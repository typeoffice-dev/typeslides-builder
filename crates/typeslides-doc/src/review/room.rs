//! The codes of a layout whose items do not stand as they are written
//! (`docs/design/agent-authoring.md`, 「배치의 공간 부족」): items a gap below nothing leaves no
//! order, items that reach past the room their layout has for them, and items their layout made
//! shorter than they are written. A layout is told of once, by the first of the three that it is.

use typecore_layout::{Axis, Frame, Laid, NodeKind, Shrunk};
use typecore_registry::layout::{PartPlan, PlanKey, PlanNode};
use typecore_registry::{Code, Diagnostic, Measured};

use super::found::Found;
use super::inventory::Slide;
use super::layout::{cm, with_measured};

/// `gap-below-limit`, `layout-items-overflow` and `layout-items-shrunk` of one slide, one finding
/// for each of its layouts that is one of these, in the order they are written: its own layout and every `Box`
/// a module writes. A `Box` a library component makes is the component's to lay out.
pub(super) fn local(slide: &Slide<'_>, measured: Measured, out: &mut Found) {
    let Some((plan, laid)) = slide.laid else {
        return;
    };
    let mut nodes = vec![&plan.root];
    while let Some(node) = nodes.pop() {
        nodes.extend(node.children().iter().rev());
        if node.key != plan.root.key && plan.written_box(&node.key).is_none() {
            continue;
        }
        let found = overlapped(slide, laid, node)
            .or_else(|| overflowing(slide, laid, node))
            .or_else(|| shrunk(slide, laid, node));
        let Some((diagnostic, items)) = found else {
            continue;
        };
        let elements = items.iter().flat_map(|item| drawn(plan, item));
        let diagnostic = with_measured(diagnostic, measured);
        out.layout(slide, &node.key.path, elements, diagnostic);
    }
}

/// The way lengths along `axis` are measured, as a finding words it.
fn way(axis: Axis) -> &'static str {
    match axis {
        Axis::Row => "across",
        Axis::Column => "down",
    }
}

/// The length of `frame` along `axis` and `more` beside it, with the way it is measured.
fn length(frame: &Frame, axis: Axis, more: i64) -> String {
    let (from, to) = frame.span(axis);
    format!("{} {}", cm(to - from + more), way(axis))
}

/// `gap-below-limit`: a gap of `node` below nothing by as much as its shortest item or more, so
/// that an item begins no later than the one before it; with the items it places.
fn overlapped<'p>(
    slide: &Slide<'_>,
    laid: &Laid<PlanKey>,
    node: &'p PlanNode,
) -> Option<(Diagnostic, Vec<&'p PlanNode>)> {
    let below = laid.gaps_below_limit(&node.key);
    let gap = laid.nodes.get(&node.key)?.spacing?;
    let lengths = |of: &dyn Fn(Axis, i64) -> i64| -> Vec<String> {
        let each = below.iter().map(|&(axis, limit)| (axis, of(axis, limit)));
        each.map(|(axis, length)| format!("{} {}", cm(length), way(axis)))
            .collect()
    };
    let (given, limits) = (
        lengths(&|axis, _| gap.along(axis)),
        lengths(&|_, limit| limit),
    );
    if below.is_empty() {
        return None;
    }
    let diagnostic = Diagnostic::new(
        Code::GapBelowLimit,
        format!(
            "slide {:?}: the gap of the layout is {} and has to be more than {}, the length of \
             its shortest item taken away",
            slide.key,
            given.join(" and "),
            limits.join(" and ")
        ),
    )
    .actual(given.join(", "))
    .expected(limits.into_iter().map(|limit| format!("more than {limit}")));
    let placed = |item: &&PlanNode| laid.nodes.get(&item.key).is_some_and(|n| n.in_flow);
    Some((diagnostic, node.children().iter().filter(placed).collect()))
}

/// `layout-items-overflow`: the items the flow of `node` places need more room than the layout
/// has inside its padding; with the items that reach past it.
fn overflowing<'p>(
    slide: &Slide<'_>,
    laid: &Laid<PlanKey>,
    node: &'p PlanNode,
) -> Option<(Diagnostic, Vec<&'p PlanNode>)> {
    let room = laid.content(&node.key)?;
    let over = laid.overflow(&node.key);
    if over.is_empty() {
        return None;
    }
    let needed: Vec<String> = over
        .iter()
        .map(|o| length(&room, o.axis, o.length))
        .collect();
    let given: Vec<String> = over.iter().map(|o| length(&room, o.axis, 0)).collect();
    let past = |item: &&PlanNode| {
        let placed = laid.nodes.get(&item.key).is_some_and(|n| n.in_flow);
        let frame = laid.frames.get(&item.key).filter(|_| placed);
        frame.is_some_and(|frame| {
            over.iter().any(|o| {
                let ((from, to), (start, end)) = (room.span(o.axis), frame.span(o.axis));
                start < from || end > to
            })
        })
    };
    let diagnostic = Diagnostic::new(
        Code::LayoutItemsOverflow,
        format!(
            "slide {:?}: the items of the layout need {} where it has room for {}",
            slide.key,
            needed.join(" and "),
            given.join(" and ")
        ),
    )
    .actual(needed.join(", "))
    .expected(given);
    Some((diagnostic, node.children().iter().filter(past).collect()))
}

/// `layout-items-shrunk`: items the flow of `node` laid out shorter than they are written, for
/// want of room; with those items.
fn shrunk<'p>(
    slide: &Slide<'_>,
    laid: &Laid<PlanKey>,
    node: &'p PlanNode,
) -> Option<(Diagnostic, Vec<&'p PlanNode>)> {
    let shrunk = laid.shrunk_in(&node.key);
    let axis = shrunk.first()?.axis;
    let lengths = |of: fn(&Shrunk<PlanKey>) -> i64| -> Vec<String> {
        shrunk.iter().map(|s| cm(of(s))).collect()
    };
    let (given, written) = (lengths(|s| s.laid), lengths(|s| s.authored));
    let diagnostic = Diagnostic::new(
        Code::LayoutItemsShrunk,
        format!(
            "slide {:?}: the layout has no room for its items at the lengths they are written \
             in {}: {} laid out at {}",
            slide.key,
            way(axis),
            written.join(", "),
            given.join(", ")
        ),
    )
    .actual(given.join(", "))
    .expected(written);
    let items = node.children().iter();
    let items = items.filter(|item| shrunk.iter().any(|s| s.key == item.key));
    Some((diagnostic, items.collect()))
}

/// Where the elements drawn for `node` are in the slide's shape tree: the node itself, or what
/// a `Box` nothing is drawn for holds.
fn drawn(plan: &PartPlan, node: &PlanNode) -> Vec<Vec<usize>> {
    match (plan.drawn_at(node), &node.kind) {
        (Some(at), _) => vec![at.to_vec()],
        (None, NodeKind::Container(items)) => {
            items.iter().flat_map(|item| drawn(plan, item)).collect()
        }
        (None, NodeKind::Leaf(_)) => Vec::new(),
    }
}
