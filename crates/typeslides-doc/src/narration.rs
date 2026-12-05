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
//! slide holds one; removing it leaves `advTm`, which is a time, as it is.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::ops::Range;

use typecore_author::edit::{Patch, import_name, insert_child};
use typecore_author::{ChildPart, ElementRanges, Literal, Value, element_at, position};
use typecore_doc::Built;
use typecore_model::assets::DocumentFiles;
use typecore_model::ids::{UNSIGNED_INT_MAX, next_free};
use typecore_ooxml::{read_fragment, write_fragment};
use typecore_registry::{Prop, Source};
use typeslides_author::edit::CONTENT_PART_MODULE;
use typeslides_author::{print_element, print_value};
use typeslides_model::schema::p;
use typeslides_registry::Registry;

use crate::DeckModel;

/// A recorded narration: the audio file and what was recorded with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Narration {
    /// An MP4 audio file (`.m4a`) holding AAC, as PowerPoint records it (mono, 48 kHz).
    pub audio: Vec<u8>,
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

/// The picture a narration is drawn as in the editing view.
const ICON: &str = "media/narration/icon.png";

/// The side of the narration's picture and its margin from the slide's right and bottom
/// edges, in EMU, as PowerPoint 16.114 places it (812800 and 215900: 64 pt and 17 pt).
const ICON_SIDE: i64 = 812_800;
const ICON_MARGIN: i64 = 215_900;

/// The extension that carries a picture's media (`p14:media`, [MS-PPTX] 2.3.1.20).
const MEDIA_EXTENSION: &str = "{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}";

/// The volume PowerPoint records a narration at.
const VOLUME: &str = "80000";

/// The patches and files that give slide `slide` of `built` the narration `narration`, or
/// take its narration away (`None`), in `files`, the sources `built` was built from.
pub fn narration_edit(
    built: &Built,
    files: &dyn DocumentFiles,
    slide: usize,
    narration: Option<&Narration>,
) -> Result<NarrationEdit, NarrationError> {
    let site = built
        .sites
        .units
        .get(slide)
        .ok_or(NarrationError::NoSlide(slide))?;
    let source = site
        .source
        .as_ref()
        .ok_or(NarrationError::NoSource(slide))?;
    let shared = built
        .sites
        .units
        .iter()
        .enumerate()
        .any(|(i, s)| i != slide && s.source.as_ref() == Some(source));
    if shared {
        return Err(NarrationError::Shared(slide));
    }
    let text = files
        .read(&source.file)
        .ok()
        .and_then(|b| String::from_utf8(b.to_vec()).ok())
        .ok_or(NarrationError::NoSource(slide))?;
    let fail = |message: String| NarrationError::Source { slide, message };
    let element = element_at(&source.file, &text, source)
        .map_err(|d| fail(d.first().map(ToString::to_string).unwrap_or_default()))?
        .ok_or_else(|| fail(format!("{source}: no slide element starts here")))?;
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
    let audio_path = format!("{NARRATION_FOLDER}/{slide_key}.m4a");
    let deck_model = DeckModel::of(built);
    match narration {
        Some(n) => {
            let id = next_free(&shape_ids(&model.slide), 1, UNSIGNED_INT_MAX)
                .ok_or_else(|| fail(String::from("the slide holds every shape number")))?;
            let t = timing.get_or_insert_with(p::SlideTiming::default);
            add_narration(t, &id.to_string()).map_err(fail)?;
            edit.files.push((audio_path.clone(), n.audio.clone()));
            edit.files
                .push((ICON.to_string(), icon_png().map_err(fail)?));
            let (cx, cy) = slide_size(&deck_model.deck.presentation);
            let picture = picture_xml(i64::try_from(id).unwrap_or(i64::MAX), cx, cy);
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
            ));
            patches.extend(set_timing_tag(
                &source.file,
                &text,
                &element,
                Some(&timing_value(&n.clicks_ms)),
            ));
        }
        None => {
            if let Some(k) = &old_key {
                patches.extend(remove_child(&source.file, &text, &element, k));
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
            patches.extend(set_timing_tag(&source.file, &text, &element, None));
        }
    }
    // Each file's patches from its end back.
    patches.sort_by(|a, b| a.file.cmp(&b.file).then(b.range.start.cmp(&a.range.start)));
    edit.patches = patches;
    Ok(edit)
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

