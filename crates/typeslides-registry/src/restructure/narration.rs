//! R15 (`docs/design/import-restructuring.md`): a slide's recorded narration read back as the one
//! `Narration` call that writes it. A file holds a narration in several places: the picture that
//! carries the recording, the time nodes that play it, the transition's time, the clicks' tag and
//! the records in the slide's extension list. A candidate takes out of the slide what the call
//! writes again; the restructurer keeps the one with which the slide writes the same
//! ([`Registry::slide_alone`]).

use std::collections::BTreeMap;
use std::slice;

use typecore_ooxml::write_fragment;
use typecore_registry::node::{Child, Node, Prop, object};
use typecore_registry::write::{ALTERNATE_CONTENT, CHOICE, Writer};
use typeslides_model::read_part;
use typeslides_model::schema::p;
use typeslides_model::timing::MEDIA_EXTENSION;

use super::units::{UnitKind, print_leaves};
use super::{at, remove};
use crate::Registry;
use crate::deck::narration::{
    DEFAULT_VOLUME, EVENTS_EXTENSION, LASER_EXTENSION, event_of, timing_value, trace_of,
};
use crate::narration::{
    ICON, PICTURE_NAME, Pictured, StandIns, Trim, is_empty, narration_target, picture_place,
    playing, remove_narration, remove_recorded_ink, root_children, root_ctn,
};
use crate::presentation::INK_ACTION_PREFIX;

type Props = BTreeMap<String, Prop>;

/// The transition a slide with none takes from its narration's recorded time, the time left out.
const RECORDED_TRANSITION: [(&str, &str); 2] = [("dur", "2000"), ("spd", "slow")];

/// Which parts of a narration a candidate reads back.
#[derive(Clone, Copy)]
struct Take {
    /// The strokes drawn while recording.
    ink: bool,
    /// The picture as it is but for its shape number and its creation ID, which the call then
    /// leaves to the registry as any other element does.
    unnumbered: bool,
}

impl Registry {
    /// The forms of `slide`, a slide as an import reads it in a presentation whose slides are
    /// `size` (EMU), with its recorded narration as a `Narration` call, those that state less
    /// first: with its strokes and without, its picture numbered by the registry and with the
    /// number the file gives it. Empty for a narration no call writes, and `None` for a slide that
    /// has none.
    pub fn raise_narration(&self, slide: &Node, size: (i64, i64)) -> Option<Vec<Node>> {
        let Some(timing @ Prop::Object(stated)) = slide.props.get("timing") else {
            return None;
        };
        if !states(timing, "isNarration") {
            return None;
        }
        let mut node = Node::new(self.component_name("p:CT_SlideTiming"));
        node.props = stated.clone();
        let (numbered, stand_ins) = StandIns::numbering(&node);
        let mut writer = Writer::new(self, self);
        let xml = writer.part("p:CT_SlideTiming", "p:timing", &numbered, "timing")?;
        let model: p::SlideTiming = read_part(xml.as_bytes()).ok()?;
        let number = narration_target(&model)?;
        let narrated = Narrated {
            registry: self,
            slide,
            size,
            timing: model,
            stand_ins,
            number,
        };
        let takes = [(true, true), (true, false), (false, true), (false, false)];
        Some(
            takes
                .into_iter()
                .filter_map(|(ink, unnumbered)| narrated.raised(Take { ink, unnumbered }))
                .collect(),
        )
    }
}

/// A slide whose timing plays a narration.
struct Narrated<'a> {
    registry: &'a Registry,
    slide: &'a Node,
    /// The size of the presentation's slides in EMU.
    size: (i64, i64),
    /// The slide's timing, each shape it names by key named by a number of `stand_ins`.
    timing: p::SlideTiming,
    stand_ins: StandIns,
    /// The number of the shape the narration plays.
    number: String,
}

