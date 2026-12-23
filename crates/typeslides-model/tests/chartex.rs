//! An extended chart part read into what it draws (SlideGlance 1's chartex parser tests,
//! and the bounds on what a series reads from its caches).

use typecore_color::Rgb;
use typecore_model::chartex::{
    AxisScaling, BinRule, ChartExData, ChartExKind, DoubleOrAuto, IntervalClosedSide, MAX_LEVELS,
    MAX_POINTS, ParentLabelLayout, QuartileMethod, SeriesLayout, read,
};
use typecore_model::schema::cx;
use typeslides_model::deck::Deck;
use typeslides_model::read_part;
use typeslides_model::resolve::Scope;

use crate::common;

/// A deck and an extended chart part, which [`Held::data`] reads.
struct Held {
    deck: Deck,
    space: cx::ChartSpace,
}

impl Held {
    fn data(&self) -> ChartExData<'_> {
        let scope = Scope::slide(&self.deck, 0).expect("the slide");
        read(&scope.theme(), &self.space)
            .expect("its colours resolve")
            .expect("a chart")
    }
}

const SCHEME: &str = concat!(
    r#"<a:dk1><a:srgbClr val="000000"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1>"#,
    r#"<a:dk2><a:srgbClr val="808080"/></a:dk2><a:lt2><a:srgbClr val="808080"/></a:lt2>"#,
    r#"<a:accent1><a:srgbClr val="4472C4"/></a:accent1><a:accent2><a:srgbClr val="ED7D31"/></a:accent2>"#,
    r#"<a:accent3><a:srgbClr val="A5A5A5"/></a:accent3><a:accent4><a:srgbClr val="FFC000"/></a:accent4>"#,
    r#"<a:accent5><a:srgbClr val="5B9BD5"/></a:accent5><a:accent6><a:srgbClr val="70AD47"/></a:accent6>"#,
    r#"<a:hlink><a:srgbClr val="808080"/></a:hlink><a:folHlink><a:srgbClr val="808080"/></a:folHlink>"#,
);

/// A chart space of `data`, a plot area region of `region` and axes `axes`.
fn space(data: &str, region: &str, axes: &str) -> Held {
    let deck = common::Fixture {
        clr_scheme: Some(SCHEME.into()),
        ..common::Fixture::default()
    }
    .deck();
    let xml = format!(
        concat!(
            r#"<cx:chartSpace xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
            r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" "#,
            r#"xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex">"#,
            r#"<cx:chartData><cx:externalData r:id="rId1" cx:autoUpdate="0"/>{}</cx:chartData>"#,
            r#"<cx:chart><cx:plotArea><cx:plotAreaRegion>{}</cx:plotAreaRegion>{}</cx:plotArea>"#,
            r#"<cx:legend pos="b" align="ctr" overlay="0"/></cx:chart></cx:chartSpace>"#,
        ),
        data, region, axes
    );
    let space = read_part(xml.as_bytes()).expect("an extended chart part");
    Held { deck, space }
}

const VALUES: &str = concat!(
    r#"<cx:data id="0"><cx:strDim type="cat"><cx:f>Sheet1!$A$2:$A$3</cx:f>"#,
    r#"<cx:lvl ptCount="2"><cx:pt idx="0">Leaf</cx:pt><cx:pt idx="1">Other</cx:pt></cx:lvl>"#,
    r#"<cx:lvl ptCount="2"><cx:pt idx="0">Root</cx:pt><cx:pt idx="1">Root</cx:pt></cx:lvl></cx:strDim>"#,
    r#"<cx:numDim type="val"><cx:f dir="row">Sheet1!$B$2:$B$3</cx:f>"#,
    r#"<cx:lvl ptCount="2" formatCode="General"><cx:pt idx="0">240</cx:pt><cx:pt idx="1">-12.5</cx:pt>"#,
    r#"</cx:lvl></cx:numDim></cx:data>"#,
);

