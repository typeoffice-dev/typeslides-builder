//! Extended chart parts read into the deck with their chart style, chart colors and theme
//! override parts.

use typecore_model::held::Held;
use typecore_model::parts::ExtendedChart;

use super::Reading;
use crate::Root;
use crate::assemble::rel;
use typecore_package::DrawingRoot;

/// The chart style and chart colors relationship types MS-ODRAWXML (2.1.1, 2.1.2) gives;
/// the Open XML SDK and PowerPoint write the 2011 ones in [`rel`].
pub(super) const CHART_STYLE_2012: &str =
    "http://schemas.microsoft.com/office/2012/relationships/chartStyle";
pub(super) const CHART_COLOR_STYLE_2012: &str =
    "http://schemas.microsoft.com/office/2012/relationships/chartColorStyle";

impl Reading<'_> {
    /// The index of the extended chart part `name` in the deck, read on first sight.
    pub(super) fn extended_chart(&mut self, name: &str) -> Option<usize> {
        if let Some(i) = self.extended_charts.get(name) {
            return Some(*i);
        }
        let Some(Root::Drawing(DrawingRoot::ExtendedChart(chart))) = self.root(name) else {
            self.dropped.push(format!(
                "{name}: an extended chart part the model does not type"
            ));
            return None;
        };
        let chart = (**chart).clone();
        let mut style = None;
        let mut colors = None;
        let mut rels = Vec::new();
        let related = self.rels(name).unwrap_or_default();
        let theme_override = self.theme_override(&related);
        for r in related {
            let kind = r.kind.as_str();
            if kind == rel::THEME_OVERRIDE {
                continue;
            }
            if kind == rel::CHART_STYLE || kind == CHART_STYLE_2012 {
                match self.copied_alone(&r.target).ok().flatten() {
                    Some(Root::Drawing(DrawingRoot::ChartStyle(s))) => style = Some((**s).clone()),
                    _ => self
                        .dropped
                        .push(format!("{name}: {}: no typed chart style", r.target)),
                }
                continue;
            }
            if kind == rel::CHART_COLOR_STYLE || kind == CHART_COLOR_STYLE_2012 {
                match self.copied_alone(&r.target).ok().flatten() {
                    Some(Root::Drawing(DrawingRoot::ChartColorStyle(c))) => {
                        colors = Some((**c).clone())
                    }
                    _ => self
                        .dropped
                        .push(format!("{name}: {}: no typed chart colors", r.target)),
                }
                continue;
            }
            // The workbook and pictures are files of the deck like any other.
            if let Some(own) = self.own(name, &r) {
                rels.push(own);
            }
        }
        let index = self.deck.extended_charts.len();
        self.deck.extended_charts.push(Held::new(ExtendedChart {
            chart,
            style,
            colors,
            rels,
            theme_override,
        }));
        self.extended_charts.insert(name.to_string(), index);
        Some(index)
    }
}
