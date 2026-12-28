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

use std::collections::BTreeMap;

use typecore_model::schema::a;
use typeslides_render::{ChartPart, GraphicPartBox};

/// `a:chart@seriesIdx` or `@categoryIdx` naming every series or category.
const EVERY: i64 = -4;

/// `a:chart@seriesIdx` and `@categoryIdx` naming the chart's background (`bldStep="gridLegend"`).
const BACKGROUND: i64 = -3;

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

    /// What the part names of a chart; `None` for what no chart draws.
    fn named(&self) -> Option<Named> {
        let one = |index: i64| usize::try_from(index).ok();
        match self.step {
            a::ChartBuildStep::GridLegend => Some(Named::Background),
            a::ChartBuildStep::AllPts => Some(Named::Points),
            _ => match (self.series, self.category) {
                (EVERY, EVERY) => Some(Named::Points),
                (series, EVERY) => Some(Named::Series(one(series)?)),
                (EVERY, category) => Some(Named::Category(one(category)?)),
                (series, category) => Some(Named::Point(one(series)?, one(category)?)),
            },
        }
    }
}

/// What of a chart a build step shows at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Named {
    Background,
    /// Every point, also one that stands for no series or no category.
    Points,
    Series(usize),
    Category(usize),
    Point(usize, usize),
}

impl Named {
    /// Everything that `drawn` is a part of.
    fn holding(drawn: &ChartPart) -> impl Iterator<Item = Self> {
        let (whole, series, category) = match *drawn {
            ChartPart::Background => (Self::Background, None, None),
            ChartPart::Point { series, category } => (Self::Points, series, category),
        };
        [
            Some(whole),
            series.map(Self::Series),
            category.map(Self::Category),
            series.zip(category).map(|(s, c)| Self::Point(s, c)),
        ]
        .into_iter()
        .flatten()
    }
}

/// The groups a slide's charts are drawn in by what a build step names, those of one name in the
/// order they are drawn.
pub(crate) struct PartIndex<'b>(BTreeMap<(&'b str, Named), Vec<&'b GraphicPartBox>>);

impl<'b> PartIndex<'b> {
    /// Of `boxes`, the parts the slide's drawing keyed.
    pub fn of(boxes: &'b [GraphicPartBox]) -> Self {
        let mut out: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for b in boxes {
            for named in Named::holding(&b.part) {
                out.entry((b.shape.as_str(), named)).or_default().push(b);
            }
        }
        Self(out)
    }

    /// The groups that draw what `part` names in the frame keyed `frame`.
    pub fn named<'a>(&'a self, frame: &'a str, part: &GraphicTarget) -> &'a [&'b GraphicPartBox] {
        part.named()
            .and_then(|named| self.0.get(&(frame, named)))
            .map_or(&[], Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use typecore_model::schema::a::ChartBuildStep as S;

    use super::*;

    fn drawn(part: ChartPart, key: &str) -> GraphicPartBox {
        GraphicPartBox {
            shape: "s/0".into(),
            part,
            key: key.into(),
        }
    }

    /// What a build step names is found by its name: the background, every point, a series, a
    /// category, one point.
    #[test]
    fn a_build_step_finds_the_groups_of_what_it_names() {
        let point = |series, category| ChartPart::Point { series, category };
        let boxes = [
            drawn(ChartPart::Background, "back"),
            drawn(point(Some(0), Some(0)), "00"),
            drawn(point(Some(0), Some(1)), "01"),
            drawn(point(Some(1), Some(0)), "10"),
            drawn(point(None, Some(1)), "-1"),
            drawn(point(Some(1), None), "1-"),
            drawn(ChartPart::Background, "legend"),
        ];
        let index = PartIndex::of(&boxes);
        let named = |step: S, series: i64, category: i64| {
            let part = GraphicTarget {
                shape: "4".into(),
                series,
                category,
                step,
            };
            let found = index.named("s/0", &part);
            assert!(index.named("s/1", &part).is_empty(), "another frame");
            found.iter().map(|b| b.key.as_str()).collect::<Vec<_>>()
        };
        assert_eq!(named(S::GridLegend, -3, -3), ["back", "legend"]);
        let points = ["00", "01", "10", "-1", "1-"];
        assert_eq!(named(S::AllPts, EVERY, EVERY), points);
        assert_eq!(named(S::Series, EVERY, EVERY), points);
        assert_eq!(named(S::Series, 0, EVERY), ["00", "01"]);
        assert_eq!(named(S::Category, EVERY, 1), ["01", "-1"]);
        assert_eq!(named(S::PtInSeries, 1, 0), ["10"]);
        assert!(named(S::PtInSeries, 1, 1).is_empty());
        assert!(named(S::Series, -1, EVERY).is_empty());
    }
}
