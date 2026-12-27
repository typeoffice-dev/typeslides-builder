//! A slide's animation effects as the Animation Pane lists them (`docs/design/viewer.md`
//! 「애니메이션 표시」): one row per effect of the main sequence, in sequence order, with the
//! click step it belongs to, how it starts, its class and the shape it targets. The effects a
//! [`Trigger`] starts are rows of their own ([`triggered_rows`]), and the effects on the
//! parts of one shape's text say which part each plays on. [`main_steps`] and [`trigger_steps`]
//! answer the same rows by the click step and the start group they stand in.
//!
//! The rows are read from the slide's `p:timing` itself, never from a copy, so a reader that
//! edits the tree reads its own change the next time it asks. The cost of a read is the size of
//! the one slide's timing tree.

use crate::schema::p;

/// How an effect starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectStart {
    /// On its own click (`clickEffect`).
    Click,
    /// With the effect before it (`withEffect`).
    With,
    /// After the effect before it (`afterEffect`).
    After,
}

/// What an effect does to its shape (`presetClass`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectClass {
    Entrance,
    Emphasis,
    Exit,
    MotionPath,
    /// An action on media (`mediacall`) or an OLE verb (`verb`).
    Media,
    /// An effect stating no class.
    Other,
}

impl EffectClass {
    /// The class PowerPoint's `presetClass` calls `name` (`entr`).
    #[must_use]
    pub fn named(name: &str) -> Self {
        Self::of(p::TLTimeNodePresetClassType::from_token(name).as_ref())
    }

    fn of(class: Option<&p::TLTimeNodePresetClassType>) -> Self {
        use p::TLTimeNodePresetClassType as C;
        match class {
            Some(C::Entr) => EffectClass::Entrance,
            Some(C::Emph) => EffectClass::Emphasis,
            Some(C::Exit) => EffectClass::Exit,
            Some(C::Path) => EffectClass::MotionPath,
            Some(C::Verb | C::Mediacall) => EffectClass::Media,
            _ => EffectClass::Other,
        }
    }
}

/// The part of a shape's text an effect plays on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextPart {
    /// The shape's own fill and line, without its text (`p:bg`).
    Background,
    /// The paragraphs from the first to the last, counted from 0 (`p:pRg`).
    Paragraphs(i64, i64),
}

/// What starts a sequence of effects that is not the slide's own.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trigger {
    /// A click on the shape with this `p:cNvPr` id (`p:spTgt@spid`).
    Click(String),
    /// The media of the shape `spid` reaching its bookmark `name` (`p14:bmkTgt`).
    Bookmark { spid: String, name: String },
}

impl Trigger {
    /// The `p:cNvPr` id of the shape that is clicked or whose media plays.
    #[must_use]
    pub fn spid(&self) -> &str {
        match self {
            Trigger::Click(spid) | Trigger::Bookmark { spid, .. } => spid,
        }
    }
}

/// One effect of a sequence of the slide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectRow {
    /// The `p:cNvPr` id of the shape the effect targets (`p:spTgt@spid`).
    pub spid: String,
    /// The part of the shape's text it plays on, none for one that plays on the shape as one.
    pub part: Option<TextPart>,
    /// Its build group (`grpId`), which the effects on the parts of one text share.
    pub group: Option<i64>,
    /// What starts its sequence, none in the main one.
    pub trigger: Option<Trigger>,
    /// The click step: 0 for an effect that starts with the slide, 1 for the first click, and
    /// so on; effects started with or after a click effect carry its step. A triggered sequence
    /// counts what triggers it.
    pub step: u32,
    pub start: EffectStart,
    pub class: EffectClass,
    /// The effect's `presetID`.
    pub preset: Option<i64>,
    /// The id of the effect's time node (`p:cTn@id`), which an edit of the effect names.
    pub node: Option<i64>,
}

impl EffectRow {
    /// Whether it plays on another part of the text that `before`, the effect before it in the
    /// timing, plays on in the same build: PowerPoint shows and edits the two as one effect.
    #[must_use]
    pub fn continues(&self, before: &EffectRow) -> bool {
        self.part.is_some()
            && before.part.is_some()
            && self.spid == before.spid
            && self.group == before.group
            && self.trigger == before.trigger
    }
}