/// The shape the slide's narration audio node plays: the first `p:audio` with
/// `isNarration` under the timing root.
fn narration_target(timing: &p::SlideTiming) -> Option<String> {
    root_children(timing)?.iter().find_map(|c| match c {
        p::TimeNodeListChoiceChoice::Audio(a) if a.is_narration == Some(true) => media_spid(a),
        _ => None,
    })
}

fn media_spid(a: &p::TLMediaNodeAudio) -> Option<String> {
    match a
        .c_media_node
        .as_deref()?
        .tgt_el
        .as_deref()?
        .choice
        .as_ref()?
    {
        p::TLTimeTargetElementChoiceChoice::SpTgt(sp) => sp.spid.clone(),
        _ => None,
    }
}

fn root_ctn(timing: &p::SlideTiming) -> Option<&p::TLCommonTimeNodeData> {
    match timing.tn_lst.as_deref()?.choice.first()? {
        p::TimeNodeListChoiceChoice::Par(root) => root.c_tn.as_deref(),
        _ => None,
    }
}

fn root_children(timing: &p::SlideTiming) -> Option<&[p::TimeNodeListChoiceChoice]> {
    Some(&root_ctn(timing)?.child_tn_lst.as_deref()?.choice[..])
}

fn root_ctn_mut(timing: &mut p::SlideTiming) -> Option<&mut p::TLCommonTimeNodeData> {
    match timing.tn_lst.as_deref_mut()?.choice.first_mut()? {
        p::TimeNodeListChoiceChoice::Par(root) => root.c_tn.as_deref_mut(),
        _ => None,
    }
}

/// `timing` without the narration of the shape `spid`: its audio node and every effect
/// whose behaviours all target it, and the step-0 groups and steps left empty.
fn remove_narration(timing: &mut p::SlideTiming, spid: &str) {
    let Some(root) = root_ctn_mut(timing) else {
        return;
    };
    let Some(list) = root.child_tn_lst.as_deref_mut() else {
        return;
    };
    list.choice.retain(|c| match c {
        p::TimeNodeListChoiceChoice::Audio(a) => {
            !(a.is_narration == Some(true) && media_spid(a).as_deref() == Some(spid))
        }
        _ => true,
    });
    for c in &mut list.choice {
        if let p::TimeNodeListChoiceChoice::Seq(seq) = c
            && let Some(ctn) = seq.c_tn.as_deref_mut()
        {
            prune(ctn, spid);
        }
    }
    // A main sequence left with no step goes; so does a root left with no child.
    list.choice.retain(|c| match c {
        p::TimeNodeListChoiceChoice::Seq(seq) if is_main(seq) => seq
            .c_tn
            .as_deref()
            .and_then(|c| c.child_tn_lst.as_deref())
            .is_some_and(|l| !l.choice.is_empty()),
        _ => true,
    });
    if list.choice.is_empty() {
        root.child_tn_lst = None;
    }
}

/// Whether `timing` plays nothing: no root, or a root with no child.
fn is_empty(timing: &p::SlideTiming) -> bool {
    root_ctn(timing).is_none_or(|r| {
        r.child_tn_lst
            .as_deref()
            .is_none_or(|l| l.choice.is_empty())
    })
}

/// Takes out of `ctn`'s children each node that only plays `spid`, then each `p:par` left
/// with no children.
fn prune(ctn: &mut p::TLCommonTimeNodeData, spid: &str) {
    let Some(list) = ctn.child_tn_lst.as_deref_mut() else {
        return;
    };
    list.choice.retain_mut(|c| match c {
        p::TimeNodeListChoiceChoice::Cmd(cmd) => cmd_target(cmd).as_deref() != Some(spid),
        p::TimeNodeListChoiceChoice::Par(par) => match par.c_tn.as_deref_mut() {
            Some(inner) => {
                let had = inner
                    .child_tn_lst
                    .as_deref()
                    .is_some_and(|l| !l.choice.is_empty());
                prune(inner, spid);
                !had || inner
                    .child_tn_lst
                    .as_deref()
                    .is_some_and(|l| !l.choice.is_empty())
            }
            None => true,
        },
        _ => true,
    });
}

