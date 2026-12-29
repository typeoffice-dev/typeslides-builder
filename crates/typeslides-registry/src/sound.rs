//! A sound an author places on a slide (`docs/design/playback.md` 「소리」): the props of a `Sound`
//! read into values, the settings its media states and the nodes that play it, written as
//! PowerPoint 16.114 writes a sound it inserts.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use typecore_ooxml::write_fragment;
use typecore_registry::node::{Child, Node, Prop};
use typeslides_model::schema::p;

use crate::Registry;
use crate::media_nodes::{
    MediaNode, PlayEffect, add_media_node, group_of, groups_with_slide, held, main_steps,
    media_picture_xml, parallel, play_effect_xml,
};
use crate::narration::{
    NAMESPACES, StandIns, Trim, free_node_ids, is_main, is_step_zero, media_spid, node_ids,
    numbered_in_order, root_children, trim_xml, xml_escaped,
};
use crate::times::{ms_of, time_of};

mod raise;

pub use raise::RaisedSound;

/// The picture a sound is drawn as where the author names none.
pub const ICON: &str = "media/sound/icon.png";

/// The volume a sound plays at without one, PowerPoint's for a sound it inserts.
const DEFAULT_VOLUME: f64 = 0.8;

/// The most time nodes a sound adds to a timing: a root, a sequence, a step, a group, an effect, a
/// command and the audio.
const NODES: usize = 7;

/// A sound as its author wrote it.
#[derive(Debug)]
pub(crate) struct Sound {
    /// The file and the icon, in the deck's files.
    pub(crate) src: String,
    pub(crate) icon: String,
    /// The name of its picture, its file's without one.
    name: Option<String>,
    /// The alternative text of its picture.
    pub(crate) descr: Option<String>,
    /// The file's length (`ST_UniversalTimeOffset`).
    length: Option<String>,
    trim: Option<Trim>,
    fade: Fade,
    bookmarks: Vec<Bookmark>,
    start: Start,
    node: MediaNode,
}

/// The times a sound's gain takes to rise from nothing and to fall back.
#[derive(Debug, Default)]
struct Fade {
    into: Option<String>,
    out: Option<String>,
}

/// A named time of a sound's file.
#[derive(Debug)]
struct Bookmark {
    name: String,
    at: String,
}

/// When a sound starts: in the slide's click step `step`, 0 the one that starts with the slide,
/// `delay` milliseconds after the step.
#[derive(Debug, Default)]
struct Start {
    step: usize,
    delay: i64,
}

/// The entries of a slide with the pictures of its sounds in their places, and the sounds, each with
/// the key of its picture.
pub(crate) type LoweredSounds = (Vec<Child>, Vec<(String, Sound)>);

/// Why a prop cannot be taken: its name and what it has to be.
pub(crate) type Refused = (&'static str, String);

/// What is to be said of a sound added to a timing.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Unmet {
    /// The slide's clicks end before the one it states: it plays on `on`, one of its own behind
    /// them.
    Behind { states: usize, on: usize },
    /// The timing cannot hold it, for this reason.
    LeftOut(String),
}

impl fmt::Display for Unmet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Behind { states, on } => write!(
                f,
                "it states click {states}, and the slide has {} before it, so it starts on click {on}",
                on - 1
            ),
            Self::LeftOut(why) => f.write_str(why),
        }
    }
}

fn stated<'n>(node: &'n Node, name: &str) -> Option<&'n Prop> {
    node.props.get(name).filter(|v| !matches!(v, Prop::Null))
}

fn flag(node: &Node, name: &'static str) -> Result<bool, Refused> {
    match stated(node, name) {
        None => Ok(false),
        Some(Prop::Bool(on)) => Ok(*on),
        Some(_) => Err((name, "is true or false".to_string())),
    }
}

fn file(node: &Node, name: &'static str) -> Result<Option<String>, Refused> {
    match stated(node, name) {
        None => Ok(None),
        Some(Prop::String(s)) if !s.is_empty() => Ok(Some(s.clone())),
        Some(_) => Err((name, "names a file of the deck".to_string())),
    }
}

