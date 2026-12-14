//! A slide's recorded narration in the form PowerPoint for Mac saves one (`docs/design/playback.md`
//! 「PowerPoint 녹음의 저장 형태」): the picture that carries the recording, a step-0 effect that
//! plays it from the start and the narration audio node under the timing root. The deck
//! assembly lowers a `Narration` into it, and the narration edit of an imported slide writes it
//! into the slide's literal form.

use std::collections::{BTreeSet, VecDeque};

use typecore_model::ids::{UNSIGNED_INT_MAX, next_free};
use typecore_model::relationship::Relationship;
use typecore_ooxml::{Opaque, read_fragment, write_fragment};
use typeslides_model::deck::INK_ACTION_RELATIONSHIP;
use typeslides_model::schema::p;

/// The picture a narration is drawn as in the editing view.
pub const ICON: &str = "media/narration/icon.png";

/// The side of the narration's picture and its margin from the slide's right and bottom
/// edges, in EMU, as PowerPoint 16.114 places it (812800 and 215900: 64 pt and 17 pt).
pub const ICON_SIDE: i64 = 812_800;
pub const ICON_MARGIN: i64 = 215_900;

/// The extension that carries a picture's media (`p14:media`, [MS-PPTX] 2.3.1.20).
pub const MEDIA_EXTENSION: &str = "{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}";

/// The volume PowerPoint records a narration at.
pub const VOLUME: i64 = 80_000;

/// The shape the slide's narration audio node plays: the first `p:audio` with
/// `isNarration` under the timing root.
pub fn narration_target(timing: &p::SlideTiming) -> Option<String> {
    root_children(timing)?.iter().find_map(|c| match c {
        p::TimeNodeListChoiceChoice::Audio(a) if a.is_narration == Some(true) => media_spid(a),
        _ => None,
    })
}