fn cmd_target(cmd: &p::TLCommandBehavior) -> Option<String> {
    match cmd.c_bhvr.as_deref()?.tgt_el.as_deref()?.choice.as_ref()? {
        p::TLTimeTargetElementChoiceChoice::SpTgt(sp) => sp.spid.clone(),
        _ => None,
    }
}

const NAMESPACES: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main""#;

/// `count` time node identifiers under `timing` does not hold, in order.
fn free_node_ids(timing: &p::SlideTiming, count: usize) -> Result<VecDeque<u64>, String> {
    let xml = write_fragment(timing, "p:timing");
    let mut used: BTreeSet<u64> = xml
        .match_indices("<p:cTn ")
        .filter_map(|(at, _)| {
            let tag = &xml[at..xml[at..].find('>').map_or(xml.len(), |e| at + e)];
            let start = tag.find(" id=\"")? + 5;
            let end = tag[start..].find('"')? + start;
            tag[start..end].parse::<u64>().ok()
        })
        .collect();
    let mut out = VecDeque::new();
    for _ in 0..count {
        let id = next_free(&used, 1, UNSIGNED_INT_MAX)
            .ok_or_else(|| String::from("the timing holds every time node number"))?;
        used.insert(id);
        out.push_back(id);
    }
    Ok(out)
}

/// `timing` with the narration of the shape `spid` added: a `playFrom(0.0)` effect after the
/// previous one in step 0 of the main sequence, which it makes when the slide has none, and
/// the narration audio node under the root.
fn add_narration(timing: &mut p::SlideTiming, spid: &str) -> Result<(), String> {
    // The identifiers the nodes written below take: a root, a sequence, a group, an effect, a
    // command, a step and the audio.
    let mut free = free_node_ids(timing, 7)?;
    let mut id = || free.pop_front().unwrap_or_default();
    if root_ctn(timing).is_none() {
        let root = format!(
            r#"<p:timing {NAMESPACES}><p:tnLst><p:par><p:cTn id="{}" dur="indefinite" restart="never" nodeType="tmRoot"/></p:par></p:tnLst></p:timing>"#,
            id()
        );
        let read: p::SlideTiming = read_fragment(root.as_bytes()).map_err(|e| e.0)?;
        timing.tn_lst = read.tn_lst;
    }
    let has_main = root_children(timing).is_some_and(|c| c.iter().any(is_main_sequence));
    if !has_main {
        let seq = format!(
            r#"<p:seq {NAMESPACES} concurrent="1" nextAc="seek"><p:cTn id="{}" dur="indefinite" nodeType="mainSeq"><p:childTnLst/></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>"#,
            id()
        );
        let seq: p::TLTimeNodeSequence = read_fragment(seq.as_bytes()).map_err(|e| e.0)?;
        let root = root_ctn_mut(timing).ok_or("no timing root")?;
        root.child_tn_lst
            .get_or_insert_with(Box::default)
            .choice
            .insert(0, p::TimeNodeListChoiceChoice::Seq(Box::new(seq)));
    }
    let (group, effect, command) = (id(), id(), id());
    let effect_par = format!(
        r#"<p:par {NAMESPACES}><p:cTn id="{group}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{effect}" presetID="1" presetClass="mediacall" presetSubtype="0" fill="hold" nodeType="afterEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:cmd type="call" cmd="playFrom(0.0)"><p:cBhvr><p:cTn id="{command}" dur="1" fill="hold"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:cmd></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"#
    );
    let effect_par: p::TLTimeNodeParallel =
        read_fragment(effect_par.as_bytes()).map_err(|e| e.0)?;
    let step_id = id();
    let audio_id = id();
    let root = root_ctn_mut(timing).ok_or("no timing root")?;
    let children = root.child_tn_lst.get_or_insert_with(Box::default);
    let main = children
        .choice
        .iter_mut()
        .find_map(|c| match c {
            p::TimeNodeListChoiceChoice::Seq(s) if is_main(s) => s.c_tn.as_deref_mut(),
            _ => None,
        })
        .ok_or("no main sequence")?;
    let main_id = main.id.unwrap_or(0);
    let steps = main.child_tn_lst.get_or_insert_with(Box::default);
    let first_is_step0 = steps.choice.first().is_some_and(is_step_zero);
    if first_is_step0 {
        if let Some(p::TimeNodeListChoiceChoice::Par(step)) = steps.choice.first_mut()
            && let Some(ctn) = step.c_tn.as_deref_mut()
        {
            ctn.child_tn_lst
                .get_or_insert_with(Box::default)
                .choice
                .insert(0, p::TimeNodeListChoiceChoice::Par(Box::new(effect_par)));
        }
    } else {
        let step = format!(
            r#"<p:par {NAMESPACES}><p:cTn id="{step_id}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/><p:cond evt="onBegin" delay="0"><p:tn val="{main_id}"/></p:cond></p:stCondLst><p:childTnLst/></p:cTn></p:par>"#
        );
        let mut step: p::TLTimeNodeParallel = read_fragment(step.as_bytes()).map_err(|e| e.0)?;
        if let Some(ctn) = step.c_tn.as_deref_mut() {
            ctn.child_tn_lst
                .get_or_insert_with(Box::default)
                .choice
                .push(p::TimeNodeListChoiceChoice::Par(Box::new(effect_par)));
        }
        steps
            .choice
            .insert(0, p::TimeNodeListChoiceChoice::Par(Box::new(step)));
    }
    let audio = format!(
        r#"<p:audio {NAMESPACES} isNarration="1"><p:cMediaNode vol="{VOLUME}" showWhenStopped="0"><p:cTn id="{audio_id}" fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:endCondLst><p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cMediaNode></p:audio>"#
    );
    let audio: p::TLMediaNodeAudio = read_fragment(audio.as_bytes()).map_err(|e| e.0)?;
    children
        .choice
        .push(p::TimeNodeListChoiceChoice::Audio(Box::new(audio)));
    Ok(())
}

