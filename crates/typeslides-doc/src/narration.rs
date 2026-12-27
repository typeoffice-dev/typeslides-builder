//! Writing a slide's narration in the deck's sources as PowerPoint for Mac stores a recorded
//! one (`docs/design/playback.md`, 「PowerPoint 녹음의 저장 형태」): a picture carrying the
//! recording, a step-0 effect that plays it from the start, a narration audio node, the time
//! the slide was shown as `advTm`, and the recorded click times as the slide's `TIMING` tag.
//!
//! The edit is made where the slide's element is written. A recording is written as one
//! `Narration` child, which the deck lowers to the picture, the effect that plays it and its
//! audio node; on a slide in the literal form an imported deck is written in, the recorded time
//! and clicks are written where that form keeps them, the transition's `advTm` and the `TIMING`
//! tag, and a narration written in that form (a `Picture` child and its timing nodes) is taken
//! out first. Its timing is read from the slide as built, changed in the model's own types and
//! printed back with the shapes it targets named by their keys. The slide holds one narration;
//! removing it leaves `advTm` and the `TIMING` tag, which are times, on the slide, whether the
//! slide or its `Narration` stated them (PowerPoint 16.114's 「현재 슬라이드의 설명 지우기」 keeps
//! both, measured).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Range;

use typecore_author::edit::{Patch, import_name, insert_child, jsx_attribute};
use typecore_author::{ChildPart, ElementRanges, Literal, LiteralRange, Value};
use typecore_doc::Built;
use typecore_model::assets::DocumentFiles;
use typecore_ooxml::write_fragment;
use typecore_registry::Prop;
use typecore_registry::profile::is_marked;
use typeslides_author::print_value;
use typeslides_model::schema::p;
use typeslides_registry::narration::{ICON, is_empty, narration_target, remove_narration};
use typeslides_registry::{Registry, presentation_package};

use crate::DeckModel;
use crate::recorded_ink::{RecordedStroke, ink_actions, ink_frame};
use crate::same::{c_nv_pr, entries_in};
use crate::timings::{
    EVENTS_EXTENSION, LASER_EXTENSION, RECORDED, any, change_extensions, children, clear_advance,
    is_narration, js, removal, remove_prop, set_advance, set_prop, set_timing_tag, slide_element,
    tag_name, timing_value,
};

/// The kind of file a narration's recording is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NarrationAudio {
    /// An MP4 audio file (`.m4a`) holding AAC, as PowerPoint for Mac records it (mono, 48 kHz).
    M4a,
    /// A RIFF WAVE file (`.wav`) holding PCM samples. PowerPoint 16.114 plays it as a narration
    /// and keeps it, byte for byte, when it saves the deck (measured).
    Wav,
}

impl NarrationAudio {
    /// The extension the recording's file is named with.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            NarrationAudio::M4a => "m4a",
            NarrationAudio::Wav => "wav",
        }
    }
}

/// A recorded narration: the audio file and what was recorded with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Narration {
    /// The recording's file, of the kind `format` says.
    pub audio: Vec<u8>,
    /// What kind of file `audio` is.
    pub format: NarrationAudio,
    /// How long the slide was shown while recording, in ms: its `advTm`.
    pub duration_ms: u32,
    /// When each main-sequence click was made, in ms from the slide's start, in order.
    pub clicks_ms: Vec<u32>,
    /// The strokes drawn while recording, each with its time (playback.md 「녹음한 잉크」).
    pub ink: Vec<RecordedStroke>,
}

impl Narration {
    /// The `ink` prop and the ink action file a narration written under the file stem `stem`
    /// writes, when it has strokes.
    fn ink_tsx(&self, stem: &str) -> Option<(String, (String, Vec<u8>))> {
        let file = ink_actions(&self.ink)?;
        let (x, y, w, h) = ink_frame(&self.ink)?;
        let path = format!("{NARRATION_FOLDER}/{stem}-ink.xml");
        let tsx = format!(
            " ink={{{{ src: {}, frame: {{ x: {x}, y: {y}, width: {w}, height: {h} }} }}}}",
            js(&path)
        );
        Some((tsx, (path, file)))
    }
}