pub fn media_spid(a: &p::TLMediaNodeAudio) -> Option<String> {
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

pub fn root_ctn(timing: &p::SlideTiming) -> Option<&p::TLCommonTimeNodeData> {
    match timing.tn_lst.as_deref()?.choice.first()? {
        p::TimeNodeListChoiceChoice::Par(root) => root.c_tn.as_deref(),
        _ => None,
    }
}

pub fn root_children(timing: &p::SlideTiming) -> Option<&[p::TimeNodeListChoiceChoice]> {
    Some(&root_ctn(timing)?.child_tn_lst.as_deref()?.choice[..])
}

pub fn root_ctn_mut(timing: &mut p::SlideTiming) -> Option<&mut p::TLCommonTimeNodeData> {
    match timing.tn_lst.as_deref_mut()?.choice.first_mut()? {
        p::TimeNodeListChoiceChoice::Par(root) => root.c_tn.as_deref_mut(),
        _ => None,
    }
}

/// `timing` without the narration of the shape `spid`: its audio node and every effect
/// whose behaviours all target it, and the step-0 groups and steps left empty.
pub fn remove_narration(timing: &mut p::SlideTiming, spid: &str) {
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
pub fn is_empty(timing: &p::SlideTiming) -> bool {
    root_ctn(timing).is_none_or(|r| {
        r.child_tn_lst
            .as_deref()
            .is_none_or(|l| l.choice.is_empty())
    })
}

/// Takes out of `ctn`'s children each node that only plays `spid`, then each `p:par` left
/// with no children.
pub fn prune(ctn: &mut p::TLCommonTimeNodeData, spid: &str) {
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

pub fn cmd_target(cmd: &p::TLCommandBehavior) -> Option<String> {
    match cmd.c_bhvr.as_deref()?.tgt_el.as_deref()?.choice.as_ref()? {
        p::TLTimeTargetElementChoiceChoice::SpTgt(sp) => sp.spid.clone(),
        _ => None,
    }
}

pub const NAMESPACES: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main""#;

/// `count` time node identifiers under `timing` does not hold, in order.
pub fn free_node_ids(timing: &p::SlideTiming, count: usize) -> Result<VecDeque<u64>, String> {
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

/// `timing` with the narration of the shape `spid` added, played at `volume` (100000 is the
/// file's own) and muted where `muted`: a `playFrom(0.0)` effect after the
/// previous one in step 0 of the main sequence, which it makes when the slide has none, and
/// the narration audio node under the root. The play command lasts `length`, the recording's
/// length as an `ST_UniversalTimeOffset`, or 1 ms where it is not known, as PowerPoint for Mac's
/// recording writes it.
pub fn add_narration(
    timing: &mut p::SlideTiming,
    spid: &str,
    volume: i64,
    muted: bool,
    length: Option<&str>,
) -> Result<(), String> {
    // The identifiers the nodes written below take: a root, a sequence, a group, an effect, a
    // command, a step and the audio.
    let mut free = free_node_ids(timing, 7)?;
    let mut id = || free.pop_front().unwrap_or_default();
    let length = length.unwrap_or("1");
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
        r#"<p:par {NAMESPACES}><p:cTn id="{group}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{effect}" presetID="1" presetClass="mediacall" presetSubtype="0" fill="hold" nodeType="afterEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:cmd type="call" cmd="playFrom(0.0)"><p:cBhvr><p:cTn id="{command}" dur="{length}" fill="hold"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:cmd></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"#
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
    let mute = if muted { r#" mute="1""# } else { "" };
    let audio = format!(
        r#"<p:audio {NAMESPACES} isNarration="1"><p:cMediaNode vol="{volume}"{mute} showWhenStopped="0"><p:cTn id="{audio_id}" fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:endCondLst><p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cMediaNode></p:audio>"#
    );
    let audio: p::TLMediaNodeAudio = read_fragment(audio.as_bytes()).map_err(|e| e.0)?;
    children
        .choice
        .push(p::TimeNodeListChoiceChoice::Audio(Box::new(audio)));
    Ok(())
}

/// `timing`, which holds the slide's narration ([`add_narration`]), with the entrance PowerPoint
/// 16.114 writes for a recording's strokes: in the step that starts with the slide, a group that
/// shows the content part `spid` and plays it from its start (`presetID` 59, measured on a saved
/// recording; playback.md 「녹음한 잉크」).
///
/// # Errors
///
/// Why the nodes could not be written: no step that starts with the slide, or no identifiers
/// left.
pub fn add_recorded_ink(timing: &mut p::SlideTiming, spid: &str) -> Result<(), String> {
    let mut free = free_node_ids(timing, 4)?;
    let mut id = || free.pop_front().unwrap_or_default();
    let (group, effect, set, command) = (id(), id(), id(), id());
    let group = format!(
        r#"<p:par {NAMESPACES}><p:cTn id="{group}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{effect}" presetID="59" presetClass="entr" presetSubtype="0" fill="hold" nodeType="withEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="{set}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set><p:cmd type="call" cmd="playFrom(0.0)"><p:cBhvr><p:cTn id="{command}" dur="1" fill="hold"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:cmd></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"#
    );
    let group: p::TLTimeNodeParallel = read_fragment(group.as_bytes()).map_err(|e| e.0)?;
    let root = root_ctn_mut(timing).ok_or("no timing root")?;
    let main = root
        .child_tn_lst
        .as_deref_mut()
        .and_then(|l| {
            l.choice.iter_mut().find_map(|c| match c {
                p::TimeNodeListChoiceChoice::Seq(s) if is_main(s) => s.c_tn.as_deref_mut(),
                _ => None,
            })
        })
        .ok_or("no main sequence")?;
    let steps = main.child_tn_lst.as_deref_mut().ok_or("no step")?;
    let Some(p::TimeNodeListChoiceChoice::Par(step)) =
        steps.choice.first_mut().filter(|c| is_step_zero(c))
    else {
        return Err("no step that starts with the slide".to_string());
    };
    step.c_tn
        .as_deref_mut()
        .ok_or("no step")?
        .child_tn_lst
        .get_or_insert_with(Box::default)
        .choice
        .push(p::TimeNodeListChoiceChoice::Par(Box::new(group)));
    Ok(())
}

/// The content part of a recording's strokes in the form PowerPoint 16.114 saves one, inside a
/// shape tree: the branch requiring `p14` and `iact`, the part named 「Ink」, related to the ink
/// action file `rIdInk` and placed at `frame` (x, y, cx, cy in EMU); [`mark_narration`] marks
/// it as narration on the slide's model. No fallback is written, as for a show's kept ink
/// (viewer.md 「잉크 저장」).
#[must_use]
pub fn recorded_ink_xml(frame: (i64, i64, i64, i64)) -> String {
    let (x, y, cx, cy) = frame;
    format!(
        r#"<p:spTree {NAMESPACES}><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:iact="{INK_ACTION_NAMESPACE}" Requires="p14 iact"><p:contentPart p14:bwMode="auto" r:id="rIdInk"><p14:nvContentPartPr><p14:cNvPr name="Ink"/><p14:cNvContentPartPr/><p14:nvPr/></p14:nvContentPartPr><p14:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></p14:xfrm></p:contentPart></mc:Choice><mc:Fallback/></mc:AlternateContent></p:spTree>"#
    )
}

/// Marks every content part of `slide`'s shape tree related to an ink action file as narration
/// (`p15:isNarration` in its non-visual extension list), as PowerPoint 16.114 saves a recording's
/// strokes; a part marked already is left as it is.
pub fn mark_narration(slide: &mut p::Slide, rels: &[Relationship]) {
    let Some(tree) = slide
        .c_sld
        .as_deref_mut()
        .and_then(|c| c.sp_tree.as_deref_mut())
    else {
        return;
    };
    for child in &mut tree.choice {
        let p::GroupShapeChoiceChoice::ContentPart(part) = child else {
            continue;
        };
        let recorded = part
            .r_id
            .as_deref()
            .and_then(|id| rels.iter().find(|r| r.id == id))
            .is_some_and(|r| r.kind == INK_ACTION_RELATIONSHIP);
        let Some(nv) = part
            .nv_content_part_pr
            .as_deref_mut()
            .and_then(|nv| nv.nv_pr.as_deref_mut())
            .filter(|_| recorded)
        else {
            continue;
        };
        let list = nv.ext_lst.get_or_insert_with(Box::default);
        if list
            .ext
            .iter()
            .any(|e| e.uri.as_deref() == Some(NARRATION_MARK_EXTENSION))
        {
            continue;
        }
        let mut ext = p::ApplicationNonVisualDrawingPropsExtension {
            uri: Some(NARRATION_MARK_EXTENSION.to_string()),
            ..Default::default()
        };
        ext.unknown.children.push((
            0,
            Opaque {
                xml: r#"<p15:isNarration xmlns:p15="http://schemas.microsoft.com/office/powerpoint/2012/main" val="1"/>"#.to_string(),
            },
        ));
        list.ext.push(ext);
    }
}

/// The namespace a recording's strokes require (`iact`).
pub const INK_ACTION_NAMESPACE: &str =
    "http://schemas.microsoft.com/office/powerpoint/2014/inkAction";

/// The non-visual extension that marks a shape as narration (`p15:isNarration`, [MS-PPTX]
/// 2.4.1.2).
pub const NARRATION_MARK_EXTENSION: &str = "{42D2F446-02D8-4167-A562-619A0277C38B}";

pub fn is_main(seq: &p::TLTimeNodeSequence) -> bool {
    seq.c_tn
        .as_deref()
        .is_some_and(|c| c.node_type == Some(p::TLTimeNodeType::MainSeq))
}

pub fn is_main_sequence(c: &p::TimeNodeListChoiceChoice) -> bool {
    matches!(c, p::TimeNodeListChoiceChoice::Seq(s) if is_main(s))
}

/// Whether a main-sequence child starts with the slide: a start condition `onBegin`.
pub fn is_step_zero(c: &p::TimeNodeListChoiceChoice) -> bool {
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

/// The time a narration leaves unplayed at its recording's start and end, each an
/// `ST_UniversalTimeOffset` (`p14:trim`, [MS-PPTX] 2.3.3.18).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trim {
    pub start: Option<String>,
    pub end: Option<String>,
}

/// The narration's picture: a square in the slide's lower right corner whose audio file and
/// media both name the recording (`rIdAudio`, `rIdMedia`), drawn as the icon (`rIdIcon`), the
/// media trimmed by `trim`. With `id` it is numbered and named 「Audio」 and that number;
/// without, the deck numbers it.
pub fn picture_xml(id: Option<i64>, slide_cx: i64, slide_cy: i64, trim: Option<&Trim>) -> String {
    let x = slide_cx - ICON_MARGIN - ICON_SIDE;
    let y = slide_cy - ICON_MARGIN - ICON_SIDE;
    let media = match trim {
        Some(t) if t.start.is_some() || t.end.is_some() => {
            let attr = |name: &str, v: &Option<String>| {
                v.as_ref()
                    .map(|v| format!(r#" {name}="{}""#, xml_escaped(v)))
                    .unwrap_or_default()
            };
            format!(
                r#"<p14:media r:embed="rIdMedia"><p14:trim{}{}/></p14:media>"#,
                attr("st", &t.start),
                attr("end", &t.end)
            )
        }
        _ => r#"<p14:media r:embed="rIdMedia"/>"#.to_string(),
    };
    let numbered = match id {
        Some(id) => format!(r#"id="{id}" name="Audio {id}""#),
        None => r#"name="Audio""#.to_string(),
    };
    format!(
        r#"<p:pic {NAMESPACES}><p:nvPicPr><p:cNvPr {numbered}><a:hlinkClick r:id="" action="ppaction://media"/></p:cNvPr><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr><a:audioFile r:link="rIdAudio"/><p:extLst><p:ext uri="{MEDIA_EXTENSION}">{media}</p:ext></p:extLst></p:nvPr></p:nvPicPr><p:blipFill><a:blip r:embed="rIdIcon"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{ICON_SIDE}" cy="{ICON_SIDE}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#
    )
}

/// `s` with the characters an XML attribute cannot hold as written escaped.
fn xml_escaped(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}
