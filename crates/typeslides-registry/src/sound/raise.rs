//! A sound a slide's file holds read back as the `Sound` call that writes it
//! (`docs/design/import-restructuring.md`, R9): the picture that carries the file becomes the
//! call, and what plays it leaves the slide's timing. A reading is a candidate only, which
//! [`Registry::slide_timing_xml`] proves.

use std::collections::BTreeMap;
use std::mem;

use typecore_model::relationship::{RelTarget, Relationship};
use typecore_ooxml::{Element, write_fragment};
use typecore_registry::node::{Child, Node, Prop, object};
use typecore_registry::write::Writer;
use typeslides_model::read_part;
use typeslides_model::schema::p;
use typeslides_model::timing::MEDIA_EXTENSION;

use super::ICON;
use crate::Registry;
use crate::narration::{
    StandIns, cmd_target, is_empty, is_main, is_step_zero, media_spid, remove_media, root_children,
};

/// How far a time stated without a unit is from seconds.
const MS_PER_SECOND: f64 = 1000.0;

/// A slide with one of its sounds as a `Sound` call: its shape-tree entries, the call in the
/// place of the picture, and what is left of its timing, none where nothing else plays.
#[derive(Debug, Clone, PartialEq)]
pub struct RaisedSound {
    pub entries: Vec<Child>,
    pub timing: Option<Prop>,
}

/// When a sound's effect starts and how long its command plays.
struct Played {
    step: usize,
    delay: i64,
    length: Option<p::TLTime>,
}

impl Registry {
    /// The keys of the shapes whose sounds `timing`, a slide's `timing` prop, plays, from the last
    /// media node back: a call's media node stands after what the timing holds, so the sounds are
    /// raised in this order. A narration is none of them.
    #[must_use]
    pub fn sound_shapes(&self, timing: &Prop) -> Vec<String> {
        let Some((timing, stand_ins)) = self.timing_model(timing) else {
            return Vec::new();
        };
        root_children(&timing)
            .unwrap_or_default()
            .iter()
            .rev()
            .filter_map(|c| match c {
                p::TimeNodeListChoiceChoice::Audio(a) if a.is_narration != Some(true) => {
                    stand_ins.key(&media_spid(a)?).map(str::to_owned)
                }
                _ => None,
            })
            .collect()
    }