/// The most characters of a slide's key a recording's file name keeps.
const STEM_LIMIT: usize = 80;

/// A slide's key as the stem of its recording's file name: letters, digits, `-` and `_` stay and
/// every other character becomes `-`, so the name is one file of the narration folder on every
/// system, whatever an opened file states as the key.
fn stem_of(key: &str) -> String {
    let stem: String = key
        .chars()
        .take(STEM_LIMIT)
        .map(|c| match c.is_alphanumeric() || c == '-' || c == '_' {
            true => c,
            false => '-',
        })
        .collect();
    let upper = stem.to_ascii_uppercase();
    let device = matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|port| {
            upper
                .strip_prefix(port)
                .is_some_and(|n| n.len() == 1 && n.bytes().all(|b| b.is_ascii_digit()))
        });
    match (stem.is_empty(), device) {
        (true, _) => String::from("slide"),
        (false, true) => format!("{stem}_"),
        (false, false) => stem,
    }
}

/// The stem the recording of the slide at `slide` of `keys` is written under, `stated` being the
/// file its narration plays now. That file's own stem is kept when it is one this slide is
/// given. Otherwise the key's stem, numbered past a name another slide's key holds and, for a key
/// that is not its own file name, past a file that is there.
fn recording_stem(
    files: &dyn DocumentFiles,
    keys: &[&str],
    slide: usize,
    stated: Option<&str>,
) -> String {
    let key = keys[slide];
    let base = stem_of(key);
    // Names are compared as file systems that fold case compare them.
    let folded = |s: &str| s.to_lowercase();
    let anothers = |stem: &str| {
        keys.iter().enumerate().any(|(i, other)| {
            i != slide && folded(other) == folded(stem) && (key != stem || i < slide)
        })
    };
    let numbered = |stem: &str| {
        stem.strip_prefix(&base).is_some_and(|rest| {
            rest.is_empty()
                || rest
                    .strip_prefix('-')
                    .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
        })
    };
    let folder = format!("{NARRATION_FOLDER}/");
    let own = stated
        .and_then(|path| path.strip_prefix(&folder))
        .and_then(|name| name.rsplit_once('.'))
        .map(|(stem, _)| stem)
        .filter(|stem| numbered(stem) && !anothers(stem));
    if let Some(own) = own {
        return own.to_string();
    }
    let held: BTreeSet<String> = files
        .paths_under(&folder)
        .filter_map(|path| path.strip_prefix(&folder)?.rsplit_once('.'))
        .map(|(stem, _)| folded(stem))
        .collect();
    let there =
        |stem: &str| held.contains(&folded(stem)) || held.contains(&folded(&format!("{stem}-ink")));
    let mut stem = base.clone();
    let mut n = 1;
    while anothers(&stem) || (stem != key && there(&stem)) {
        n += 1;
        stem = format!("{base}-{n}");
    }
    stem
}

/// The sources and files a narration edit writes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NarrationEdit {
    /// The source patches, each file's from its end back.
    pub patches: Vec<Patch>,
    /// Files written, by deck path. A recording the slide no longer plays stays in the deck's
    /// files; writing the deck leaves out a file no part names.
    pub files: Vec<(String, Vec<u8>)>,
}

/// Why a narration cannot be written.
#[derive(Debug, Clone, PartialEq)]
pub enum NarrationError {
    /// The deck has no slide at this index.
    NoSlide(usize),
    /// The slide's element writes other slides too.
    Shared(usize),
    /// The slide has no source position, or its source cannot be read.
    NoSource(usize),
    /// The source does not write the slide in the literal form, or the edit cannot be
    /// placed in it.
    Source { slide: usize, message: String },
}

impl fmt::Display for NarrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NarrationError::NoSlide(i) => write!(f, "the deck has no slide {}", i + 1),
            NarrationError::Shared(i) => write!(
                f,
                "slide {} is written by an element that writes other slides too",
                i + 1
            ),
            NarrationError::NoSource(i) => write!(f, "slide {} has no source to write", i + 1),
            NarrationError::Source { slide, message } => {
                write!(f, "slide {}: {message}", slide + 1)
            }
        }
    }
}

