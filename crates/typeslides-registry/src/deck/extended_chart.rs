//! An `ExtendedChart`: its props other than the frame's make the extended chart part,
//! its chart style, chart colors and theme override children make the parts beside it, and
//! the graphic frame that shows it takes the rest.

use std::collections::BTreeMap;

use typecore_model::held::Held;
use typecore_model::parts::ExtendedChart;
use typecore_model::schema::{cs, cx};
use typecore_ooxml::Bound;

use super::{Builder, FRAME_PROPS};
use typecore_registry::node::{Node, Prop, object};

/// The URI of the graphic data that shows an extended chart.
const CHARTEX_URI: &str = "http://schemas.microsoft.com/office/drawing/2014/chartex";

impl Builder<'_> {
    pub(super) fn extended_chart(&mut self, node: &Node) -> Node {
        let registry = self.registry;
        let index = self.counts().extended_charts;
        let key = format!(
            "chartex:{}",
            node.key.clone().unwrap_or_else(|| index.to_string())
        );
        let space_ct = <cx::ChartSpace as Bound>::binding().ct;
        let style_ct = <cs::ChartStyle as Bound>::binding().ct;
        let colors_ct = <cs::ColorStyle as Bound>::binding().ct;
        let style_component = registry.component_name(style_ct);
        let colors_component = registry.component_name(colors_ct);
        let mut space = node.clone();
        space.component = registry.component_name(space_ct);
        let mut frame_props = BTreeMap::new();
        for k in FRAME_PROPS {
            if let Some(v) = space.props.remove(*k) {
                frame_props.insert(k.to_string(), v);
            }
        }
        let [style, colors, theme_override] = self.take_part_children(
            &key,
            "an ExtendedChart",
            &mut space,
            [&style_component, &colors_component, "ThemeOverride"],
        );
        let theme_override = theme_override.map(|n| self.theme_override(&n, &key));
        let (chart, rels) = self.part::<cx::ChartSpace>(space_ct, "cx:chartSpace", &space, &key);
        let (style, colors) = self.chart_style_parts(&key, style, colors);
        self.extended_charts.push(Held::new(ExtendedChart {
            chart,
            style,
            colors,
            theme_override,
            rels,
        }));
        let target = object([("rId", Prop::String(format!("chartex:{index}")))]);
        self.graphic_frame(node, frame_props, CHARTEX_URI, "cx:chart", target)
    }
}