/// What one click of a sequence plays, or the slide's start.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EffectStep {
    /// What starts its sequence, none in the main one.
    pub trigger: Option<Trigger>,
    /// Which click of the sequence it is, as [`EffectRow::step`] counts them.
    pub number: u32,
    /// The id of its time node.
    pub node: Option<i64>,
    /// Its start groups, in order.
    pub groups: Vec<EffectGroup>,
}

impl EffectStep {
    /// Its effects, group after group.
    pub fn rows(&self) -> impl Iterator<Item = &EffectRow> {
        self.groups.iter().flat_map(|group| &group.rows)
    }
}

/// Effects whose delays count from one start: a child `p:par` of a click step, or an effect that
/// stands in the step itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EffectGroup {
    /// The id of the group's time node, none for an effect standing in the step itself.
    pub node: Option<i64>,
    pub rows: Vec<EffectRow>,
}

fn children(ctn: Option<&p::TLCommonTimeNodeData>) -> &[p::TimeNodeListChoiceChoice] {
    ctn.and_then(|c| c.child_tn_lst.as_deref())
        .map_or(&[][..], |l| &l.choice[..])
}

/// The shape a behaviour of an effect targets, and the part of it.
fn behaviour_target(node: &p::TimeNodeListChoiceChoice) -> Option<(String, Option<TextPart>)> {
    use p::TimeNodeListChoiceChoice as N;
    let c_bhvr = match node {
        N::Set(b) => b.c_bhvr.as_deref(),
        N::Anim(b) => b.c_bhvr.as_deref(),
        N::AnimClr(b) => b.c_bhvr.as_deref(),
        N::AnimEffect(b) => b.c_bhvr.as_deref(),
        N::AnimMotion(b) => b.c_bhvr.as_deref(),
        N::AnimRot(b) => b.c_bhvr.as_deref(),
        N::AnimScale(b) => b.c_bhvr.as_deref(),
        N::Cmd(b) => b.c_bhvr.as_deref(),
        _ => None,
    }?;
    match c_bhvr.tgt_el.as_deref()?.choice.as_ref()? {
        p::TLTimeTargetElementChoiceChoice::SpTgt(sp) => {
            Some((sp.spid.clone()?, sp.choice.as_ref().and_then(part_of)))
        }
        _ => None,
    }
}

/// The part of a shape's text a shape target names; none for a part that is not one.
fn part_of(target: &p::TLShapeTargetElementChoiceChoice) -> Option<TextPart> {
    match target {
        p::TLShapeTargetElementChoiceChoice::Bg(_) => Some(TextPart::Background),
        p::TLShapeTargetElementChoiceChoice::TxEl(text) => match text.choice.as_ref()? {
            p::TLTextTargetElementChoiceChoice::PRg(range) => {
                Some(TextPart::Paragraphs(range.st?, range.end?))
            }
            p::TLTextTargetElementChoiceChoice::CharRg(_) => None,
        },
        _ => None,
    }
}

/// The first shape any behaviour below `ctn` targets, and the part of it.
fn target_below(ctn: &p::TLCommonTimeNodeData) -> Option<(String, Option<TextPart>)> {
    for child in children(Some(ctn)) {
        if let Some(target) = behaviour_target(child) {
            return Some(target);
        }
        if let p::TimeNodeListChoiceChoice::Par(par) = child
            && let Some(inner) = par.c_tn.as_deref()
            && let Some(target) = target_below(inner)
        {
            return Some(target);
        }
    }
    None
}

/// Whether a child of the main sequence starts with the slide: it states a start other than the
/// click (`delay="indefinite"`) that waits for one.
fn starts_with_slide(child: &p::TimeNodeListChoiceChoice, main: Option<i64>) -> bool {
    let p::TimeNodeListChoiceChoice::Par(par) = child else {
        return false;
    };
    let Some(conds) = par.c_tn.as_deref().and_then(|c| c.st_cond_lst.as_deref()) else {
        return true;
    };
    conds.cond.iter().any(|c| {
        let timed = !matches!(c.delay, Some(p::TLTime::TLTimeIndefinite(_)));
        match (c.evt.as_ref(), &c.choice) {
            (None, None) => timed,
            (
                Some(p::TLTriggerEvent::OnBegin | p::TLTriggerEvent::Begin),
                Some(p::TLTimeConditionChoiceChoice::Tn(tn)),
            ) => timed && (main.is_none() || tn.val == main),
            (Some(p::TLTriggerEvent::OnBegin | p::TLTriggerEvent::Begin), None) => timed,
            _ => false,
        }
    })
}