/// The entries of the object `name`, each of `entries` read as a time.
fn times<const N: usize>(
    node: &Node,
    name: &'static str,
    entries: [&'static str; N],
) -> Result<Option<[Option<String>; N]>, Refused> {
    let refused = || {
        let named = entries.join(" and ");
        (
            name,
            format!("states its {named} in seconds or as a file writes them"),
        )
    };
    let object = match stated(node, name) {
        None => return Ok(None),
        Some(Prop::Object(object)) => object,
        Some(_) => return Err(refused()),
    };
    let mut out = [const { None }; N];
    for (out, entry) in out.iter_mut().zip(entries) {
        *out = match object.get(entry) {
            None | Some(Prop::Null) => None,
            Some(time) => Some(time_of(time).ok_or_else(refused)?),
        };
    }
    Ok(Some(out))
}

/// The milliseconds of a time, 0 of none.
fn ms(time: Option<&String>) -> f64 {
    time.and_then(|t| ms_of(t)).unwrap_or(0.0)
}

fn bookmarks(node: &Node, length: Option<f64>) -> Result<Vec<Bookmark>, Refused> {
    let refused = |why: &str| ("bookmarks", why.to_string());
    let items = match stated(node, "bookmarks") {
        None => return Ok(Vec::new()),
        Some(Prop::List(items)) => items,
        Some(_) => return Err(refused("are a list")),
    };
    let (mut names, mut times) = (BTreeSet::new(), BTreeSet::new());
    let mut out: Vec<Bookmark> = Vec::with_capacity(items.len());
    for item in items {
        let Prop::Object(item) = item else {
            return Err(refused("each state a name and when, in at"));
        };
        let (Some(Prop::String(name)), Some(at)) = (item.get("name"), item.get("at")) else {
            return Err(refused("each state a name and when, in at"));
        };
        let at =
            time_of(at).ok_or_else(|| refused("state when in seconds or as a file writes it"))?;
        let when = ms(Some(&at));
        if length.is_some_and(|length| when > length) {
            return Err(refused("stand within the file's length"));
        }
        // Whole names and times differ within the list ([MS-PPTX] 2.3.3.12).
        if !names.insert(name) | !times.insert(when.to_bits()) {
            return Err(refused("have a name and a time each of its own"));
        }
        out.push(Bookmark {
            name: name.clone(),
            at,
        });
    }
    Ok(out)
}

fn start(node: &Node) -> Result<Start, Refused> {
    let refused = |why: &str| ("start", why.to_string());
    let object = match stated(node, "start") {
        None => return Ok(Start::default()),
        Some(Prop::Object(object)) => object,
        Some(_) => return Err(refused("states the click step and the delay it starts at")),
    };
    let step = match object.get("step") {
        None | Some(Prop::Null) => 0,
        Some(step) => usize::try_from(whole(step).ok_or_else(|| {
            refused("counts its step from 0, the one that starts with the slide")
        })?)
        .unwrap_or(usize::MAX),
    };
    let delay = match object.get("delay") {
        None | Some(Prop::Null) => 0,
        Some(Prop::Number(seconds)) if seconds.is_finite() && *seconds >= 0.0 => {
            // Whole milliseconds, as a condition counts them.
            #[allow(clippy::cast_possible_truncation)]
            let ms = (seconds * 1000.0).round() as i64;
            ms
        }
        Some(_) => return Err(refused("states its delay in seconds")),
    };
    Ok(Start { step, delay })
}

/// A whole number from 0 a prop states.
fn whole(value: &Prop) -> Option<u32> {
    match value {
        Prop::Number(n) if n.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(n) => {
            // Whole and within the type.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let whole = *n as u32;
            Some(whole)
        }
        _ => None,
    }
}

/// The prop of the `Sound` call `node` a file cannot hold as written, none where it holds them
/// all: what an edit of a sound asks before it writes one.
#[must_use]
pub fn refused_prop(node: &Node) -> Option<&'static str> {
    Sound::read(node).err().map(|(prop, _)| prop)
}

