//! A slide's `Narration` lowered as PowerPoint for Mac saves a recorded narration
//! (`docs/design/playback.md` 「내레이션」): the picture that carries the recording, where the call
//! stands among the slide's shapes and in the slide's lower right corner unless it states a box,
//! the step-0 effect that plays it from the start and the narration
//! audio node, the recorded time as the transition's `advTm` and the recorded clicks as the
//! slide's `TIMING` tag. The slide's own timing, transition and tags take them beside what
//! they already hold. The contract's other parts are written where the file holds them
//! (playback.md 「내레이션」 모델): the trim on the picture's media (`p14:trim`), the file's length as
//! the play command's duration, the show's events (`p14:showEvtLst`) and the laser traces
//! (`p14:laserTraceLst`) in the slide's extension list.

use std::collections::{BTreeMap, BTreeSet};

use typecore_ooxml::write_fragment;
use typecore_registry::diagnostic::Code;
use typecore_registry::node::{Child, Node, Prop};
use typecore_units::authored::length_emu;
use typeslides_model::schema::p;

use super::Builder;
use crate::library::deep_merge;
use crate::narration::{
    ICON, PICTURE_NAME, Pictured, StandIns, Trim, VOLUME, add_narration, add_recorded_ink,
    node_ids, numbered_in_order, picture_place, recorded_ink_xml,
};
use crate::presentation::INK_ACTION_PREFIX;

/// The slide extension holding the recorded laser traces ([MS-PPTX] 2.3.1.17).
pub(crate) const LASER_EXTENSION: &str = "{3A86A75C-4F4B-4683-9AE1-C65F6400EC91}";
/// The slide extension holding the recorded show events ([MS-PPTX] 2.3.1.26).
pub(crate) const EVENTS_EXTENSION: &str = "{E180D4A7-C9FB-4DFB-919C-405C955672EB}";

/// The volume a `Narration` plays at without one: PowerPoint's recording, 80000 of 100000.
pub(crate) const DEFAULT_VOLUME: f64 = 0.8;

/// What a slide's narration adds to its timing once the timing is made.
pub(super) struct Narrated {
    /// The key of the picture the narration plays.
    key: String,
    /// Its volume, 100000 the file's own.
    volume: i64,
    muted: bool,
    /// The recording's length, the play command's duration.
    length: Option<String>,
    /// The key of the content part holding the recording's strokes, if it has any.
    ink: Option<String>,
}

impl Narrated {
    /// Whether the narration has recorded strokes.
    pub(super) fn has_ink(&self) -> bool {
        self.ink.is_some()
    }

    /// `timing` with the narration added: the effect that plays its picture, its audio node and
    /// the entrance of its strokes, both shapes named by their numbers in `stand_ins`.
    fn added_to(
        &self,
        mut timing: p::SlideTiming,
        stand_ins: &mut StandIns,
    ) -> Result<p::SlideTiming, String> {
        add_narration(
            &mut timing,
            &stand_ins.number(&self.key),
            self.volume,
            self.muted,
            self.length.as_deref(),
        )?;
        if let Some(ink) = &self.ink {
            add_recorded_ink(&mut timing, &stand_ins.number(ink))?;
        }
        Ok(timing)
    }
}

