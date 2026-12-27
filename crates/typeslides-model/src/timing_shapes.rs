//! A slide's timing once shapes have left the slide: nothing it keeps names one of them, and
//! every other effect keeps its start and its delay. An effect one of them started plays in the
//! slide's own order ([`order`]).

mod order;

use std::collections::BTreeSet;

use crate::schema::p;

/// Shapes by their number (`p:cNvPr@id`), as a timing names them.
type Shapes<'s> = BTreeSet<&'s str>;

/// Takes out of `timing` what plays on a shape of `gone`, the numbers of the shapes that leave the
/// slide: the behaviours on it with the effects, groups and steps they leave empty, its media node
/// and its build entries. What a click on one, or a bookmark of one, started goes to the end of the
/// slide's own order. Answers whether the timing named one of them.
///
/// The cost is the size of the one slide's timing.
pub fn without_shapes(timing: &mut p::SlideTiming, gone: &Shapes<'_>) -> bool {
    let mut changed = false;
    if let Some(list) = timing.tn_lst.as_deref_mut() {
        for root in roots(&mut list.choice) {
            changed |= order::handed_over(root, gone);
        }
        changed |= prune(&mut list.choice, gone);
        if changed {
            roots(&mut list.choice).for_each(order::in_line);
        }
        if list.choice.is_empty() {
            timing.tn_lst = None;
        }
    }
    if let Some(builds) = timing.bld_lst.as_deref_mut() {
        let before = builds.choice.len();
        builds
            .choice
            .retain(|build| !named(build_shape(build), gone));
        changed |= builds.choice.len() < before;
        if builds.choice.is_empty() {
            timing.bld_lst = None;
        }
    }
    changed
}

/// The time nodes the sequences of a slide stand in.
fn roots(
    nodes: &mut [p::TimeNodeListChoiceChoice],
) -> impl Iterator<Item = &mut p::TLCommonTimeNodeData> {
    nodes.iter_mut().filter_map(|node| match node {
        p::TimeNodeListChoiceChoice::Par(root) => root.c_tn.as_deref_mut(),
        _ => None,
    })
}

/// Whether `timing` plays nothing and builds nothing, so that a slide states none.
#[must_use]
pub fn is_empty(timing: &p::SlideTiming) -> bool {
    let plays = timing.tn_lst.as_deref().is_some_and(|roots| {
        roots.choice.iter().any(|root| match root {
            p::TimeNodeListChoiceChoice::Par(root) => holds_nodes(root.c_tn.as_deref()),
            _ => true,
        })
    });
    !plays && timing.bld_lst.is_none() && timing.ext_lst.is_none()
}

fn holds_nodes(node: Option<&p::TLCommonTimeNodeData>) -> bool {
    node.and_then(|n| n.child_tn_lst.as_deref())
        .is_some_and(|list| !list.choice.is_empty())
}

fn named(shape: Option<&str>, gone: &Shapes<'_>) -> bool {
    shape.is_some_and(|shape| gone.contains(shape))
}

/// The shape a build entry builds.
fn build_shape(build: &p::BuildListChoiceChoice) -> Option<&str> {
    match build {
        p::BuildListChoiceChoice::BldP(b) => b.spid.as_deref(),
        p::BuildListChoiceChoice::BldDgm(b) => b.spid.as_deref(),
        p::BuildListChoiceChoice::BldOleChart(b) => b.spid.as_deref(),
        p::BuildListChoiceChoice::BldGraphic(b) => b.spid.as_deref(),
    }
}

/// Whether `target` is a shape of `gone`, ink of one, or a bookmark of one.
fn aims_at(target: Option<&p::TLTimeTargetElement>, gone: &Shapes<'_>) -> bool {
    use p::TLShapeTargetElementChoiceChoice as S;
    use p::TLTimeTargetElementChoiceChoice as T;
    match target.and_then(|t| t.choice.as_ref()) {
        Some(T::SpTgt(shape)) => {
            named(shape.spid.as_deref(), gone)
                || matches!(&shape.choice, Some(S::SubSp(part)) if named(part.spid.as_deref(), gone))
        }
        Some(T::InkTgt(ink)) => named(ink.spid.as_deref(), gone),
        Some(T::BmkTgt(mark)) => mark.spid.is_some_and(|n| gone.contains(&*n.to_string())),
        Some(T::SldTgt(_) | T::SndTgt(_)) | None => false,
    }
}