impl Narrated<'_> {
    /// The slide with its narration as a call that states what `take` says; `None` when the
    /// narration is not held in the form the call writes.
    fn raised(&self, take: Take) -> Option<Node> {
        let key = self.stand_ins.key(&self.number)?;
        let place = self.slide.children.iter().position(|c| {
            matches!(c, Child::Node(n) if n.component == "Picture" && n.key.as_deref() == Some(key))
        })?;
        let Child::Node(picture) = &self.slide.children[place] else {
            return None;
        };
        let mut out = self.slide.clone();
        let mut timing = self.timing.clone();
        let mut call = Node::new("Narration");
        call.key = Some(key.to_string());
        self.read_picture(picture, take.unnumbered, &mut call.props)?;
        self.read_playing(&mut call.props)?;
        if take.ink {
            // The strokes stand after the picture, where the call writes them.
            let (ink, spid) = self.ink_after(place)?;
            if !remove_recorded_ink(&mut timing, &spid) {
                return None;
            }
            out.children.remove(place + 1);
            call.props.insert("ink".to_string(), ink);
        }
        lift_times(&mut out.props, &mut call.props);
        lift_records(&mut out.props, &mut call.props);
        remove_narration(&mut timing, &self.number);
        self.put_timing(&timing, &mut out.props)?;
        out.children[place] = Child::from(self.registry.print_units(&call).unwrap_or(call));
        Some(out)
    }

    /// Writes what the narration's picture states as `props`: the recording, its trim, the icon,
    /// the name and the box where they are not the ones a call writes without them, and the rest
    /// as residue.
    fn read_picture(&self, picture: &Node, unnumbered: bool, props: &mut Props) -> Option<()> {
        let registry = self.registry;
        let src = text(at(
            &picture.props,
            &["nvPicPr", "nvPr", "audioFile", "rLink"],
        )?)?;
        let extensions = at(&picture.props, &["nvPicPr", "nvPr", "extLst", "ext"])?;
        let Prop::Object(media) = entries(extensions)
            .iter()
            .find_map(|e| extension(e, MEDIA_EXTENSION)?.get("media"))?
        else {
            return None;
        };
        let trim = match media.get("trim") {
            Some(Prop::Object(t)) => Some(Trim {
                start: t.get("st").and_then(text),
                end: t.get("end").and_then(text),
            }),
            _ => None,
        };
        let icon = text(at(&picture.props, &["blipFill", "blip", "rEmbed"])?)?;
        let name = at(&picture.props, &["nvPicPr", "cNvPr", "name"])
            .and_then(text)
            .unwrap_or_else(|| PICTURE_NAME.to_string());
        let place = picture_place(self.size.0, self.size.1);
        let frame = at(&picture.props, &["spPr", "xfrm"])
            .and_then(frame_of)
            .unwrap_or(place);
        let written = Pictured {
            src: &src,
            icon: &icon,
            name: &name,
            frame,
            trim: trim.as_ref(),
        }
        .node(registry)
        .ok()?;
        let bare = if unnumbered {
            registry.drop_shape_id(picture)
        } else {
            None
        };
        let target = registry.normalized(bare.as_ref().unwrap_or(picture));
        let residue = registry.rest_of(&written, &registry.normalized(&written), &target);
        props.insert("src".to_string(), Prop::String(src));
        if icon != ICON {
            props.insert("icon".to_string(), Prop::String(icon));
        }
        if name != PICTURE_NAME {
            props.insert("name".to_string(), Prop::String(name));
        }
        if frame != place {
            props.insert("frame".to_string(), frame_prop(frame));
        }
        if let Some(Trim { start, end }) = trim {
            let sides = [("start", start), ("end", end)];
            let stated: Props = sides
                .into_iter()
                .filter_map(|(side, t)| Some((side.to_string(), time(&t?))))
                .collect();
            props.insert("trim".to_string(), Prop::Object(stated));
        }
        if !residue.is_empty() {
            props.insert("shape".to_string(), Prop::Object(residue));
        }
        Some(())
    }

    /// Writes how the narration's time nodes play the recording as `props`: its length, its volume
    /// and whether it is muted.
    fn read_playing(&self, props: &mut Props) -> Option<()> {
        let command = playing(root_ctn(&self.timing)?, &self.number)?;
        match &command.c_bhvr.as_deref()?.c_tn.as_deref()?.dur {
            // The length a recording of PowerPoint for Mac states, whatever the file's is.
            Some(p::TLTime::Integer(1)) => {}
            Some(p::TLTime::Integer(length)) => {
                props.insert("length".to_string(), time(&length.to_string()));
            }
            Some(p::TLTime::Unknown(length)) => {
                props.insert("length".to_string(), time(length));
            }
            Some(p::TLTime::TLTimeIndefinite(_)) | None => return None,
        }
        let audio = root_children(&self.timing)?.iter().find_map(|c| match c {
            p::TimeNodeListChoiceChoice::Audio(a) if a.is_narration == Some(true) => {
                a.c_media_node.as_deref()
            }
            _ => None,
        })?;
        let volume = audio.vol?.0 as f64 / 100_000.0;
        if volume != DEFAULT_VOLUME {
            props.insert("volume".to_string(), Prop::Number(volume));
        }
        if audio.mute == Some(true) {
            props.insert("muted".to_string(), Prop::Bool(true));
        }
        Some(())
    }

    /// The `ink` prop for the strokes that stand after the child at `place`, and the number the
    /// slide's timing names them by; `None` when what stands there is not a recording's strokes in
    /// the form a call writes: a content part related to an ink action file inside its branch.
    fn ink_after(&self, place: usize) -> Option<(Prop, String)> {
        let Child::Node(alternate) = self.slide.children.get(place + 1)? else {
            return None;
        };
        if alternate.component != ALTERNATE_CONTENT {
            return None;
        }
        let part = alternate.children.iter().find_map(|c| match c {
            Child::Node(branch) if branch.component == CHOICE => match &branch.children[..] {
                [Child::Node(part)] if part.component == "ContentPart" => Some(part),
                _ => None,
            },
            _ => None,
        })?;
        let related = part.props.get("rId").and_then(text)?;
        let src = related.strip_prefix(INK_ACTION_PREFIX)?;
        let frame = part.props.get("xfrm").and_then(frame_of)?;
        // The timing names a content part by the number its non-visual properties state.
        let number = part.children.iter().find_map(|c| match c {
            Child::Node(nv) if nv.component == "P14ContentPartNonVisual" => {
                match at(&nv.props, &["cNvPr", "id"]) {
                    Some(Prop::Number(number)) => Some(number.to_string()),
                    _ => None,
                }
            }
            _ => None,
        })?;
        let ink = object([
            ("src", Prop::String(src.to_string())),
            ("frame", frame_prop(frame)),
        ]);
        Some((ink, number))
    }

    /// Puts `timing`, what the slide's timing plays beside its narration, on the slide's `props`,
    /// its shapes named by their keys again; a timing that plays nothing more leaves none.
    fn put_timing(&self, timing: &p::SlideTiming, props: &mut Props) -> Option<()> {
        if is_empty(timing) && timing.bld_lst.is_none() && timing.ext_lst.is_none() {
            props.remove("timing");
            return Some(());
        }
        let xml = write_fragment(timing, "p:timing");
        let (mut node, _) = self
            .registry
            .node_from_xml("p:CT_SlideTiming", &xml, &BTreeMap::new())
            .ok()?;
        self.stand_ins.name(&mut node);
        props.insert("timing".to_string(), Prop::Object(node.props));
        Some(())
    }
}