impl Builder<'_> {
    /// Lowers the slide `slide_key`'s `Narration` call `node`: its picture, and its strokes after
    /// it, are put at `at` among `shapes`, and the recorded time and clicks are written into the
    /// slide's `props` (`transition`, the `TIMING` tag). `None`, with a finding, for a call that
    /// cannot be lowered.
    pub(super) fn narration(
        &mut self,
        node: &Node,
        slide_key: &str,
        props: &mut BTreeMap<String, Prop>,
        shapes: &mut Vec<Child>,
        at: usize,
    ) -> Option<Narrated> {
        let src = match node.props.get("src") {
            Some(Prop::String(s)) if !s.is_empty() => s.clone(),
            _ => {
                self.finding(
                    Code::RequiredMissing,
                    node,
                    format!("slide {slide_key:?}: a Narration names its recording in src"),
                );
                return None;
            }
        };
        let seconds = |p: Option<&Prop>| match p {
            Some(Prop::Number(n)) if *n >= 0.0 => Some(*n),
            _ => None,
        };
        let recorded = match node.props.get("recorded") {
            None | Some(Prop::Null) => None,
            p => {
                match seconds(p) {
                    Some(s) => Some(s),
                    None => {
                        self.finding(
                        Code::ValueInvalid,
                        node,
                        format!("slide {slide_key:?}: a Narration states its recorded time in seconds"),
                    );
                        return None;
                    }
                }
            }
        };
        let clicks: Vec<f64> = match node.props.get("clicks") {
            None | Some(Prop::Null) => Vec::new(),
            Some(Prop::List(items)) => {
                let read: Option<Vec<f64>> = items.iter().map(|c| seconds(Some(c))).collect();
                let ordered = read
                    .as_ref()
                    .is_some_and(|c| c.windows(2).all(|w| w[0] <= w[1]));
                match (read, ordered) {
                    (Some(c), true) => c,
                    _ => {
                        self.finding(
                            Code::ValueInvalid,
                            node,
                            format!(
                                "slide {slide_key:?}: a Narration's clicks are seconds from the slide's start, in order"
                            ),
                        );
                        return None;
                    }
                }
            }
            Some(_) => {
                self.finding(
                    Code::ValueInvalid,
                    node,
                    format!("slide {slide_key:?}: a Narration's clicks are a list of seconds"),
                );
                return None;
            }
        };
        let volume = match node.props.get("volume") {
            None | Some(Prop::Null) => DEFAULT_VOLUME,
            Some(Prop::Number(v)) if (0.0..=1.0).contains(v) => *v,
            Some(_) => {
                self.finding(
                    Code::ValueInvalid,
                    node,
                    format!("slide {slide_key:?}: a Narration's volume is from 0 to 1"),
                );
                return None;
            }
        };
        let muted = matches!(node.props.get("muted"), Some(Prop::Bool(true)));
        let fail = |this: &mut Self, what: &str| {
            this.finding(
                Code::ValueInvalid,
                node,
                format!("slide {slide_key:?}: a Narration's {what}"),
            );
        };
        let length = match node.props.get("length") {
            None | Some(Prop::Null) => None,
            Some(p) => match time_of(p) {
                Some(t) => Some(t),
                None => {
                    fail(self, "length is seconds or a time as a file writes it");
                    return None;
                }
            },
        };
        let trim = match node.props.get("trim") {
            None | Some(Prop::Null) => None,
            Some(Prop::Object(t)) => {
                let part = |name: &str| match t.get(name) {
                    None | Some(Prop::Null) => Some(None),
                    Some(p) => time_of(p).map(Some),
                };
                match (part("start"), part("end")) {
                    (Some(start), Some(end)) => Some(Trim { start, end }),
                    _ => {
                        fail(
                            self,
                            "trim states its start and end in seconds or as a file writes them",
                        );
                        return None;
                    }
                }
            }
            Some(_) => {
                fail(self, "trim is an object of start and end");
                return None;
            }
        };
        if let (Some(len), Some(t)) = (length.as_deref().and_then(ms_of), &trim) {
            let cut = t.start.as_deref().and_then(ms_of).unwrap_or(0.0)
                + t.end.as_deref().and_then(ms_of).unwrap_or(0.0);
            if cut >= len {
                fail(self, "trim leaves nothing of its length to play");
                return None;
            }
        }
        let events = match node.props.get("events") {
            None | Some(Prop::Null) => None,
            Some(Prop::List(items)) => {
                match items.iter().map(event_of).collect::<Result<Vec<_>, _>>() {
                    Ok(records) => Some(records),
                    Err(e) => {
                        fail(self, &e);
                        return None;
                    }
                }
            }
            Some(_) => {
                fail(self, "events are a list");
                return None;
            }
        };
        let laser = match node.props.get("laser") {
            None | Some(Prop::Null) => None,
            Some(Prop::List(traces)) => {
                match traces.iter().map(trace_of).collect::<Result<Vec<_>, _>>() {
                    Ok(traces) => Some(traces),
                    Err(e) => {
                        fail(self, &e);
                        return None;
                    }
                }
            }
            Some(_) => {
                fail(self, "laser is a list of traces");
                return None;
            }
        };
        let ink = match node.props.get("ink") {
            None | Some(Prop::Null) => None,
            Some(Prop::Object(ink)) => {
                let src = match ink.get("src") {
                    Some(Prop::String(s)) if !s.is_empty() => s.clone(),
                    _ => {
                        fail(self, "ink names its strokes' file in src");
                        return None;
                    }
                };
                let Some(Prop::Object(frame)) = ink.get("frame") else {
                    fail(self, "ink states the box around its strokes in frame");
                    return None;
                };
                match box_of(frame) {
                    Some(frame) => Some((src, frame)),
                    None => {
                        fail(self, "ink's frame states x, y, width and height as lengths");
                        return None;
                    }
                }
            }
            Some(_) => {
                fail(self, "ink is an object of src and frame");
                return None;
            }
        };
        let icon = match node.props.get("icon") {
            Some(Prop::String(s)) if !s.is_empty() => s.clone(),
            _ => ICON.to_string(),
        };
        let name = match node.props.get("name") {
            None | Some(Prop::Null) => PICTURE_NAME.to_string(),
            Some(Prop::String(s)) => s.clone(),
            Some(_) => {
                fail(self, "name is text");
                return None;
            }
        };
        let frame = match node.props.get("frame") {
            None | Some(Prop::Null) => {
                let (cx, cy) = self.slide_size;
                self.deck_reads.slide_size = Some((cx, cy));
                picture_place(cx, cy)
            }
            Some(p) => {
                let stated = match p {
                    Prop::Object(frame) => box_of(frame),
                    _ => None,
                };
                let Some(stated) = stated else {
                    fail(self, "frame states x, y, width and height as lengths");
                    return None;
                };
                stated
            }
        };
        let residue = match node.props.get("shape") {
            None | Some(Prop::Null) => BTreeMap::new(),
            Some(Prop::Object(residue)) => residue.clone(),
            Some(_) => {
                fail(self, "shape is an object of its picture's props");
                return None;
            }
        };
        let key = node
            .key
            .clone()
            .unwrap_or_else(|| format!("narration-{slide_key}"));
        let pictured = Pictured {
            src: &src,
            icon: &icon,
            name: &name,
            frame,
            trim: trim.as_ref(),
        };
        let mut picture = match pictured.node(self.registry) {
            Ok(picture) => picture,
            Err(e) => {
                self.finding(
                    Code::ValueInvalid,
                    node,
                    format!("slide {slide_key:?}: {e}"),
                );
                return None;
            }
        };
        picture.props = deep_merge(picture.props, residue);
        picture.key = Some(key.clone());
        picture.source = node.source.clone();
        picture.path = node.path.clone();
        shapes.insert(at, Child::from(picture));
        // The recording's strokes: the content part PowerPoint saves, inside its branch, after
        // the picture (playback.md 「녹음한 잉크」).
        let ink_key = match ink {
            Some((src, frame)) => {
                let targets = BTreeMap::from([(
                    "rIdInk".to_string(),
                    Prop::String(format!("{INK_ACTION_PREFIX}{src}")),
                )]);
                let tree = match self.registry.node_from_xml(
                    "p:CT_GroupShape",
                    &recorded_ink_xml(frame),
                    &targets,
                ) {
                    Ok((tree, _)) => tree,
                    Err(e) => {
                        fail(self, &e);
                        return None;
                    }
                };
                let ink_key = format!("{key}-ink");
                let Some(mut part) = tree.children.into_iter().find_map(|c| match c {
                    Child::Node(n) if n.component.ends_with("AlternateContent") => Some(n),
                    _ => None,
                }) else {
                    fail(self, "ink could not be written");
                    return None;
                };
                mark_ink(&mut part, &ink_key);
                part.source = node.source.clone();
                part.path = node.path.clone();
                shapes.insert(at + 1, Child::Node(part));
                Some(ink_key)
            }
            None => None,
        };
        if let Some(recorded) = recorded {
            write_advance(props, recorded);
        }
        write_clicks(props, &clicks);
        if let Some(traces) = laser {
            let list = Prop::Object(BTreeMap::from([(
                "tracePtLst".to_string(),
                Prop::List(traces),
            )]));
            write_extension(props, LASER_EXTENSION, "laserTraceLst", list);
        }
        if let Some(records) = events {
            let list = Prop::Object(BTreeMap::from([(
                "choice".to_string(),
                Prop::List(records),
            )]));
            write_extension(props, EVENTS_EXTENSION, "showEvtLst", list);
        }
        // Rounded to PowerPoint's whole thousandths of the file's volume; within 0 and 100000.
        #[allow(clippy::cast_possible_truncation)]
        let volume = (volume * 100_000.0).round() as i64;
        Some(Narrated {
            key,
            volume: if volume == 80_000 { VOLUME } else { volume },
            muted,
            length,
            ink: ink_key,
        })
    }

    /// `timing`, made when the slide has none, with the narration `narrated` plays added: the
    /// step-0 effect that plays it from the start and its audio node. Its time nodes are numbered
    /// in the order they stand; a timing `as_written` in the slide's schema prop keeps the numbers
    /// it states, and the narration's nodes take free ones.
    pub(super) fn narration_timing(
        &mut self,
        node: &Node,
        timing: Option<Node>,
        narrated: &Narrated,
        component: &str,
        as_written: bool,
    ) -> Option<Node> {
        // The timing is read here on its own, before the slide's shapes are written: numbers stand
        // for the shapes it names by key.
        let mut stand_ins = StandIns::default();
        let model: p::SlideTiming = match &timing {
            Some(t) => {
                let (numbered, numbers) = StandIns::numbering(t);
                stand_ins = numbers;
                self.settings(&numbered, "p:CT_SlideTiming", "p:timing")
            }
            None => p::SlideTiming::default(),
        };
        let kept = if as_written {
            node_ids(&model)
        } else {
            BTreeSet::new()
        };
        let made = narrated
            .added_to(model, &mut stand_ins)
            .and_then(|made| numbered_in_order(&made, &kept))
            .and_then(|made| {
                self.registry.node_from_xml(
                    "p:CT_SlideTiming",
                    &write_fragment(&made, "p:timing"),
                    &BTreeMap::new(),
                )
            });
        match made {
            Ok((mut written, _)) => {
                stand_ins.name(&mut written);
                written.component = component.to_string();
                if let Some(t) = &timing {
                    written.source = t.source.clone();
                    written.path = t.path.clone();
                }
                Some(written)
            }
            Err(e) => {
                self.finding(Code::ValueInvalid, node, e);
                timing
            }
        }
    }
}