#[test]
fn a_waterfall_keeps_its_data_its_subtotals_and_its_axes() {
    let held = space(
        VALUES,
        concat!(
            r#"<cx:series layoutId="waterfall" uniqueId="{A}"><cx:tx><cx:txData>"#,
            r#"<cx:f>Sheet1!$B$1</cx:f><cx:v>Value</cx:v></cx:txData></cx:tx>"#,
            r#"<cx:dataLabels pos="outEnd"><cx:visibility seriesName="0" categoryName="0" value="1"/>"#,
            r#"</cx:dataLabels><cx:dataId val="0"/><cx:layoutPr><cx:visibility connectorLines="0"/>"#,
            r#"<cx:subtotals><cx:idx val="0"/><cx:idx val="1"/></cx:subtotals></cx:layoutPr></cx:series>"#,
        ),
        concat!(
            r#"<cx:axis id="0"><cx:catScaling gapWidth="0.5"/><cx:tickLabels/></cx:axis>"#,
            r#"<cx:axis id="1" hidden="1"><cx:valScaling max="auto" min="-50" majorUnit="25"/>"#,
            r#"<cx:majorGridlines/><cx:majorTickMarks type="out"/><cx:tickLabels/></cx:axis>"#,
        ),
    );
    let chart = held.data();
    assert_eq!(chart.kind(), Some(ChartExKind::Waterfall));
    assert_eq!(chart.theme.accents[1], Rgb::new(0xED, 0x7D, 0x31));
    assert_eq!(chart.theme.background, Rgb::new(0xFF, 0xFF, 0xFF));
    let series = &chart.series[0];
    assert_eq!(series.name, "Value");
    assert_eq!(series.points.levels.len(), 2, "both category levels");
    assert_eq!(series.points.levels[1][0], "Root");
    assert_eq!(series.points.category(1), "Other");
    assert_eq!(series.points.values, vec![Some(240.0), Some(-12.5)]);
    assert_eq!(series.points.format_code.as_deref(), Some("General"));
    assert_eq!(series.layout_properties.subtotals, vec![0, 1]);
    assert_eq!(
        series.layout_properties.visibility.connector_lines,
        Some(false)
    );
    let labels = series.data_labels.as_ref().expect("labels");
    assert_eq!(labels.format.visibility.and_then(|v| v.value), Some(true));
    assert!(labels.shows_values());
    assert_eq!(chart.axes.len(), 2);
    assert_eq!(
        chart.axes[0].scaling,
        AxisScaling::Category {
            gap_width: Some(DoubleOrAuto::Value(0.5))
        }
    );
    assert_eq!(
        chart.axes[1].scaling,
        AxisScaling::Value {
            max: Some(DoubleOrAuto::Auto),
            min: Some(DoubleOrAuto::Value(-50.0)),
            major_unit: Some(DoubleOrAuto::Value(25.0)),
            minor_unit: None,
        }
    );
    assert!(chart.axes[1].hidden);
    assert!(chart.axes[1].major_gridlines.is_some());
    assert!(chart.axes[1].tick_labels);
    assert!(!chart.axes[1].shows_labels());
    assert!(chart.legend.is_some());
}

/// The layout properties of the first series of a chart whose region is `region`.
fn layout_of(region: &str) -> (Option<ChartExKind>, Held) {
    let held = space(VALUES, region, "");
    (held.data().kind(), held)
}

