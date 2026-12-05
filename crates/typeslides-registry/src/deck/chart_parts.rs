//! The parts a chart component writes beside its chart part from its children: the chart
//! style and chart colors parts of a `Chart` or an `ExtendedChart`, and a `Chart`'s user
//! shapes drawing.

use typecore_model::schema::cs;
use typecore_ooxml::Bound;

use super::Builder;
use typecore_registry::diagnostic::Code;
use typecore_registry::node::{Child, Node};

impl Builder<'_> {
    /// Takes out of `space`'s children one node of each of `components`, in that order,
    /// leaving the rest; a second node of one of them is reported. `owner` names the
    /// chart component for the finding (`a Chart`).
    pub(super) fn take_part_children<const N: usize>(
        &mut self,
        key: &str,
        owner: &str,
        space: &mut Node,
        components: [&str; N],
    ) -> [Option<Node>; N] {
        let mut taken: [Option<Node>; N] = std::array::from_fn(|_| None);
        let mut rest = Vec::new();
        for child in std::mem::take(&mut space.children) {
            let at = match &child {
                Child::Node(n) => components.iter().position(|c| *c == n.component),
                Child::Text(_) => None,
            };
            match (at, child) {
                (Some(i), Child::Node(n)) => {
                    if taken[i].is_some() {
                        self.finding(
                            Code::ChildCount,
                            &n,
                            format!("{key}: {owner} has one {}", components[i]),
                        );
                    }
                    taken[i] = Some(n.into_inner());
                }
                (_, other) => rest.push(other),
            }
        }
        space.children = rest.into();
        taken
    }

    /// The chart style and chart colors parts written by `style` and `colors`, children of
    /// the chart `key`. Neither part refers to a file.
    pub(super) fn chart_style_parts(
        &mut self,
        key: &str,
        style: Option<Node>,
        colors: Option<Node>,
    ) -> (Option<cs::ChartStyle>, Option<cs::ColorStyle>) {
        let style = style.map(|n| {
            let ct = <cs::ChartStyle as Bound>::binding().ct;
            let (style, rels) = self.part::<cs::ChartStyle>(ct, "cs:chartStyle", &n, key);
            if !rels.is_empty() {
                self.finding(
                    Code::ValueInvalid,
                    &n,
                    format!("{key}: a chart style refers to no file"),
                );
            }
            style
        });
        let colors = colors.map(|n| {
            let ct = <cs::ColorStyle as Bound>::binding().ct;
            let (colors, rels) = self.part::<cs::ColorStyle>(ct, "cs:colorStyle", &n, key);
            if !rels.is_empty() {
                self.finding(
                    Code::ValueInvalid,
                    &n,
                    format!("{key}: chart colors refer to no file"),
                );
            }
            colors
        });
        (style, colors)
    }
}