/// Moves the recorded time and the recorded clicks from the slide's `props` to the `call`: the
/// transition's `advTm`, with the transition where the call makes the same one, and the `TIMING`
/// tag where the call writes the same text.
fn lift_times(props: &mut Props, call: &mut Props) {
    if let Some(Prop::Object(transition)) = props.get_mut("transition")
        && let Some(shown) = transition.get("advTm").and_then(text)
        && let Prop::Number(seconds) = time(&shown)
    {
        call.insert("recorded".to_string(), Prop::Number(seconds));
        transition.remove("advTm");
        let made = transition.len() == RECORDED_TRANSITION.len()
            && RECORDED_TRANSITION
                .iter()
                .all(|(name, value)| transition.get(*name) == Some(&Prop::from(*value)));
        if made {
            props.remove("transition");
        }
    }
    for path in [
        &["cSld", "custDataLst", "tags", "rId", "TIMING"][..],
        &["tags", "TIMING"][..],
    ] {
        if let Some(clicks) = at(props, path).and_then(text).and_then(|t| clicks_of(&t)) {
            remove(props, path);
            call.insert(
                "clicks".to_string(),
                Prop::List(clicks.into_iter().map(Prop::Number).collect()),
            );
            return;
        }
    }
}

/// The clicks a `TIMING` tag of `value` records, in seconds from the slide's start; `None` when
/// writing them gives another text.
fn clicks_of(value: &str) -> Option<Vec<f64>> {
    let mut at = 0.0;
    let mut clicks = Vec::new();
    for gap in value.strip_prefix('|')?.split('|') {
        let gap: f64 = gap.parse().ok()?;
        // Whole milliseconds, so that the sums do not drift.
        at = ((at + gap) * 1000.0).round() / 1000.0;
        clicks.push(at);
    }
    (timing_value(&clicks) == value).then_some(clicks)
}

/// Moves the records of the show the slide's extensions hold from its `props` to the `call`: the
/// call writes the laser traces and then the show's events after every other extension, so those
/// alone that stand last in that order move.
fn lift_records(props: &mut Props, call: &mut Props) {
    lift_last(props, call, "events", |last| {
        events_of(extension(last, EVENTS_EXTENSION)?.get("showEvtLst")?)
    });
    lift_last(props, call, "laser", |last| {
        traces_of(extension(last, LASER_EXTENSION)?.get("laserTraceLst")?)
    });
}

