//! Writing a slide's narration in the deck's sources as PowerPoint for Mac stores a recorded
//! one (`docs/design/playback.md`, 「PowerPoint 녹음의 저장 형태」): a picture carrying the
//! recording, a step-0 effect that plays it from the start, a narration audio node, the time
//! the slide was shown as `advTm`, and the recorded click times as the slide's `TIMING` tag.
//!
//! The edit is made where the slide's element is written, in the literal form an imported
//! deck is written in: the `timing`, `transition` and `cSld` props of the slide element and a
//! `Picture` child. The timing is read from the slide as built, changed in the model's own
//! types and printed back with the shapes it targets named by their keys; the other props
//! are changed in place. Replacing a narration removes the slide's narration first, so the
//! slide holds one; removing it leaves `advTm` and the `TIMING` tag, which are times, as they are
//! (PowerPoint 16.114's 「현재 슬라이드의 설명 지우기」 keeps both, measured).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use typecore_author::edit::{Patch, import_name, insert_child};
use typecore_author::{ChildPart, ElementRanges, Literal, Value};
use typecore_doc::Built;
use typecore_model::assets::DocumentFiles;
use typecore_model::ids::{UNSIGNED_INT_MAX, next_free};
use typecore_ooxml::write_fragment;
use typecore_registry::Prop;
use typecore_registry::profile::is_marked;
use typeslides_author::edit::CONTENT_PART_MODULE;
use typeslides_author::{print_element, print_value};
use typeslides_model::schema::p;
use typeslides_registry::narration::{
    ICON, VOLUME, add_narration, is_empty, narration_target, picture_xml, remove_narration,
};
use typeslides_registry::{Registry, presentation_package};