impl std::error::Error for NarrationError {}

/// The folder of the deck the recordings are kept in, each named by its slide's key.
pub const NARRATION_FOLDER: &str = "media/narration";

/// What taking a slide's narration away takes with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Clear {
    /// The narration and its laser traces; the recorded time, clicks and show events stay
    /// (PowerPoint 16.114's 「현재 슬라이드의 설명 지우기」, measured).
    Narration,
    /// The narration, its laser traces, the show events and the recorded time with a transition
    /// left bare; the clicks' `TIMING` tag stays (the recording view's clear in PowerPoint
    /// 16.114, measured).
    Recording,
}

/// The patches and files that give slide `slide` of `built` the narration `narration`, or
/// take its narration away (`None`), in `files`, the sources `built` was built from.
pub fn narration_edit(
    built: &Built,
    files: &dyn DocumentFiles,
    slide: usize,
    narration: Option<&Narration>,
) -> Result<NarrationEdit, NarrationError> {
    edit(built, files, slide, narration, Clear::Narration)
}

/// The patches that clear slide `slide` of `built` as the recording view's clear does: its
/// narration, its laser traces, its show events and its recorded time go, with a transition
/// left bare; the `TIMING` tag of its clicks stays (PowerPoint 16.114, measured).
pub fn recording_clear_edit(
    built: &Built,
    files: &dyn DocumentFiles,
    slide: usize,
) -> Result<Vec<Patch>, NarrationError> {
    Ok(edit(built, files, slide, None, Clear::Recording)?.patches)
}