/// Keys the content part inside the branch `node` as `key`, the target its entrance names: the
/// branch reads its content part as a prop, which becomes its keyed `ContentPart` child, the
/// form an imported slide writes it in.
fn mark_ink(node: &mut Node, key: &str) {
    for child in &mut node.children {
        let Child::Node(choice) = child else {
            continue;
        };
        let part = match choice.props.remove("contentPart") {
            Some(Prop::List(mut items)) if items.len() == 1 => items.pop(),
            Some(Prop::Object(o)) => Some(Prop::Object(o)),
            Some(other) => {
                choice.props.insert("contentPart".to_string(), other);
                None
            }
            None => None,
        };
        if let Some(Prop::Object(props)) = part {
            let mut part = Node::new("ContentPart".to_string());
            part.key = Some(key.to_string());
            part.props = props;
            choice.children.push(Child::from(part));
            return;
        }
    }
}

/// The slide's transition advancing after `recorded` seconds: on its `transition` prop, made
/// as PowerPoint's recorded transition (slow, `p14:dur` 2000) where it has none.
fn write_advance(props: &mut BTreeMap<String, Prop>, recorded: f64) {
    // Whole milliseconds, as `advTm` counts them.
    #[allow(clippy::cast_possible_truncation)]
    let ms = (recorded * 1000.0).round() as i64;
    let transition = props.entry("transition".to_string()).or_insert_with(|| {
        Prop::Object(BTreeMap::from([
            ("dur".to_string(), Prop::String("2000".to_string())),
            ("spd".to_string(), Prop::String("slow".to_string())),
        ]))
    });
    if let Prop::Object(t) = transition {
        t.insert("advTm".to_string(), Prop::String(ms.to_string()));
    }
}

