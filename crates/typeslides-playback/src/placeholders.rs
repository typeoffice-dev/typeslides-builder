//! What the placeholders of a slide make of the effects on them (`docs/design/playback.md`,
//! 「레이아웃과 마스터의 타이밍」): a layout's or a master's effects on the paragraphs of a placeholder are
//! made anew for the paragraphs the slide holds, and an effect put on a placeholder that is still
//! empty is none of the slide's.
//!
//! Work: one effect for each paragraph of a placeholder whose layout or master builds it by
//! paragraph, for the one slide being read.

use std::borrow::Cow;
use std::collections::BTreeMap;

use typeslides_model::schema::p;

use crate::ends::{behaviour, container};
use crate::targets::{ShapeText, drawn_by_slide};

type Node = p::TimeNodeListChoiceChoice;
type Ctn = p::TLCommonTimeNodeData;
type Target = p::TLTimeTargetElement;

/// The most nodes the builds of a layout or a master go through and make for a slide: what a hundred builds
/// of a sequence of forty thousand nodes take. Past it the part's own effects play as they are.
const MOST_REMADE: usize = 1 << 22;

/// The timing of a layout or of a master as the slide plays it. The slide knows the part's shapes
/// by `names`, and `text` answers the text of a shape by the id the slide knows it by.
///
/// PowerPoint 16.114 made a build by paragraph (`p:bldP build="p"`) anew for the slide's own
/// paragraphs, whatever paragraphs the part's effects name, and played an effect on a range of a
/// placeholder without such a build on the whole of it (`testing/powerpoint-probes/layout-text`).
///
/// With it, whether the part lists more builds than a slide's paragraphs take ([`MOST_REMADE`]).
pub(crate) fn from_above(
    timing: &p::SlideTiming,
    names: &BTreeMap<String, String>,
    text: &mut dyn FnMut(&str) -> Option<ShapeText>,
) -> (p::SlideTiming, bool) {
    let mut timing = timing.clone();
    let lists = timing.bld_lst.as_deref().map_or(&[][..], |l| &l.choice[..]);
    let builds: Vec<Build> = lists
        .iter()
        .filter_map(|build| match build {
            p::BuildListChoiceChoice::BldP(build) => Build::read(build, names, text),
            _ => None,
        })
        .collect();
    let Some(roots) = timing.tn_lst.as_deref_mut() else {
        return (timing, false);
    };
    let mut work = 0_usize;
    let mut last_id = 0;
    for root in &mut roots.choice {
        each(root, &mut |held| {
            if let Held::Time(ctn) = held {
                last_id = last_id.max(ctn.id.unwrap_or(0));
            }
        });
    }
    for root in &mut roots.choice {
        widen(root, names, &builds);
        let Some(ctn) = time_node(root) else {
            continue;
        };
        for child in children(ctn) {
            if let Node::Seq(seq) = child
                && let Some(ctn) = seq.c_tn.as_deref_mut()
            {
                let mut nodes = 0;
                let mut built = BTreeMap::new();
                for node in listed(ctn) {
                    nodes += paragraphs_built(node, &mut built);
                }
                for build in &builds {
                    // One that builds nothing here leaves the sequence as it is.
                    let Some(size) = built.get(&(build.group, build.spid.clone())) else {
                        continue;
                    };
                    let made = build.size().unwrap_or(*size);
                    let more =
                        nodes.saturating_add(made.saturating_mul(build.text.paragraphs.len()));
                    work = work.saturating_add(more);
                    if work > MOST_REMADE {
                        return (timing, true);
                    }
                    build.remake(ctn, &mut last_id);
                    nodes = more;
                }
            }
        }
    }
    (timing, false)
}

/// The groups of effects in `node` that build paragraphs, by their number and the shape's id in the part,
/// each with the nodes of the largest of them; how many nodes `node` is.
fn paragraphs_built(node: &Node, built: &mut BTreeMap<(i64, String), usize>) -> usize {
    let Some(ctn) = container(node) else {
        return 1;
    };
    let mut nodes = 1;
    for child in listed(ctn) {
        nodes += paragraphs_built(child, built);
    }
    let changes = listed(ctn).iter().filter_map(behaviour);
    for change in changes.filter(|change| paragraphs_of(change).is_some()) {
        if let Some(shape) = shape_of(change) {
            let size = built
                .entry((ctn.grp_id.unwrap_or(0), shape.to_owned()))
                .or_default();
            *size = nodes.max(*size);
        }
    }
    nodes
}