/// What every behaviour says, for a node that is one.
fn behaviour(node: &p::TimeNodeListChoiceChoice) -> Option<&p::TLCommonBehaviorData> {
    use p::TimeNodeListChoiceChoice as N;
    match node {
        N::Anim(b) => b.c_bhvr.as_deref(),
        N::AnimClr(b) => b.c_bhvr.as_deref(),
        N::AnimEffect(b) => b.c_bhvr.as_deref(),
        N::AnimMotion(b) => b.c_bhvr.as_deref(),
        N::AnimRot(b) => b.c_bhvr.as_deref(),
        N::AnimScale(b) => b.c_bhvr.as_deref(),
        N::Cmd(b) => b.c_bhvr.as_deref(),
        N::Set(b) => b.c_bhvr.as_deref(),
        N::Audio(_) | N::Video(_) | N::Par(_) | N::Seq(_) | N::Excl(_) => None,
    }
}

/// What `node` plays on, for a behaviour or a media node; `None` for one that holds others.
fn target(node: &p::TimeNodeListChoiceChoice) -> Option<&p::TLTimeTargetElement> {
    use p::TimeNodeListChoiceChoice as N;
    match node {
        N::Audio(a) => a.c_media_node.as_deref()?.tgt_el.as_deref(),
        N::Video(v) => v.c_media_node.as_deref()?.tgt_el.as_deref(),
        other => behaviour(other)?.tgt_el.as_deref(),
    }
}

/// Takes out of `nodes` what plays on a shape of `gone` and what waits for one, with every node
/// left holding none. Answers whether anything was taken out.
fn prune(nodes: &mut Vec<p::TimeNodeListChoiceChoice>, gone: &Shapes<'_>) -> bool {
    let mut changed = false;
    nodes.retain_mut(|node| {
        let stays = !aims_at(target(node), gone) && left(node, gone, &mut changed);
        changed |= !stays;
        stays
    });
    changed
}

/// Whether `node`, which plays on no shape of `gone` itself, has anything left to play.
fn left(node: &mut p::TimeNodeListChoiceChoice, gone: &Shapes<'_>, changed: &mut bool) -> bool {
    let mut fewer = false;
    if let p::TimeNodeListChoiceChoice::Seq(steps) = node {
        fewer |= let_go(&mut steps.prev_cond_lst, gone) | let_go(&mut steps.next_cond_lst, gone);
    }
    let Some(held) = holder(node) else {
        return true;
    };
    if waits_on(held, gone) {
        return false;
    }
    let ends = let_go(&mut held.end_cond_lst, gone);
    *changed |= fewer | ends;
    fewer = false;
    for list in [&mut held.child_tn_lst, &mut held.sub_tn_lst] {
        let Some(nodes) = list.as_deref_mut() else {
            continue;
        };
        fewer |= prune(&mut nodes.choice, gone);
        if nodes.choice.is_empty() {
            *list = None;
        }
    }
    *changed |= fewer;
    !fewer || holds_nodes(Some(held))
}

/// Whether `node` starts with something that happens to a shape of `gone`: its click, or a
/// bookmark of it.
fn waits_on(node: &p::TLCommonTimeNodeData, gone: &Shapes<'_>) -> bool {
    let starts = node.st_cond_lst.as_deref();
    starts.is_some_and(|starts| starts.cond.iter().any(|cond| is_of(cond, gone)))
}

/// Whether `condition` is something that happens to a shape of `gone`.
fn is_of(condition: &p::TLTimeCondition, gone: &Shapes<'_>) -> bool {
    match &condition.choice {
        Some(p::TLTimeConditionChoiceChoice::TgtEl(target)) => aims_at(Some(target), gone),
        _ => false,
    }
}

/// Takes out of `conditions` those of a shape of `gone`. Answers whether there were any.
fn let_go(conditions: &mut Option<Box<p::TLTimeConditionList>>, gone: &Shapes<'_>) -> bool {
    let Some(listed) = conditions.as_deref_mut() else {
        return false;
    };
    let before = listed.cond.len();
    listed.cond.retain(|cond| !is_of(cond, gone));
    let fewer = listed.cond.len() < before;
    if listed.cond.is_empty() {
        *conditions = None;
    }
    fewer
}