    /// The slide of `entries` and `timing` with the sound of the shape `key` as a `Sound` call.
    /// `None` where the picture or what plays it states something the call does not.
    #[must_use]
    pub fn raise_sound(&self, key: &str, timing: &Prop, entries: &[Child]) -> Option<RaisedSound> {
        let at = entries.iter().position(|entry| {
            matches!(entry, Child::Node(n)
                if n.component == "Picture" && n.key.as_deref() == Some(key))
        })?;
        let Child::Node(picture) = &entries[at] else {
            return None;
        };
        let (mut model, mut stand_ins) = self.timing_model(timing)?;
        let spid = stand_ins.number(key);
        let mut props = self.picture_props(picture)?;
        media_node_props(&model, &spid, &mut props)?;
        let played = played(&model, &spid)?;
        if played.step > 0 || played.delay > 0 {
            #[allow(
                clippy::cast_precision_loss,
                reason = "a slide has few steps, and a delay is far below what a number holds"
            )]
            let (step, delay) = (played.step as f64, played.delay as f64 / MS_PER_SECOND);
            let mut start = BTreeMap::new();
            if step > 0.0 {
                start.insert("step".to_string(), Prop::Number(step));
            }
            if delay > 0.0 {
                start.insert("delay".to_string(), Prop::Number(delay));
            }
            props.insert("start".to_string(), Prop::Object(start));
        }
        match played.length {
            // A command of one millisecond plays a file of a length its writer did not know.
            None | Some(p::TLTime::Integer(..=1)) => {}
            Some(p::TLTime::Integer(ms)) => {
                props.insert("length".to_string(), time(&ms.to_string()));
            }
            Some(p::TLTime::TLTimeIndefinite(_) | p::TLTime::Unknown(_)) => return None,
        }
        remove_media(&mut model, &spid, false);
        let timing = if is_empty(&model) && model.bld_lst.is_none() {
            None
        } else {
            let xml = write_fragment(&model, "p:timing");
            let (mut left, _) = self
                .node_from_xml("p:CT_SlideTiming", &xml, &BTreeMap::new())
                .ok()?;
            stand_ins.name(&mut left);
            // The timing's lists stand as props or as children by the reader's own choice; a
            // slide's prop holds them as props alone.
            if !left.children.is_empty() {
                return None;
            }
            Some(Prop::Object(left.props))
        };
        let mut call = Node::new("Sound");
        call.key = picture.key.clone();
        call.props = props;
        call.source = picture.source.clone();
        call.path = picture.path.clone();
        let mut entries = entries.to_vec();
        entries[at] = Child::from(call);
        Some(RaisedSound { entries, timing })
    }

    /// `timing`, a slide's `timing` prop, in the model's types, with the numbers that stand for the
    /// shapes it names by key.
    fn timing_model(&self, timing: &Prop) -> Option<(p::SlideTiming, StandIns)> {
        let Some(Child::Node(node)) = self.timing_node(timing) else {
            return None;
        };
        let (numbered, stand_ins) = StandIns::numbering(&node);
        let (model, _) = self.model_of(&numbered, "p:CT_SlideTiming", "p:timing")?;
        Some((model, stand_ins))
    }

    /// `node` written as the element `qname` of the type `ct` and read in the model's types, with
    /// the relationships it names.
    pub(crate) fn model_of<T: Element + Default>(
        &self,
        node: &Node,
        ct: &str,
        qname: &str,
    ) -> Option<(T, Vec<Relationship>)> {
        let mut writer = Writer::new(self, self);
        let xml = writer.part(ct, qname, node, "node")?;
        if !writer.findings.is_empty() {
            return None;
        }
        Some((read_part(xml.as_bytes()).ok()?, mem::take(&mut writer.rels)))
    }

    /// The props `picture`, a slide's picture that carries a sound, gives its `Sound` call.
    fn picture_props(&self, picture: &Node) -> Option<BTreeMap<String, Prop>> {
        let mut slide = Node::new("Slide");
        slide.children.push(Child::from(picture.clone()));
        let (slide, findings) = self.expand_tree(&slide);
        let Some(Child::Node(expanded)) = slide.children.iter().next() else {
            return None;
        };
        if !findings.is_empty() {
            return None;
        }
        let (model, rels): (p::Picture, _) = self.model_of(expanded, "p:CT_Picture", "p:pic")?;
        let file = |id: &str| {
            rels.iter()
                .find(|r| r.id == id)
                .and_then(|r| match &r.target {
                    RelTarget::Asset(path) => Some(path.clone()),
                    _ => None,
                })
        };
        let nv = model.nv_pic_pr.as_deref()?;
        let nv_pr = nv.nv_pr.as_deref()?;
        let Some(p::ApplicationNonVisualDrawingPropsChoiceChoice::AudioFile(linked)) =
            &nv_pr.choice
        else {
            return None;
        };
        let media = nv_pr
            .ext_lst
            .as_deref()?
            .ext
            .iter()
            .filter(|e| e.uri.as_deref() == Some(MEDIA_EXTENSION))
            .find_map(|e| e.media.as_deref())?;
        let src = file(media.r_embed.as_deref()?)?;
        if file(linked.r_link.as_deref()?)? != src {
            return None;
        }
        let icon = file(
            model
                .blip_fill
                .as_deref()?
                .blip
                .as_deref()?
                .r_embed
                .as_deref()?,
        )?;
        let mut props = BTreeMap::new();
        let named = nv.c_nv_pr.as_deref()?;
        if let Some(name) = &named.name
            && *name != super::file_stem(&src)
        {
            props.insert("name".to_string(), Prop::String(name.clone()));
        }
        if let Some(descr) = &named.descr {
            props.insert("descr".to_string(), Prop::String(descr.clone()));
        }
        // Where a picture stands and the placeholder it fills are its convenience props, which the
        // call takes as they are.
        props.insert("frame".to_string(), picture.props.get("frame")?.clone());
        if let Some(placeholder) = picture.props.get("placeholder") {
            props.insert("placeholder".to_string(), placeholder.clone());
        }
        props.insert("src".to_string(), Prop::String(src));
        if icon != ICON {
            props.insert("icon".to_string(), Prop::String(icon));
        }
        let mut times = |name: &str, entries: [(&'static str, Option<&String>); 2]| {
            let held: BTreeMap<String, Prop> = entries
                .into_iter()
                .filter_map(|(entry, value)| Some((entry.to_string(), time(value?))))
                .collect();
            if !held.is_empty() {
                props.insert(name.to_string(), Prop::Object(held));
            }
        };
        if let Some(trim) = media.trim.as_deref() {
            times(
                "trim",
                [("start", trim.st.as_ref()), ("end", trim.end.as_ref())],
            );
        }
        if let Some(fade) = media.fade.as_deref() {
            times(
                "fade",
                [("in", fade.in_.as_ref()), ("out", fade.out.as_ref())],
            );
        }
        if let Some(marks) = media.bmk_lst.as_deref() {
            let marks = marks
                .bmk
                .iter()
                .map(|mark| {
                    Some(object([
                        ("name", Prop::String(mark.name.clone()?)),
                        ("at", time(mark.time.as_deref()?)),
                    ]))
                })
                .collect::<Option<Vec<Prop>>>()?;
            props.insert("bookmarks".to_string(), Prop::List(marks));
        }
        Some(props)
    }
}