fn edit(
    built: &Built,
    files: &dyn DocumentFiles,
    slide: usize,
    narration: Option<&Narration>,
    clear: Clear,
) -> Result<NarrationEdit, NarrationError> {
    let (source, text, element) = slide_element(built, files, slide)?;
    let path = source.file.as_str();
    let fail = |message: String| NarrationError::Source { slide, message };
    let keys: Vec<&str> = DeckModel::of(built)
        .deck
        .slides
        .iter()
        .map(|s| s.key.as_str())
        .collect();
    if slide >= keys.len() {
        return Err(NarrationError::NoSlide(slide));
    }
    // The slide's narration goes first: its `Narration` child, or the picture and the time nodes
    // the literal form writes it in.
    let old = children(path, &text, &element, is_narration);
    let mut patches: Vec<Patch> = old.iter().map(|c| removal(path, &text, &c.range)).collect();
    patches.extend(literal_narration(built, slide, path, &text, &element).map_err(fail)?);
    let held = !patches.is_empty();
    let old = old.first();
    let mut edit = NarrationEdit::default();
    match narration {
        Some(n) => {
            let stated = old.and_then(|c| match c.value_at(&["src"]) {
                Some(Value::Literal(LiteralRange {
                    value: Literal::String(src),
                    ..
                })) => Some(src.as_str()),
                _ => None,
            });
            let stem = recording_stem(files, &keys, slide, stated);
            let audio_path = format!("{NARRATION_FOLDER}/{stem}.{}", n.format.extension());
            let mut tsx = format!("<Narration {}", jsx_attribute("src", &js(&audio_path)));
            // A recording with no click leaves the clicks the slide had (PowerPoint 16.114,
            // measured): its tag, or the clicks the narration taken out states.
            if is_marked(&text) {
                patches.extend(set_advance(
                    path,
                    &text,
                    &element,
                    &js(&n.duration_ms.to_string()),
                    RECORDED,
                ));
                let clicks = match old {
                    Some(child) if n.clicks_ms.is_empty() => {
                        stated_clicks(&text, child).map_err(fail)?
                    }
                    _ => n.clicks_ms.clone(),
                };
                patches.extend(clicks_tag(path, &text, &element, &clicks));
            } else {
                tsx.push_str(&format!(" recorded={{{}}}", seconds(n.duration_ms)));
                if n.clicks_ms.is_empty() {
                    if let Some(clicks) = old.and_then(|c| c.attribute("clicks")) {
                        tsx.push_str(&format!(" {}", &text[clicks.range.clone()]));
                    }
                } else {
                    let clicks: Vec<String> = n.clicks_ms.iter().map(|c| seconds(*c)).collect();
                    tsx.push_str(&format!(" clicks={{[{}]}}", clicks.join(", ")));
                    // The child's clicks are the slide's: a tag a narration cleared before left
                    // on the slide goes.
                    patches.extend(set_timing_tag(path, &text, &element, None));
                }
            }
            if let Some((ink, file)) = n.ink_tsx(&stem) {
                tsx.push_str(&ink);
                edit.files.push(file);
            }
            tsx.push_str(" />");
            // A new recording holds no laser trace and no show event.
            patches.extend(change_extensions(
                path,
                &text,
                &element,
                &[LASER_EXTENSION, EVENTS_EXTENSION],
                None,
            ));
            patches.push(
                insert_child(path, &text, element.range.start, None, &tsx)
                    .map_err(|e| fail(e.0))?,
            );
            patches.extend(
                import_name(path, &text, "Narration", COMPONENTS, &|s| s == COMPONENTS)
                    .map_err(|e| fail(e.0))?,
            );
            edit.files.push((audio_path, n.audio.clone()));
            edit.files
                .push((ICON.to_string(), sound_icon().map_err(fail)?));
        }
        None => {
            // The clicks stay as the slide's `TIMING` tag, whichever clear it is.
            if let Some(child) = old {
                let clicks = stated_clicks(&text, child).map_err(fail)?;
                patches.extend(clicks_tag(path, &text, &element, &clicks));
            }
            match clear {
                // The laser traces go with the narration; the recorded time and the show events
                // stay on the slide.
                Clear::Narration if held => {
                    let shown = recorded_ms(&text, old.and_then(|c| c.value_at(&["recorded"])))
                        .map_err(|m| fail(format!("a Narration's recorded time {m}")))?;
                    if let Some(ms) = shown {
                        patches.extend(set_advance(
                            path,
                            &text,
                            &element,
                            &js(&ms.to_string()),
                            RECORDED,
                        ));
                    }
                    let events = match old.and_then(|c| c.value_at(&["events"])) {
                        Some(events) => events_tsx(&text, events)
                            .map_err(|m| fail(format!("a Narration's events {m}")))?,
                        None => None,
                    };
                    patches.extend(change_extensions(
                        path,
                        &text,
                        &element,
                        &[LASER_EXTENSION],
                        events.as_deref(),
                    ));
                }
                Clear::Narration => {}
                // The recording view's clear takes what the slide holds of the recording beside
                // its narration: the show events, the laser traces and the recorded time.
                Clear::Recording => {
                    patches.extend(change_extensions(
                        path,
                        &text,
                        &element,
                        &[LASER_EXTENSION, EVENTS_EXTENSION],
                        None,
                    ));
                    patches.extend(clear_advance(path, &text, &element));
                }
            }
        }
    }
    // Each file's patches from its end back.
    patches.sort_by(|a, b| a.file.cmp(&b.file).then(b.range.start.cmp(&a.range.start)));
    edit.patches = patches;
    Ok(edit)
}

/// The clicks the `Narration` child `narration` states, in ms from the slide's start.
fn stated_clicks(text: &str, narration: &ElementRanges) -> Result<Vec<u32>, String> {
    match narration.value_at(&["clicks"]) {
        Some(Value::Array { items, .. }) => items
            .iter()
            .map(|v| recorded_ms(text, Some(v)))
            .collect::<Result<Option<Vec<u32>>, String>>()
            .map(Option::unwrap_or_default)
            .map_err(|m| format!("a Narration's click time {m}")),
        None => Ok(Vec::new()),
        Some(_) => Err(String::from("a Narration's clicks are not a list")),
    }
}

/// The patches that write `clicks_ms` as the slide's `TIMING` tag; none for no click, which
/// leaves the tag the slide has.
fn clicks_tag(path: &str, text: &str, element: &ElementRanges, clicks_ms: &[u32]) -> Vec<Patch> {
    if clicks_ms.is_empty() {
        return Vec::new();
    }
    set_timing_tag(path, text, element, Some(&timing_value(clicks_ms)))
}

