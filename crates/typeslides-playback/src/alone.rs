//! One effect of a slide's timing on its own, as PowerPoint 16.114 previews an effect it has
//! just applied (measured): the effect plays at once on its shape while the slide's other
//! effects are left out, so their shapes stand as the slide draws them without effects. A sequence
//! an effect's trigger starts stands on its own the same way when it is played from the effect.

use typeslides_model::schema::p;

/// The slide's timing holding only the effect whose time node is `node`: the main sequence's
/// click and group that hold it, the group starting at the click's start. `None` when no time
/// node of the timing has that number.
pub(crate) fn alone(timing: &p::SlideTiming, node: i64) -> Option<p::SlideTiming> {
    let mut timing = timing.clone();
    let list = timing.tn_lst.as_deref_mut()?;
    list.choice.retain_mut(|root| keep(root, node));
    if list.choice.is_empty() {
        return None;
    }
    // The build list names the groups of the effects left out; the effect plays on its own.
    timing.bld_lst = None;
    Some(timing)
}

/// The slide's timing holding only the sequence the effect whose time node is `node` plays in,
/// whole. `None` when no time node of the timing has that number.
pub(crate) fn sequence(timing: &p::SlideTiming, node: i64) -> Option<p::SlideTiming> {
    let mut timing = timing.clone();
    let list = timing.tn_lst.as_deref_mut()?;
    let mut found = false;
    for root in &mut list.choice {
        let children = common(root).and_then(|root| root.child_tn_lst.as_deref_mut());
        let Some(children) = children else {
            continue;
        };
        children.choice.retain_mut(|sequence| {
            let holds = keep(&mut sequence.clone(), node);
            found |= holds;
            holds
        });
    }
    // The build list names the groups of the effects left out.
    timing.bld_lst = None;
    found.then_some(timing)
}

/// The common time node of `child`, when it is a group of others.
fn common(child: &mut p::TimeNodeListChoiceChoice) -> Option<&mut p::TLCommonTimeNodeData> {
    match child {
        p::TimeNodeListChoiceChoice::Par(par) => par.c_tn.as_deref_mut(),
        p::TimeNodeListChoiceChoice::Seq(seq) => seq.c_tn.as_deref_mut(),
        _ => None,
    }
}

/// Whether `child` holds the effect `node`, trimmed to the path down to it.
fn keep(child: &mut p::TimeNodeListChoiceChoice, node: i64) -> bool {
    common(child).is_some_and(|ctn| trim(ctn, node))
}

/// Trims `ctn` to the path down to the effect `node`; whether it holds it. The group that
/// holds the effect starts with its click: the effects it waited for are left out.
fn trim(ctn: &mut p::TLCommonTimeNodeData, node: i64) -> bool {
    if ctn.id == Some(node) {
        return true;
    }
    let Some(children) = ctn.child_tn_lst.as_deref_mut() else {
        return false;
    };
    let holds_effect = children.choice.iter().any(|c| match c {
        p::TimeNodeListChoiceChoice::Par(par) => {
            par.c_tn.as_deref().is_some_and(|c| c.id == Some(node))
        }
        _ => false,
    });
    children.choice.retain_mut(|c| keep(c, node));
    if children.choice.is_empty() {
        return false;
    }
    if holds_effect && let Some(conditions) = ctn.st_cond_lst.as_deref_mut() {
        for condition in &mut conditions.cond {
            condition.delay = Some(p::TLTime::Integer(0));
        }
    }
    true
}