/// The slide's own timing as it plays: without the effects marked as put on an empty placeholder
/// (`p:cTn@nodePh`) for as long as it is empty. PowerPoint 16.114 played no step for such an effect,
/// and one for the same effect without the mark (`testing/powerpoint-probes/layout-text`).
pub(crate) fn on_slide<'t>(
    timing: &'t p::SlideTiming,
    text: &mut dyn FnMut(&str) -> Option<ShapeText>,
) -> Cow<'t, p::SlideTiming> {
    let roots = timing.tn_lst.as_deref().map_or(&[][..], |l| &l.choice[..]);
    if !roots.iter().any(marked) {
        return Cow::Borrowed(timing);
    }
    let mut timing = timing.clone();
    if let Some(roots) = timing.tn_lst.as_deref_mut() {
        roots.choice.retain_mut(|root| !emptied_by(root, text));
    }
    Cow::Owned(timing)
}

/// Whether `node` is or holds an effect put on an empty placeholder.
fn marked(node: &Node) -> bool {
    container(node).is_some_and(|ctn| ctn.node_ph == Some(true) || listed(ctn).iter().any(marked))
}

/// Takes the effects marked as put on an empty placeholder that still is empty out of `node`;
/// whether that leaves nothing of it.
fn emptied_by(node: &mut Node, text: &mut dyn FnMut(&str) -> Option<ShapeText>) -> bool {
    let Some(ctn) = container(node) else {
        return false;
    };
    if ctn.node_ph == Some(true) {
        let shape = listed(ctn).iter().filter_map(behaviour).find_map(shape_of);
        return shape
            .and_then(&mut *text)
            .is_some_and(|text| text.paragraphs.iter().all(|p| p.chars == 0));
    }
    if !marked(node) {
        return false;
    }
    let Some(ctn) = time_node(node) else {
        return false;
    };
    let children = children(ctn);
    children.retain_mut(|child| !emptied_by(child, text));
    children.is_empty()
}

/// A build by paragraph of a layout or a master, and the text the slide fills it with.
struct Build {
    /// The placeholder's id in the part, and the group of effects that build it.
    spid: String,
    group: i64,
    /// Paragraphs of a level below this one, from 0, start a step; deeper ones go with them.
    level: usize,
    /// The effect of a paragraph of each level (`p:tmpl`), by level from 0; none when the build
    /// lists none.
    templates: BTreeMap<usize, Node>,
    text: ShapeText,
}

impl Build {
    /// The build `build` for the slide; `None` for one that is not by paragraph or is not of a
    /// placeholder the slide fills.
    fn read(
        build: &p::TLBuildParagraph,
        names: &BTreeMap<String, String>,
        text: &mut dyn FnMut(&str) -> Option<ShapeText>,
    ) -> Option<Self> {
        if build.build != Some(p::TLParaBuildType::P) {
            return None;
        }
        let spid = build.spid.clone()?;
        let own = names.get(&spid).filter(|id| drawn_by_slide(id))?;
        let templates = build.tmpl_lst.as_deref().map_or(&[][..], |l| &l.tmpl[..]);
        Some(Self {
            text: text(own)?,
            spid,
            group: build.grp_id.unwrap_or(0),
            level: usize::try_from(build.bld_lvl.unwrap_or(1)).unwrap_or(1),
            templates: templates
                .iter()
                .filter_map(|template| {
                    let level = usize::try_from(template.lvl.unwrap_or(0)).ok()?;
                    let effect = template.tn_lst.as_deref()?.choice.first()?;
                    Some((level.saturating_sub(1), effect.clone()))
                })
                .collect(),
        })
    }

    /// The nodes of the largest effect the build lists; `None` when it lists none.
    fn size(&self) -> Option<usize> {
        let effects = self.templates.values();
        effects
            .map(|effect| paragraphs_built(effect, &mut BTreeMap::new()))
            .max()
    }

    /// Whether `node` is one of the effects that build a paragraph.
    fn covers(&self, node: &Node) -> bool {
        container(node).is_some_and(|ctn| {
            ctn.grp_id.unwrap_or(0) == self.group
                && listed(ctn).iter().filter_map(behaviour).any(|change| {
                    shape_of(change) == Some(&self.spid) && paragraphs_of(change).is_some()
                })
        })
    }

