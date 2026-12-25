//! Where in an imported deck its elements stand, by what the import wrote them as: placed by a
//! `Box`, as a library component, or holding content kept as the package wrote it. The counts
//! of the first two are the metrics' own ([`super::ImportMetrics`]), taken by the same walk.

use typecore_registry::{Child, Node};

/// The component that holds XML no component declares.
const PRESERVED: &str = "Preserved";
/// The component whose branches hold one element for different consumers.
const ALTERNATE: &str = "AlternateContent";

/// One element of an imported slide.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ImportPlace {
    /// The slide's key.
    pub slide: String,
    /// The element's key in its slide; `None` for one that has none.
    pub element: Option<String>,
}

/// The elements of the slides by what the import wrote them as, in the deck's order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportPlaces {
    /// Placed by a `Box`.
    pub boxed: Vec<ImportPlace>,
    /// Written as a library component.
    pub library: Vec<ImportPlace>,
    /// Holding content no component declares, kept as the package wrote it.
    pub kept: Vec<ImportPlace>,
}

/// Whether the frame element `node` holds content kept as written, the frame elements inside it
/// (`is_frame`) left to answer for themselves.
pub(super) fn holds_kept(node: &Node, is_frame: &dyn Fn(&Node) -> bool) -> bool {
    nodes(node).any(|n| n.component == PRESERVED || (!is_frame(n) && holds_kept(n, is_frame)))
}

/// Whether `node` is alternate content one of whose choices is kept as written: the element its
/// fallback holds stands for content the deck cannot edit.
pub(super) fn keeps_a_choice(node: &Node) -> bool {
    let kept = |choice: &Node| nodes(choice).any(|n| n.component == PRESERVED);
    node.component == ALTERNATE && nodes(node).any(|n| n.component == "Choice" && kept(n))
}

fn nodes(node: &Node) -> impl Iterator<Item = &Node> {
    node.children.iter().filter_map(|child| match child {
        Child::Node(n) => Some(&**n),
        Child::Text(_) => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(component: &str, children: Vec<Node>) -> Node {
        children.into_iter().fold(Node::new(component), Node::child)
    }

    fn is_frame(node: &Node) -> bool {
        matches!(node.component.as_str(), "Shape" | "Group")
    }

    #[test]
    fn an_element_answers_for_what_it_holds_and_not_for_the_elements_in_it() {
        let kept = node("Shape", vec![node("P", vec![node("Preserved", vec![])])]);
        assert!(holds_kept(&kept, &is_frame));
        let around = node("Group", vec![kept]);
        assert!(!holds_kept(&around, &is_frame));
        assert!(!holds_kept(&node("Shape", vec![]), &is_frame));
    }

    #[test]
    fn a_choice_kept_as_written_is_told_from_one_that_is_read() {
        let choice = |held| node("Choice", vec![node(held, vec![])]);
        let fallback = || node("Fallback", vec![node("Shape", vec![])]);
        let of = |held| node("AlternateContent", vec![choice(held), fallback()]);
        assert!(keeps_a_choice(&of("Preserved")));
        assert!(!keeps_a_choice(&of("Shape")));
    }
}