/// What starts the sequence `ctn`: the first of its start conditions that names a shape or a
/// bookmark.
fn trigger_of(ctn: &p::TLCommonTimeNodeData) -> Option<Trigger> {
    use p::TLTimeTargetElementChoiceChoice as T;
    let conds = ctn.st_cond_lst.as_deref()?;
    conds.cond.iter().find_map(|cond| {
        let p::TLTimeConditionChoiceChoice::TgtEl(target) = cond.choice.as_ref()? else {
            return None;
        };
        match (cond.evt.as_ref(), target.choice.as_ref()?) {
            (Some(p::TLTriggerEvent::OnMediaBookmark), T::BmkTgt(mark)) => {
                Some(Trigger::Bookmark {
                    spid: mark.spid?.to_string(),
                    name: mark.bmk_name.clone()?,
                })
            }
            (_, T::SpTgt(sp)) => sp.spid.clone().map(Trigger::Click),
            _ => None,
        }
    })
}

/// The sequences of `timing` whose node is of `kind`, in the order of the file.
fn sequences(
    timing: &p::SlideTiming,
    kind: p::TLTimeNodeType,
) -> impl Iterator<Item = &p::TLCommonTimeNodeData> {
    let roots = timing.tn_lst.as_deref().map_or(&[][..], |l| &l.choice[..]);
    roots
        .iter()
        .filter_map(|root| match root {
            p::TimeNodeListChoiceChoice::Par(root) => Some(children(root.c_tn.as_deref())),
            _ => None,
        })
        .flatten()
        .filter_map(|node| match node {
            p::TimeNodeListChoiceChoice::Seq(seq) => seq.c_tn.as_deref(),
            _ => None,
        })
        .filter(move |ctn| ctn.node_type.as_ref() == Some(&kind))
}

/// The click steps of the main sequence of `timing`, in order: step 0 where the first one starts
/// with the slide, then one for each click.
#[must_use]
pub fn main_steps(timing: &p::SlideTiming) -> Vec<EffectStep> {
    let mut steps = Vec::new();
    for main in sequences(timing, p::TLTimeNodeType::MainSeq) {
        let mut number = 0;
        for (index, click) in children(Some(main)).iter().enumerate() {
            let auto = index == 0 && starts_with_slide(click, main.id);
            if !auto {
                number += 1;
            }
            if let p::TimeNodeListChoiceChoice::Par(click) = click {
                steps.push(step_of(click.c_tn.as_deref(), None, number, !auto));
            }
        }
    }
    steps
}

/// The steps of the triggered sequences, sequence after sequence in the order of the file: what
/// starts a sequence plays its first step.
#[must_use]
pub fn trigger_steps(timing: &p::SlideTiming) -> Vec<EffectStep> {
    let mut steps = Vec::new();
    for sequence in sequences(timing, p::TLTimeNodeType::InteractiveSeq) {
        let trigger = trigger_of(sequence);
        if trigger.is_none() {
            continue;
        }
        for (number, click) in (1..).zip(children(Some(sequence))) {
            if let p::TimeNodeListChoiceChoice::Par(click) = click {
                steps.push(step_of(
                    click.c_tn.as_deref(),
                    trigger.as_ref(),
                    number,
                    true,
                ));
            }
        }
    }
    steps
}

fn rows_of(steps: Vec<EffectStep>) -> Vec<EffectRow> {
    steps
        .into_iter()
        .flat_map(|step| step.groups)
        .flat_map(|group| group.rows)
        .collect()
}

/// The effects of the main sequence of `timing`, in order. The triggered sequences are not
/// listed: they start on an event of their own, not in the order of the slide
/// ([`triggered_rows`]).
#[must_use]
pub fn effect_rows(timing: &p::SlideTiming) -> Vec<EffectRow> {
    rows_of(main_steps(timing))
}

/// The effects a trigger starts, sequence after sequence in the order of the file.
#[must_use]
pub fn triggered_rows(timing: &p::SlideTiming) -> Vec<EffectRow> {
    rows_of(trigger_steps(timing))
}

/// Every effect of a slide's timing: the main sequence's ([`effect_rows`]), then the ones a
/// trigger starts ([`triggered_rows`]).
#[must_use]
pub fn slide_rows(timing: &p::SlideTiming) -> Vec<EffectRow> {
    let mut rows = effect_rows(timing);
    rows.append(&mut triggered_rows(timing));
    rows
}