    /// Puts the effects of the slide's paragraphs in the place of the part's own in the sequence
    /// `seq`; the ids after `last_id` are free.
    fn remake(&self, seq: &mut Ctn, last_id: &mut i64) {
        let steps = std::mem::take(children(seq));
        let mut out = Steps {
            done: Vec::with_capacity(steps.len()),
            last_id,
        };
        let mut made = false;
        for step in steps {
            let covered = |node: &Node| self.covers(node) || held_by(node).any(|n| self.covers(n));
            if !held_by(&step).any(covered) {
                out.done.push(step);
                continue;
            }
            let (step, groups) = taken_apart(step);
            // The step goes on as it was up to the paragraphs; what followed them follows the last
            // of the slide's.
            let mut opened = Some(step);
            for group in groups {
                let (mut group, effects) = if held_by(&group).any(|n| container(n).is_some()) {
                    let (group, effects) = taken_apart(group);
                    (Some(group), effects)
                } else {
                    (None, vec![group])
                };
                for effect in effects {
                    if !self.covers(&effect) {
                        out.place(effect, opened.take().zip(group.take()));
                        continue;
                    }
                    if !std::mem::replace(&mut made, true) {
                        for effect in self.effects(&effect, out.last_id) {
                            out.place(effect, opened.take().zip(group.take()));
                        }
                    }
                    (opened, group) = (None, None);
                }
            }
        }
        *children(seq) = out.done;
    }

    /// The effects of the slide's paragraphs, `own` being the part's first effect on one. A level
    /// the build lists no effect for goes with the paragraph above it; without a list every
    /// paragraph plays `own`, one of the build's levels as it starts and a deeper one with the one
    /// above it.
    fn effects(&self, own: &Node, last_id: &mut i64) -> Vec<Node> {
        let mut out = Vec::new();
        let mut above: Option<&Node> = None;
        for (index, paragraph) in self.text.paragraphs.iter().enumerate() {
            if paragraph.chars == 0 {
                continue;
            }
            let stated = self.templates.get(&paragraph.level);
            let (effect, starts) = match (stated, above) {
                (Some(effect), _) => (effect, true),
                (None, Some(above)) if !self.templates.is_empty() => (above, false),
                (None, _) => match self.templates.values().next() {
                    Some(first) => (first, true),
                    None => (own, paragraph.level < self.level || above.is_none()),
                },
            };
            out.push(self.effect(effect, index, starts, last_id));
            above = Some(effect);
        }
        out
    }

    /// `effect` on the paragraph `index` of the slide's placeholder, starting as it states or, when
    /// not `starts`, with the one before it.
    fn effect(&self, effect: &Node, index: usize, starts: bool, last_id: &mut i64) -> Node {
        let mut effect = effect.clone();
        let index = i64::try_from(index).ok();
        let mut renamed = BTreeMap::new();
        each(&mut effect, &mut |held| match held {
            Held::Time(ctn) => {
                *last_id += 1;
                if let Some(old) = ctn.id.replace(*last_id) {
                    renamed.insert(old, *last_id);
                }
            }
            Held::Target(target) => {
                if let Some(p::TLTimeTargetElementChoiceChoice::SpTgt(shape)) = &mut target.choice
                    && shape.spid.as_deref() == Some(&self.spid)
                {
                    let range = p::IndexRange {
                        st: index,
                        end: index,
                        ..p::IndexRange::default()
                    };
                    let text = p::TLTextTargetElement {
                        choice: Some(p::TLTextTargetElementChoiceChoice::PRg(Box::new(range))),
                        ..p::TLTextTargetElement::default()
                    };
                    shape.choice = Some(p::TLShapeTargetElementChoiceChoice::TxEl(Box::new(text)));
                }
            }
        });
        each(&mut effect, &mut |held| {
            if let Held::Time(ctn) = held {
                rename(ctn, &renamed);
            }
        });
        if let Some(ctn) = time_node(&mut effect) {
            ctn.grp_id = Some(self.group);
            if !starts {
                ctn.node_type = Some(p::TLTimeNodeType::WithEffect);
            }
        }
        effect
    }
}

/// The steps of a sequence as its effects are put into them again.
struct Steps<'i> {
    done: Vec<Node>,
    last_id: &'i mut i64,
}

