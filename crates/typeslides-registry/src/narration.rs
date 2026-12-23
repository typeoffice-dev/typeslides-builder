//! A slide's recorded narration in the form PowerPoint for Mac saves one (`docs/design/playback.md`
//! 「PowerPoint 녹음의 저장 형태」): the picture that carries the recording, a step-0 effect that
//! plays it from the start and the narration audio node under the timing root. The deck
//! assembly lowers a `Narration` into it, and the narration edit of an imported slide writes it
//! into the slide's literal form.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::Range;

use typecore_model::ids::UNSIGNED_INT_MAX;
use typecore_model::relationship::Relationship;
use typecore_ooxml::{Opaque, read_fragment, write_fragment};
use typecore_registry::keys::is_shape_number;
use typecore_registry::node::{Child, Node, Prop};
use typeslides_model::deck::INK_ACTION_RELATIONSHIP;
use typeslides_model::schema::p;

use crate::Registry;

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
    drop_emptied(root);
}

/// Takes out of the timing root a main sequence left with no step, and the root's list of
/// children when it is left with none.
fn drop_emptied(root: &mut p::TLCommonTimeNodeData) {
    let Some(list) = root.child_tn_lst.as_deref_mut() else {
        return;
    };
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
    behaviour_target(cmd.c_bhvr.as_deref()?)
}

/// The shape a behaviour acts on.
fn behaviour_target(behaviour: &p::TLCommonBehaviorData) -> Option<String> {
    match behaviour.tgt_el.as_deref()?.choice.as_ref()? {
        p::TLTimeTargetElementChoiceChoice::SpTgt(sp) => sp.spid.clone(),
        _ => None,
    }
}

/// The command that plays the shape `spid`, among the time nodes under `node`.
pub(crate) fn playing<'t>(
    node: &'t p::TLCommonTimeNodeData,
    spid: &str,
) -> Option<&'t p::TLCommandBehavior> {
    node.child_tn_lst
        .as_deref()?
        .choice
        .iter()
        .find_map(|c| match c {
            p::TimeNodeListChoiceChoice::Cmd(cmd) => {
                (cmd_target(cmd).as_deref() == Some(spid)).then_some(&**cmd)
            }
            p::TimeNodeListChoiceChoice::Par(par) => playing(par.c_tn.as_deref()?, spid),
            p::TimeNodeListChoiceChoice::Seq(seq) => playing(seq.c_tn.as_deref()?, spid),
            _ => None,
        })
}

pub const NAMESPACES: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main""#;

/// Where the elements `tag` of `xml` state `attribute`: the range of each value, in the order the
/// elements stand.
fn stated(xml: &str, tag: &str, attribute: &str) -> Vec<Range<usize>> {
    let open = format!("<{tag} ");
    let named = format!(" {attribute}=\"");
    xml.match_indices(&open)
        .filter_map(|(at, _)| {
            let close = xml[at..].find('>').map_or(xml.len(), |e| at + e);
            let start = at + xml[at..close].find(&named)? + named.len();
            let end = start + xml[start..close].find('"')?;
            Some(start..end)
        })
        .collect()
}

/// The numbers the time nodes of `timing` state.
pub fn node_ids(timing: &p::SlideTiming) -> BTreeSet<u64> {
    let xml = write_fragment(timing, "p:timing");
    stated(&xml, "p:cTn", "id")
        .into_iter()
        .filter_map(|id| xml[id].parse().ok())
        .collect()
}

/// The first `count` time node numbers `timing` does not hold, in order.
pub fn free_node_ids(timing: &p::SlideTiming, count: usize) -> Result<VecDeque<u64>, String> {
    let used = node_ids(timing);
    let free: VecDeque<u64> = (1..=UNSIGNED_INT_MAX)
        .filter(|id| !used.contains(id))
        .take(count)
        .collect();
    if free.len() < count {
        return Err(String::from("the timing holds every time node number"));
    }
    Ok(free)
}