/// The patches that take the narration of a slide in the literal form out of its source: the
/// `Picture` child its narration node plays, and that node with the effect that plays it. None
/// for a slide whose source writes no narration in that form.
fn literal_narration(
    built: &Built,
    slide: usize,
    path: &str,
    text: &str,
    element: &ElementRanges,
) -> Result<Vec<Patch>, String> {
    let timing = DeckModel::of(built)
        .deck
        .slides
        .get(slide)
        .and_then(|s| s.slide.timing.as_deref());
    let Some((timing, number)) = timing.and_then(|t| Some((t, narration_target(t)?))) else {
        return Ok(Vec::new());
    };
    let shapes = shape_keys(built, slide, path, text, element);
    let Some(picture) = shapes
        .get(&number)
        .and_then(|key| literal_child(text, element, key))
    else {
        return Ok(Vec::new());
    };
    let mut timing = timing.clone();
    remove_narration(&mut timing, &number);
    let mut patches = literal_timing(path, text, element, &timing, &shapes)?;
    patches.push(removal(path, text, &picture));
    Ok(patches)
}

/// The patches that write the slide's literal `timing` once its narration's node has gone
/// from it: the prop without the node, or no prop where nothing else stays.
fn literal_timing(
    path: &str,
    text: &str,
    element: &ElementRanges,
    timing: &p::SlideTiming,
    shapes: &BTreeMap<String, String>,
) -> Result<Vec<Patch>, String> {
    if is_empty(timing) && timing.bld_lst.is_none() {
        return Ok(remove_prop(path, text, element, "timing")
            .into_iter()
            .collect());
    }
    Ok(vec![set_prop(
        path,
        element,
        "timing",
        &timing_tsx(timing, shapes)?,
    )])
}

/// The slide's extension entry, as TSX, holding the show events a `Narration` states in
/// `events` (its literal list in `text`); `None` for an empty list.
fn events_tsx(text: &str, events: &Value) -> Result<Option<String>, String> {
    let Value::Array { items, .. } = events else {
        return Err(String::from("are not a list"));
    };
    if items.is_empty() {
        return Ok(None);
    }
    let mut records = Vec::new();
    for item in items {
        let Value::Object { entries, .. } = item else {
            return Err(String::from("hold something other than objects"));
        };
        let get = |name: &str| entries.iter().find(|(k, _)| k == name).map(|(_, v)| v);
        let literal = |name: &str| match get(name) {
            Some(Value::Literal(l)) => Some(l.value.clone()),
            _ => None,
        };
        let time = |name: &str| match literal(name) {
            Some(Literal::Number(n)) if n >= 0.0 => {
                // Whole milliseconds, as a new value is written.
                #[allow(clippy::cast_possible_truncation)]
                let ms = (n * 1000.0).round() as i64;
                Ok(js(&ms.to_string()))
            }
            Some(Literal::String(s)) => Ok(js(&s)),
            _ => Err(format!("state {name} as seconds or as a file writes it")),
        };
        let element = match literal("kind") {
            Some(Literal::String(k)) => match k.as_str() {
                "trigger" => "triggerEvt",
                "play" => "playEvt",
                "stop" => "stopEvt",
                "pause" => "pauseEvt",
                "resume" => "resumeEvt",
                "seek" => "seekEvt",
                "null" => "nullEvt",
                _ => return Err(format!("name the kind {k:?}")),
            },
            _ => return Err(String::from("name their kind")),
        };
        let target = match get("target") {
            Some(v) => text[v.range()].to_string(),
            None => return Err(String::from("name their shape")),
        };
        let mut fields = vec![format!("objId: {target}"), format!("time: {}", time("at")?)];
        if element == "triggerEvt" {
            match literal("event") {
                Some(Literal::String(e)) => fields.push(format!("type: {}", js(&e))),
                _ => return Err(String::from("of a trigger name its event")),
            }
        }
        if element == "seekEvt" {
            fields.push(format!("seek: {}", time("to")?));
        }
        records.push(format!("{{ {element}: {{ {} }} }}", fields.join(", ")));
    }
    Ok(Some(format!(
        "{{ showEvtLst: {{ choice: [{}] }}, uri: {} }}",
        records.join(", "),
        js(EVENTS_EXTENSION)
    )))
}