fn is_main(seq: &p::TLTimeNodeSequence) -> bool {
    seq.c_tn
        .as_deref()
        .is_some_and(|c| c.node_type == Some(p::TLTimeNodeType::MainSeq))
}

fn is_main_sequence(c: &p::TimeNodeListChoiceChoice) -> bool {
    matches!(c, p::TimeNodeListChoiceChoice::Seq(s) if is_main(s))
}

/// Whether a main-sequence child starts with the slide: a start condition `onBegin`.
fn is_step_zero(c: &p::TimeNodeListChoiceChoice) -> bool {
    let p::TimeNodeListChoiceChoice::Par(par) = c else {
        return false;
    };
    par.c_tn
        .as_deref()
        .and_then(|c| c.st_cond_lst.as_deref())
        .is_some_and(|l| {
            l.cond
                .iter()
                .any(|c| c.evt == Some(p::TLTriggerEvent::OnBegin))
        })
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

/// The `TIMING` tag value of clicks made at `clicks_ms` from the slide's start: each click's
/// seconds since the one before, the first since the slide's start.
fn timing_value(clicks_ms: &[u32]) -> String {
    let mut out = String::new();
    let mut last = 0u32;
    for &at in clicks_ms {
        let gap = at.saturating_sub(last);
        last = at;
        out.push('|');
        let whole = gap / 1000;
        let fraction = gap % 1000;
        if fraction == 0 {
            out.push_str(&whole.to_string());
        } else {
            let digits = format!("{fraction:03}");
            out.push_str(&format!("{whole}.{}", digits.trim_end_matches('0')));
        }
    }
    out
}

/// A JavaScript string literal.
fn js(s: &str) -> String {
    format!("{s:?}")
}

/// The patch that writes the prop `name` of `element` as `{value}`, over the one it has or
/// after its tag name.
fn set_prop(path: &str, element: &ElementRanges, name: &str, value: &str) -> Patch {
    match element.attribute(name) {
        Some(a) => Patch::new(path, a.range.clone(), format!("{name}={{{value}}}")),
        None => Patch::insert(path, element.name_range.end, format!(" {name}={{{value}}}")),
    }
}

/// The patches that write `advTm` on the slide's transition: on the `transition` prop, or on
/// both transitions of the alternate content a transition the writer keeps as read stands in
/// (a `p14:dur` of 2000 and a speed alone, PowerPoint's own form for a recorded slide). A
/// slide with no transition takes PowerPoint's recorded one: `p14:dur` 2000, slow.
fn set_advance(path: &str, text: &str, element: &ElementRanges, value: &str) -> Vec<Patch> {
    if element.attribute("transition").is_none() {
        let alternates: Vec<ElementRanges> = children(path, text, element)
            .into_iter()
            .filter(|c| c.name == "AlternateContent")
            .flat_map(|a| children(path, text, &a))
            .filter(|c| c.attribute("transition").is_some())
            .collect();
        if !alternates.is_empty() {
            return alternates
                .iter()
                .flat_map(|c| set_entry(path, text, c, "transition", &[], "advTm", Some(value), ""))
                .collect();
        }
    }
    set_entry(
        path,
        text,
        element,
        "transition",
        &[],
        "advTm",
        Some(value),
        "{ advTm: \"\", dur: \"2000\", spd: \"slow\" }",
    )
}

/// The child elements of `element`.
fn children(path: &str, text: &str, element: &ElementRanges) -> Vec<ElementRanges> {
    element
        .parts
        .iter()
        .filter_map(|part| {
            let ChildPart::Element(range) = part else {
                return None;
            };
            let (line, column) = position(text, range.start);
            let at = Source {
                file: path.to_string(),
                line,
                column,
                end_line: line,
                end_column: column,
            };
            element_at(path, text, &at).ok().flatten()
        })
        .collect()
}

/// The patch that takes the prop `name` off `element`, with the whitespace before it.
fn remove_prop(path: &str, text: &str, element: &ElementRanges, name: &str) -> Option<Patch> {
    let a = element.attribute(name)?;
    let start = text[..a.range.start].trim_end().len();
    Some(Patch::new(path, start..a.range.end, ""))
}

/// The patches that write the entry `key` of the object at `object` under the prop `prop`
/// as `value` (a TSX expression), or take it out (`None`). A prop the element lacks is
/// written as `fresh` with the entry's value put in its empty string.
#[allow(clippy::too_many_arguments)]
fn set_entry(
    path: &str,
    text: &str,
    element: &ElementRanges,
    prop: &str,
    object: &[&str],
    key: &str,
    value: Option<&str>,
    fresh: &str,
) -> Vec<Patch> {
    let mut at = vec![prop];
    at.extend_from_slice(object);
    let Some(Value::Object { range, entries }) = element.value_at(&at) else {
        return match value {
            Some(v) if object.is_empty() && element.attribute(prop).is_none() => {
                vec![set_prop(path, element, prop, &fresh.replacen("\"\"", v, 1))]
            }
            _ => Vec::new(),
        };
    };
    object_entry(path, text, range, entries, key, value)
}

/// The patches that write `key` in the object literal at `range` as `value`, or take it out.
fn object_entry(
    path: &str,
    text: &str,
    range: &Range<usize>,
    entries: &[(String, Value)],
    key: &str,
    value: Option<&str>,
) -> Vec<Patch> {
    let found = entries.iter().position(|(k, _)| k == key);
    match (found, value) {
        (Some(i), Some(v)) => vec![Patch::new(path, entries[i].1.range(), v)],
        (None, Some(v)) => {
            let body = &text[range.start + 1..range.end - 1];
            let entry = format!("{key}: {v}");
            if body.trim().is_empty() {
                vec![Patch::new(path, range.clone(), format!("{{ {entry} }}"))]
            } else {
                vec![Patch::insert(path, range.start + 1, format!(" {entry},"))]
            }
        }
        (Some(i), None) => {
            // From the entry's key to the start of the next entry's, or back to the end of
            // the one before for the last.
            let start = entry_start(text, range, &entries[i].1);
            let end = match entries.get(i + 1) {
                Some((_, next)) => entry_start(text, range, next),
                None => entries[i].1.range().end,
            };
            let start = if entries.get(i + 1).is_none() && i > 0 {
                entries[i - 1].1.range().end
            } else {
                start
            };
            if entries.len() == 1 {
                vec![Patch::new(path, range.clone(), "{}")]
            } else {
                vec![Patch::new(path, start..end, "")]
            }
        }
        (None, None) => Vec::new(),
    }
}

/// Where the entry whose value is `value` starts: its key, after the comma or brace before it.
fn entry_start(text: &str, object: &Range<usize>, value: &Value) -> usize {
    let before = &text[object.start..value.range().start];
    let at = before.rfind([',', '{']).map_or(0, |i| i + 1);
    let skipped = before[at..].len() - before[at..].trim_start().len();
    object.start + at + skipped
}

/// The patches that write the slide's `TIMING` tag (`cSld.custDataLst.tags.rId.TIMING`) as
/// `value`, or take it out with what holds only it.
fn set_timing_tag(
    path: &str,
    text: &str,
    element: &ElementRanges,
    value: Option<&str>,
) -> Vec<Patch> {
    let tags = element.value_at(&["cSld", "custDataLst", "tags", "rId"]);
    match (tags, value) {
        (Some(Value::Object { range, entries }), Some(v)) => {
            object_entry(path, text, range, entries, "TIMING", Some(&js(v)))
        }
        (Some(Value::Object { entries, .. }), None) => {
            let others = entries.iter().any(|(k, _)| k != "TIMING");
            if others {
                let Some(Value::Object { range, entries }) = tags else {
                    return Vec::new();
                };
                object_entry(path, text, range, entries, "TIMING", None)
            } else {
                match element.value_at(&["cSld"]) {
                    Some(Value::Object { range, entries }) => {
                        object_entry(path, text, range, entries, "custDataLst", None)
                    }
                    _ => Vec::new(),
                }
            }
        }
        (_, Some(v)) => {
            let tag = format!("{{ tags: {{ rId: {{ TIMING: {} }} }} }}", js(v));
            match element.value_at(&["cSld"]) {
                Some(Value::Object { range, entries }) => {
                    object_entry(path, text, range, entries, "custDataLst", Some(&tag))
                }
                _ => vec![set_prop(
                    path,
                    element,
                    "cSld",
                    &format!("{{ custDataLst: {tag} }}"),
                )],
            }
        }
        (_, None) => Vec::new(),
    }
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
        .map(|r| {
            let start = text[..r.start].rfind('\n').map_or(r.start, |n| n + 1);
            let start = if text[start..r.start].trim().is_empty() {
                start
            } else {
                r.start
            };
            let end = if text[r.end..].starts_with('\n') {
                r.end + 1
            } else {
                r.end
            };
            Patch::new(path, start..end, "")
        })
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

/// The narration's picture: a square in the slide's lower right corner whose audio file and
/// media both name the recording, drawn as the icon.
fn picture_xml(id: i64, slide_cx: i64, slide_cy: i64) -> String {
    let x = slide_cx - ICON_MARGIN - ICON_SIDE;
    let y = slide_cy - ICON_MARGIN - ICON_SIDE;
    format!(
        r#"<p:pic {NAMESPACES}><p:nvPicPr><p:cNvPr id="{id}" name="Audio {id}"><a:hlinkClick r:id="" action="ppaction://media"/></p:cNvPr><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr><a:audioFile r:link="rIdAudio"/><p:extLst><p:ext uri="{MEDIA_EXTENSION}"><p14:media r:embed="rIdMedia"/></p:ext></p:extLst></p:nvPr></p:nvPicPr><p:blipFill><a:blip r:embed="rIdIcon"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{ICON_SIDE}" cy="{ICON_SIDE}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#
    )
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
