//! A cell's fill, the table style's background, and a cell's 3D bevel.

use typecore_draw::{EdgeMode, Paint, Primitive};

use super::*;
use crate::test_support::{encoded_png, with_picture};
use typecore_render::transform::quantized;

fn one_cell(pr: &str, cell: &str) -> String {
    frame_at((0, 0), &tbl(pr, &[96], &[(96, vec![cell.to_owned()])]))
}

#[test]
fn a_cell_with_no_fill_paints_nothing() {
    for cell in [tc("", ""), tc("", &tc_pr("<a:noFill/>"))] {
        let drawn = render(one_cell(">", &cell));
        assert!(fills(&drawn).is_empty(), "{cell}");
    }
}

/// A solid cell is one crisp rectangle over its box: cells meet each other,
/// and antialiased edges would show the slide through a seam.
#[test]
fn a_solid_cell_is_one_crisp_rectangle_over_its_box() {
    let drawn = render(one_cell(">", &tc("", &tc_pr(&solid("FF0000")))));
    let fills = fills(&drawn);
    assert_eq!(
        fills,
        vec![(colour("FF0000"), Rect::new(0.0, 0.0, 96.0, 96.0))]
    );
    let crisp = everything(&drawn)
        .into_iter()
        .any(|(_, i)| matches!(i, Item::Path(p) if p.fill.is_some() && p.edges == EdgeMode::Crisp));
    assert!(crisp);
}

/// A table style naming no part for a cell fills nothing, and a style ID
/// nothing defines is no style.
#[test]
fn a_style_id_nothing_defines_fills_nothing() {
    let drawn = render(one_cell(
        r#"firstRow="1"><a:tableStyleId>not-a-real-guid</a:tableStyleId>"#,
        &tc("", ""),
    ));
    assert!(fills(&drawn).is_empty());
}

/// The style's part fills a cell that states no fill, and the cell's own
/// fill wins over it.
#[test]
fn a_cells_own_fill_wins_over_the_styles() {
    let style = inline_style(&format!(
        "<a:wholeTbl><a:tcStyle><a:fill>{}</a:fill></a:tcStyle></a:wholeTbl>",
        solid("4472C4")
    ));
    let rows = vec![(96, vec![tc("", ""), tc("", &tc_pr(&solid("FF0000")))])];
    let drawn = render(frame_at(
        (0, 0),
        &tbl(&format!(">{style}"), &[96, 96], &rows),
    ));
    let colours: Vec<_> = fills(&drawn).into_iter().map(|(c, _)| c).collect();
    assert_eq!(colours, vec![colour("4472C4"), colour("FF0000")]);
}

/// `a:tblBg` lies under every cell.
#[test]
fn a_styles_background_lies_under_the_cells() {
    let style = inline_style(&format!(
        "<a:tblBg><a:fill>{}</a:fill></a:tblBg><a:wholeTbl><a:tcStyle><a:fill>{}</a:fill></a:tcStyle></a:wholeTbl>",
        solid("4472C4"),
        solid("DDDDDD")
    ));
    let rows = vec![(96, vec![tc("", ""), tc("", "")])];
    let drawn = render(frame_at(
        (0, 0),
        &tbl(&format!(">{style}"), &[96, 96], &rows),
    ));
    let fills = fills(&drawn);
    assert_eq!(
        fills[0],
        (colour("4472C4"), Rect::new(0.0, 0.0, 192.0, 96.0))
    );
    assert_eq!(fills[1].0, colour("DDDDDD"));
}

/// The table's own `a:tblPr` fill lies under the cells and takes the style's background's
/// place (`testing/powerpoint-probes/not-drawn`, `pattern`).
#[test]
fn a_tables_own_fill_lies_under_the_cells_in_place_of_the_styles_background() {
    let style = inline_style(&format!(
        "<a:tblBg><a:fill>{}</a:fill></a:tblBg>",
        solid("4472C4")
    ));
    let rows = vec![(96, vec![tc("", ""), tc("", &tc_pr(&solid("DDDDDD")))])];
    let drawn = render(frame_at(
        (0, 0),
        &tbl(&format!(">{}{style}", solid("FF0000")), &[96, 96], &rows),
    ));
    let fills = fills(&drawn);
    assert_eq!(
        fills,
        vec![
            (colour("FF0000"), Rect::new(0.0, 0.0, 192.0, 96.0)),
            (colour("DDDDDD"), Rect::new(96.0, 0.0, 96.0, 96.0)),
        ]
    );
}