/// Adds to `props` what the media node of the shape `spid` states, each at its default left out.
fn media_node_props(
    timing: &p::SlideTiming,
    spid: &str,
    props: &mut BTreeMap<String, Prop>,
) -> Option<()> {
    let node = root_children(timing)?.iter().find_map(|c| match c {
        p::TimeNodeListChoiceChoice::Audio(a) if media_spid(a).as_deref() == Some(spid) => {
            a.c_media_node.as_deref()
        }
        _ => None,
    })?;
    let mut set = |name: &str, value: Prop| {
        props.insert(name.to_string(), value);
    };
    #[allow(
        clippy::cast_precision_loss,
        reason = "a volume is at most 100000 and slides are few"
    )]
    if let Some(volume) = node.vol
        && volume.0 != 80_000
    {
        set("volume", Prop::Number(volume.0 as f64 / 100_000.0));
    }
    if node.mute == Some(true) {
        set("muted", Prop::Bool(true));
    }
    #[allow(clippy::cast_precision_loss, reason = "a presentation has few slides")]
    if let Some(slides) = node.num_sld.filter(|n| *n != 1) {
        set("slides", Prop::Number(slides as f64));
    }
    if node.show_when_stopped == Some(false) {
        set("hideInShow", Prop::Bool(true));
    }
    match node.c_tn.as_deref()?.repeat_count {
        None => {}
        Some(p::TLTime::TLTimeIndefinite(_)) => set("loop", Prop::Bool(true)),
        Some(p::TLTime::Integer(_) | p::TLTime::Unknown(_)) => return None,
    }
    Some(())
}

/// When the main sequence of `timing` plays the sound of the shape `spid`, and for how long: its
/// first effect that commands it.
fn played(timing: &p::SlideTiming, spid: &str) -> Option<Played> {
    let main = root_children(timing)?.iter().find_map(|c| match c {
        p::TimeNodeListChoiceChoice::Seq(s) if is_main(s) => s.c_tn.as_deref(),
        _ => None,
    })?;
    let steps = held(main);
    let with_slide = usize::from(steps.first().is_some_and(is_step_zero));
    for (at, step) in steps.iter().enumerate() {
        for effect in nodes(step).iter().flat_map(nodes) {
            let p::TimeNodeListChoiceChoice::Par(par) = effect else {
                continue;
            };
            let Some(ctn) = par.c_tn.as_deref() else {
                continue;
            };
            let command = held(ctn).iter().find_map(|c| match c {
                p::TimeNodeListChoiceChoice::Cmd(cmd)
                    if cmd_target(cmd).as_deref() == Some(spid) =>
                {
                    cmd.c_bhvr.as_deref()?.c_tn.as_deref()
                }
                _ => None,
            });
            let Some(command) = command else {
                continue;
            };
            let delay = ctn.st_cond_lst.as_deref()?.cond.first()?.delay.as_ref()?;
            let p::TLTime::Integer(delay) = delay else {
                return None;
            };
            return Some(Played {
                step: at + 1 - with_slide,
                delay: *delay,
                length: command.dur.clone(),
            });
        }
    }
    None
}