#[test]
fn each_layout_reads_its_own_properties() {
    let (kind, treemap) = layout_of(
        r#"<cx:series layoutId="treemap"><cx:dataId val="0"/><cx:layoutPr><cx:parentLabelLayout val="banner"/></cx:layoutPr></cx:series>"#,
    );
    assert_eq!(kind, Some(ChartExKind::Treemap));
    assert_eq!(
        treemap.data().series[0]
            .layout_properties
            .parent_label_layout,
        Some(ParentLabelLayout::Banner)
    );

    let (kind, _) = layout_of(r#"<cx:series layoutId="sunburst"/>"#);
    assert_eq!(kind, Some(ChartExKind::Sunburst));
    let (kind, _) = layout_of(r#"<cx:series layoutId="funnel"/>"#);
    assert_eq!(kind, Some(ChartExKind::Funnel));

    let (kind, histogram) = layout_of(
        r#"<cx:series layoutId="clusteredColumn"><cx:layoutPr><cx:binning intervalClosed="r" underflow="auto" overflow="300"><cx:binSize>25</cx:binSize></cx:binning></cx:layoutPr></cx:series>"#,
    );
    assert_eq!(kind, Some(ChartExKind::Histogram));
    let data = histogram.data();
    let binning = data.series[0]
        .layout_properties
        .binning
        .as_ref()
        .expect("binning");
    assert_eq!(binning.interval_closed, Some(IntervalClosedSide::R));
    assert_eq!(binning.underflow, Some(DoubleOrAuto::Auto));
    assert_eq!(binning.overflow, Some(DoubleOrAuto::Value(300.0)));
    assert_eq!(binning.bins, Some(BinRule::Size(25.0)));

    // The `val` attribute form PowerPoint writes, beside the text form the schema states.
    for (rule, expected) in [
        (r#"<cx:binCount val="5"/>"#, BinRule::Count(5)),
        (r#"<cx:binSize val="10"/>"#, BinRule::Size(10.0)),
        (r#"<cx:binCount>7</cx:binCount>"#, BinRule::Count(7)),
    ] {
        let (_, counted) = layout_of(&format!(
            r#"<cx:series layoutId="clusteredColumn"><cx:layoutPr><cx:binning intervalClosed="r">{rule}</cx:binning></cx:layoutPr></cx:series>"#
        ));
        assert_eq!(
            counted.data().series[0]
                .layout_properties
                .binning
                .as_ref()
                .and_then(|b| b.bins),
            Some(expected),
            "{rule}"
        );
    }

    // A Pareto chart: a clusteredColumn series counted as it stands and a paretoLine
    // series it owns.
    let (kind, pareto) = layout_of(concat!(
        r#"<cx:series layoutId="clusteredColumn" uniqueId="{B}"><cx:dataId val="0"/>"#,
        r#"<cx:layoutPr><cx:aggregation/></cx:layoutPr><cx:axisId>0</cx:axisId><cx:axisId>1</cx:axisId></cx:series>"#,
        r#"<cx:series layoutId="paretoLine" ownerIdx="0" formatIdx="1"><cx:axisId>2</cx:axisId></cx:series>"#,
    ));
    assert_eq!(kind, Some(ChartExKind::Pareto));
    let data = pareto.data();
    assert!(data.series[0].layout_properties.aggregation);
    assert_eq!(data.series[1].layout, SeriesLayout::ParetoLine);
    assert_eq!(data.series[1].owner_index, Some(0));

    let (kind, box_whisker) = layout_of(
        r#"<cx:series layoutId="boxWhisker"><cx:layoutPr><cx:visibility meanLine="0" meanMarker="1" nonoutliers="0" outliers="1"/><cx:statistics quartileMethod="exclusive"/></cx:layoutPr></cx:series>"#,
    );
    assert_eq!(kind, Some(ChartExKind::BoxWhisker));
    let data = box_whisker.data();
    let layout = &data.series[0].layout_properties;
    assert_eq!(layout.quartile_method, Some(QuartileMethod::Exclusive));
    assert_eq!(layout.visibility.mean_marker, Some(true));
    assert_eq!(layout.visibility.outliers, Some(true));

    let (kind, _) = layout_of(
        r#"<cx:series layoutId="regionMap"><cx:layoutPr><cx:regionLabelLayout val="showAll"/></cx:layoutPr></cx:series>"#,
    );
    assert_eq!(kind, Some(ChartExKind::RegionMap));
}

#[test]
fn a_point_count_the_deck_states_is_read_as_far_as_the_cap() {
    let data = concat!(
        r#"<cx:data id="0"><cx:strDim type="cat"><cx:lvl ptCount="3000000"><cx:pt idx="0">a</cx:pt>"#,
        r#"<cx:pt idx="2999999">z</cx:pt></cx:lvl></cx:strDim><cx:numDim type="val">"#,
        r#"<cx:lvl ptCount="3000000"><cx:pt idx="0">1</cx:pt><cx:pt idx="1">NaN</cx:pt></cx:lvl></cx:numDim></cx:data>"#,
    );
    let held = space(
        data,
        r#"<cx:series layoutId="funnel"><cx:dataId val="0"/></cx:series>"#,
        "",
    );
    let chart = held.data();
    let points = &chart.series[0].points;
    assert_eq!(points.values.len(), MAX_POINTS);
    assert!(points.levels[0].len() <= MAX_POINTS);
    assert_eq!(points.value(0), Some(1.0));
    assert_eq!(points.value(1), None, "a value that is not a finite number");
}

#[test]
fn the_levels_a_series_reads_are_capped() {
    let levels: String = (0..MAX_LEVELS * 4)
        .map(|d| format!(r#"<cx:lvl ptCount="1"><cx:pt idx="0">l{d}</cx:pt></cx:lvl>"#))
        .collect();
    let data = format!(
        r#"<cx:data id="0"><cx:strDim type="cat">{levels}</cx:strDim><cx:numDim type="val"><cx:lvl ptCount="1"><cx:pt idx="0">5</cx:pt></cx:lvl></cx:numDim></cx:data>"#
    );
    let held = space(
        &data,
        r#"<cx:series layoutId="treemap"><cx:dataId val="0"/></cx:series>"#,
        "",
    );
    assert_eq!(held.data().series[0].points.levels.len(), MAX_LEVELS);
}

mod stats {
    use std::time::{Duration, Instant};

    use typecore_model::chartex::{
        Bin, BinRange, BinRule, Binning, DoubleOrAuto, IntervalClosedSide, MAX_BINS,
        QuartileMethod, bins, quartile,
    };

    /// A bound on a whole binning that the unbounded pass misses by orders of magnitude,
    /// generous enough for a loaded machine.
    const BUDGET: Duration = Duration::from_secs(10);

    const CYCLE: [f64; 22] = [
        6.0, 9.0, 11.0, 12.0, 14.0, 15.0, 15.0, 17.0, 18.0, 19.0, 21.0, 22.0, 22.0, 24.0, 27.0,
        29.0, 31.0, 35.0, 38.0, 44.0, 52.0, 61.0,
    ];

    fn between(from: f64, to: f64, from_closed: bool, to_closed: bool) -> BinRange {
        BinRange::Between {
            from,
            to,
            from_closed,
            to_closed,
        }
    }

    #[test]
    fn automatic_bins_are_scott_wide_from_the_minimum() {
        let bins = bins(
            &CYCLE,
            &Binning {
                interval_closed: Some(IntervalClosedSide::R),
                ..Binning::default()
            },
        );
        let ranges: Vec<BinRange> = bins.iter().map(|b| b.range).collect();
        assert_eq!(
            ranges,
            [
                between(6.0, 24.0, true, true),
                between(24.0, 42.0, false, true),
                between(42.0, 60.0, false, true),
                between(60.0, 78.0, false, true),
            ]
        );
        let counts: Vec<f64> = bins.iter().map(|b| b.count).collect();
        assert_eq!(counts, [14.0, 5.0, 2.0, 1.0]);
    }

    #[test]
    fn underflow_and_overflow_gather_the_ends() {
        let bins = bins(
            &CYCLE,
            &Binning {
                interval_closed: Some(IntervalClosedSide::L),
                underflow: Some(DoubleOrAuto::Value(20.0)),
                overflow: Some(DoubleOrAuto::Value(60.0)),
                bins: Some(BinRule::Size(10.0)),
            },
        );
        assert_eq!(
            bins.first(),
            Some(&Bin {
                range: BinRange::Below {
                    bound: 20.0,
                    inclusive: false
                },
                count: 10.0
            })
        );
        assert_eq!(
            bins.last().map(|b| b.range),
            Some(BinRange::Above {
                bound: 60.0,
                inclusive: true
            })
        );
        let total: f64 = bins.iter().map(|b| b.count).sum();
        assert_eq!(total, 22.0, "every value lands in one bin");
    }

    #[test]
    fn exclusive_quartiles_match_the_drawn_box() {
        let q1 = [8.0, 11.0, 12.0, 14.0, 15.0, 17.0, 19.0, 24.0, 41.0];
        let exclusive = QuartileMethod::Exclusive;
        assert_eq!(quartile(&q1, 0.25, &exclusive), Some(11.5));
        assert_eq!(quartile(&q1, 0.5, &exclusive), Some(15.0));
        assert_eq!(quartile(&q1, 0.75, &exclusive), Some(21.5));
        assert_eq!(quartile(&q1, 0.25, &QuartileMethod::Inclusive), Some(12.0));
        assert_eq!(quartile(&[], 0.5, &exclusive), None);
    }

    #[test]
    fn a_histogram_bins_in_time_that_does_not_grow_with_its_bins_times_its_values() {
        let sample: Vec<f64> = (0..4_000_000).map(|i| f64::from(i % 10_007)).collect();
        let binning = Binning {
            bins: Some(BinRule::Size(0.001)),
            ..Binning::default()
        };
        let start = Instant::now();
        let bins = bins(&sample, &binning);
        let elapsed = start.elapsed();
        assert_eq!(bins.len(), MAX_BINS);
        assert!(elapsed < BUDGET, "binned in {elapsed:?}");
    }

    /// The bins `binning` makes of `values` counted the long way: each value tested
    /// against each bin.
    fn counted_by_hand(values: &[f64], binning: &Binning, width: f64) -> Vec<f64> {
        let mut sorted = values.to_vec();
        sorted.sort_by(f64::total_cmp);
        let closed_left = binning.interval_closed == Some(IntervalClosedSide::L);
        let drawn = bins(values, binning);
        let (min, max) = (sorted[0], sorted[sorted.len() - 1]);
        let underflow = binning
            .underflow
            .and_then(DoubleOrAuto::value)
            .filter(|v| *v > min);
        let overflow = binning
            .overflow
            .and_then(DoubleOrAuto::value)
            .filter(|v| *v < max);
        let mut counts = Vec::new();
        let inner =
            drawn.len() - usize::from(underflow.is_some()) - usize::from(overflow.is_some());
        let lo = underflow.unwrap_or(min);
        let is_under = |v: f64| underflow.is_some_and(|u| if closed_left { v < u } else { v <= u });
        let is_over = |v: f64| overflow.is_some_and(|o| if closed_left { v >= o } else { v > o });
        if underflow.is_some() {
            counts.push(sorted.iter().filter(|v| is_under(**v)).count() as f64);
        }
        for i in 0..inner {
            let a = lo + width * i as f64;
            let b = a + width;
            let first = i == 0 && underflow.is_none();
            let last = i + 1 == inner;
            let n = sorted
                .iter()
                .filter(|&&v| {
                    if is_under(v) || is_over(v) {
                        return false;
                    }
                    if closed_left {
                        (v >= a && v < b) || (last && v == b && v >= a)
                    } else {
                        (v > a || (first && v >= a)) && v <= b
                    }
                })
                .count();
            counts.push(n as f64);
        }
        if overflow.is_some() {
            counts.push(sorted.iter().filter(|v| is_over(**v)).count() as f64);
        }
        counts
    }

    #[test]
    fn binary_search_bins_count_what_testing_each_value_counts() {
        let sample: Vec<f64> = (0..300).map(|i| f64::from((i * 37) % 101) / 2.0).collect();
        for closed in [IntervalClosedSide::L, IntervalClosedSide::R] {
            for (underflow, overflow) in [
                (None, None),
                (Some(10.0), None),
                (None, Some(40.0)),
                (Some(10.0), Some(40.0)),
            ] {
                for rule in [BinRule::Count(5), BinRule::Count(8), BinRule::Size(5.0)] {
                    let binning = Binning {
                        interval_closed: Some(closed.clone()),
                        underflow: underflow.map(DoubleOrAuto::Value),
                        overflow: overflow.map(DoubleOrAuto::Value),
                        bins: Some(rule),
                    };
                    let by_search: Vec<f64> =
                        bins(&sample, &binning).iter().map(|b| b.count).collect();
                    let (lo, hi) = (underflow.unwrap_or(0.0), overflow.unwrap_or(50.0));
                    let width = match rule {
                        BinRule::Size(size) => size,
                        BinRule::Count(n) => (hi - lo) / f64::from(n),
                    };
                    let by_hand = counted_by_hand(&sample, &binning, width);
                    assert_eq!(by_search, by_hand, "{binning:?}");
                    let total: f64 = by_search.iter().sum();
                    assert_eq!(total, sample.len() as f64, "{binning:?}");
                }
            }
        }
    }
}