/// The milliseconds of a seconds literal `value` in `text`; `None` for no value.
fn recorded_ms(text: &str, value: Option<&Value>) -> Result<Option<u32>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    let Value::Literal(literal) = value else {
        return Err(String::from("is not a number"));
    };
    let written = &text[literal.range.clone()];
    let seconds: f64 = written
        .trim()
        .parse()
        .map_err(|_| format!("{written:?} is not a number"))?;
    if !(0.0..=f64::from(u32::MAX) / 1000.0).contains(&seconds) {
        return Err(format!("{written:?} is out of range"));
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Ok(Some((seconds * 1000.0).round() as u32))
}

/// The components module an authored slide imports `Narration` from.
const COMPONENTS: &str = presentation_package!();

/// Milliseconds as the seconds a `Narration` states: the shortest decimal, no trailing zeros.
fn seconds(ms: u32) -> String {
    let whole = ms / 1000;
    let rest = ms % 1000;
    if rest == 0 {
        return whole.to_string();
    }
    let fraction = format!("{rest:03}");
    format!("{whole}.{}", fraction.trim_end_matches('0'))
}

/// The key of each shape of slide `slide` by the shape's number (`p:cNvPr@id`), groups' shapes
/// included. The build names the shapes, numbered in the source or not; on a slide whose
/// alternate content keeps the build's places from the model's, those whose number the source
/// states are named.
fn shape_keys(
    built: &Built,
    slide: usize,
    path: &str,
    text: &str,
    element: &ElementRanges,
) -> BTreeMap<String, String> {
    let named: BTreeMap<String, String> =
        entries_in(&DeckModel::of(built).deck, &built.sites, slide)
            .into_iter()
            .filter_map(|e| Some((c_nv_pr(e.element)?.id?.to_string(), e.name.key?)))
            .collect();
    if !named.is_empty() {
        return named;
    }
    let mut out = BTreeMap::new();
    let mut stack = vec![element.clone()];
    while let Some(e) = stack.pop() {
        for child in children(path, text, &e, any) {
            let id = [
                "nvSpPr",
                "nvPicPr",
                "nvGrpSpPr",
                "nvGraphicFramePr",
                "nvCxnSpPr",
            ]
            .iter()
            .find_map(|nv| match child.value_at(&[nv, "cNvPr", "id"]) {
                Some(Value::Literal(l)) => match l.value {
                    Literal::Number(n) => Some(n.to_string()),
                    _ => None,
                },
                _ => None,
            });
            let key = match child.attribute("key").and_then(|a| a.value.as_ref()) {
                Some(Value::Literal(l)) => match &l.value {
                    Literal::String(s) => Some(s.clone()),
                    _ => None,
                },
                _ => None,
            };
            if let (Some(key), Some(id)) = (key, id) {
                out.insert(id, key);
            }
            if child.children.is_some() {
                stack.push(child);
            }
        }
    }
    out
}

/// Whether slide `slide` of `built` plays a narration: an audio node marked as one
/// (`isNarration`) under its timing's root.
#[must_use]
pub fn has_narration(built: &Built, slide: usize) -> bool {
    DeckModel::of(built)
        .deck
        .slides
        .get(slide)
        .and_then(|s| s.slide.timing.as_deref())
        .and_then(narration_target)
        .is_some()
}

/// The `timing` prop's TSX: the model's timing printed as the literal form prints it, each
/// shape identifier a time node targets written as the shape's key.
fn timing_tsx(timing: &p::SlideTiming, keys: &BTreeMap<String, String>) -> Result<String, String> {
    let xml = write_fragment(timing, "p:timing");
    let xml = keyed_spids(&xml, keys);
    let (node, _) = Registry::shared().node_from_xml("p:CT_SlideTiming", &xml, &BTreeMap::new())?;
    Ok(print_value(&Prop::Object(node.props)))
}