/// The shapes that carry a sound the show hides: a narration, or one its media node leaves out
/// while it is stopped.
#[must_use]
pub fn unseen_sounds(timing: &p::SlideTiming) -> BTreeSet<String> {
    root_children(timing)
        .unwrap_or_default()
        .iter()
        .filter_map(|c| match c {
            p::TimeNodeListChoiceChoice::Audio(audio) => Some(audio),
            _ => None,
        })
        .filter(|audio| {
            audio.is_narration == Some(true)
                || audio
                    .c_media_node
                    .as_deref()
                    .is_some_and(|node| node.show_when_stopped == Some(false))
        })
        .filter_map(|audio| media_spid(audio))
        .collect()
}

/// The name of the file at `path`, without its folder and its extension.
fn file_stem(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    match file.rsplit_once('.') {
        Some((name, _)) if !name.is_empty() => name,
        _ => file,
    }
}

impl Registry {
    /// `entries`, a slide's shape-tree entries, with each `Sound` call that has a key and a frame
    /// as the picture that carries it, and the sounds with the keys of their pictures, in order.
    /// `None` where one cannot be lowered.
    pub(crate) fn lowered_sounds(&self, entries: &[Child]) -> Option<LoweredSounds> {
        let mut sounds = Vec::new();
        let entries = entries
            .iter()
            .map(|entry| match entry {
                Child::Node(call) if call.component == "Sound" => {
                    let sound = Sound::read(call).ok()?;
                    let key = call.key.clone()?;
                    stated(call, "frame")?;
                    let picture = sound.picture(self, call, &key, None).ok()?;
                    sounds.push((key, sound));
                    Some(Child::from(picture))
                }
                other => Some(other.clone()),
            })
            .collect::<Option<Vec<Child>>>()?;
        Some((entries, sounds))
    }
}

/// `timing` with what `add` adds to it, which names a shape by its number in the stand-ins. Its
/// time nodes are numbered in the order they stand; a timing `as_written` in the slide's schema
/// prop keeps the numbers it states, and the added nodes take free ones.
///
/// # Errors
///
/// Why the nodes could not be added.
pub(crate) fn timing_added(
    registry: &Registry,
    mut timing: p::SlideTiming,
    mut stand_ins: StandIns,
    as_written: bool,
    add: impl FnOnce(&mut p::SlideTiming, &mut StandIns) -> Result<(), String>,
) -> Result<Node, String> {
    let kept = if as_written {
        node_ids(&timing)
    } else {
        BTreeSet::new()
    };
    add(&mut timing, &mut stand_ins)?;
    let made = numbered_in_order(&timing, &kept)?;
    let xml = write_fragment(&made, "p:timing");
    let (mut written, _) = registry.node_from_xml("p:CT_SlideTiming", &xml, &BTreeMap::new())?;
    stand_ins.name(&mut written);
    Ok(written)
}