/// `timing` with its time nodes numbered from 1 in the order they stand, and each condition that
/// waits for a node (`p:tn`) naming it by its new number, as PowerPoint numbers every timing it
/// saves. The nodes `kept` numbers keep them and the others take the ones it leaves free: nodes
/// taken out of a timing PowerPoint numbered and put back have the numbers they had. A timing in
/// which two nodes state one number is left as it is: which of them a condition names is not
/// known.
pub fn numbered_in_order(
    timing: &p::SlideTiming,
    kept: &BTreeSet<u64>,
) -> Result<p::SlideTiming, String> {
    let xml = write_fragment(timing, "p:timing");
    let nodes = stated(&xml, "p:cTn", "id");
    let stated_once: BTreeSet<&str> = nodes.iter().map(|at| &xml[at.clone()]).collect();
    if stated_once.len() != nodes.len() {
        return Ok(timing.clone());
    }
    let mut free = (1..=UNSIGNED_INT_MAX).filter(|number| !kept.contains(number));
    let numbers: BTreeMap<&str, u64> = nodes
        .iter()
        .map(|at| &xml[at.clone()])
        .filter(|number| !number.parse().is_ok_and(|n| kept.contains(&n)))
        .zip(&mut free)
        .collect();
    let mut places: Vec<Range<usize>> = nodes;
    places.extend(stated(&xml, "p:tn", "val"));
    places.sort_by_key(|at| at.start);
    let mut out = String::with_capacity(xml.len());
    let mut from = 0;
    for at in places {
        // A condition that waits for a node the timing does not hold keeps what it names.
        if let Some(number) = numbers.get(&xml[at.clone()]) {
            out.push_str(&xml[from..at.start]);
            out.push_str(&number.to_string());
            from = at.end;
        }
    }
    out.push_str(&xml[from..]);
    read_fragment(out.as_bytes()).map_err(|e| e.0)
}

/// Numbers that stand for the shapes a timing names by key while the timing is read on its own:
/// the writer resolves a key among the shapes of the part it writes, and a timing alone has none.
#[derive(Debug, Default)]
pub(crate) struct StandIns {
    /// The key each number stands for.
    keys: BTreeMap<String, String>,
    /// The shape numbers the timing states, which stand for themselves.
    stated: BTreeSet<String>,
}

impl StandIns {
    /// `node`, a slide's timing, with each shape it names by key named by a number, and the
    /// numbers.
    pub(crate) fn numbering(node: &Node) -> (Node, StandIns) {
        let mut out = node.clone();
        let mut stand_ins = StandIns::default();
        each_shape(&mut out, &mut |shape| {
            if is_shape_number(shape) {
                stand_ins.stated.insert(shape.clone());
            }
        });
        each_shape(&mut out, &mut |shape| {
            if !is_shape_number(shape) {
                *shape = stand_ins.number(shape);
            }
        });
        (out, stand_ins)
    }

    /// The number that stands for the shape of `key`.
    pub(crate) fn number(&mut self, key: &str) -> String {
        if let Some((number, _)) = self.keys.iter().find(|(_, k)| *k == key) {
            return number.clone();
        }
        // From the last number a shape can have down, past those the timing states: a slide's
        // shapes are numbered from the first.
        let taken = |n: &String| self.keys.contains_key(n) || self.stated.contains(n);
        let number = (1..=UNSIGNED_INT_MAX)
            .rev()
            .map(|n| n.to_string())
            .find(|n| !taken(n))
            .unwrap_or_default();
        self.keys.insert(number.clone(), key.to_string());
        number
    }

    /// The key `number` stands for; `None` for a number the timing states itself.
    pub(crate) fn key(&self, number: &str) -> Option<&str> {
        self.keys.get(number).map(String::as_str)
    }

    /// Names each shape of `node` a number stands for by its key again.
    pub(crate) fn name(&self, node: &mut Node) {
        each_shape(node, &mut |shape| {
            if let Some(key) = self.keys.get(shape) {
                shape.clone_from(key);
            }
        });
    }
}

/// Calls `each` with every shape `node` and what it holds name (`spid`).
fn each_shape(node: &mut Node, each: &mut dyn FnMut(&mut String)) {
    for value in node.props.values_mut() {
        each_shape_in(value, each);
    }
    for child in &mut node.children {
        if let Child::Node(n) = child {
            each_shape(n, each);
        }
    }
}

