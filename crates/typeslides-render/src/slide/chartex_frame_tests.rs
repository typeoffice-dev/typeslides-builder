//! An extended chart drawn in its frame on a slide, and a region map drawn from the picture
//! PowerPoint saved in the frame's `mc:Fallback` (SlideGlance 1's `chartex_fallback.rs`).

use typecore_font::AdvanceGrid;
use typecore_model::parts::ExtendedChart;
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_render::test_support::chartex::{data_of, plot, space};
use typecore_render::test_support::drawn::{filled, stroked};
use typeslides_model::deck::Deck;

use crate::slide::drawer_tests::text::{Fonts, runs};
use crate::test_support::{Fixture, four_colour_png, pictures};
use crate::{Approximated, NotDrawn, RenderOptions, Rendered, render_slide};

/// A graphic frame showing the extended chart its slide relates as `rId9`.
const FRAME: &str = concat!(
    r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="3" name="Chart 3"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>"#,
    r#"<p:xfrm><a:off x="914400" y="914400"/><a:ext cx="2743200" cy="1828800"/></p:xfrm>"#,
    r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/drawing/2014/chartex">"#,
    r#"<cx:chart xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex" "#,
    r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="rId9"/>"#,
    r#"</a:graphicData></a:graphic></p:graphicFrame>"#,
);

/// `FRAME` as PowerPoint writes a frame it made: in an `mc:Choice` requiring the extended
/// chart namespace, with a picture of the chart, related as `rIdP`, in the `mc:Fallback`.
fn with_fallback_picture() -> String {
    format!(
        concat!(
            r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
            r#"<mc:Choice xmlns:cx1="http://schemas.microsoft.com/office/drawing/2015/9/8/chartex" Requires="cx1">{}</mc:Choice>"#,
            r#"<mc:Fallback><p:pic><p:nvPicPr><p:cNvPr id="3" name="Chart 3"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>"#,
            r#"<p:blipFill><a:blip r:embed="rIdP"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>"#,
            r#"<p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="2743200" cy="1828800"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic></mc:Fallback></mc:AlternateContent>"#,
        ),
        FRAME
    )
}

/// A slide showing `frame`, whose relationship names the deck's first extended chart, a
/// chart of one series of `layout` over 40, -15 and 25, and whose `rIdP` names a picture.
fn slide_with(frame: &str, layout: &str) -> Rendered {
    let f = Fixture {
        slide: frame.to_owned(),
        assets: vec![("media/p.png".into(), four_colour_png())],
        slide_rels: vec![
            Relationship {
                id: "rId9".to_owned(),
                kind: RelKind::ExtendedChart,
                target: RelTarget::ExtendedChart(0),
            },
            Relationship {
                id: "rIdP".to_owned(),
                kind: RelKind::Image,
                target: RelTarget::Asset("media/p.png".into()),
            },
        ],
        ..Fixture::default()
    };
    let mut deck = f.deck();
    deck.extended_charts.push(
        ExtendedChart {
            chart: space(
                &data_of(&[], &[40.0, -15.0, 25.0]),
                &plot(layout, "", ""),
                "",
            ),
            ..ExtendedChart::default()
        }
        .into(),
    );
    render_slide(&deck, 0, &RenderOptions::default()).expect("a slide")
}

#[test]
fn a_region_map_draws_the_picture_powerpoint_saved_of_it() {
    let drawn = slide_with(&with_fallback_picture(), "regionMap");
    assert_eq!(pictures(&drawn.list.items).len(), 1);
    assert!(
        drawn.not_drawn.iter().all(|n| n.what != "a region map (its geography is Bing Maps content, which the Bing Maps terms forbid storing or redistributing)"),
        "{:?}",
        drawn.not_drawn
    );
    assert_eq!(
        drawn.approximated,
        [Approximated {
            key: "slide/0".into(),
            what: "a region map, drawn from the picture PowerPoint saved of it (its geography is Bing Maps content, which the Bing Maps terms forbid storing or redistributing)",
        }]
    );
}