impl Sound {
    /// The sound the `Sound` call `node` states.
    ///
    /// # Errors
    ///
    /// The prop PowerPoint could not hold as written, and why.
    pub(crate) fn read(node: &Node) -> Result<Self, Refused> {
        let src = file(node, "src")?.ok_or(("src", "names a file of the deck".to_string()))?;
        let icon = file(node, "icon")?.unwrap_or_else(|| ICON.to_string());
        let text = |prop: &'static str| match stated(node, prop) {
            None => Ok(None),
            Some(Prop::String(text)) => Ok(Some(text.clone())),
            Some(_) => Err((prop, "is a text".to_string())),
        };
        let (name, descr) = (text("name")?, text("descr")?);
        let length = stated(node, "length")
            .map(|p| {
                time_of(p).ok_or((
                    "length",
                    "is seconds or a time as a file writes it".to_string(),
                ))
            })
            .transpose()?;
        let trim = times(node, "trim", ["start", "end"])?.map(|[start, end]| Trim { start, end });
        let [into, out] = times(node, "fade", ["in", "out"])?.unwrap_or_default();
        let fade = Fade { into, out };
        let file_ms = length.as_deref().and_then(ms_of);
        if let Some(file_ms) = file_ms {
            let cut = trim
                .as_ref()
                .map_or(0.0, |t| ms(t.start.as_ref()) + ms(t.end.as_ref()));
            if cut >= file_ms {
                return Err(("trim", "leaves something of its length to play".to_string()));
            }
            if ms(fade.into.as_ref()) + ms(fade.out.as_ref()) > file_ms - cut {
                return Err(("fade", "is no longer than what is played".to_string()));
            }
        }
        let volume = match stated(node, "volume") {
            None => DEFAULT_VOLUME,
            Some(Prop::Number(v)) if (0.0..=1.0).contains(v) => *v,
            Some(_) => return Err(("volume", "is from 0 to 1".to_string())),
        };
        let slides = match stated(node, "slides") {
            None => 1,
            Some(n) => whole(n)
                .filter(|n| *n >= 1)
                .ok_or(("slides", "counts slides from 1".to_string()))?,
        };
        Ok(Sound {
            src,
            icon,
            name,
            descr,
            trim,
            fade,
            bookmarks: bookmarks(node, file_ms)?,
            start: start(node)?,
            node: MediaNode {
                // Thousandths of the file's own, within 0 and 100000.
                #[allow(clippy::cast_possible_truncation)]
                volume: (volume * 100_000.0).round() as i64,
                muted: flag(node, "muted")?,
                slides,
                hidden: flag(node, "hideInShow")?,
                repeated: flag(node, "loop")?,
                narration: false,
            },
            length,
        })
    }

    /// The name of the sound's picture: its author's, else its file's without the extension, as
    /// PowerPoint names one.
    pub(crate) fn name(&self) -> &str {
        self.name.as_deref().unwrap_or_else(|| file_stem(&self.src))
    }

    /// The picture that carries the sound of the call `node`, keyed `key`: where the call says, in
    /// the box `frame` (x, y, cx, cy in EMU) where it says nothing. It fills the placeholder the
    /// call states.
    ///
    /// # Errors
    ///
    /// Why the picture could not be written.
    pub(crate) fn picture(
        &self,
        registry: &Registry,
        node: &Node,
        key: &str,
        frame: Option<(i64, i64, i64, i64)>,
    ) -> Result<Node, String> {
        let targets = BTreeMap::from([
            ("rIdAudio".to_string(), Prop::String(self.src.clone())),
            ("rIdMedia".to_string(), Prop::String(self.src.clone())),
            ("rIdIcon".to_string(), Prop::String(self.icon.clone())),
        ]);
        let mut named = format!(r#"name="{}""#, xml_escaped(self.name()));
        if let Some(descr) = &self.descr {
            named.push_str(&format!(r#" descr="{}""#, xml_escaped(descr)));
        }
        let placed = stated(node, "placeholder").is_some();
        let xml = media_picture_xml(&named, frame, &self.settings_xml(), placed);
        let (mut picture, _) = registry.node_from_xml("p:CT_Picture", &xml, &targets)?;
        for own in ["frame", "placeholder"] {
            if let Some(value) = stated(node, own) {
                picture.props.insert(own.to_string(), value.clone());
            }
        }
        picture.key = Some(key.to_string());
        picture.source = node.source.clone();
        picture.path = node.path.clone();
        Ok(picture)
    }

    /// What the picture's `p14:media` holds, in the schema's order.
    pub(crate) fn settings_xml(&self) -> String {
        let mut out = self.trim.as_ref().map_or_else(String::new, trim_xml);
        let attribute = |name: &str, time: &Option<String>| {
            time.as_ref()
                .map_or_else(String::new, |t| format!(r#" {name}="{}""#, xml_escaped(t)))
        };
        if self.fade.into.is_some() || self.fade.out.is_some() {
            out.push_str(&format!(
                "<p14:fade{}{}/>",
                attribute("in", &self.fade.into),
                attribute("out", &self.fade.out)
            ));
        }
        if !self.bookmarks.is_empty() {
            out.push_str("<p14:bmkLst>");
            for mark in &self.bookmarks {
                out.push_str(&format!(
                    r#"<p14:bmk name="{}" time="{}"/>"#,
                    xml_escaped(&mark.name),
                    xml_escaped(&mark.at)
                ));
            }
            out.push_str("</p14:bmkLst>");
        }
        out
    }

    /// Adds what plays the sound of the shape `spid` to `timing`: the effect in the step `step` and
    /// its media node. In a step that already plays something the effect starts with the step's
    /// first; a step after the last is made for it. Its time nodes are numbered from `free`, which
    /// holds at least [`NODES`] numbers of no node of `timing`.
    ///
    /// # Errors
    ///
    /// Why the timing cannot hold it: a step past the one after the last.
    fn add_to(
        &self,
        step: usize,
        timing: &mut p::SlideTiming,
        spid: &str,
        free: &mut VecDeque<u64>,
    ) -> Result<(), String> {
        let mut id = || free.pop_front().unwrap_or_default();
        let (main_id, steps) = main_steps(timing, &mut id)?;
        let groups = match step {
            0 => groups_with_slide(steps, main_id, &mut id)?,
            step => groups_of_click(steps, step, &mut id)?,
        };
        let (group, effect, command, audio) = (id(), id(), id(), id());
        let node_type = match (groups.choice.is_empty(), step) {
            (false, _) => "withEffect",
            (true, 0) => "afterEffect",
            (true, _) => "clickEffect",
        };
        let played = play_effect_xml(&PlayEffect {
            spid,
            node_type,
            delay: self.start.delay,
            // PowerPoint states 1 ms for a sound that plays on behind its slide: the file's length
            // would hold a slide that advances by itself until the sound has ended.
            length: match self.node.slides {
                1 => self.length.as_deref().unwrap_or("1"),
                _ => "1",
            },
            effect,
            command,
        });
        match groups.choice.first_mut() {
            Some(first) => held(first)?.choice.push(parallel(&played)?),
            None => groups.choice.push(group_of(group, &played)?),
        }
        add_media_node(timing, audio, spid, &self.node)
    }
}

/// Adds what plays `sounds`, each beside the key of its shape, to `timing` in their order, and
/// gives what is to be said of them, each by its place among them. One that starts on a click
/// another after it makes is added once that click is there. The numbers the nodes take are read
/// off the timing once, whatever the count of the sounds.
///
/// The clicks the sounds state past the ones of `timing` follow those one after another, in their
/// order, whatever their numbers are.
///
/// # Errors
///
/// The timing has no numbers left.
pub(crate) fn add_sounds<'s>(
    sounds: impl ExactSizeIterator<Item = (&'s str, &'s Sound)>,
    timing: &mut p::SlideTiming,
    shapes: &mut StandIns,
) -> Result<Vec<(usize, Unmet)>, String> {
    let mut free = free_node_ids(timing, NODES * sounds.len())?;
    let mut waiting: Vec<_> = sounds.enumerate().collect();
    let clicks = clicks_of(timing);
    let steps = waiting.iter().map(|(_, (_, sound))| sound.start.step);
    let own: BTreeSet<usize> = steps.filter(|step| *step > clicks).collect();
    let own: BTreeMap<usize, usize> = own.into_iter().zip(clicks + 1..).collect();
    let stands = |sound: &Sound| {
        let states = sound.start.step;
        own.get(&states).copied().unwrap_or(states)
    };
    let mut unmet = Vec::new();
    for (at, (_, sound)) in &waiting {
        let (states, on) = (sound.start.step, stands(sound));
        if on != states {
            unmet.push((*at, Unmet::Behind { states, on }));
        }
    }
    loop {
        let asked = waiting.len();
        let mut refused = Vec::new();
        waiting.retain(|(at, (key, sound))| {
            let added = sound.add_to(stands(sound), timing, &shapes.number(key), &mut free);
            let why = added.err().map(|why| (*at, Unmet::LeftOut(why)));
            let waits = why.is_some();
            refused.extend(why);
            waits
        });
        if waiting.is_empty() || waiting.len() == asked {
            unmet.extend(refused);
            return Ok(unmet);
        }
    }
}

/// How many steps of the main sequence `steps` a click starts.
fn clicks_in(steps: &p::TimeNodeList) -> usize {
    steps.choice.len() - usize::from(steps.choice.first().is_some_and(is_step_zero))
}

/// How many clicks the effects of `timing` take.
fn clicks_of(timing: &p::SlideTiming) -> usize {
    let mut children = root_children(timing).into_iter().flatten();
    let main = children.find_map(|child| match child {
        p::TimeNodeListChoiceChoice::Seq(seq) if is_main(seq) => seq.c_tn.as_deref(),
        _ => None,
    });
    let steps = main.and_then(|main| main.child_tn_lst.as_deref());
    steps.map_or(0, clicks_in)
}

/// The groups of the click step `step` of `steps`, counted from 1, made where it is the one after
/// the last.
fn groups_of_click<'t>(
    steps: &'t mut p::TimeNodeList,
    step: usize,
    id: &mut dyn FnMut() -> u64,
) -> Result<&'t mut p::TimeNodeList, String> {
    let clicks = clicks_in(steps);
    let before = steps.choice.len() - clicks;
    if step > clicks + 1 {
        return Err(format!(
            "it starts on click {step}, and the slide has {clicks}"
        ));
    }
    if step > clicks {
        steps.choice.push(parallel(&format!(
            r#"<p:par {NAMESPACES}><p:cTn id="{}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst/></p:cTn></p:par>"#,
            id()
        ))?);
    }
    held(
        steps
            .choice
            .get_mut(before + step - 1)
            .ok_or("no click step")?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_registry::node::object;

    fn sound() -> Node {
        Node::new("Sound").prop("src", Prop::from("media/sound/calm rain.mp3"))
    }

    fn timing_of(calls: &[Node]) -> Result<String, String> {
        let mut timing = p::SlideTiming::default();
        for (index, call) in calls.iter().enumerate() {
            let sound = Sound::read(call).map_err(|(prop, why)| format!("{prop} {why}"))?;
            let mut free = free_node_ids(&timing, NODES)?;
            let spid = (index + 4).to_string();
            sound.add_to(sound.start.step, &mut timing, &spid, &mut free)?;
        }
        Ok(write_fragment(&timing, "p:timing"))
    }

    #[test]
    fn a_sound_starts_with_its_slide_at_the_volume_powerpoint_inserts_one_at() {
        let sound_node = sound().prop("length", Prop::Number(2.0));
        assert_eq!(Sound::read(&sound_node).unwrap().name(), "calm rain");
        let xml = timing_of(&[sound_node]).unwrap();
        for stated in [
            r#"nodeType="afterEffect""#,
            r#"evt="onBegin""#,
            r#"cmd="playFrom(0.0)""#,
            r#"dur="2000""#,
            r#"vol="80000""#,
        ] {
            assert!(xml.contains(stated), "{stated}: {xml}");
        }
        for absent in [
            "numSld",
            "mute",
            "showWhenStopped",
            "repeatCount",
            "isNarration",
        ] {
            assert!(!xml.contains(absent), "{absent}: {xml}");
        }
    }

    #[test]
    fn music_states_the_slides_it_plays_across_and_that_it_repeats_unseen() {
        let xml = timing_of(&[sound()
            .prop("length", Prop::Number(2.0))
            .prop("slides", Prop::Number(4.0))
            .prop("loop", Prop::Bool(true))
            .prop("hideInShow", Prop::Bool(true))
            .prop("muted", Prop::Bool(true))
            .prop("volume", Prop::Number(0.35))])
        .unwrap();
        for stated in [
            r#"vol="35000""#,
            r#"mute="1""#,
            r#"numSld="4""#,
            r#"dur="1" fill="hold""#,
            r#"showWhenStopped="0""#,
            r#"repeatCount="indefinite""#,
        ] {
            assert!(xml.contains(stated), "{stated}: {xml}");
        }
        assert!(!xml.contains(r#"dur="2000""#), "{xml}");
    }

    #[test]
    fn a_sound_on_a_click_makes_the_step_after_the_last_and_no_further_one() {
        let on = |step: f64, delay: f64| {
            sound().prop(
                "start",
                object([("step", Prop::Number(step)), ("delay", Prop::Number(delay))]),
            )
        };
        // The first makes the step, the second starts with what the step plays.
        let xml = timing_of(&[on(1.0, 0.0), on(1.0, 1.5)]).unwrap();
        assert_eq!(xml.matches(r#"nodeType="clickEffect""#).count(), 1, "{xml}");
        assert_eq!(xml.matches(r#"nodeType="withEffect""#).count(), 1, "{xml}");
        assert!(xml.contains(r#"delay="1500""#), "{xml}");
        assert!(!xml.contains(r#"evt="onBegin""#), "{xml}");
        assert_eq!(
            timing_of(&[on(3.0, 0.0)]).unwrap_err(),
            "it starts on click 3, and the slide has 0"
        );
    }

    #[test]
    fn a_sound_starts_on_the_click_after_one_a_sound_behind_it_makes() {
        let on = |step: f64| {
            let start = object([("step", Prop::Number(step))]);
            Sound::read(&sound().prop("start", start)).unwrap()
        };
        let sounds = [on(2.0), on(1.0), on(4.0)];
        let mut timing = p::SlideTiming::default();
        let mut shapes = StandIns::default();
        let keyed = ["second", "first", "past"].into_iter().zip(&sounds);
        assert_eq!(
            add_sounds(keyed, &mut timing, &mut shapes).unwrap(),
            [(2, Unmet::Behind { states: 4, on: 3 })]
        );
        let xml = write_fragment(&timing, "p:timing");
        assert_eq!(xml.matches(r#"nodeType="clickEffect""#).count(), 3, "{xml}");
        let played = |shapes: &mut StandIns, key: &str| {
            let effect = format!(r#"<p:spTgt spid="{}""#, shapes.number(key));
            xml.find(&effect).unwrap()
        };
        let [first, second, past] = ["first", "second", "past"].map(|key| played(&mut shapes, key));
        assert!(first < second && second < past, "{xml}");
    }

    #[test]
    fn the_media_states_its_trim_its_fades_and_its_bookmarks_in_order() {
        let mark = |name: &str, at: f64| object([("name", name.into()), ("at", Prop::Number(at))]);
        let read = Sound::read(
            &sound()
                .prop("length", Prop::Number(10.0))
                .prop("trim", object([("start", Prop::Number(1.0))]))
                .prop(
                    "fade",
                    object([("in", Prop::Number(0.5)), ("out", Prop::Number(2.0))]),
                )
                .prop(
                    "bookmarks",
                    Prop::List(vec![mark("Chorus", 4.0), mark("A & B", 6.25)]),
                ),
        )
        .unwrap();
        assert_eq!(
            read.settings_xml(),
            concat!(
                r#"<p14:trim st="1000"/><p14:fade in="500" out="2000"/><p14:bmkLst>"#,
                r#"<p14:bmk name="Chorus" time="4000"/><p14:bmk name="A &amp; B" time="6250"/>"#,
                "</p14:bmkLst>"
            )
        );
    }

    #[test]
    fn what_a_file_cannot_hold_is_refused_at_its_prop() {
        let long = || sound().prop("length", Prop::Number(10.0));
        let seconds = |name: &'static str, s: f64| object([(name, Prop::Number(s))]);
        let mark = |name: &str, at: f64| object([("name", name.into()), ("at", Prop::Number(at))]);
        let refused = |node: Node| Sound::read(&node).unwrap_err().0;
        assert_eq!(refused(Node::new("Sound")), "src");
        assert_eq!(refused(long().prop("trim", seconds("end", 10.0))), "trim");
        assert_eq!(
            refused(
                long()
                    .prop("trim", seconds("end", 7.0))
                    .prop("fade", seconds("in", 3.5))
            ),
            "fade"
        );
        assert_eq!(refused(sound().prop("volume", Prop::Number(1.2))), "volume");
        assert_eq!(refused(sound().prop("slides", Prop::Number(0.0))), "slides");
        for marks in [
            vec![mark("late", 11.0)],
            vec![mark("same", 1.0), mark("same", 2.0)],
            vec![mark("one", 1.0), mark("other", 1.0)],
        ] {
            assert_eq!(
                refused(long().prop("bookmarks", Prop::List(marks))),
                "bookmarks"
            );
        }
    }
}