/// The shape an effect names by `spid` ([`EffectRow::spid`]), in `tree` or in a group inside it.
#[must_use]
pub fn target_shape<'a>(tree: &'a p::GroupShape, spid: &str) -> Option<&'a p::Shape> {
    let id: i64 = spid.parse().ok()?;
    tree.choice.iter().find_map(|child| match child {
        p::GroupShapeChoiceChoice::Sp(shape) => {
            let own = shape.nv_sp_pr.as_deref()?.c_nv_pr.as_deref()?;
            (own.id == Some(id)).then_some(shape.as_ref())
        }
        p::GroupShapeChoiceChoice::GrpSp(group) => target_shape(group, spid),
        _ => None,
    })
}

/// The step `ctn` plays, the `number`th of the sequence of `trigger`; `clicked` when a click
/// starts it.
fn step_of(
    ctn: Option<&p::TLCommonTimeNodeData>,
    trigger: Option<&Trigger>,
    number: u32,
    clicked: bool,
) -> EffectStep {
    let mut step = EffectStep {
        trigger: trigger.cloned(),
        number,
        node: ctn.and_then(|c| c.id),
        groups: Vec::new(),
    };
    for child in children(ctn) {
        let p::TimeNodeListChoiceChoice::Par(par) = child else {
            continue;
        };
        let Some(inner) = par.c_tn.as_deref() else {
            continue;
        };
        let mut effects = Vec::new();
        let node = if is_effect(inner) {
            effects.push(inner);
            None
        } else {
            effects_below(inner, &mut effects);
            inner.id
        };
        let mut rows = Vec::new();
        for effect in effects {
            let first = rows.is_empty() && step.rows().next().is_none();
            rows.extend(row_of(effect, &step, clicked && first));
        }
        step.groups.push(EffectGroup { node, rows });
    }
    step
}

/// Whether the time node is an effect: one with a preset class, or one whose kind says how it
/// starts.
fn is_effect(ctn: &p::TLCommonTimeNodeData) -> bool {
    ctn.preset_class.is_some()
        || matches!(
            ctn.node_type,
            Some(
                p::TLTimeNodeType::ClickEffect
                    | p::TLTimeNodeType::WithEffect
                    | p::TLTimeNodeType::AfterEffect
            )
        )
}

/// The first effect below the step `ctn`; none where it holds none.
pub(crate) fn first_effect(ctn: &p::TLCommonTimeNodeData) -> Option<&p::TLCommonTimeNodeData> {
    let mut effects = Vec::new();
    effects_below(ctn, &mut effects);
    effects.into_iter().next()
}

/// The effects below a start group, in order.
fn effects_below<'t>(
    ctn: &'t p::TLCommonTimeNodeData,
    effects: &mut Vec<&'t p::TLCommonTimeNodeData>,
) {
    for child in children(Some(ctn)) {
        if let p::TimeNodeListChoiceChoice::Par(par) = child
            && let Some(inner) = par.c_tn.as_deref()
        {
            if is_effect(inner) {
                effects.push(inner);
            } else {
                effects_below(inner, effects);
            }
        }
    }
}

/// The row of the effect `ctn` of `step`; none for one that targets no shape. `opens` says whether
/// it is the first effect a click plays, which an effect stating no start of its own follows.
fn row_of(ctn: &p::TLCommonTimeNodeData, step: &EffectStep, opens: bool) -> Option<EffectRow> {
    let (spid, part) = target_below(ctn)?;
    let start = match ctn.node_type {
        Some(p::TLTimeNodeType::ClickEffect) => EffectStart::Click,
        Some(p::TLTimeNodeType::AfterEffect) => EffectStart::After,
        Some(p::TLTimeNodeType::WithEffect) => EffectStart::With,
        _ if opens => EffectStart::Click,
        _ => EffectStart::With,
    };
    Some(EffectRow {
        spid,
        part,
        group: ctn.grp_id,
        trigger: step.trigger.clone(),
        step: step.number,
        start,
        class: EffectClass::of(ctn.preset_class.as_ref()),
        preset: ctn.preset_id,
        node: ctn.id,
    })
}

#[cfg(test)]
mod tests {
    use typecore_ooxml::read_fragment;

    use super::*;

    const NS: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main""#;

    fn timing(steps: &str) -> p::SlideTiming {
        let xml = format!(
            r#"<p:timing {NS}><p:tnLst><p:par><p:cTn id="1" dur="indefinite" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>{steps}</p:childTnLst></p:cTn></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#
        );
        read_fragment::<p::SlideTiming>(xml.as_bytes()).expect("the timing reads")
    }

