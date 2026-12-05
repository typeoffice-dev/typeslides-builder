//! A slide's animation effects as the Animation Pane lists them (`docs/design/viewer.md`
//! 「애니메이션 표시」): one row per effect of the main sequence, in sequence order, with the
//! click step it belongs to, how it starts, its class and the shape it targets.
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

/// One effect of the main sequence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectRow {
    /// The `p:cNvPr` id of the shape the effect targets (`p:spTgt@spid`).
    pub spid: String,
    /// The click step: 0 for an effect that starts with the slide, 1 for the first click, and
    /// so on; effects started with or after a click effect carry its step.
    pub step: u32,
    pub start: EffectStart,
    pub class: EffectClass,
    /// The effect's `presetID`.
    pub preset: Option<i64>,
    /// The id of the effect's time node (`p:cTn@id`), which an edit of the effect names.
    pub node: Option<i64>,
}

fn children(ctn: Option<&p::TLCommonTimeNodeData>) -> &[p::TimeNodeListChoiceChoice] {
    ctn.and_then(|c| c.child_tn_lst.as_deref())
        .map_or(&[][..], |l| &l.choice[..])
}

/// The shape a behaviour of an effect targets.
fn behaviour_target(node: &p::TimeNodeListChoiceChoice) -> Option<String> {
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
        p::TLTimeTargetElementChoiceChoice::SpTgt(sp) => sp.spid.clone(),
        _ => None,
    }
}

/// The first shape any behaviour below `ctn` targets.
fn target_below(ctn: &p::TLCommonTimeNodeData) -> Option<String> {
    for child in children(Some(ctn)) {
        if let Some(spid) = behaviour_target(child) {
            return Some(spid);
        }
        if let p::TimeNodeListChoiceChoice::Par(par) = child
            && let Some(inner) = par.c_tn.as_deref()
            && let Some(spid) = target_below(inner)
        {
            return Some(spid);
        }
    }
    None
}

fn class_of(ctn: &p::TLCommonTimeNodeData) -> EffectClass {
    use p::TLTimeNodePresetClassType as C;
    match ctn.preset_class {
        Some(C::Entr) => EffectClass::Entrance,
        Some(C::Emph) => EffectClass::Emphasis,
        Some(C::Exit) => EffectClass::Exit,
        Some(C::Path) => EffectClass::MotionPath,
        Some(C::Verb | C::Mediacall) => EffectClass::Media,
        _ => EffectClass::Other,
    }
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

/// The effects of the main sequence of `timing`, in order. Trigger sequences
/// (`interactiveSeq`) are not listed: they start on a shape's own event, not in the order of
/// the slide.
#[must_use]
pub fn effect_rows(timing: &p::SlideTiming) -> Vec<EffectRow> {
    let mut rows = Vec::new();
    let roots = timing.tn_lst.as_deref().map_or(&[][..], |l| &l.choice[..]);
    for root in roots {
        let p::TimeNodeListChoiceChoice::Par(root) = root else {
            continue;
        };
        for node in children(root.c_tn.as_deref()) {
            let p::TimeNodeListChoiceChoice::Seq(seq) = node else {
                continue;
            };
            let Some(main) = seq.c_tn.as_deref() else {
                continue;
            };
            if main.node_type != Some(p::TLTimeNodeType::MainSeq) {
                continue;
            }
            let mut step = 0;
            for (index, click) in children(Some(main)).iter().enumerate() {
                let auto = index == 0 && starts_with_slide(click, main.id);
                if !auto {
                    step += 1;
                }
                let p::TimeNodeListChoiceChoice::Par(click) = click else {
                    continue;
                };
                effects_in(click.c_tn.as_deref(), step, !auto, &mut rows);
            }
        }
    }
    rows
}

/// The effects below a click's `p:par`: its groups' effects, or an effect standing in the click.
fn effects_in(
    ctn: Option<&p::TLCommonTimeNodeData>,
    step: u32,
    clicked: bool,
    rows: &mut Vec<EffectRow>,
) {
    let Some(ctn) = ctn else {
        return;
    };
    for child in children(Some(ctn)) {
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
            if let Some(spid) = target_below(inner) {
                let start = match inner.node_type {
                    Some(p::TLTimeNodeType::ClickEffect) => EffectStart::Click,
                    Some(p::TLTimeNodeType::AfterEffect) => EffectStart::After,
                    Some(p::TLTimeNodeType::WithEffect) => EffectStart::With,
                    // An effect stating no start follows its click, or the slide.
                    _ if clicked && rows.last().is_none_or(|r| r.step != step) => {
                        EffectStart::Click
                    }
                    _ => EffectStart::With,
                };
                rows.push(EffectRow {
                    spid,
                    step,
                    start,
                    class: class_of(inner),
                    preset: inner.preset_id,
                    node: inner.id,
                });
            }
        } else {
            effects_in(Some(inner), step, clicked, rows);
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
    }
}