fn each_shape_in(value: &mut Prop, each: &mut dyn FnMut(&mut String)) {
    match value {
        Prop::Object(entries) => {
            for (name, v) in entries.iter_mut() {
                match v {
                    Prop::String(shape) if name == "spid" => each(shape),
                    other => each_shape_in(other, each),
                }
            }
        }
        Prop::List(items) => items.iter_mut().for_each(|v| each_shape_in(v, each)),
        _ => {}
    }
}

/// `timing` with the narration of the shape `spid` added, played at `volume` (100000 is the
/// file's own) and muted where `muted`: a `playFrom(0.0)` effect after the
/// previous one in step 0 of the main sequence, which it makes when the slide has none, and
/// the narration audio node under the root. The play command lasts `length`, the recording's
/// length as an `ST_UniversalTimeOffset`, or 1 ms where it is not known, as PowerPoint for Mac's
/// recording writes it. The nodes it writes take numbers `timing` leaves free.
pub fn add_narration(
    timing: &mut p::SlideTiming,
    spid: &str,
    volume: i64,
    muted: bool,
    length: Option<&str>,
) -> Result<(), String> {
    // The identifiers the nodes written below take: a root, a sequence, a step, a group, an
    // effect, a command and the audio.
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
    let root = root_ctn_mut(timing).ok_or("no timing root")?;
    let main = root
        .child_tn_lst
        .as_deref_mut()
        .and_then(main_sequence_mut)
        .ok_or("no main sequence")?;
    let main_id = main.id.unwrap_or(0);
    let steps = main.child_tn_lst.get_or_insert_with(Box::default);
    if !steps.choice.first().is_some_and(is_step_zero) {
        let step = format!(
            r#"<p:par {NAMESPACES}><p:cTn id="{}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/><p:cond evt="onBegin" delay="0"><p:tn val="{main_id}"/></p:cond></p:stCondLst><p:childTnLst/></p:cTn></p:par>"#,
            id()
        );
        let step: p::TLTimeNodeParallel = read_fragment(step.as_bytes()).map_err(|e| e.0)?;
        steps
            .choice
            .insert(0, p::TimeNodeListChoiceChoice::Par(Box::new(step)));
    }
    let (group, effect, command, audio) = (id(), id(), id(), id());
    let played = format!(
        r#"<p:par {NAMESPACES}><p:cTn id="{group}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{effect}" presetID="1" presetClass="mediacall" presetSubtype="0" fill="hold" nodeType="afterEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:cmd type="call" cmd="playFrom(0.0)"><p:cBhvr><p:cTn id="{command}" dur="{length}" fill="hold"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:cmd></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"#
    );
    let played: p::TLTimeNodeParallel = read_fragment(played.as_bytes()).map_err(|e| e.0)?;
    let Some(p::TimeNodeListChoiceChoice::Par(step)) = steps.choice.first_mut() else {
        return Err("no step that starts with the slide".to_string());
    };
    step.c_tn
        .as_deref_mut()
        .ok_or("no step")?
        .child_tn_lst
        .get_or_insert_with(Box::default)
        .choice
        .insert(0, p::TimeNodeListChoiceChoice::Par(Box::new(played)));
    let mute = if muted { r#" mute="1""# } else { "" };
    let audio = format!(
        r#"<p:audio {NAMESPACES} isNarration="1"><p:cMediaNode vol="{volume}"{mute} showWhenStopped="0"><p:cTn id="{audio}" fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:endCondLst><p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cMediaNode></p:audio>"#
    );
    let audio: p::TLMediaNodeAudio = read_fragment(audio.as_bytes()).map_err(|e| e.0)?;
    root.child_tn_lst
        .get_or_insert_with(Box::default)
        .choice
        .push(p::TimeNodeListChoiceChoice::Audio(Box::new(audio)));
    Ok(())
}

/// The main sequence's time node among the timing root's children `list`.
fn main_sequence_mut(list: &mut p::TimeNodeList) -> Option<&mut p::TLCommonTimeNodeData> {
    list.choice.iter_mut().find_map(|c| match c {
        p::TimeNodeListChoiceChoice::Seq(s) if is_main(s) => s.c_tn.as_deref_mut(),
        _ => None,
    })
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
        .and_then(main_sequence_mut)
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

/// `timing` without the entrance of a recording's strokes ([`add_recorded_ink`]): each group of
/// the step that starts with the slide that only shows and plays the content part `spid`, and the
/// step and the sequence that leaves empty. Returns whether it held one.
pub fn remove_recorded_ink(timing: &mut p::SlideTiming, spid: &str) -> bool {
    let Some(root) = root_ctn_mut(timing) else {
        return false;
    };
    let Some(steps) = root
        .child_tn_lst
        .as_deref_mut()
        .and_then(main_sequence_mut)
        .and_then(|main| main.child_tn_lst.as_deref_mut())
    else {
        return false;
    };
    let Some(groups) = steps
        .choice
        .first_mut()
        .filter(|step| is_step_zero(step))
        .and_then(|step| match step {
            p::TimeNodeListChoiceChoice::Par(step) => {
                step.c_tn.as_deref_mut()?.child_tn_lst.as_deref_mut()
            }
            _ => None,
        })
    else {
        return false;
    };
    let held = groups.choice.len();
    groups.choice.retain(|group| !only_plays(group, spid));
    let removed = groups.choice.len() < held;
    if removed && groups.choice.is_empty() {
        steps.choice.remove(0);
        drop_emptied(root);
    }
    removed
}

/// Whether `node` does nothing but show and play the shape `spid`.
fn only_plays(node: &p::TimeNodeListChoiceChoice, spid: &str) -> bool {
    match node {
        p::TimeNodeListChoiceChoice::Par(par) => par
            .c_tn
            .as_deref()
            .and_then(|c| c.child_tn_lst.as_deref())
            .is_some_and(|l| !l.choice.is_empty() && l.choice.iter().all(|c| only_plays(c, spid))),
        p::TimeNodeListChoiceChoice::Cmd(cmd) => cmd_target(cmd).as_deref() == Some(spid),
        p::TimeNodeListChoiceChoice::Set(set) => {
            set.c_bhvr.as_deref().and_then(behaviour_target).as_deref() == Some(spid)
        }
        _ => false,
    }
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

/// Where a narration's picture stands on a slide of `slide_cx` by `slide_cy` that does not say:
/// a square in its lower right corner (x, y, cx, cy in EMU).
#[must_use]
pub fn picture_place(slide_cx: i64, slide_cy: i64) -> (i64, i64, i64, i64) {
    (
        slide_cx - ICON_MARGIN - ICON_SIDE,
        slide_cy - ICON_MARGIN - ICON_SIDE,
        ICON_SIDE,
        ICON_SIDE,
    )
}

/// What a narration's picture is named when it does not say.
pub const PICTURE_NAME: &str = "Audio";

/// The narration's picture: `name` at `frame` (x, y, cx, cy in EMU), whose audio file and media
/// both name the recording (`rIdAudio`, `rIdMedia`), drawn as the icon (`rIdIcon`), the media
/// trimmed by `trim`. The deck numbers it.
fn picture_xml(name: &str, frame: (i64, i64, i64, i64), trim: Option<&Trim>) -> String {
    let (x, y, cx, cy) = frame;
    let name = xml_escaped(name);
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
    format!(
        r#"<p:pic {NAMESPACES}><p:nvPicPr><p:cNvPr name="{name}"><a:hlinkClick r:id="" action="ppaction://media"/></p:cNvPr><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr><a:audioFile r:link="rIdAudio"/><p:extLst><p:ext uri="{MEDIA_EXTENSION}">{media}</p:ext></p:extLst></p:nvPr></p:nvPicPr><p:blipFill><a:blip r:embed="rIdIcon"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#
    )
}

/// What a narration's call says of its picture.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pictured<'c> {
    /// The recording in the deck's files.
    pub(crate) src: &'c str,
    /// The picture the editing view shows, in the deck's files.
    pub(crate) icon: &'c str,
    pub(crate) name: &'c str,
    /// Its box: x, y, width and height in EMU.
    pub(crate) frame: (i64, i64, i64, i64),
    pub(crate) trim: Option<&'c Trim>,
}

impl Pictured<'_> {
    /// The picture as the element the slide's shape tree holds.
    pub(crate) fn node(&self, registry: &Registry) -> Result<Node, String> {
        let targets = BTreeMap::from([
            ("rIdAudio".to_string(), Prop::String(self.src.to_string())),
            ("rIdMedia".to_string(), Prop::String(self.src.to_string())),
            ("rIdIcon".to_string(), Prop::String(self.icon.to_string())),
        ]);
        let xml = picture_xml(self.name, self.frame, self.trim);
        registry
            .node_from_xml("p:CT_Picture", &xml, &targets)
            .map(|(picture, _)| picture)
    }
}

/// `s` with the characters an XML attribute cannot hold as written escaped.
fn xml_escaped(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slide's timing with the narration of shape 4, its strokes in shape 5 and a click effect of
    /// shape 2, its nodes numbered in the order they stand.
    fn narrated() -> p::SlideTiming {
        let at_once = r#"<p:stCondLst><p:cond delay="0"/></p:stCondLst>"#;
        let shape = |number: u32| format!(r#"<p:tgtEl><p:spTgt spid="{number}"/></p:tgtEl>"#);
        let play = |id: u32, number: u32| {
            format!(
                r#"<p:cmd type="call" cmd="playFrom(0.0)"><p:cBhvr><p:cTn id="{id}" dur="1" fill="hold"/>{}</p:cBhvr></p:cmd>"#,
                shape(number)
            )
        };
        let show = |id: u32, number: u32| {
            format!(
                r#"<p:set><p:cBhvr><p:cTn id="{id}" dur="1" fill="hold">{at_once}</p:cTn>{}<p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set>"#,
                shape(number)
            )
        };
        let group = |id: u32, effect: &str, plays: &str| {
            format!(
                r#"<p:par><p:cTn id="{id}" fill="hold">{at_once}<p:childTnLst><p:par><p:cTn id="{}" {effect}>{at_once}<p:childTnLst>{plays}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"#,
                id + 1
            )
        };
        let sound = group(
            4,
            r#"presetID="1" presetClass="mediacall" presetSubtype="0" fill="hold" nodeType="afterEffect""#,
            &play(6, 4),
        );
        let strokes = group(
            7,
            r#"presetID="59" presetClass="entr" presetSubtype="0" fill="hold" nodeType="withEffect""#,
            &format!("{}{}", show(9, 5), play(10, 5)),
        );
        let click = group(
            12,
            r#"presetID="1" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect""#,
            &show(14, 2),
        );
        let xml = format!(
            r#"<p:timing {NAMESPACES}><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst><p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/><p:cond evt="onBegin" delay="0"><p:tn val="2"/></p:cond></p:stCondLst><p:childTnLst>{sound}{strokes}</p:childTnLst></p:cTn></p:par><p:par><p:cTn id="11" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst>{click}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq><p:audio isNarration="1"><p:cMediaNode vol="80000" showWhenStopped="0"><p:cTn id="15" fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:endCondLst><p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst></p:cTn>{}</p:cMediaNode></p:audio></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#,
            shape(4)
        );
        read_fragment(xml.as_bytes()).unwrap()
    }

    #[test]
    fn a_narration_put_back_takes_the_numbers_it_had() {
        let whole = narrated();
        let mut timing = whole.clone();
        assert!(remove_recorded_ink(&mut timing, "5"));
        remove_narration(&mut timing, "4");
        assert_eq!(narration_target(&timing), None);
        let kept = node_ids(&timing);
        add_narration(&mut timing, "4", VOLUME, false, None).unwrap();
        add_recorded_ink(&mut timing, "5").unwrap();
        let timing = numbered_in_order(&timing, &kept).unwrap();
        assert_eq!(
            write_fragment(&timing, "p:timing"),
            write_fragment(&whole, "p:timing")
        );
    }

    #[test]
    fn nodes_numbered_in_order_take_the_conditions_that_name_them_along() {
        let xml = write_fragment(&narrated(), "p:timing");
        // With the space before it, so that the shape an effect names (`spid`) stays.
        let shuffled = xml
            .replace(r#" id="2""#, r#" id="40""#)
            .replace(r#"<p:tn val="2"/>"#, r#"<p:tn val="40"/>"#)
            .replace(r#" id="7""#, r#" id="2""#);
        assert_ne!(shuffled, xml);
        let timing: p::SlideTiming = read_fragment(shuffled.as_bytes()).unwrap();
        let numbered = numbered_in_order(&timing, &BTreeSet::new()).unwrap();
        assert_eq!(write_fragment(&numbered, "p:timing"), xml);
    }
}