    fn effect(id: u32, class: &str, kind: &str, spid: u32) -> String {
        format!(
            r#"<p:par><p:cTn id="{id}" presetID="10" presetClass="{class}" presetSubtype="0" fill="hold" nodeType="{kind}"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="{}" dur="1" fill="hold"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set></p:childTnLst></p:cTn></p:par>"#,
            id + 100
        )
    }

    fn click(id: u32, delay: &str, effects: &str) -> String {
        format!(
            r#"<p:par><p:cTn id="{id}" fill="hold"><p:stCondLst><p:cond delay="{delay}"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{effects}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"#,
            id + 50
        )
    }

    #[test]
    fn rows_follow_the_sequence_with_their_click_step_start_class_and_shape() {
        let steps = format!(
            "{}{}",
            click(
                3,
                "indefinite",
                &format!(
                    "{}{}",
                    effect(5, "entr", "clickEffect", 4),
                    effect(6, "emph", "withEffect", 5)
                )
            ),
            click(
                4,
                "indefinite",
                &format!(
                    "{}{}",
                    effect(7, "exit", "clickEffect", 4),
                    effect(8, "path", "afterEffect", 6)
                )
            ),
        );
        let rows = effect_rows(&timing(&steps));
        let got: Vec<_> = rows
            .iter()
            .map(|r| (r.spid.as_str(), r.step, r.start, r.class))
            .collect();
        assert_eq!(
            got,
            vec![
                ("4", 1, EffectStart::Click, EffectClass::Entrance),
                ("5", 1, EffectStart::With, EffectClass::Emphasis),
                ("4", 2, EffectStart::Click, EffectClass::Exit),
                ("6", 2, EffectStart::After, EffectClass::MotionPath),
            ]
        );
        assert_eq!(rows[0].node, Some(5));
        assert_eq!(rows[0].preset, Some(10));
    }

    #[test]
    fn an_effect_starting_with_the_slide_is_step_zero() {
        let steps = format!(
            "{}{}",
            click(3, "0", &effect(5, "entr", "withEffect", 4)),
            click(4, "indefinite", &effect(7, "entr", "clickEffect", 5)),
        );
        let rows = effect_rows(&timing(&steps));
        assert_eq!(rows.iter().map(|r| r.step).collect::<Vec<_>>(), vec![0, 1]);
    }

    #[test]
    fn a_slide_without_timing_has_no_rows() {
        assert!(effect_rows(&timing("")).is_empty());
        assert!(triggered_rows(&timing("")).is_empty());
    }

