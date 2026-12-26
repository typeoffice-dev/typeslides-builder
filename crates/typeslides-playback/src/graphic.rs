//! Effects on parts of a chart (`p:graphicEl`/`a:chart`): the chart builds (`p:bldGraphic`,
//! `a:bldChart`), which play one effect per series, category or point
//! (`docs/design/playback.md`, 「차트와 다이어그램의 빌드」), and on a shape's background (`p:bg`),
//! its fill and its line without its words (「도형의 배경」).
//!
//! A chart part and a shape's background are drawn by the groups the render keys per point, per
//! run of the chart's background and per shape when [`RenderOptions::graphic_parts`] asks for them. A diagram's element
//! (`a:dgm`) is not a target: PowerPoint 16.114 plays a SmartArt built by element as the diagram
//! at rest, which the timeline reports.
//!
//! [`RenderOptions::graphic_parts`]: typeslides_render::RenderOptions::graphic_parts

use typecore_model::schema::a;
use typeslides_render::{ChartPart, GraphicPartBox};

use crate::targets::Target;

/// `a:chart@seriesIdx` and `@categoryIdx` naming the chart's background (`bldStep="gridLegend"`).
const BACKGROUND: i64 = -3;
/// `a:chart@seriesIdx` or `@categoryIdx` naming every series or category.
const EVERY: i64 = -4;

/// A part of a graphic frame's chart: the frame (`p:spTgt@spid`), `series` and `category` as
/// `a:chart` states them, and its build step. The background of a shape is named as a chart's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GraphicTarget {
    pub shape: String,
    series: i64,
    category: i64,
    step: a::ChartBuildStep,
}

impl GraphicTarget {
    /// The chart part `a:chart` names in the frame `shape`; `None` when it states no step.
    pub fn read(shape: &str, chart: &a::AnimationChartElement) -> Option<Self> {
        Some(Self {
            shape: shape.to_owned(),
            series: chart.series_idx.unwrap_or(-1),
            category: chart.category_idx.unwrap_or(-1),
            step: chart.bld_step.clone()?,
        })
    }

    /// The background of `shape` (`p:bg`).
    pub fn background(shape: &str) -> Self {
        Self {
            shape: shape.to_owned(),
            series: BACKGROUND,
            category: BACKGROUND,
            step: a::ChartBuildStep::GridLegend,
        }
    }

    /// Whether the part is what stands under the others.
    pub fn is_background(&self) -> bool {
        self.step == a::ChartBuildStep::GridLegend
    }

    /// The id behaviours name the part by, never a shape's `p:cNvPr@id`.
    pub fn id(&self) -> String {
        format!(
            "{}#part:{}:{}:{:?}",
            self.shape, self.series, self.category, self.step
        )
    }

    /// The target the part names among `boxes`, the parts the slide's drawing keyed, in the
    /// frame `shape` targets; `None` when the drawing keys none of it.
    pub fn resolve(&self, shape: &Target, boxes: &[GraphicPartBox]) -> Option<Target> {
        let wanted = |b: &GraphicPartBox| b.shape == shape.key && self.covers(&b.part);
        let mut covered = boxes.iter().filter(|b| wanted(b));
        let first = covered.next()?;
        let parts = covered.map(|b| b.key.clone()).collect();
        Some(Target {
            key: first.key.clone(),
            parts,
            rest: shape.rest,
        })
    }

    /// Whether a drawn part is one this target names.
    fn covers(&self, drawn: &ChartPart) -> bool {
        let (series, category, step) = (&self.series, &self.category, &self.step);
        let matches = |want: i64, got: Option<usize>| {
            want == EVERY || got.is_some_and(|g| i64::try_from(g).is_ok_and(|g| g == want))
        };
        match (drawn, step) {
            (ChartPart::Background, a::ChartBuildStep::GridLegend) => true,
            (ChartPart::Background, _) => false,
            (ChartPart::Point { .. }, a::ChartBuildStep::GridLegend) => false,
            (ChartPart::Point { .. }, a::ChartBuildStep::AllPts) => true,
            (
                ChartPart::Point {
                    series: s,
                    category: c,
                },
                _,
            ) => *series != BACKGROUND && matches(*series, *s) && matches(*category, *c),
        }
    }
}