/// A table's own effect list casts its shadow behind the table, and an effect container
/// leaves the table undrawn (`testing/powerpoint-probes/not-drawn`, `same-table-effects`).
#[test]
fn a_tables_own_effects_shadow_it_or_leave_it_undrawn() {
    let shadow = r#"<a:outerShdw blurRad="0" dist="101600" dir="2700000" algn="tl"><a:srgbClr val="FF0000"/></a:outerShdw>"#;
    let rows = || vec![(96, vec![tc("", &tc_pr(&solid("C0E0FF")))])];
    let listed = render(frame_at(
        (0, 0),
        &tbl(
            &format!("><a:effectLst>{shadow}</a:effectLst>"),
            &[96],
            &rows(),
        ),
    ));
    let filtered = everything(&listed)
        .into_iter()
        .filter(|(_, i)| matches!(i, Item::Group(g) if g.filter.is_some()))
        .count();
    assert_eq!(filtered, 1, "the shadow is a filtered copy of the table");
    assert_eq!(fills(&listed).len(), 2, "the copy and the cell");
    let dag = render(frame_at(
        (0, 0),
        &tbl(
            &format!(r#"><a:effectDag><a:cont type="sib">{shadow}</a:cont></a:effectDag>"#),
            &[96],
            &rows(),
        ),
    ));
    assert_eq!(dag.list.items.len(), 1, "the slide's background alone");
}

/// A patterned cell lays its tiles on the slide's grid, as a shape does:
/// saved as PDF, PowerPoint drew a table at (275, 377) pt with patterned
/// cells on the same 8 pt grid as the shapes around it.
#[test]
fn a_patterned_cell_tiles_from_the_slides_grid() {
    let pattern = r#"<a:pattFill prst="ltDnDiag"><a:fgClr><a:srgbClr val="000000"/></a:fgClr><a:bgClr><a:srgbClr val="FFFFFF"/></a:bgClr></a:pattFill>"#;
    let at = |pt: i64| pt * 4 / 3;
    let slide = frame_at(
        (at(276), at(378)),
        &tbl(">", &[96], &[(96, vec![tc("", &tc_pr(pattern))])]),
    );
    let drawn = render(slide);
    let (_, pattern) = everything(&drawn)
        .into_iter()
        .find_map(|(a, i)| match i {
            Item::Path(p) => match p.fill.as_ref().map(|f| &f.paint) {
                Some(Paint::Pattern(pat)) => Some((a, pat.clone())),
                _ => None,
            },
            _ => None,
        })
        .expect("a patterned cell");
    let (x, y) = (at(276) as f64, at(378) as f64);
    let px = 4.0 / 3.0;
    assert_eq!(
        pattern.transform,
        quantized(Affine::translate(-x, -y).then(Affine::scale(px, px)))
    );
}

/// PowerPoint 16.114 aligned the tiles of a picture in every cell by the cell's own size, from the
/// corner of the table, in tables read from the left and from the right: tiles aligned at the top
/// left make one grid over the cells (`testing/powerpoint-probes/theme-overrides`, `tiles`).
#[test]
fn a_picture_tiled_in_the_cells_is_aligned_by_each_cell_from_the_tables_corner() {
    let (columns, heights) = ([97, 61], [41, 53]);
    let (rgb, eight) = (png::ColorType::Rgb, png::BitDepth::Eight);
    let picture = encoded_png(20, 10, rgb, eight, &[0; 20 * 10 * 3]);
    for (algn, align) in [("tl", (0.0, 0.0)), ("ctr", (0.5, 0.5)), ("br", (1.0, 1.0))] {
        for props in [">", r#" rtl="1">"#] {
            let tile = format!(
                r#"<a:blipFill><a:blip r:embed="rIdP"/><a:tile tx="28575" ty="0" sx="100000" sy="100000" flip="none" algn="{algn}"/></a:blipFill>"#
            );
            let cell = || tc("", &tc_pr(&tile));
            let rows: Vec<_> = heights.map(|h| (h, vec![cell(), cell()])).into();
            let mut fixture = with_picture(frame_at((40, 30), &tbl(props, &columns, &rows)));
            fixture.assets[0].1.clone_from(&picture);
            let options = RenderOptions::default();
            let drawn = render_slide(&fixture.deck(), 0, &options).expect("a slide");
            let corners: Vec<_> = everything(&drawn)
                .into_iter()
                .filter_map(|(at, item)| match item {
                    Item::Path(path) => match path.fill.as_ref().map(|fill| &fill.paint) {
                        Some(Paint::Pattern(pattern)) => {
                            let tile = pattern.tile();
                            let corner = Point::new(tile.x, tile.y);
                            Some((at.then(pattern.transform).apply(corner), tile))
                        }
                        _ => None,
                    },
                    _ => None,
                })
                .collect();
            let cells = heights.iter().flat_map(|h| columns.map(|w| (w, *h)));
            assert_eq!(corners.len(), 4);
            for ((corner, tile), (w, h)) in corners.into_iter().zip(cells) {
                let first = (
                    40.0 + align.0 * (w as f64 - tile.width) + 3.0,
                    30.0 + align.1 * (h as f64 - tile.height),
                );
                let steps = [
                    (corner.x - first.0) / tile.width,
                    (corner.y - first.1) / tile.height,
                ];
                assert!(
                    steps.iter().all(|s| (s - s.round()).abs() < 1e-6),
                    "{algn} {props} {w} by {h}: {steps:?}"
                );
            }
        }
    }
}

/// A table style whose whole table has a `a:cell3D` with a `bevel` of
/// `bevel` and `material`.
fn bevel_style(bevel: &str, material: &str) -> String {
    inline_style(&format!(
        r#"<a:wholeTbl><a:tcStyle><a:fill>{}</a:fill><a:cell3D prstMaterial="{material}"><a:bevel prst="{bevel}"/><a:lightRig rig="threePt" dir="t"/></a:cell3D></a:tcStyle></a:wholeTbl>"#,
        solid("4472C4")
    ))
}

/// A cell under [`bevel_style`].
fn styled_bevel(bevel: &str, material: &str) -> String {
    one_cell(&format!(">{}", bevel_style(bevel, material)), &tc("", ""))
}

/// A cell's own `a:cell3D` lit from `dir`, of `material`, over a fill.
fn own_bevel(dir: &str, material: &str) -> String {
    tc(
        "",
        &tc_pr(&format!(
            r#"<a:cell3D prstMaterial="{material}"><a:bevel prst="circle"/><a:lightRig rig="threePt" dir="{dir}"/></a:cell3D>{}"#,
            solid("4472C4")
        )),
    )
}

/// The items under the table's group: what a scene adds is told apart by
/// them.
fn drawn_items(drawn: &Rendered) -> String {
    format!("{:?}", table_group(drawn).items)
}

#[test]
fn a_styles_cell_3d_lights_the_cell_over_its_face() {
    let flat = render(one_cell(">", &tc("", &tc_pr(&solid("4472C4")))));
    let lit = render(styled_bevel("circle", "plastic"));
    assert!(lit.approximated.is_empty(), "{:?}", lit.approximated);
    // The face is drawn as before under the band, lit, and not crisp.
    let paths = |d: &Rendered| {
        everything(d)
            .into_iter()
            .filter(|(_, i)| matches!(i, Item::Path(_)))
            .count()
    };
    assert!(
        paths(&lit) > paths(&flat),
        "the bevel's band is drawn over the face"
    );
    let filtered = everything(&lit)
        .into_iter()
        .any(|(_, i)| matches!(i, Item::Group(g) if g.filter.is_some()));
    assert!(filtered, "the face is lit");
}

/// The cell's own bevel wins over the style's: the style lights from the
/// top and the cell from the left.
#[test]
fn a_cells_own_bevel_wins_over_its_styles() {
    let styled = styled_bevel("circle", "warmMatte");
    let own = render(one_cell(
        &format!(">{}", bevel_style("circle", "warmMatte")),
        &own_bevel("l", "warmMatte"),
    ));
    assert_ne!(drawn_items(&render(styled)), drawn_items(&own));
}

/// PowerPoint drew a table style's `a:cell3D` naming metal, plastic,
/// warmMatte or no material with the same pixels, and the same metal on a
/// cell's own `a:tcPr` as a metal shape.
#[test]
fn a_styles_material_draws_as_warm_matte_and_a_cells_own_is_read() {
    let styled = |m: &str| drawn_items(&render(styled_bevel("circle", m)));
    assert_eq!(styled("metal"), styled("warmMatte"));
    assert_eq!(styled("plastic"), styled("warmMatte"));
    let own = |m: &str| drawn_items(&render(one_cell(">", &own_bevel("t", m))));
    assert_ne!(own("metal"), own("warmMatte"));
    assert_eq!(own("warmMatte"), styled("metal"));
}

#[test]
fn the_side_a_rig_lights_from_turns_the_bevel() {
    let from = |dir: &str| render(one_cell(">", &own_bevel(dir, "warmMatte")));
    let (top, right) = (from("t"), from("r"));
    assert_ne!(drawn_items(&top), drawn_items(&right));
    assert!(right.approximated.is_empty(), "{:?}", right.approximated);
}

/// A rig side or a bevel the schema does not name draws the default in its
/// place, as on a shape.
#[test]
fn a_token_the_schema_does_not_name_reads_as_its_default() {
    for (unknown, known) in [
        (
            render(one_cell(">", &own_bevel("sideways", "warmMatte"))),
            render(one_cell(">", &own_bevel("t", "warmMatte"))),
        ),
        (
            render(styled_bevel("octagon", "warmMatte")),
            render(styled_bevel("circle", "warmMatte")),
        ),
    ] {
        assert!(
            unknown.approximated.is_empty(),
            "{:?}",
            unknown.approximated
        );
        assert!(unknown.not_drawn.is_empty(), "{:?}", unknown.not_drawn);
        assert_eq!(drawn_items(&unknown), drawn_items(&known));
    }
}

/// A table style's `a:tblBg` effects shadow a table stating none of its own, an effect
/// container leaves it undrawn, and the table's own list takes the style's place
/// (`testing/powerpoint-probes/unprobed-rows`, `effects` slides 2, 4 and 6).
#[test]
fn a_styles_background_effects_shadow_a_table_stating_none() {
    let shadow = |rgb: &str| {
        format!(
            r#"<a:outerShdw blurRad="0" dist="101600" dir="2700000" algn="tl"><a:srgbClr val="{rgb}"/></a:outerShdw>"#
        )
    };
    let styled = |effect: &str| {
        inline_style(&format!(
            "<a:tblBg><a:fill>{}</a:fill>{effect}</a:tblBg>",
            solid("FFFF00")
        ))
    };
    let listed_effect = format!(
        "<a:effect><a:effectLst>{}</a:effectLst></a:effect>",
        shadow("0000FF")
    );
    let rows = || vec![(96, vec![tc("", "")])];
    let floods = |drawn: &Rendered| -> Vec<ResolvedColor> {
        everything(drawn)
            .into_iter()
            .filter_map(|(_, i)| match i {
                Item::Group(g) => g.filter.as_ref(),
                _ => None,
            })
            .flat_map(|f| f.primitives().to_vec())
            .filter_map(|p| match p {
                Primitive::Flood { color } => Some(color),
                _ => None,
            })
            .collect()
    };
    let listed = render(frame_at(
        (0, 0),
        &tbl(&format!(">{}", styled(&listed_effect)), &[96], &rows()),
    ));
    assert_eq!(floods(&listed), vec![colour("0000FF")]);
    let dag = render(frame_at(
        (0, 0),
        &tbl(
            &format!(
                ">{}",
                styled(&format!(
                    "<a:effect><a:effectDag>{}</a:effectDag></a:effect>",
                    shadow("0000FF")
                ))
            ),
            &[96],
            &rows(),
        ),
    ));
    assert_eq!(dag.list.items.len(), 1, "the slide's background alone");
    let own = render(frame_at(
        (0, 0),
        &tbl(
            &format!(
                "><a:effectLst>{}</a:effectLst>{}",
                shadow("FF0000"),
                styled(&listed_effect)
            ),
            &[96],
            &rows(),
        ),
    ));
    assert_eq!(floods(&own), vec![colour("FF0000")]);
}
