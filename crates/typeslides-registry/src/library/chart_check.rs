//! The chart checks (`docs/design/agent-authoring.md`, chart checks): what a library chart
//! refuses once its residue is merged into its expansion.

use std::collections::BTreeMap;

use super::js;
use typecore_registry::node::{Node, Prop};

/// The library charts the chart checks read.
const CHARTS: &[&str] = &[
    "BarChart",
    "LineChart",
    "PieChart",
    "AreaChart",
    "ScatterChart",
    "RadarChart",
];

/// The value at `path` among `props`.
fn at<'p>(props: &'p BTreeMap<String, Prop>, path: &[&str]) -> Option<&'p Prop> {
    let (first, rest) = path.split_first()?;
    let value = props.get(*first)?;
    if rest.is_empty() {
        return Some(value);
    }
    match value {
        Prop::Object(o) => at(o, rest),
        _ => None,
    }
}

/// The objects a field holds: one object, or each object of a list.
fn entries(value: Option<&Prop>) -> Vec<&BTreeMap<String, Prop>> {
    match value {
        Some(Prop::Object(o)) => vec![o],
        Some(Prop::List(items)) => items
            .iter()
            .filter_map(|i| match i {
                Prop::Object(o) => Some(o),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// A number written bare, as text or as `{ val }`.
fn number(value: &Prop) -> Option<f64> {
    match value {
        Prop::Number(n) => Some(*n),
        Prop::String(s) => s.trim().parse().ok(),
        Prop::Object(o) => o.get("val").and_then(number),
        _ => None,
    }
}

/// The axis ids a chart group plots on, in order.
fn plotted_axes(group: &BTreeMap<String, Prop>) -> Vec<i64> {
    match group.get("axId") {
        Some(Prop::List(ids)) => ids.iter().filter_map(number).map(|n| n as i64).collect(),
        Some(one) => number(one).map(|n| n as i64).into_iter().collect(),
        None => Vec::new(),
    }
}

/// The cells a series' categories come from: its category or x values' formula.
fn category_area(series: &BTreeMap<String, Prop>) -> Option<String> {
    ["cat", "xVal"].iter().find_map(|field| {
        let source = match series.get(*field)? {
            Prop::Object(o) => o,
            _ => return None,
        };
        ["strRef", "numRef", "multiLvlStrRef"]
            .iter()
            .find_map(|r| match at(source, &[r, "f"])? {
                Prop::String(f) => Some(f.clone()),
                _ => None,
            })
    })
}

/// The chart checks (`docs/design/agent-authoring.md`, chart checks) over a library
/// chart's expansion with its residue merged: a bar chart whose value axis starts above 0
/// unless the call states `truncatedAxis`, and a secondary axis whose categories are not
/// the primary axis's.
pub(super) fn check(
    component: &str,
    props: &BTreeMap<String, Prop>,
    expanded: &Node,
) -> Result<(), String> {
    if !CHARTS.contains(&component) {
        return Ok(());
    }
    let Some(Prop::Object(plot)) = at(&expanded.props, &["chart", "plotArea"]) else {
        return Ok(());
    };
    let truncated = props.get("truncatedAxis").is_some_and(js::truthy);
    if component == "BarChart" && !truncated {
        for axis in entries(plot.get("valAx")) {
            if let Some(min) = at(axis, &["scaling", "min"]).and_then(number)
                && min > 0.0
            {
                return Err(format!(
                    "its value axis starts at {min}, above 0, so a bar's length no longer shows \
                     its value: state truncatedAxis to cut the axis on purpose"
                ));
            }
        }
    }
    let groups: Vec<&BTreeMap<String, Prop>> = plot
        .iter()
        .filter(|(k, _)| k.ends_with("Chart"))
        .flat_map(|(_, v)| entries(Some(v)))
        .collect();
    let Some((primary, others)) = groups.split_first() else {
        return Ok(());
    };
    let primary_axes = plotted_axes(primary);
    let Some(primary_area) = entries(primary.get("ser"))
        .into_iter()
        .find_map(category_area)
    else {
        return Ok(());
    };
    for group in others {
        if plotted_axes(group) == primary_axes {
            continue;
        }
        for series in entries(group.get("ser")) {
            if let Some(area) = category_area(series)
                && area != primary_area
            {
                return Err(format!(
                    "its secondary axis plots the categories {area} where the primary axis \
                     plots {primary_area}: show them as two charts"
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::PRESENTATION_COMPONENTS;
    use crate::Registry;
    use typecore_registry::node::object;
    use typecore_registry::{Code, Node, Prop};

    fn chart(component: &str, extra: &[(&str, Prop)]) -> Node {
        let series = object([
            ("name", "Revenue".into()),
            (
                "values",
                Prop::List(vec![Prop::Number(3.0), Prop::Number(5.0)]),
            ),
        ]);
        let mut node = Node::new(component)
            .prop("categories", Prop::List(vec!["Q1".into(), "Q2".into()]))
            .prop("series", Prop::List(vec![series]));
        for (k, v) in extra {
            node = node.prop(k, v.clone());
        }
        node
    }

    /// A library call's residue for the root's `key`, given in `shape`.
    fn shape(key: &str, value: Prop) -> (&'static str, Prop) {
        ("shape", object([(key, value)]))
    }

    /// Residue that starts the value axis at `min`.
    fn axis_from(min: f64) -> (&'static str, Prop) {
        shape(
            "chart",
            object([(
                "plotArea",
                object([(
                    "valAx",
                    object([(
                        "scaling",
                        object([("min", object([("val", Prop::Number(min))]))]),
                    )]),
                )]),
            )]),
        )
    }

    fn refused(node: &Node) -> Option<String> {
        match Registry::new(&PRESENTATION_COMPONENTS).expand(node) {
            Ok(_) => None,
            Err(d) => {
                assert_eq!(d.code, Code::LibraryInvalid, "{d}");
                Some(d.message)
            }
        }
    }

    #[test]
    fn a_bar_chart_whose_value_axis_starts_above_0_needs_truncated_axis() {
        let message = refused(&chart("BarChart", &[axis_from(2.0)])).expect("refused");
        assert!(message.contains("truncatedAxis"), "{message}");
        assert_eq!(refused(&chart("BarChart", &[axis_from(0.0)])), None);
        assert_eq!(
            refused(&chart(
                "BarChart",
                &[axis_from(2.0), ("truncatedAxis", Prop::Bool(true))]
            )),
            None
        );
        // A line's height is no length: a line chart takes any minimum.
        assert_eq!(refused(&chart("LineChart", &[axis_from(2.0)])), None);
    }

    #[test]
    fn truncated_axis_writes_nothing() {
        let plain = Registry::new(&PRESENTATION_COMPONENTS)
            .expand(&chart("BarChart", &[]))
            .unwrap();
        let stated = Registry::new(&PRESENTATION_COMPONENTS)
            .expand(&chart("BarChart", &[("truncatedAxis", Prop::Bool(true))]))
            .unwrap();
        assert_eq!(plain, stated);
    }

    /// Residue that adds a line group on a secondary axis pair over the cells `categories`.
    fn secondary_over(categories: &str) -> (&'static str, Prop) {
        let series = object([
            ("idx", object([("val", Prop::Number(1.0))])),
            ("order", object([("val", Prop::Number(1.0))])),
            (
                "cat",
                object([("strRef", object([("f", categories.into())]))]),
            ),
        ]);
        shape(
            "chart",
            object([(
                "plotArea",
                object([(
                    "lineChart",
                    object([
                        ("ser", Prop::List(vec![series])),
                        (
                            "axId",
                            Prop::List(vec![
                                object([("val", Prop::Number(3.0))]),
                                object([("val", Prop::Number(4.0))]),
                            ]),
                        ),
                    ]),
                )]),
            )]),
        )
    }

    #[test]
    fn a_secondary_axis_over_other_categories_is_refused() {
        let message =
            refused(&chart("BarChart", &[secondary_over("Sheet1!$A$2:$A$9")])).expect("refused");
        assert!(message.contains("secondary axis"), "{message}");
        assert_eq!(
            refused(&chart("BarChart", &[secondary_over("Sheet1!$A$2:$A$3")])),
            None
        );
    }
}