/// The time node of `node` when it holds others.
fn holder(node: &mut p::TimeNodeListChoiceChoice) -> Option<&mut p::TLCommonTimeNodeData> {
    match node {
        p::TimeNodeListChoiceChoice::Par(n) => n.c_tn.as_deref_mut(),
        p::TimeNodeListChoiceChoice::Seq(n) => n.c_tn.as_deref_mut(),
        p::TimeNodeListChoiceChoice::Excl(n) => n.c_tn.as_deref_mut(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use typecore_ooxml::write_fragment;

    use super::*;
    use crate::read_part;

    /// A timing whose main sequence appears the shape 4 with a click and the shape 5 after it,
    /// where the click of the shape 6 appears the shape 5 again, with the video of the shape 7.
    fn timing() -> p::SlideTiming {
        let appear = |shape: &str| {
            format!(
                "<p:par><p:cTn fill=\"hold\"><p:stCondLst><p:cond delay=\"0\"/></p:stCondLst><p:childTnLst>\
                 <p:set><p:cBhvr><p:cTn dur=\"1\" fill=\"hold\"/><p:tgtEl><p:spTgt spid=\"{shape}\"/></p:tgtEl>\
                 <p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr>\
                 <p:to><p:strVal val=\"visible\"/></p:to></p:set></p:childTnLst></p:cTn></p:par>"
            )
        };
        let xml = format!(
            "<p:timing xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"><p:tnLst><p:par>\
             <p:cTn dur=\"indefinite\" nodeType=\"tmRoot\"><p:childTnLst>\
             <p:seq><p:cTn dur=\"indefinite\" nodeType=\"mainSeq\"><p:childTnLst>{}{}</p:childTnLst></p:cTn></p:seq>\
             <p:seq><p:cTn nodeType=\"interactiveSeq\"><p:stCondLst><p:cond evt=\"onClick\" delay=\"0\"><p:tgtEl>\
             <p:spTgt spid=\"6\"/></p:tgtEl></p:cond></p:stCondLst><p:childTnLst>{}</p:childTnLst></p:cTn></p:seq>\
             <p:video><p:cMediaNode><p:cTn><p:stCondLst><p:cond delay=\"indefinite\"/></p:stCondLst></p:cTn>\
             <p:tgtEl><p:spTgt spid=\"7\"/></p:tgtEl></p:cMediaNode></p:video>\
             </p:childTnLst></p:cTn></p:par></p:tnLst>\
             <p:bldLst><p:bldP spid=\"4\" grpId=\"0\"/><p:bldP spid=\"5\" grpId=\"0\"/></p:bldLst></p:timing>",
            appear("4"),
            appear("5"),
            appear("5"),
        );
        read_part(xml.as_bytes()).unwrap()
    }

    /// What stays of the timing once the shapes `gone` have left, as written.
    fn left(gone: &[&str]) -> (bool, String) {
        let mut timing = timing();
        let changed = without_shapes(&mut timing, &gone.iter().copied().collect());
        (changed, write_fragment(&timing, "p:timing"))
    }

    #[test]
    fn a_timing_that_names_no_shape_taken_out_stays_as_it_is() {
        assert_eq!(left(&["9"]), (false, write_fragment(&timing(), "p:timing")));
    }

    #[test]
    fn an_effect_leaves_with_its_shape_and_the_others_stay() {
        let (changed, xml) = left(&["4"]);
        assert!(changed && !xml.contains("spid=\"4\""), "{xml}");
        assert_eq!(xml.matches("spid=\"5\"").count(), 3, "{xml}");
        assert!(xml.contains("spid=\"6\"") && xml.contains("spid=\"7\""));
    }

    #[test]
    fn a_media_node_leaves_with_its_shape() {
        let (changed, xml) = left(&["7"]);
        assert!(changed && !xml.contains("p:video"), "{xml}");
        assert!(xml.contains("mainSeq") && xml.contains("interactiveSeq"));
    }

    #[test]
    fn a_sequence_left_with_no_effect_leaves() {
        let (changed, xml) = left(&["5"]);
        assert!(changed && !xml.contains("interactiveSeq"), "{xml}");
        assert!(xml.contains("spid=\"4\"") && !xml.contains("spid=\"6\""));
    }

    #[test]
    fn a_timing_left_with_nothing_to_play_is_empty() {
        let mut timing = timing();
        assert!(!is_empty(&timing));
        let gone = BTreeSet::from(["4", "5", "7"]);
        assert!(without_shapes(&mut timing, &gone) && is_empty(&timing));
    }
}