/// `xml` with each `spid="N"` naming a shape of `keys` written as its key.
fn keyed_spids(xml: &str, keys: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(at) = rest.find("spid=\"") {
        let start = at + 6;
        out.push_str(&rest[..start]);
        let end = rest[start..].find('"').map_or(rest.len(), |e| start + e);
        let id = &rest[start..end];
        out.push_str(keys.get(id).map_or(id, String::as_str));
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// Where the child of `element` whose key is `key` stands; none for the key of a `Narration`,
/// which is no element of the literal form.
fn literal_child(text: &str, element: &ElementRanges, key: &str) -> Option<Range<usize>> {
    let needle = format!("key={}", js(key));
    element
        .parts
        .iter()
        .filter_map(|part| match part {
            ChildPart::Element(r) => Some(r.clone()),
            _ => None,
        })
        .find(|r| {
            let tag_end = text[r.clone()].find('>').map_or(r.end, |e| r.start + e);
            text[r.start..tag_end].contains(&needle)
        })
        .filter(|r| !is_narration(tag_name(&text[r.clone()])))
}

/// The icon a sound and a narration are drawn as: a 64 × 64 speaker, grey on transparent, as a
/// PNG.
///
/// # Errors
///
/// What the encoder says of a picture it cannot write.
pub fn sound_icon() -> Result<Vec<u8>, String> {
    const SIDE: u32 = 64;
    let mut pixels = vec![0u8; (SIDE * SIDE * 4) as usize];
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let dy = (fy - 32.0).abs();
            // The speaker's body and cone, then two arcs of sound.
            let body = (14.0..24.0).contains(&fx) && dy < 8.0;
            let cone = (24.0..36.0).contains(&fx) && dy < 8.0 + (fx - 24.0) * 1.2;
            let r = ((fx - 34.0) * (fx - 34.0) + (fy - 32.0) * (fy - 32.0)).sqrt();
            let arc = fx > 40.0 && ((r - 10.0).abs() < 1.8 || (r - 17.0).abs() < 1.8) && dy < 14.0;
            if body || cone || arc {
                let i = ((y * SIDE + x) * 4) as usize;
                pixels[i..i + 4].copy_from_slice(&[0x59, 0x59, 0x59, 0xff]);
            }
        }
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, SIDE, SIDE);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer
            .write_image_data(&pixels)
            .map_err(|e| e.to_string())?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_becomes_one_file_name_of_the_folder() {
        for (key, stem) in [
            ("plan", "plan"),
            ("Slide_2-b", "Slide_2-b"),
            ("계획", "계획"),
            ("a\"b\\c{d<e&f", "a-b-c-d-e-f"),
            ("../../x", "------x"),
            ("/x", "-x"),
            ("C:\\x", "C--x"),
            (".hidden", "-hidden"),
            ("CON", "CON_"),
            ("com1", "com1_"),
            ("", "slide"),
        ] {
            assert_eq!(stem_of(key), stem, "{key:?}");
        }
        assert_eq!(stem_of(&"가".repeat(500)).chars().count(), STEM_LIMIT);
    }

    #[test]
    fn timing_values_count_seconds_since_the_click_before() {
        assert_eq!(timing_value(&[3100, 6100]), "|3.1|3");
        assert_eq!(timing_value(&[500]), "|0.5");
        assert_eq!(timing_value(&[]), "");
        assert_eq!(timing_value(&[1234, 1234]), "|1.234|0");
    }

    #[test]
    fn spids_are_written_as_keys() {
        let keys = BTreeMap::from([("4".to_string(), "song".to_string())]);
        assert_eq!(
            keyed_spids(r#"<p:spTgt spid="4"/><p:spTgt spid="9"/>"#, &keys),
            r#"<p:spTgt spid="song"/><p:spTgt spid="9"/>"#
        );
    }

    #[test]
    fn the_icon_is_a_png() {
        assert!(sound_icon().unwrap().starts_with(b"\x89PNG"));
    }
}