impl Steps<'_> {
    /// Puts `effect` after the others: into `opened`, the emptied step and start group it was first
    /// in, or as its node type tells into a step of its own, a start group that follows the last
    /// one, or the last one.
    fn place(&mut self, effect: Node, opened: Option<(Node, Node)>) {
        use p::TLTimeNodeType as Kind;
        if let Some((mut step, mut group)) = opened {
            put(&mut group, effect);
            put(&mut step, group);
            self.done.push(step);
            return;
        }
        let kind = container(&effect).and_then(|ctn| ctn.node_type.clone());
        let last = self
            .done
            .last_mut()
            .filter(|step| held_by(step).any(|n| container(n).is_some()));
        let Some(step) = last.filter(|_| kind != Some(Kind::ClickEffect)) else {
            let group = par(self.last_id, waits(0), effect);
            let click = p::TLTimeCondition {
                delay: Some(p::TLTime::TLTimeIndefinite(p::TLTimeIndefinite::Indefinite)),
                ..p::TLTimeCondition::default()
            };
            self.done.push(par(self.last_id, click, group));
            return;
        };
        let groups = time_node(step).map(children);
        let Some(group) = groups.and_then(|groups| groups.last_mut()) else {
            return;
        };
        if kind != Some(Kind::AfterEffect) {
            put(group, effect);
            return;
        }
        // It follows the group before it, however long that lasts.
        let before = container(group).and_then(|ctn| ctn.id);
        let after = p::TLTimeCondition {
            evt: Some(p::TLTriggerEvent::End),
            choice: Some(p::TLTimeConditionChoiceChoice::Tn(Box::new(
                p::TLTriggerTimeNodeID {
                    val: before,
                    ..p::TLTriggerTimeNodeID::default()
                },
            ))),
            ..waits(0)
        };
        let group = par(self.last_id, after, effect);
        put(step, group);
    }
}

/// A condition of the delay `ms` alone.
fn waits(ms: i64) -> p::TLTimeCondition {
    p::TLTimeCondition {
        delay: Some(p::TLTime::Integer(ms)),
        ..p::TLTimeCondition::default()
    }
}

/// A `p:par` of `child` that starts by `cond` and holds what it changed.
fn par(last_id: &mut i64, cond: p::TLTimeCondition, child: Node) -> Node {
    *last_id += 1;
    let ctn = Ctn {
        id: Some(*last_id),
        fill: Some(p::TLTimeNodeFillType::Hold),
        st_cond_lst: Some(Box::new(p::TLTimeConditionList {
            cond: vec![cond],
            ..p::TLTimeConditionList::default()
        })),
        child_tn_lst: Some(Box::new(p::TimeNodeList {
            choice: vec![child],
            ..p::TimeNodeList::default()
        })),
        ..Ctn::default()
    };
    Node::Par(Box::new(p::TLTimeNodeParallel {
        c_tn: Some(Box::new(ctn)),
        ..p::TLTimeNodeParallel::default()
    }))
}

/// Puts `child` last into the container `node`.
fn put(node: &mut Node, child: Node) {
    if let Some(ctn) = time_node(node) {
        children(ctn).push(child);
    }
}

/// The container `node` without its children, and them.
fn taken_apart(mut node: Node) -> (Node, Vec<Node>) {
    let held = time_node(&mut node).map(|ctn| std::mem::take(children(ctn)));
    (node, held.unwrap_or_default())
}

fn children(ctn: &mut Ctn) -> &mut Vec<Node> {
    &mut ctn.child_tn_lst.get_or_insert_default().choice
}

fn listed(ctn: &Ctn) -> &[Node] {
    ctn.child_tn_lst
        .as_deref()
        .map_or(&[][..], |l| &l.choice[..])
}

/// The nodes the container `node` holds.
fn held_by(node: &Node) -> impl Iterator<Item = &Node> {
    container(node).map_or(&[][..], listed).iter()
}

/// The shape a behaviour changes, by its id in the part.
fn shape_of(change: &p::TLCommonBehaviorData) -> Option<&str> {
    match change.tgt_el.as_deref()?.choice.as_ref()? {
        p::TLTimeTargetElementChoiceChoice::SpTgt(shape) => shape.spid.as_deref(),
        _ => None,
    }
}

/// The paragraphs of the shape a behaviour changes, when it names some.
fn paragraphs_of(change: &p::TLCommonBehaviorData) -> Option<&p::IndexRange> {
    let p::TLTimeTargetElementChoiceChoice::SpTgt(shape) =
        change.tgt_el.as_deref()?.choice.as_ref()?
    else {
        return None;
    };
    let p::TLShapeTargetElementChoiceChoice::TxEl(text) = shape.choice.as_ref()? else {
        return None;
    };
    match text.choice.as_ref()? {
        p::TLTextTargetElementChoiceChoice::PRg(range) => Some(range),
        p::TLTextTargetElementChoiceChoice::CharRg(_) => None,
    }
}