#[test]
fn a_chart_the_renderer_draws_ignores_its_fallback_picture() {
    let drawn = slide_with(&with_fallback_picture(), "waterfall");
    assert!(pictures(&drawn.list.items).is_empty());
    assert_eq!(filled(&drawn.list.items, "4472C4").len(), 2);
    assert!(drawn.approximated.is_empty(), "{:?}", drawn.approximated);
}

/// A slide showing `FRAME`, whose relationship names the deck's first extended chart: that of
/// [`deck_of`], or no part.
fn slide_of(layout: &str, with_part: bool) -> Rendered {
    let mut deck = deck_of(layout);
    if !with_part {
        deck.extended_charts.clear();
    }
    render_slide(&deck, 0, &RenderOptions::default()).expect("a slide")
}

/// A deck whose slide shows its first extended chart in `FRAME`, a chart of one series of `layout` over
/// 40, -15 and 25.
fn deck_of(layout: &str) -> Deck {
    let f = Fixture {
        slide: FRAME.to_owned(),
        slide_rels: vec![Relationship {
            id: "rId9".to_owned(),
            kind: RelKind::ExtendedChart,
            target: RelTarget::ExtendedChart(0),
        }],
        ..Fixture::default()
    };
    let mut deck = f.deck();
    deck.extended_charts.push(
        ExtendedChart {
            chart: space(
                &data_of(&[], &[40.0, -15.0, 25.0]),
                &plot(layout, "", ""),
                "",
            ),
            ..ExtendedChart::default()
        }
        .into(),
    );
    deck
}

/// The letters of an extended chart advance by eighths of a point as those of a shape do: PowerPoint
/// 16.114 for Mac stood the last letter of `Leads` in 8 pt Calibri 15.5 pt from the first, where the
/// letters' own widths sum to 15.38.
#[test]
fn the_letters_of_an_extended_chart_advance_by_eighths_of_a_point() {
    let fonts = Fonts::new();
    let drawn = render_slide(&deck_of("waterfall"), 0, &fonts.options()).expect("a slide");
    let runs = runs(&drawn);
    let letters = runs.iter().flat_map(|run| run.glyphs());
    let steps: Vec<f64> = letters
        .map(|letter| letter.advance / AdvanceGrid::Eighths.step_px())
        .collect();
    assert!(!steps.is_empty());
    let whole = |steps: &f64| (steps - steps.round()).abs() < 1e-6;
    assert!(steps.iter().all(whole), "{steps:?}");
}

#[test]
fn an_extended_charts_frame_draws_its_chart() {
    let drawn = slide_of("waterfall", true);
    let items = &drawn.list.items;
    // The increase in accent1 and the decrease in accent2 of the Office theme, both
    // outlined in bg1.
    assert_eq!(filled(items, "4472C4").len(), 2);
    assert_eq!(filled(items, "ED7D31").len(), 1);
    assert!(stroked(items, "FFFFFF").len() >= 3);
    assert_eq!(
        drawn.not_drawn,
        [NotDrawn {
            key: "slide/0".into(),
            what: "chart text (no fonts given to draw it in)",
        }]
    );
}

#[test]
fn a_region_map_is_reported_rather_than_drawn() {
    let drawn = slide_of("regionMap", true);
    assert!(filled(&drawn.list.items, "4472C4").is_empty());
    assert_eq!(
        drawn.not_drawn,
        [NotDrawn {
            key: "slide/0".into(),
            what: "a region map (its geography is Bing Maps content, which the Bing Maps terms forbid storing or redistributing)",
        }]
    );
}

#[test]
fn a_frame_whose_part_is_not_in_the_deck_is_reported() {
    let drawn = slide_of("waterfall", false);
    assert_eq!(
        drawn.not_drawn,
        [NotDrawn {
            key: "slide/0".into(),
            what: "an extended chart whose part is not in the document",
        }]
    );
}