/// Moves the last extension of the slide's `props` to the prop `name` of the `call` when `read`
/// gives what it says as that prop.
fn lift_last(
    props: &mut Props,
    call: &mut Props,
    name: &str,
    read: impl FnOnce(&Prop) -> Option<Prop>,
) {
    let Some(Prop::List(extensions)) = at(props, &["extLst", "ext"]) else {
        return;
    };
    let Some((last, before)) = extensions.split_last() else {
        return;
    };
    let Some(stated) = read(last) else {
        return;
    };
    let before = before.to_vec();
    call.insert(name.to_string(), stated);
    if before.is_empty() {
        remove(props, &["extLst", "ext"]);
    } else if let Some(Prop::Object(list)) = props.get_mut("extLst") {
        list.insert("ext".to_string(), Prop::List(before));
    }
}

/// The show's events of a `p14:showEvtLst` as the `events` prop; `None` for a list with a record
/// the prop does not write as it is.
fn events_of(list: &Prop) -> Option<Prop> {
    let Prop::Object(list) = list else {
        return None;
    };
    let [(name, held)] = list.iter().collect::<Vec<_>>()[..] else {
        return None;
    };
    // Records of one kind are read as that kind's list, records of several as one list of
    // single entries.
    let records: Vec<(&str, &Prop)> = if name == "choice" {
        entries(held)
            .iter()
            .map(|one| match one {
                Prop::Object(one) if one.len() == 1 => {
                    one.first_key_value().map(|(k, v)| (k.as_str(), v))
                }
                _ => None,
            })
            .collect::<Option<_>>()?
    } else {
        entries(held).iter().map(|r| (name.as_str(), r)).collect()
    };
    records
        .into_iter()
        .map(|(element, record)| {
            let event = event_from(element, record)?;
            let Prop::Object(written) = event_of(&event).ok()? else {
                return None;
            };
            (written.get(element) == Some(record)).then_some(event)
        })
        .collect::<Option<Vec<_>>>()
        .map(Prop::List)
}

/// One record of the show's events, `element` its name in the file.
fn event_from(element: &str, record: &Prop) -> Option<Prop> {
    let Prop::Object(record) = record else {
        return None;
    };
    let kind = match element {
        "triggerEvt" => "trigger",
        "playEvt" => "play",
        "stopEvt" => "stop",
        "pauseEvt" => "pause",
        "resumeEvt" => "resume",
        "seekEvt" => "seek",
        "nullEvt" => "null",
        _ => return None,
    };
    let mut event = Props::from([("kind".to_string(), Prop::from(kind))]);
    for (name, value) in record {
        let (name, value) = match (name.as_str(), kind) {
            ("time", _) => ("at", time(&text(value)?)),
            ("objId", _) => ("target", value.clone()),
            ("type", "trigger") => ("event", value.clone()),
            ("seek", "seek") => ("to", time(&text(value)?)),
            _ => return None,
        };
        event.insert(name.to_string(), value);
    }
    Some(Prop::Object(event))
}

/// The laser traces of a `p14:laserTraceLst` as the `laser` prop; `None` for a list with a trace
/// the prop does not write as it is.
fn traces_of(list: &Prop) -> Option<Prop> {
    let point = |point: &Prop| {
        let Prop::Object(stated) = point else {
            return None;
        };
        let mut place = object([
            ("x", stated.get("x")?.clone()),
            ("y", stated.get("y")?.clone()),
        ]);
        print_leaves(UnitKind::Length, &mut place);
        let Prop::Object(mut point) = place else {
            return None;
        };
        point.insert("at".to_string(), time(&stated.get("t").and_then(text)?));
        Some(Prop::Object(point))
    };
    let Prop::Object(list) = list else {
        return None;
    };
    entries(list.get("tracePtLst")?)
        .iter()
        .map(|trace| {
            let Prop::Object(stated) = trace else {
                return None;
            };
            let points = entries(stated.get("tracePt")?)
                .iter()
                .map(point)
                .collect::<Option<Vec<_>>>()?;
            let points = Prop::List(points);
            (trace_of(&points).ok()? == *trace).then_some(points)
        })
        .collect::<Option<Vec<_>>>()
        .map(Prop::List)
}

/// A time the file states as a `Narration` states it: whole milliseconds in seconds, any other
/// notation as the file writes it.
fn time(stated: &str) -> Prop {
    match stated.parse::<u32>() {
        Ok(ms) if ms.to_string() == stated => Prop::Number(f64::from(ms) / 1000.0),
        _ => Prop::String(stated.to_string()),
    }
}

