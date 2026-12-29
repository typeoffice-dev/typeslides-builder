//! Chart parts read into the deck with their chart style, chart colors, user shapes and
//! theme override parts.

use typecore_model::parts::{Chart, ChartDrawing};

use super::Reading;
use super::extended_chart::{CHART_COLOR_STYLE_2012, CHART_STYLE_2012};
use crate::Root;
use crate::assemble::rel;
use typecore_package::DrawingRoot;

impl Reading<'_> {
    /// The index of the chart part `name` in the deck, read on first sight.
    pub(super) fn chart(&mut self, name: &str) -> Option<usize> {
        if let Some(i) = self.charts.get(name) {
            return Some(*i);
        }
        let Some(Root::Drawing(DrawingRoot::Chart(chart))) = self.root(name) else {
            self.dropped
                .push(format!("{name}: a chart part the model does not type"));
            return None;
        };
        let mut chart = Chart {
            chart: (**chart).clone(),
            ..Chart::default()
        };
        let named_drawing = chart
            .chart
            .user_shapes
            .as_ref()
            .and_then(|u| u.r_id.clone());
        for r in self.rels(name).unwrap_or_default() {
            let kind = r.kind.as_str();
            if kind == rel::CHART_STYLE || kind == CHART_STYLE_2012 {
                match self.copied_alone(&r.target).ok().flatten() {
                    Some(Root::Drawing(DrawingRoot::ChartStyle(s))) => {
                        chart.style = Some((**s).clone())
                    }
                    _ => self
                        .dropped
                        .push(format!("{name}: {}: no typed chart style", r.target)),
                }
                continue;
            }
            if kind == rel::CHART_COLOR_STYLE || kind == CHART_COLOR_STYLE_2012 {
                match self.copied_alone(&r.target).ok().flatten() {
                    Some(Root::Drawing(DrawingRoot::ChartColorStyle(c))) => {
                        chart.colors = Some((**c).clone())
                    }
                    _ => self
                        .dropped
                        .push(format!("{name}: {}: no typed chart colors", r.target)),
                }
                continue;
            }
            if kind == rel::THEME_OVERRIDE {
                match self.copied_alone(&r.target).ok().flatten() {
                    Some(Root::Drawing(DrawingRoot::ThemeOverride(o))) => {
                        chart.theme_override = Some((**o).clone())
                    }
                    _ => self
                        .dropped
                        .push(format!("{name}: {}: no typed theme override", r.target)),
                }
                continue;
            }
            if kind == rel::CHART_USER_SHAPES {
                // PowerPoint draws a chart's user shapes only when `c:userShapes` names the
                // drawing: PowerPoint 16.113.4 for Mac drew none of a drawing the chart only
                // relates (`testing/powerpoint-probes/vrt-variants`, `user-shapes`).
                if named_drawing.as_deref() == Some(r.id.as_str()) {
                    chart.user_shapes = self.chart_drawing(name, &r.target);
                } else {
                    self.dropped.push(format!(
                        "{name}: {}: a user shapes drawing the chart does not name, which \
                         PowerPoint does not draw",
                        r.target
                    ));
                }
                continue;
            }
            // The workbook and pictures are files of the deck like any other.
            if let Some(own) = self.own(name, &r) {
                chart.rels.push(own);
            }
        }
        // The package writer names the drawing's relationship itself.
        chart.chart.user_shapes = None;
        let index = self.deck.charts.len();
        self.deck.charts.push(chart.into());
        self.charts.insert(name.to_string(), index);
        Some(index)
    }

    /// The user shapes part `target` of chart `name` with its own relationships, or
    /// `None` (listed) when it is not a typed chart drawing.
    fn chart_drawing(&mut self, name: &str, target: &str) -> Option<ChartDrawing> {
        let copied = self.copied(target).ok().flatten();
        let Some(Root::Drawing(DrawingRoot::ChartDrawing(drawing))) = copied else {
            self.dropped
                .push(format!("{name}: {target}: no typed chart drawing"));
            return None;
        };
        let drawing = (**drawing).clone();
        let mut rels = Vec::new();
        for r in self.rels(target).unwrap_or_default() {
            if let Some(own) = self.own(target, &r) {
                rels.push(own);
            }
        }
        Some(ChartDrawing { drawing, rels })
    }
}