/// The slide's `TIMING` tag for `clicks`, seconds from the slide's start: on its `tags` prop
/// where it writes one, else on its own tag list (`cSld.custDataLst.tags.rId`). No clicks
/// write no tag.
fn write_clicks(props: &mut BTreeMap<String, Prop>, clicks: &[f64]) {
    if clicks.is_empty() {
        return;
    }
    let value = timing_value(clicks);
    if let Some(Prop::Object(tags)) = props.get_mut("tags") {
        tags.insert("TIMING".to_string(), Prop::String(value));
        return;
    }
    let mut at = props;
    for name in ["cSld", "custDataLst", "tags", "rId"] {
        let next = at
            .entry(name.to_string())
            .or_insert_with(|| Prop::Object(BTreeMap::new()));
        let Prop::Object(inner) = next else {
            return;
        };
        at = inner;
    }
    at.insert("TIMING".to_string(), Prop::String(value));
}

/// A time of a narration's record as the file writes it: seconds as whole milliseconds, or a
/// string already in the file's notation (`ST_UniversalTimeOffset`, [MS-PPTX] 2.3.4.6), kept as
/// written. `None` for anything else.
fn time_of(p: &Prop) -> Option<String> {
    match p {
        Prop::Number(n) if n.is_finite() && *n >= 0.0 => {
            // Whole milliseconds, as a new value is written.
            #[allow(clippy::cast_possible_truncation)]
            let ms = (n * 1000.0).round() as i64;
            Some(ms.to_string())
        }
        Prop::String(s) if is_time_offset(s) => Some(s.clone()),
        _ => None,
    }
}