/// The box a transform (`xfrm`) states: x, y, width and height in EMU.
fn frame_of(xfrm: &Prop) -> Option<(i64, i64, i64, i64)> {
    let Prop::Object(xfrm) = xfrm else {
        return None;
    };
    // Whole EMU, far within i64.
    let length = |path: [&str; 2]| match at(xfrm, &path) {
        Some(Prop::Number(n)) if n.fract() == 0.0 => Some(*n as i64),
        _ => None,
    };
    Some((
        length(["off", "x"])?,
        length(["off", "y"])?,
        length(["ext", "cx"])?,
        length(["ext", "cy"])?,
    ))
}

/// A box as a `frame` prop states it, its lengths with their units.
fn frame_prop((x, y, width, height): (i64, i64, i64, i64)) -> Prop {
    let mut frame = object([
        ("x", Prop::Number(x as f64)),
        ("y", Prop::Number(y as f64)),
        ("width", Prop::Number(width as f64)),
        ("height", Prop::Number(height as f64)),
    ]);
    print_leaves(UnitKind::Length, &mut frame);
    frame
}

fn text(value: &Prop) -> Option<String> {
    match value {
        Prop::String(s) => Some(s.clone()),
        _ => None,
    }
}

/// The items of a list; a value that is no list is its one item.
fn entries(value: &Prop) -> &[Prop] {
    match value {
        Prop::List(items) => items,
        one => slice::from_ref(one),
    }
}

/// The extension `entry` when it is the one of `uri`.
fn extension<'p>(entry: &'p Prop, uri: &str) -> Option<&'p Props> {
    match entry {
        Prop::Object(e) if e.get("uri").and_then(text).as_deref() == Some(uri) => Some(e),
        _ => None,
    }
}

/// Whether `value` or anything it holds states the prop `name`.
fn states(value: &Prop, name: &str) -> bool {
    match value {
        Prop::Object(o) => o.contains_key(name) || o.values().any(|v| states(v, name)),
        Prop::List(items) => items.iter().any(|v| states(v, name)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_are_read_back_only_when_they_write_the_same_tag() {
        assert_eq!(clicks_of("|3.1|3"), Some(vec![3.1, 6.1]));
        assert_eq!(clicks_of("|1.5|1.6|0.001"), Some(vec![1.5, 3.1, 3.101]));
        // A tag with more digits than a click is written with, and one of another form.
        assert_eq!(clicks_of("|3.1000"), None);
        assert_eq!(clicks_of("3.1"), None);
        assert_eq!(clicks_of("|"), None);
    }

    #[test]
    fn a_time_in_whole_milliseconds_is_seconds_and_any_other_stays_as_written() {
        assert_eq!(time("14730"), Prop::Number(14.73));
        assert_eq!(time("0"), Prop::Number(0.0));
        assert_eq!(time("0.4s"), Prop::from("0.4s"));
        assert_eq!(time("0500"), Prop::from("0500"));
    }

    #[test]
    fn records_that_do_not_stand_last_in_the_order_the_call_writes_stay() {
        let events = || {
            object([
                (
                    "showEvtLst",
                    object([(
                        "nullEvt",
                        Prop::List(vec![object([
                            ("time", Prop::from("0")),
                            ("objId", Prop::Number(4.0)),
                        ])]),
                    )]),
                ),
                ("uri", Prop::from(EVENTS_EXTENSION)),
            ])
        };
        let laser = || {
            object([
                (
                    "laserTraceLst",
                    object([("tracePtLst", Prop::List(Vec::new()))]),
                ),
                ("uri", Prop::from(LASER_EXTENSION)),
            ])
        };
        let lifted = |ext: Vec<Prop>| {
            let mut props =
                Props::from([("extLst".to_string(), object([("ext", Prop::List(ext))]))]);
            let mut call = Props::new();
            lift_records(&mut props, &mut call);
            let names: Vec<String> = call.into_keys().collect();
            let left = at(&props, &["extLst", "ext"]).map_or(0, |e| entries(e).len());
            (names, left)
        };
        let names = |of: &[&str]| of.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(
            lifted(vec![laser(), events()]),
            (names(&["events", "laser"]), 0)
        );
        assert_eq!(lifted(vec![events(), laser()]), (names(&["laser"]), 1));
        let other = object([("uri", Prop::from("{0}"))]);
        assert_eq!(lifted(vec![laser(), events(), other]), (names(&[]), 3));
    }
}
