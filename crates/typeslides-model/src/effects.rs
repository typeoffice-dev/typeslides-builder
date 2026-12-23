//! A slide's animation effects as the Animation Pane lists them (`docs/design/viewer.md`
//! 「애니메이션 표시」): one row per effect of the main sequence, in sequence order, with the
//! click step it belongs to, how it starts, its class and the shape it targets. The effects a
//! click on a shape starts are rows of their own ([`triggered_rows`]), and the effects on the
//! parts of one shape's text say which part each plays on.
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

/// One effect of a sequence of the slide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectRow {
    /// The `p:cNvPr` id of the shape the effect targets (`p:spTgt@spid`).
    pub spid: String,
    /// The part of the shape's text it plays on, none for one that plays on the shape as one.
    pub part: Option<TextPart>,
    /// Its build group (`grpId`), which the effects on the parts of one text share.
    pub group: Option<i64>,
    /// The `p:cNvPr` id of the shape whose click starts its sequence, none in the main one.
    pub trigger: Option<String>,
    /// The click step: 0 for an effect that starts with the slide, 1 for the first click, and
    /// so on; effects started with or after a click effect carry its step. A sequence a shape
    /// starts counts the clicks on the shape.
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

/// The shape whose click starts the sequence `ctn`.
fn trigger_of(ctn: &p::TLCommonTimeNodeData) -> Option<String> {
    let conds = ctn.st_cond_lst.as_deref()?;
    conds.cond.iter().find_map(|cond| {
        let p::TLTimeConditionChoiceChoice::TgtEl(target) = cond.choice.as_ref()? else {
            return None;
        };
        match target.choice.as_ref()? {
            p::TLTimeTargetElementChoiceChoice::SpTgt(sp) => sp.spid.clone(),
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

/// The effects of the main sequence of `timing`, in order. The sequences a shape starts are not
/// listed: they start on the shape's own event, not in the order of the slide
/// ([`triggered_rows`]).
#[must_use]
pub fn effect_rows(timing: &p::SlideTiming) -> Vec<EffectRow> {
    let mut rows = Vec::new();
    for main in sequences(timing, p::TLTimeNodeType::MainSeq) {
        let mut step = 0;
        for (index, click) in children(Some(main)).iter().enumerate() {
            let auto = index == 0 && starts_with_slide(click, main.id);
            if !auto {
                step += 1;
            }
            if let p::TimeNodeListChoiceChoice::Par(click) = click {
                let step = Step {
                    trigger: None,
                    number: step,
                    clicked: !auto,
                };
                effects_in(click.c_tn.as_deref(), &step, &mut rows);
            }
        }
    }
    rows
}

/// The effects a click on a shape starts, sequence after sequence in the order of the file: the
/// click that starts a sequence plays its first step.
#[must_use]
pub fn triggered_rows(timing: &p::SlideTiming) -> Vec<EffectRow> {
    let mut rows = Vec::new();
    for sequence in sequences(timing, p::TLTimeNodeType::InteractiveSeq) {
        let trigger = trigger_of(sequence);
        if trigger.is_none() {
            continue;
        }
        for (number, click) in (1..).zip(children(Some(sequence))) {
            if let p::TimeNodeListChoiceChoice::Par(click) = click {
                let step = Step {
                    trigger: trigger.as_deref(),
                    number,
                    clicked: true,
                };
                effects_in(click.c_tn.as_deref(), &step, &mut rows);
            }
        }
    }
    rows
}

/// Every effect of a slide's timing: the main sequence's ([`effect_rows`]), then the ones a
/// click on a shape starts ([`triggered_rows`]).
#[must_use]
pub fn slide_rows(timing: &p::SlideTiming) -> Vec<EffectRow> {
    let mut rows = effect_rows(timing);
    rows.append(&mut triggered_rows(timing));
    rows
}

/// A click step while its effects are listed.
struct Step<'a> {
    /// The shape that starts its sequence, none in the main one.
    trigger: Option<&'a str>,
    number: u32,
    /// Whether a click starts it.
    clicked: bool,
}

/// The effects below a click's `p:par`: its groups' effects, or an effect standing in the click.
fn effects_in(ctn: Option<&p::TLCommonTimeNodeData>, step: &Step<'_>, rows: &mut Vec<EffectRow>) {
    for child in children(ctn) {
        let p::TimeNodeListChoiceChoice::Par(par) = child else {
            continue;
        };
        let Some(inner) = par.c_tn.as_deref() else {
            continue;
        };
        if inner.preset_class.is_some()
            || matches!(
                inner.node_type,
                Some(
                    p::TLTimeNodeType::ClickEffect
                        | p::TLTimeNodeType::WithEffect
                        | p::TLTimeNodeType::AfterEffect
                )
            )
        {
            if let Some((spid, part)) = target_below(inner) {
                let first_of_step = rows
                    .last()
                    .is_none_or(|r| r.step != step.number || r.trigger.as_deref() != step.trigger);
                let start = match inner.node_type {
                    Some(p::TLTimeNodeType::ClickEffect) => EffectStart::Click,
                    Some(p::TLTimeNodeType::AfterEffect) => EffectStart::After,
                    Some(p::TLTimeNodeType::WithEffect) => EffectStart::With,
                    // An effect stating no start follows its click, or the slide.
                    _ if step.clicked && first_of_step => EffectStart::Click,
                    _ => EffectStart::With,
                };
                rows.push(EffectRow {
                    spid,
                    part,
                    group: inner.grp_id,
                    trigger: step.trigger.map(str::to_owned),
                    step: step.number,
                    start,
                    class: EffectClass::of(inner.preset_class.as_ref()),
                    preset: inner.preset_id,
                    node: inner.id,
                });
            }
        } else {
            effects_in(Some(inner), step, rows);
        }
    }
}

#[cfg(test)]
mod tests {
    use typecore_ooxml::read_fragment;

    use super::*;

    const NS: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;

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
            .map(|r| (r.trigger.as_deref(), r.step, r.start, r.spid.as_str()))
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
}