    #[test]
    fn the_effects_on_the_parts_of_a_text_name_their_part_and_their_group() {
        let on = |id: u32, part: &str| {
            effect(id, "entr", "withEffect", 4)
                .replace(
                    r#"<p:spTgt spid="4"/>"#,
                    &format!(r#"<p:spTgt spid="4">{part}</p:spTgt>"#),
                )
                .replace(
                    r#"fill="hold" nodeType"#,
                    r#"fill="hold" grpId="1" nodeType"#,
                )
        };
        let paragraph = r#"<p:txEl><p:pRg st="2" end="2"/></p:txEl>"#;
        let steps = click(
            3,
            "indefinite",
            &format!(
                "{}{}{}",
                on(5, "<p:bg/>"),
                on(6, paragraph),
                effect(7, "entr", "withEffect", 4)
            ),
        );
        let rows = effect_rows(&timing(&steps));
        let got: Vec<_> = rows.iter().map(|r| (r.part, r.group)).collect();
        assert_eq!(
            got,
            [
                (Some(TextPart::Background), Some(1)),
                (Some(TextPart::Paragraphs(2, 2)), Some(1)),
                (None, None),
            ]
        );
        // The two parts are one effect; the effect on the shape as one is another.
        assert!(rows[1].continues(&rows[0]));
        assert!(!rows[2].continues(&rows[1]));
        // So are two builds of one text.
        let next = EffectRow {
            group: Some(2),
            ..rows[1].clone()
        };
        assert!(!next.continues(&rows[1]));
    }

    #[test]
    fn the_effects_a_click_on_a_shape_starts_are_rows_of_their_own() {
        let main = click(3, "indefinite", &effect(5, "entr", "clickEffect", 4));
        let sequence = |shape: u32, steps: &str| {
            format!(
                r#"</p:childTnLst></p:cTn></p:seq><p:seq concurrent="1" nextAc="seek"><p:cTn id="30" restart="whenNotActive" fill="hold" evtFilter="cancelBubble" nodeType="interactiveSeq"><p:stCondLst><p:cond evt="onClick" delay="0"><p:tgtEl><p:spTgt spid="{shape}"/></p:tgtEl></p:cond></p:stCondLst><p:childTnLst>{steps}"#
            )
        };
        let steps = format!(
            "{main}{}{}",
            sequence(
                9,
                &format!(
                    "{}{}",
                    click(
                        31,
                        "0",
                        &format!(
                            "{}{}",
                            effect(32, "emph", "clickEffect", 6),
                            effect(33, "emph", "withEffect", 7)
                        )
                    ),
                    click(34, "indefinite", &effect(35, "exit", "clickEffect", 6))
                )
            ),
            sequence(6, &click(41, "0", &effect(42, "entr", "clickEffect", 7)))
        );
        let timing = timing(&steps);
        assert_eq!(effect_rows(&timing).len(), 1);
        let rows = triggered_rows(&timing);
        let got: Vec<_> = rows
            .iter()
            .map(|r| {
                (
                    r.trigger.as_ref().map(Trigger::spid),
                    r.step,
                    r.start,
                    r.spid.as_str(),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                (Some("9"), 1, EffectStart::Click, "6"),
                (Some("9"), 1, EffectStart::With, "7"),
                (Some("9"), 2, EffectStart::Click, "6"),
                (Some("6"), 1, EffectStart::Click, "7"),
            ]
        );
    }

    #[test]
    fn the_effects_a_bookmark_starts_name_the_media_and_the_bookmark() {
        let begun = |cond: &str| {
            let steps = click(31, "0", &effect(32, "entr", "withEffect", 6));
            let timing = timing(&format!(
                r#"</p:childTnLst></p:cTn></p:seq><p:seq concurrent="1" nextAc="seek"><p:cTn id="30" restart="whenNotActive" fill="hold" evtFilter="cancelBubble" nodeType="interactiveSeq"><p:stCondLst>{cond}</p:stCondLst><p:childTnLst>{steps}"#
            ));
            let rows = triggered_rows(&timing);
            rows.into_iter().map(|row| row.trigger).collect::<Vec<_>>()
        };
        let mark = r#"<p14:bmkTgt spid="9" bmkName="Here"/>"#;
        let on = |event: &str| {
            format!(r#"<p:cond evt="{event}" delay="0"><p:tgtEl>{mark}</p:tgtEl></p:cond>"#)
        };
        let started = Trigger::Bookmark {
            spid: "9".into(),
            name: "Here".into(),
        };
        assert_eq!(begun(&on("onMediaBookmark")), [Some(started)]);
        // A bookmark takes no other event.
        assert!(begun(&on("onClick")).is_empty());
    }

    #[test]
    fn a_step_holds_its_start_groups_and_their_nodes() {
        let group = |id: u32, delay: u32, effects: &str| {
            format!(
                r#"<p:par><p:cTn id="{id}" fill="hold"><p:stCondLst><p:cond delay="{delay}"/></p:stCondLst><p:childTnLst>{effects}</p:childTnLst></p:cTn></p:par>"#
            )
        };
        let steps = format!(
            r#"<p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst>{}{}{}</p:childTnLst></p:cTn></p:par>"#,
            group(
                4,
                0,
                &format!(
                    "{}{}",
                    effect(5, "entr", "clickEffect", 4),
                    effect(6, "entr", "withEffect", 5)
                )
            ),
            group(7, 500, &effect(8, "exit", "afterEffect", 4)),
            effect(9, "emph", "withEffect", 5)
        );
        let read = main_steps(&timing(&steps));
        assert_eq!(read.len(), 1);
        assert_eq!((read[0].number, read[0].node), (1, Some(3)));
        let groups: Vec<_> = read[0]
            .groups
            .iter()
            .map(|g| (g.node, g.rows.iter().map(|r| r.node).collect::<Vec<_>>()))
            .collect();
        assert_eq!(
            groups,
            [
                (Some(4), vec![Some(5), Some(6)]),
                (Some(7), vec![Some(8)]),
                (None, vec![Some(9)]),
            ]
        );
        assert_eq!(
            read[0].rows().cloned().collect::<Vec<_>>(),
            effect_rows(&timing(&steps))
        );
    }
}