/// The nodes `ctn` holds.
fn held(ctn: &p::TLCommonTimeNodeData) -> &[p::TimeNodeListChoiceChoice] {
    ctn.child_tn_lst
        .as_deref()
        .map_or(&[], |list| &list.choice[..])
}

/// The nodes the parallel node `node` holds.
fn nodes(node: &p::TimeNodeListChoiceChoice) -> &[p::TimeNodeListChoiceChoice] {
    match node {
        p::TimeNodeListChoiceChoice::Par(par) => par.c_tn.as_deref().map_or(&[], held),
        _ => &[],
    }
}

/// The time a file states as `written`: seconds where it is whole milliseconds, as an author
/// writes one, else as it is written.
fn time(written: &str) -> Prop {
    let whole = !written.is_empty() && written.bytes().all(|b| b.is_ascii_digit());
    match written.parse::<u32>() {
        Ok(ms) if whole && ms.to_string() == written => Prop::Number(f64::from(ms) / MS_PER_SECOND),
        _ => Prop::String(written.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PRESENTATION_COMPONENTS;
    use crate::narration::{free_node_ids, numbered_in_order};
    use crate::sound::NODES;
    use std::collections::BTreeSet;
    use std::slice;
    use typecore_registry::node::Children;

    fn registry() -> Registry {
        Registry::new(&PRESENTATION_COMPONENTS)
    }

    /// A slide's pictures with the sounds `calls` as they lower, and the timing that plays them,
    /// numbered as the deck builder writes it.
    fn lowered(calls: &[Node]) -> (Vec<Child>, Prop) {
        let r = registry();
        let entries: Vec<Child> = calls.iter().cloned().map(Child::from).collect();
        let (entries, sounds) = r.lowered_sounds(&entries).unwrap();
        let mut timing = p::SlideTiming::default();
        for (index, (_, sound)) in sounds.iter().enumerate() {
            let mut free = free_node_ids(&timing, NODES).unwrap();
            sound
                .add_to(
                    sound.start.step,
                    &mut timing,
                    &(index + 100).to_string(),
                    &mut free,
                )
                .unwrap();
        }
        let timing = numbered_in_order(&timing, &BTreeSet::new()).unwrap();
        let xml = write_fragment(&timing, "p:timing");
        let named = sounds
            .iter()
            .enumerate()
            .fold(xml, |xml, (index, (key, _))| {
                xml.replace(
                    &format!(r#"spid="{}""#, index + 100),
                    &format!(r#"spid="{key}""#),
                )
            });
        let (node, _) = r
            .node_from_xml("p:CT_SlideTiming", &named, &BTreeMap::new())
            .unwrap();
        assert!(node.children.is_empty(), "{node:?}");
        (entries, Prop::Object(node.props))
    }

    fn frame() -> Prop {
        object([
            ("x", Prop::Number(10.0)),
            ("y", Prop::Number(20.0)),
            ("width", Prop::Number(64.0)),
            ("height", Prop::Number(64.0)),
        ])
    }

    fn sound(key: &str) -> Node {
        let mut node = Node::new("Sound")
            .prop("src", Prop::from("media/calm rain.mp3"))
            .prop("frame", frame());
        node.key = Some(key.to_string());
        node
    }

    #[test]
    fn a_sound_lowered_is_read_back_as_its_call() {
        let r = registry();
        let call = sound("rain")
            .prop("name", Prop::from("Rain"))
            .prop("length", Prop::Number(12.5))
            .prop("volume", Prop::Number(0.4))
            .prop("loop", Prop::Bool(true))
            .prop("slides", Prop::Number(3.0))
            .prop("hideInShow", Prop::Bool(true))
            .prop("icon", Prop::from("media/image1.png"))
            .prop("trim", object([("start", Prop::Number(1.0))]))
            .prop("fade", object([("out", Prop::Number(2.0))]))
            .prop(
                "start",
                object([("step", Prop::Number(1.0)), ("delay", Prop::Number(0.5))]),
            );
        let (entries, timing) = lowered(slice::from_ref(&call));
        assert_eq!(r.sound_shapes(&timing), ["rain"]);
        let raised = r.raise_sound("rain", &timing, &entries).expect("reads");
        assert_eq!(raised.timing, None);
        let [Child::Node(back)] = &raised.entries[..] else {
            panic!("{:?}", raised.entries);
        };
        // The file states no length for a sound that plays on behind its slide.
        let mut stated = call.props.clone();
        assert!(stated.remove("length").is_some());
        assert_eq!(back.props, stated);
        assert_eq!(back.key, call.key);

        let mut on_one_slide = call;
        on_one_slide.props.remove("slides");
        let (entries, timing) = lowered(slice::from_ref(&on_one_slide));
        let raised = r.raise_sound("rain", &timing, &entries).expect("reads");
        let [Child::Node(back)] = &raised.entries[..] else {
            panic!("{:?}", raised.entries);
        };
        assert_eq!(back.props, on_one_slide.props);
    }

    #[test]
    fn a_sound_that_fills_a_placeholder_is_written_and_read_back_in_it() {
        let r = registry();
        let filled = object([("type", "media".into()), ("idx", Prop::Number(13.0))]);
        let call = sound("rain").prop("placeholder", filled);
        let (entries, timing) = lowered(slice::from_ref(&call));
        let nothing = Prop::Object(BTreeMap::new());
        let still = r.timing_node(&nothing).expect("a timing");
        let xml = r
            .slide_timing_xml(&entries, &still, &BTreeMap::new(), None)
            .expect("writes");
        for stated in [
            r#"<p:ph type="media" idx="13"/><a:audioFile "#,
            r#"<a:picLocks noGrp="1" noChangeAspect="1"/>"#,
            "<a:xfrm>",
        ] {
            assert!(xml.contains(stated), "{stated}: {xml}");
        }
        assert!(!xml.contains("prstGeom"), "{xml}");
        let raised = r.raise_sound("rain", &timing, &entries).expect("reads");
        let [Child::Node(back)] = &raised.entries[..] else {
            panic!("{:?}", raised.entries);
        };
        assert_eq!(back.props, call.props);
    }

    #[test]
    fn two_sounds_are_raised_from_the_last_and_the_slide_is_written_the_same() {
        let r = registry();
        let (entries, timing) = lowered(&[sound("first"), sound("second")]);
        assert_eq!(r.sound_shapes(&timing), ["second", "first"]);
        let written = |entries: &[Child], timing: &Prop| {
            let timing = r.timing_node(timing).expect("a timing");
            r.slide_timing_xml(entries, &timing, &BTreeMap::new(), None)
                .expect("writes")
        };
        let original = written(&entries, &timing);
        let one = r.raise_sound("second", &timing, &entries).expect("reads");
        let left = one.timing.clone().expect("the first still plays");
        assert_eq!(written(&one.entries, &left), original);
        let both = r.raise_sound("first", &left, &one.entries).expect("reads");
        assert_eq!(both.timing, None);
        assert_eq!(
            written(&both.entries, &Prop::Object(BTreeMap::new())),
            original
        );
    }

    #[test]
    fn a_picture_that_is_no_sound_is_not_raised() {
        let r = registry();
        let (entries, timing) = lowered(&[sound("rain")]);
        let mut shapes: Children = entries.iter().cloned().collect();
        shapes.push(Child::from(Node::new("Shape")));
        let shapes: Vec<Child> = shapes.iter().cloned().collect();
        assert!(r.raise_sound("other", &timing, &shapes).is_none());
    }
}
