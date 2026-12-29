//! An extended chart frame as the `ExtendedChart` that makes the extended chart part and
//! its chart style and chart colors parts.

use typecore_model::parts::ExtendedChart;

use super::Printer;
use typecore_registry::node::{Child, Node, Prop};

/// The URI of the graphic data that shows an extended chart.
pub(super) const CHARTEX_URI: &str = "http://schemas.microsoft.com/office/drawing/2014/chartex";

impl Printer<'_> {
    pub(super) fn extended_chart(&mut self, frame: Node, chart: &ExtendedChart) -> Node {
        let xml = typecore_ooxml::write_fragment(&chart.chart, "cx:chartSpace");
        self.unnamed("an extended chart", &xml, &chart.rels);
        let printed = self.node(&chart.chart, "cx:chartSpace", &chart.rels);
        let mut out = Node::new("ExtendedChart");
        out.key = frame.key.clone();
        out.props = printed.props;
        out.children = printed.children;
        if let Some(style) = &chart.style {
            let style = self.node(style, "cs:chartStyle", &[]);
            out.children.push(Child::from(style));
        }
        if let Some(colors) = &chart.colors {
            let colors = self.node(colors, "cs:colorStyle", &[]);
            out.children.push(Child::from(colors));
        }
        if let Some(theme_override) = &chart.theme_override {
            let theme_override = self.theme_override(theme_override);
            out.children.push(Child::from(theme_override));
        }
        let mut frame_props = frame.props;
        frame_props.remove("graphic");
        out.props
            .insert("graphicFrame".into(), Prop::Object(frame_props));
        out
    }
}