/// Whether `s` is an `ST_UniversalTimeOffset`: a decimal, a sign allowed, then a unit of `h`,
/// `min`, `s`, `ms`, `µs` or `ns`, or none for milliseconds.
fn is_time_offset(s: &str) -> bool {
    let number = s
        .strip_suffix("min")
        .or_else(|| s.strip_suffix("ms"))
        .or_else(|| s.strip_suffix("µs"))
        .or_else(|| s.strip_suffix("ns"))
        .or_else(|| s.strip_suffix('h'))
        .or_else(|| s.strip_suffix('s'))
        .unwrap_or(s);
    let digits = number.strip_prefix('-').unwrap_or(number);
    let mut parts = digits.splitn(2, '.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next();
    !whole.is_empty()
        && whole.bytes().all(|b| b.is_ascii_digit())
        && fraction.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
}

/// The milliseconds an `ST_UniversalTimeOffset` states.
fn ms_of(s: &str) -> Option<f64> {
    let (number, per_ms) = [
        ("min", 60_000.0),
        ("ms", 1.0),
        ("µs", 0.001),
        ("ns", 0.000_001),
        ("h", 3_600_000.0),
        ("s", 1000.0),
    ]
    .iter()
    .find_map(|(unit, per)| s.strip_suffix(unit).map(|n| (n, *per)))
    .unwrap_or((s, 1.0));
    number.parse::<f64>().ok().map(|n| n * per_ms)
}

/// The box `frame` states as lengths: x, y, width and height in EMU.
fn box_of(frame: &BTreeMap<String, Prop>) -> Option<(i64, i64, i64, i64)> {
    let length = |name: &str| match frame.get(name) {
        Some(Prop::Number(n)) if n.fract() == 0.0 => Some(*n),
        Some(Prop::String(s)) => length_emu(s).map(f64::round),
        _ => None,
    };
    let (x, y) = (length("x")?, length("y")?);
    let (width, height) = (length("width")?, length("height")?);
    if width < 0.0 || height < 0.0 {
        return None;
    }
    // Whole EMU, far within i64.
    #[allow(clippy::cast_possible_truncation)]
    let stated = (x as i64, y as i64, width as i64, height as i64);
    Some(stated)
}

/// One recorded show event as the file's record (`p14:showEvtLst`'s choice): its element by
/// kind, `time`, `objId` (a key, which the deck turns into the shape's id, or a stated id), a
/// trigger's `type` and a seek's `seek`.
pub(crate) fn event_of(p: &Prop) -> Result<Prop, String> {
    let Prop::Object(e) = p else {
        return Err("events are objects".to_string());
    };
    let text = |name: &str| match e.get(name) {
        Some(Prop::String(s)) => Some(s.clone()),
        _ => None,
    };
    let element = match text("kind").as_deref() {
        Some("trigger") => "triggerEvt",
        Some("play") => "playEvt",
        Some("stop") => "stopEvt",
        Some("pause") => "pauseEvt",
        Some("resume") => "resumeEvt",
        Some("seek") => "seekEvt",
        Some("null") => "nullEvt",
        _ => return Err("events name their kind".to_string()),
    };
    let time = e
        .get("at")
        .and_then(time_of)
        .ok_or_else(|| "events state when, in seconds or as a file writes it".to_string())?;
    let target = match e.get("target") {
        Some(Prop::String(key)) if !key.is_empty() => Prop::String(key.clone()),
        Some(Prop::Number(id)) if id.fract() == 0.0 && *id >= 0.0 => Prop::Number(*id),
        _ => return Err("events name the shape they happened on".to_string()),
    };
    let mut record = BTreeMap::from([
        ("time".to_string(), Prop::String(time)),
        ("objId".to_string(), target),
    ]);
    match element {
        "triggerEvt" => {
            let event =
                text("event").ok_or_else(|| "a trigger event names its event".to_string())?;
            record.insert("type".to_string(), Prop::String(event));
        }
        "seekEvt" => {
            let to = e
                .get("to")
                .and_then(time_of)
                .ok_or_else(|| "a seek event states where it seeks to".to_string())?;
            record.insert("seek".to_string(), Prop::String(to));
        }
        _ => {}
    }
    Ok(Prop::Object(BTreeMap::from([(
        element.to_string(),
        Prop::Object(record),
    )])))
}

/// One laser trace as the file's list of points (`p14:tracePtLst`): each point's time and its
/// place on the slide in EMU.
pub(crate) fn trace_of(p: &Prop) -> Result<Prop, String> {
    let Prop::List(points) = p else {
        return Err("laser traces are lists of points".to_string());
    };
    let point = |p: &Prop| -> Result<Prop, String> {
        let Prop::Object(pt) = p else {
            return Err("laser points are objects".to_string());
        };
        let t = pt.get("at").and_then(time_of).ok_or_else(|| {
            "laser points state when, in seconds or as a file writes it".to_string()
        })?;
        let place = |name: &str| match pt.get(name) {
            Some(Prop::Number(n)) if n.fract() == 0.0 => Some(*n),
            Some(Prop::String(s)) => length_emu(s).map(f64::round),
            _ => None,
        };
        let (Some(x), Some(y)) = (place("x"), place("y")) else {
            return Err("laser points state their place as lengths".to_string());
        };
        Ok(Prop::Object(BTreeMap::from([
            ("t".to_string(), Prop::String(t)),
            ("x".to_string(), Prop::Number(x)),
            ("y".to_string(), Prop::Number(y)),
        ])))
    };
    let points = points.iter().map(point).collect::<Result<Vec<_>, _>>()?;
    Ok(Prop::Object(BTreeMap::from([(
        "tracePt".to_string(),
        Prop::List(points),
    )])))
}

/// The slide's extension `uri` holding `name` as `value`, on its `extLst` prop: the one of that
/// uri the slide states is replaced.
fn write_extension(props: &mut BTreeMap<String, Prop>, uri: &str, name: &str, value: Prop) {
    let list = props
        .entry("extLst".to_string())
        .or_insert_with(|| Prop::Object(BTreeMap::new()));
    let Prop::Object(list) = list else {
        return;
    };
    let ext = list
        .entry("ext".to_string())
        .or_insert_with(|| Prop::List(Vec::new()));
    let Prop::List(ext) = ext else {
        return;
    };
    ext.retain(
        |e| !matches!(e, Prop::Object(o) if o.get("uri") == Some(&Prop::String(uri.to_string()))),
    );
    ext.push(Prop::Object(BTreeMap::from([
        (name.to_string(), value),
        ("uri".to_string(), Prop::String(uri.to_string())),
    ])));
}

/// The `TIMING` tag's value: `|` before each click's seconds since the click before it (the
/// first since the slide's start), as PowerPoint writes them.
pub(crate) fn timing_value(clicks: &[f64]) -> String {
    let mut out = String::new();
    let mut before = 0.0;
    for c in clicks {
        let gap = ((c - before) * 1000.0).round() / 1000.0;
        out.push('|');
        out.push_str(&format_seconds(gap));
        before = *c;
    }
    out
}

/// Seconds as the shortest decimal PowerPoint writes: no trailing zeros, no point for a whole
/// number.
fn format_seconds(s: f64) -> String {
    let text = format!("{s:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    text.to_string()
}

#[cfg(test)]
mod tests {
    use super::timing_value;

    #[test]
    fn the_timing_tag_counts_seconds_since_the_click_before() {
        assert_eq!(timing_value(&[3.1, 6.1]), "|3.1|3");
        assert_eq!(timing_value(&[0.5]), "|0.5");
        assert_eq!(timing_value(&[1.5, 3.1]), "|1.5|1.6");
    }
}