/// Aims the effects on a part of a placeholder's text at the whole placeholder, but for the ones
/// `builds` remake.
fn widen(node: &mut Node, names: &BTreeMap<String, String>, builds: &[Build]) {
    if builds.iter().any(|build| build.covers(node)) {
        return;
    }
    let (ctn, target) = held(node);
    if let Some(p::TLTimeTargetElementChoiceChoice::SpTgt(shape)) =
        target.and_then(|target| target.choice.as_mut())
        && matches!(
            shape.choice,
            Some(p::TLShapeTargetElementChoiceChoice::TxEl(_))
        )
        && shape
            .spid
            .as_deref()
            .and_then(|spid| names.get(spid))
            .is_some_and(|id| drawn_by_slide(id))
    {
        shape.choice = None;
    }
    for child in ctn.into_iter().flat_map(lists) {
        widen(child, names, builds);
    }
}

/// Changes the time nodes `renamed` holds where the conditions of `ctn` name them.
fn rename(ctn: &mut Ctn, renamed: &BTreeMap<i64, i64>) {
    let conds = [&mut ctn.st_cond_lst, &mut ctn.end_cond_lst]
        .into_iter()
        .filter_map(Option::as_deref_mut)
        .flat_map(|list| &mut list.cond)
        .chain(ctn.end_sync.as_deref_mut());
    for cond in conds {
        if let Some(p::TLTimeConditionChoiceChoice::Tn(node)) = &mut cond.choice
            && let Some(id) = node.val.and_then(|old| renamed.get(&old))
        {
            node.val = Some(*id);
        }
    }
}

/// What a node holds that a copy of it changes.
enum Held<'n> {
    Time(&'n mut Ctn),
    Target(&'n mut Target),
}

/// Shows `visit` the time node and the target of `node` and of every node in it.
fn each(node: &mut Node, visit: &mut dyn FnMut(Held<'_>)) {
    let (ctn, target) = held(node);
    if let Some(target) = target {
        visit(Held::Target(target));
    }
    if let Some(ctn) = ctn {
        visit(Held::Time(ctn));
        for child in lists(ctn) {
            each(child, visit);
        }
    }
}

/// The nodes in `ctn`: its children and its after effects.
fn lists(ctn: &mut Ctn) -> impl Iterator<Item = &mut Node> {
    [&mut ctn.child_tn_lst, &mut ctn.sub_tn_lst]
        .into_iter()
        .filter_map(Option::as_deref_mut)
        .flat_map(|list| &mut list.choice)
}

/// The time node of the container `node`.
fn time_node(node: &mut Node) -> Option<&mut Ctn> {
    match node {
        Node::Par(n) => n.c_tn.as_deref_mut(),
        Node::Seq(n) => n.c_tn.as_deref_mut(),
        Node::Excl(n) => n.c_tn.as_deref_mut(),
        _ => None,
    }
}

/// The time node and the target of `node`.
fn held(node: &mut Node) -> (Option<&mut Ctn>, Option<&mut Target>) {
    let change = match node {
        Node::Par(_) | Node::Seq(_) | Node::Excl(_) => return (time_node(node), None),
        Node::Audio(n) => return n.c_media_node.as_deref_mut().map_or((None, None), media),
        Node::Video(n) => return n.c_media_node.as_deref_mut().map_or((None, None), media),
        Node::Anim(b) => &mut b.c_bhvr,
        Node::Set(b) => &mut b.c_bhvr,
        Node::AnimEffect(b) => &mut b.c_bhvr,
        Node::AnimMotion(b) => &mut b.c_bhvr,
        Node::AnimRot(b) => &mut b.c_bhvr,
        Node::AnimScale(b) => &mut b.c_bhvr,
        Node::AnimClr(b) => &mut b.c_bhvr,
        Node::Cmd(b) => &mut b.c_bhvr,
    };
    change.as_deref_mut().map_or((None, None), |change| {
        (change.c_tn.as_deref_mut(), change.tgt_el.as_deref_mut())
    })
}

/// The time node and the target of a media node.
fn media(node: &mut p::TLCommonMediaNodeData) -> (Option<&mut Ctn>, Option<&mut Target>) {
    (node.c_tn.as_deref_mut(), node.tgt_el.as_deref_mut())
}