use crate::DeckModel;
use crate::timings::{
    EVENTS_EXTENSION, LASER_EXTENSION, add_extension, children, is_narration, js, removal,
    remove_extension, remove_prop, set_advance, set_prop, set_timing_tag, slide_element,
    timing_value,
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Narration {
    /// The recording's file, of the kind `format` says.
    pub audio: Vec<u8>,
    /// What kind of file `audio` is.
    pub format: NarrationAudio,
    /// How long the slide was shown while recording, in ms: its `advTm`.
    pub duration_ms: u32,
    /// When each main-sequence click was made, in ms from the slide's start, in order.
    pub clicks_ms: Vec<u32>,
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

/// A recorded slide with no transition takes PowerPoint's recorded one: `p14:dur` 2000, slow.
const RECORDED: &str = "{ advTm: \"\", dur: \"2000\", spd: \"slow\" }";

/// The patches and files that give slide `slide` of `built` the narration `narration`, or
/// take its narration away (`None`), in `files`, the sources `built` was built from.
pub fn narration_edit(
    built: &Built,
    files: &dyn DocumentFiles,
    slide: usize,
    narration: Option<&Narration>,
) -> Result<NarrationEdit, NarrationError> {
    let (source, text, element) = slide_element(built, files, slide)?;
    let fail = |message: String| NarrationError::Source { slide, message };
    if !is_marked(&text) {
        return authored_edit(built, slide, &source.file, &text, &element, narration);
    }
    let model = DeckModel::of(built)
        .deck
        .slides
        .get(slide)
        .ok_or(NarrationError::NoSlide(slide))?;
    let slide_key = model.key.clone();
    let shapes = shape_keys(&source.file, &text, &element);

    // The slide's narration as it is: the picture its narration node plays.
    let mut timing = model.slide.timing.as_deref().cloned();
    let old_spid = timing.as_ref().and_then(narration_target);
    let old_key = old_spid.as_ref().and_then(|id| {
        shapes
            .iter()
            .find(|(_, i)| i.to_string() == *id)
            .map(|(k, _)| k.clone())
    });
    if let (Some(t), Some(id)) = (timing.as_mut(), old_spid.as_ref()) {
        remove_narration(t, id);
    }

    let mut edit = NarrationEdit::default();
    let mut patches: Vec<Patch> = Vec::new();
    let key = format!("narration-{slide_key}");
    let deck_model = DeckModel::of(built);
    match narration {
        Some(n) => {
            let audio_path = format!("{NARRATION_FOLDER}/{slide_key}.{}", n.format.extension());
            let id = next_free(&shape_ids(&model.slide), 1, UNSIGNED_INT_MAX)
                .ok_or_else(|| fail(String::from("the slide holds every shape number")))?;
            let t = timing.get_or_insert_with(p::SlideTiming::default);
            add_narration(t, &id.to_string(), VOLUME, false, None).map_err(fail)?;
            edit.files.push((audio_path.clone(), n.audio.clone()));
            edit.files
                .push((ICON.to_string(), icon_png().map_err(fail)?));
            let (cx, cy) = slide_size(&deck_model.deck.presentation);
            let picture = picture_xml(Some(i64::try_from(id).unwrap_or(i64::MAX)), cx, cy, None);
            let (mut node, _) = Registry::shared()
                .node_from_xml("p:CT_Picture", &picture, &picture_targets(&audio_path))
                .map_err(fail)?;
            node.key = Some(key.clone());
            let tsx = print_element(&node);
            if let Some(k) = &old_key {
                patches.extend(remove_child(&source.file, &text, &element, k));
            }
            let at = element.range.start;
            patches.push(insert_child(&source.file, &text, at, None, &tsx).map_err(|e| fail(e.0))?);
            patches.extend(
                import_name(&source.file, &text, "Picture", CONTENT_PART_MODULE, &|s| {
                    s == CONTENT_PART_MODULE
                })
                .map_err(|e| fail(e.0))?,
            );
            let mut keys: BTreeMap<String, String> = shapes
                .iter()
                .map(|(k, i)| (i.to_string(), k.clone()))
                .collect();
            keys.insert(id.to_string(), key.clone());
            patches.push(set_prop(
                &source.file,
                &element,
                "timing",
                &timing_tsx(t, &keys).map_err(fail)?,
            ));
            patches.extend(set_advance(
                &source.file,
                &text,
                &element,
                &js(&n.duration_ms.to_string()),
                RECORDED,
            ));
            // A new recording holds no laser trace and no show event.
            patches.extend(remove_extension(
                &source.file,
                &text,
                &element,
                LASER_EXTENSION,
            ));
            patches.extend(remove_extension(
                &source.file,
                &text,
                &element,
                EVENTS_EXTENSION,
            ));
            // A recording with no click writes no tag (measured), and takes away the one the
            // slide had.
            let tag = (!n.clicks_ms.is_empty()).then(|| timing_value(&n.clicks_ms));
            patches.extend(set_timing_tag(
                &source.file,
                &text,
                &element,
                tag.as_deref(),
            ));
        }
        None => {
            if let Some(k) = &old_key {
                patches.extend(remove_child(&source.file, &text, &element, k));
                // The laser traces go with the narration; the show events stay (PowerPoint
                // 16.114's 「현재 슬라이드의 설명 지우기」, measured).
                patches.extend(remove_extension(
                    &source.file,
                    &text,
                    &element,
                    LASER_EXTENSION,
                ));
            }
            if let Some(t) = &timing {
                let keys: BTreeMap<String, String> = shapes
                    .iter()
                    .map(|(k, i)| (i.to_string(), k.clone()))
                    .collect();
                if old_key.is_some() && is_empty(t) && t.bld_lst.is_none() {
                    patches.extend(remove_prop(&source.file, &text, &element, "timing"));
                } else if old_key.is_some() {
                    patches.push(set_prop(
                        &source.file,
                        &element,
                        "timing",
                        &timing_tsx(t, &keys).map_err(fail)?,
                    ));
                }
            }
        }
    }
    // Each file's patches from its end back.
    patches.sort_by(|a, b| a.file.cmp(&b.file).then(b.range.start.cmp(&a.range.start)));
    edit.patches = patches;
    Ok(edit)
}

/// A narration written into an authored slide: its `Narration` child, which the deck lowers
/// into the form PowerPoint saves; replacing writes it anew, removing takes it out. The
/// recording and the icon are written beside the sources.
fn authored_edit(
    built: &Built,
    slide: usize,
    path: &str,
    text: &str,
    element: &ElementRanges,
    narration: Option<&Narration>,
) -> Result<NarrationEdit, NarrationError> {
    let fail = |message: String| NarrationError::Source { slide, message };
    let slide_key = DeckModel::of(built)
        .deck
        .slides
        .get(slide)
        .ok_or(NarrationError::NoSlide(slide))?
        .key
        .clone();
    let mut edit = NarrationEdit::default();
    let old: Vec<ElementRanges> = children(path, text, element)
        .into_iter()
        .filter(|c| is_narration(&c.name))
        .collect();
    let mut patches: Vec<Patch> = old.iter().map(|c| removal(path, text, &c.range)).collect();
    if narration.is_none() {
        // The recorded time and clicks stay on the slide, as its transition's `advTm` and its
        // `TIMING` tag, as the narration had them lowered.
        if let Some(child) = old.first() {
            let recorded = recorded_ms(text, child.value_at(&["recorded"]))
                .map_err(|m| fail(format!("a Narration's recorded time {m}")))?;
            let clicks = match child.value_at(&["clicks"]) {
                Some(Value::Array { items, .. }) => items
                    .iter()
                    .map(|v| recorded_ms(text, Some(v)))
                    .collect::<Result<Option<Vec<u32>>, String>>()
                    .map_err(|m| fail(format!("a Narration's click time {m}")))?
                    .unwrap_or_default(),
                None => Vec::new(),
                Some(_) => return Err(fail(String::from("a Narration's clicks are not a list"))),
            };
            if let Some(ms) = recorded {
                patches.extend(set_advance(
                    path,
                    text,
                    element,
                    &js(&ms.to_string()),
                    RECORDED,
                ));
            }
            if !clicks.is_empty() {
                patches.extend(set_timing_tag(
                    path,
                    text,
                    element,
                    Some(&timing_value(&clicks)),
                ));
            }
            // The show events stay on the slide and the laser traces go, as the narration's
            // clear does in PowerPoint 16.114 (measured).
            if let Some(events) = child.value_at(&["events"]) {
                let item = events_tsx(text, events)
                    .map_err(|m| fail(format!("a Narration's events {m}")))?;
                if let Some(item) = item {
                    patches.push(add_extension(path, element, &item));
                }
            }
        }
    }
    if let Some(n) = narration {
        let audio_path = format!("{NARRATION_FOLDER}/{slide_key}.{}", n.format.extension());
        let clicks: Vec<String> = n.clicks_ms.iter().map(|c| seconds(*c)).collect();
        let mut tsx = format!(
            "<Narration src={} recorded={{{}}}",
            js(&audio_path),
            seconds(n.duration_ms)
        );
        if !clicks.is_empty() {
            tsx.push_str(&format!(" clicks={{[{}]}}", clicks.join(", ")));
        }
        tsx.push_str(" />");
        // The child's clicks and events are the slide's: a tag or events left on the slide by a
        // narration cleared before go.
        patches.extend(set_timing_tag(path, text, element, None));
        patches.extend(remove_extension(path, text, element, EVENTS_EXTENSION));
        patches.push(
            insert_child(path, text, element.range.start, None, &tsx).map_err(|e| fail(e.0))?,
        );
        patches.extend(
            import_name(path, text, "Narration", COMPONENTS, &|s| s == COMPONENTS)
                .map_err(|e| fail(e.0))?,
        );
        edit.files.push((audio_path, n.audio.clone()));
        edit.files
            .push((ICON.to_string(), icon_png().map_err(fail)?));
    }
    patches.sort_by(|a, b| a.file.cmp(&b.file).then(b.range.start.cmp(&a.range.start)));
    edit.patches = patches;
    Ok(edit)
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

/// The keys and shape identifiers of the shapes the slide element's children write, groups'
/// children included.
fn shape_keys(path: &str, text: &str, element: &ElementRanges) -> Vec<(String, i64)> {
    let mut out = Vec::new();
    let mut stack = vec![element.clone()];
    while let Some(e) = stack.pop() {
        for child in children(path, text, &e) {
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
                    Literal::Number(n) => Some(n as i64),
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
                out.push((key, id));
            }
            if child.children.is_some() {
                stack.push(child);
            }
        }
    }
    out
}

/// The shape identifiers (`cNvPr@id`) the slide as built holds, every shape counted whether or
/// not its source names a key or an identifier.
fn shape_ids(slide: &p::Slide) -> BTreeSet<u64> {
    let xml = write_fragment(slide, "p:sld");
    xml.match_indices(":cNvPr ")
        .filter_map(|(at, _)| {
            let tag = &xml[at..xml[at..].find('>').map_or(xml.len(), |e| at + e)];
            let start = tag.find(" id=\"")? + 5;
            let end = tag[start..].find('"')? + start;
            tag[start..end].parse::<u64>().ok()
        })
        .collect()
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

/// The patch that takes out the child of `element` whose key is `key`, with its line.
fn remove_child(path: &str, text: &str, element: &ElementRanges, key: &str) -> Vec<Patch> {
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
        .map(|r| removal(path, text, &r))
        .into_iter()
        .collect()
}

/// The slide's size in EMU, PowerPoint's default 16:9 when the presentation states none.
fn slide_size(presentation: &p::Presentation) -> (i64, i64) {
    presentation
        .sld_sz
        .as_deref()
        .and_then(|s| Some((s.cx?.0, s.cy?.0)))
        .unwrap_or((12_192_000, 6_858_000))
}

/// The deck paths the picture's relationships name: the literal form names files by path.
fn picture_targets(audio: &str) -> BTreeMap<String, Prop> {
    BTreeMap::from([
        ("rIdAudio".to_string(), Prop::String(audio.to_string())),
        ("rIdMedia".to_string(), Prop::String(audio.to_string())),
        ("rIdIcon".to_string(), Prop::String(ICON.to_string())),
    ])
}

/// The narration's icon: a 64 × 64 speaker, grey on transparent, as a PNG.
fn icon_png() -> Result<Vec<u8>, String> {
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
        assert!(icon_png().unwrap().starts_with(b"\x89PNG"));
    }
}
