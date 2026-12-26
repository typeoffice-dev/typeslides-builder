//! A run filled with a pattern, a picture or a group fill, against what
//! PowerPoint 16.113.4 for Mac drew (`testing/powerpoint-probes/fills-and-shadows`).

use typecore_draw::{Affine, Item, Paint, Point};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};

use super::{Fonts, all, para, render, runs, text_shape};
use crate::slide::{Rendered, render_slide};
use crate::test_support::{Fixture, four_colour_png};
use crate::units::PX_PER_PT;

/// The pattern each glyph run of `drawn` is filled with, with the map from
/// the pattern's space to the slide.
fn patterns(drawn: &Rendered) -> Vec<Affine> {
    all(drawn)
        .into_iter()
        .filter_map(|(at, item)| match item {
            Item::Glyphs(run) => match run.fill.as_ref().map(|f| &f.paint) {
                Some(Paint::Pattern(p)) => Some(at.then(p.transform)),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

#[test]
fn a_picture_filled_run_is_stretched_over_its_lines_box() {
    // PowerPoint stretched the picture from the line's first character as
    // wide as its words and 1.2 of the size tall from the line's top.
    let blip =
        r#"><a:blipFill><a:blip r:embed="rIdP"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>"#;
    let fonts = Fonts::new();
    let drawn = render_slide(
        &Fixture {
            slide: text_shape("rect", "", &para(blip, "HH")),
            assets: vec![("media/four.png".into(), four_colour_png())],
            slide_rels: vec![Relationship {
                id: "rIdP".into(),
                kind: RelKind::Image,
                target: RelTarget::Asset("media/four.png".into()),
            }],
            ..Fixture::default()
        }
        .deck(),
        0,
        &fonts.options(),
    )
    .expect("a slide");
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
    let maps = patterns(&drawn);
    assert!(!maps.is_empty(), "the glyphs take the picture");
    let words_end = all(&drawn)
        .into_iter()
        .filter_map(|(at, item)| match item {
            Item::Glyphs(run) => run
                .glyphs()
                .iter()
                .map(|g| {
                    at.apply(Point::new(run.origin().x + g.x + g.advance, 0.0))
                        .x
                })
                .reduce(f64::max),
            _ => None,
        })
        .fold(0.0, f64::max);
    let size = 18.0 * PX_PER_PT;
    let near = |a: Point, b: (f64, f64)| (a.x - b.0).abs() < 0.5 && (a.y - b.1).abs() < 0.5;
    for map in maps {
        let top_left = map.apply(Point::new(0.0, 0.0));
        let bottom_right = map.apply(Point::new(1.0, 1.0));
        // The default insets: 0.1 in at the left, 0.05 in at the top.
        assert!(near(top_left, (9.6, 4.8)), "{top_left:?}");
        assert!(
            near(bottom_right, (words_end, 4.8 + 1.2 * size)),
            "{bottom_right:?} for words ending at {words_end}"
        );
    }
}

#[test]
fn a_pattern_filled_runs_cells_lie_on_the_slides_grid() {
    // Three boxes a third of a tile apart drew one phase on the slide.
    let pattern = r#"><a:pattFill prst="lgCheck"><a:fgClr><a:srgbClr val="FF0000"/></a:fgClr><a:bgClr><a:srgbClr val="0000FF"/></a:bgClr></a:pattFill>"#;
    let shape = text_shape("rect", "", &para(pattern, "HH"));
    let moved = shape.replace(r#"<a:off x="0" y="0"/>"#, r#"<a:off x="31750" y="9525"/>"#);
    assert_ne!(shape, moved);
    let mut maps = patterns(&render(shape));
    maps.extend(patterns(&render(moved)));
    assert!(maps.len() >= 2, "{maps:?}");
    let cell = 4.0 / 3.0;
    for map in maps {
        let origin = map.apply(Point::new(0.0, 0.0));
        let one = map.apply(Point::new(1.0, 1.0));
        assert!(origin.x.abs() < 1e-6 && origin.y.abs() < 1e-6, "{map:?}");
        assert!(
            (one.x - cell).abs() < 1e-6 && (one.y - cell).abs() < 1e-6,
            "{map:?}"
        );
    }
}

#[test]
fn a_group_filled_run_draws_nothing() {
    // In a green group, the group's fill is not laid on the words.
    let e = 9525;
    let words = text_shape("rect", "", &para("><a:grpFill/>", "HH"));
    let group = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="5" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{0}" cy="{1}"/><a:chOff x="0" y="0"/><a:chExt cx="{0}" cy="{1}"/></a:xfrm><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></p:grpSpPr>{words}</p:grpSp>"#,
        400 * e,
        200 * e,
    );
    for slide in [group, words] {
        let drawn = render(slide);
        assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
        assert!(runs(&drawn).is_empty(), "{:?}", runs(&drawn));
    }
}

#[test]
fn a_picture_fill_naming_no_file_draws_no_glyphs() {
    // PowerPoint drew its missing-picture cross and none of the words.
    let blip = r#"><a:blipFill><a:blip r:embed="rId99"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>"#;
    let drawn = render(text_shape("rect", "", &para(blip, "HH")));
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
    assert!(runs(&drawn).is_empty(), "{:?}", runs(&drawn));
}
