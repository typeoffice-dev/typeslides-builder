//! A shape's text drawn end to end from decks written as XML, in DejaVu
//! Sans registered as the theme's Calibri.

mod effect_move;
mod fill;
mod links;
mod mirrored;
mod path_mode;

use std::sync::Arc;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Affine, GlyphRun, Item, Paint, PathItem, Point};
use typecore_font::{BufferFontResolver, CjkPlatform, FontFace, FontMapping};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};

use crate::slide::{RenderOptions, Rendered, render_slide};
use crate::test_support::{Fixture, four_colour_png, pixels_of, rect_shape, xml};
use crate::units::PX_PER_PT;

pub(crate) fn dejavu() -> FontFace {
    let bytes = crate::typecore_dir::fixture_face("DejaVuSans.ttf");
    FontFace::from_bytes(bytes, 0).expect("DejaVu Sans parses")
}

/// The faces every test draws in: DejaVu Sans as Calibri and Arial.
pub(crate) struct Fonts {
    pub(super) resolver: BufferFontResolver,
    mapping: FontMapping,
}

impl Fonts {
    pub(crate) fn new() -> Self {
        let mut resolver = BufferFontResolver::new();
        resolver.insert("Calibri", dejavu());
        resolver.insert("Arial", dejavu());
        Self::of(resolver)
    }

    /// The faces `resolver` holds and nothing else.
    pub(crate) fn of(resolver: BufferFontResolver) -> Self {
        Self {
            resolver,
            mapping: FontMapping::new(),
        }
    }

    pub(crate) fn options(&self) -> RenderOptions<'_> {
        RenderOptions {
            text: Some(typecore_render::text::TextFonts {
                resolver: &self.resolver,
                mapping: &self.mapping,
                platform: CjkPlatform::Other,
            }),
            ..RenderOptions::default()
        }
    }
}

pub(super) fn colour(hex: &str) -> ResolvedColor {
    ResolvedColor::new(Rgb::from_hex(hex).expect("a colour"), 1.0)
}

/// A 400 by 200 px rectangle at the origin holding `paragraphs`, its
/// `a:bodyPr` stating `body_pr`, `geometry` its preset.
pub(crate) fn text_shape(geometry: &str, body_pr: &str, paragraphs: &str) -> String {
    rect_shape(2, (0, 0, 400, 200), "", "")
        .replace(r#"prst="rect""#, &format!(r#"prst="{geometry}""#))
        .replace(
            "</p:sp>",
            &format!("<p:txBody><a:bodyPr {body_pr}/><a:lstStyle/>{paragraphs}</p:txBody></p:sp>"),
        )
}

/// One paragraph of one run of `text` stating `r_pr` inside `a:rPr`.
pub(crate) fn para(r_pr: &str, text: &str) -> String {
    format!(
        r#"<a:p><a:r><a:rPr lang="en-US" sz="1800" {r_pr}</a:rPr><a:t>{text}</a:t></a:r></a:p>"#
    )
}

pub(crate) fn render(slide: String) -> Rendered {
    render_in(slide, &Fonts::new())
}

/// `slide` drawn in `fonts`.
pub(crate) fn render_in(slide: String, fonts: &Fonts) -> Rendered {
    render_slide(
        &Fixture {
            slide,
            ..Fixture::default()
        }
        .deck(),
        0,
        &fonts.options(),
    )
    .expect("a slide")
}

/// Every item at any depth, with the composed transform of the groups
/// above it.
pub(crate) fn walk<'i>(items: &'i [Item], at: Affine, out: &mut Vec<(Affine, &'i Item)>) {
    for item in items {
        out.push((at, item));
        if let Item::Group(g) = item {
            walk(&g.items, at.then(g.transform), out);
        }
    }
}

pub(crate) fn all(drawn: &Rendered) -> Vec<(Affine, &Item)> {
    let mut out = Vec::new();
    walk(&drawn.list.items, Affine::IDENTITY, &mut out);
    out
}

pub(crate) fn runs(drawn: &Rendered) -> Vec<&GlyphRun> {
    all(drawn)
        .into_iter()
        .filter_map(|(_, i)| match i {
            Item::Glyphs(run) => Some(run),
            _ => None,
        })
        .collect()
}

pub(super) fn fill_colour(run: &GlyphRun) -> Option<ResolvedColor> {
    match run.fill.as_ref().map(|f| &f.paint) {
        Some(Paint::Solid(c)) => Some(*c),
        _ => None,
    }
}

/// How far across the slide the first words of `slide` begin.
fn begins_across(slide: String) -> f64 {
    all(&render(slide))
        .into_iter()
        .find_map(|(at, item)| match item {
            Item::Glyphs(run) => Some(at.apply(run.origin()).x),
            _ => None,
        })
        .expect("a run")
}

#[test]
fn a_shapes_text_is_drawn_as_glyph_runs_in_the_faces_that_shaped_it() {
    let drawn = render(text_shape("rect", "", &para(">", "Hi")).replace(
        "</a:prstGeom>",
        r#"</a:prstGeom><a:solidFill><a:srgbClr val="DDDDDD"/></a:solidFill>"#,
    ));
    assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
    let runs = runs(&drawn);
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].text(), "Hi");
    assert_eq!(runs[0].glyphs().len(), 2);
    assert!((runs[0].size() - 18.0 * PX_PER_PT).abs() < 1e-9);
    // The face table and the faces agree index for index.
    assert_eq!(drawn.faces.as_slice().len(), drawn.list.faces().len());
    let face = drawn.list.face(runs[0].face()).expect("a face");
    assert_eq!(face.family, "DejaVu Sans");
    assert_eq!(face.weight, 400);
    let drawn_face = &drawn.faces.as_slice()[runs[0].face().index()];
    assert_eq!(drawn_face.family_name().as_deref(), Some("DejaVu Sans"));
    // The words are drawn inside the shape's group, over its face.
    let Item::Group(shape) = &drawn.list.items[1] else {
        panic!("the shape's group");
    };
    assert!(matches!(shape.items[0], Item::Path(_)));
    assert!(matches!(shape.items.last(), Some(Item::Group(_))));
}

/// A body stating `forceAA` draws the same runs, keeping no characters for the backends that
/// carry them (`testing/powerpoint-probes/text-gaps`, `wordart-flags`).
#[test]
fn a_body_drawn_as_shapes_keeps_no_text_layer() {
    let plain = render(text_shape("rect", "", &para(">", "Hi")));
    let shapes = render(text_shape("rect", r#"forceAA="1""#, &para(">", "Hi")));
    let (plain, shapes) = (runs(&plain), runs(&shapes));
    assert_eq!(plain.len(), 1);
    assert!(plain[0].text_layer);
    assert_eq!(shapes.len(), 1);
    assert!(!shapes[0].text_layer);
    assert_eq!(plain[0].glyphs(), shapes[0].glyphs());
}

/// Text no stage gives a fill is drawn opaque black, whatever the theme's
/// `dk1` holds (`testing/powerpoint-probes`, color-readings); a stated
/// colour is drawn as stated, and `a:noFill` draws nothing.
#[test]
fn unstated_text_is_opaque_black_and_stated_text_its_own_colour() {
    let unstated = render(text_shape("rect", "", &para(">", "x")));
    assert_eq!(fill_colour(runs(&unstated)[0]), Some(colour("000000")));
    let red = render(text_shape(
        "rect",
        "",
        &para(
            r#"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#,
            "x",
        ),
    ));
    assert_eq!(fill_colour(runs(&red)[0]), Some(colour("FF0000")));
    let none = render(text_shape("rect", "", &para("><a:noFill/>", "x")));
    assert!(runs(&none).is_empty());
}

/// A bold run in a face lighter than bold is widened by a stroke of its own
/// fill under the fill, 1.5 % of its size wide; an outline the run states
/// strokes over the fill instead, at its whole width, and no widening.
#[test]
fn a_bold_run_in_a_regular_face_is_widened_and_an_outline_strokes_over_it() {
    let bold = render(text_shape("rect", "", &para(r#"b="1">"#, "x")));
    let r = runs(&bold);
    assert_eq!(r.len(), 2);
    let stroke = r[0].stroke.as_ref().expect("the widening stroke");
    assert!((stroke.width() - 18.0 * PX_PER_PT * 0.015).abs() < 1e-9);
    assert!(r[0].fill.is_none());
    assert!(r[1].fill.is_some() && r[1].stroke.is_none());
    let outlined = render(text_shape(
        "rect",
        "",
        &para(
            r#"b="1"><a:ln w="12700"><a:solidFill><a:srgbClr val="1B2A4A"/></a:solidFill></a:ln>"#,
            "x",
        ),
    ));
    let r = runs(&outlined);
    assert_eq!(r.len(), 1);
    let stroke = r[0].stroke.as_ref().expect("the outline");
    assert!((stroke.width() - PX_PER_PT).abs() < 1e-9);
    assert_eq!(stroke.paint, Paint::Solid(colour("1B2A4A")));
}

/// An italic run in a face that does not slant is slanted 12 degrees about
/// its baseline.
#[test]
fn an_italic_run_in_an_upright_face_is_slanted_about_its_baseline() {
    let drawn = render(text_shape("rect", "", &para(r#"i="1">"#, "x")));
    let slanted = all(&drawn)
        .into_iter()
        .find_map(|(_, item)| match item {
            Item::Group(g) if matches!(g.items.first(), Some(Item::Glyphs(_))) => Some(g),
            _ => None,
        })
        .expect("a group holding the run");
    let run = match &slanted.items[0] {
        Item::Glyphs(run) => run,
        _ => unreachable!(),
    };
    let baseline = run.origin().y;
    // A point on the baseline stays where it is; one above moves right.
    let on = slanted.transform.apply(Point::new(10.0, baseline));
    assert!((on.x - 10.0).abs() < 1e-6 && (on.y - baseline).abs() < 1e-9);
    let above = slanted.transform.apply(Point::new(10.0, baseline - 10.0));
    let slant = libm::tan(12.0_f64.to_radians());
    assert!((above.x - 10.0 - 10.0 * slant).abs() < 1e-9, "{above:?}");
}

/// A highlight is a rectangle behind the run's glyphs; an underline a
/// rectangle over them, its top a whole number of points below the block's
/// top.
/// A run nothing gives a size is set at 18 pt, whatever the run before it is set in (PowerPoint 16.114,
/// `testing/corpus/decks/shapecrawler/015.pptx` slide 1).
#[test]
fn a_run_without_a_size_is_set_at_eighteen_points() {
    let words = concat!(
        r#"<a:p><a:r><a:rPr lang="en-US" sz="4000"/><a:t>large</a:t></a:r>"#,
        r#"<a:r><a:rPr lang="en-US"/><a:t>small</a:t></a:r></a:p>"#
    );
    let mut deck = Fixture {
        slide: text_shape("rect", "", words),
        ..Fixture::default()
    }
    .deck();
    let style = r#"<p:defaultTextStyle><a:lvl1pPr><a:defRPr/></a:lvl1pPr></p:defaultTextStyle>"#;
    deck.presentation.default_text_style = Some(Box::new(xml(style)));
    let drawn = render_slide(&deck, 0, &Fonts::new().options()).expect("a slide");
    let points = runs(&drawn).into_iter().map(|run| run.size() / PX_PER_PT);
    assert_eq!(points.map(f64::round).collect::<Vec<_>>(), [40.0, 18.0]);
}

#[test]
fn a_highlight_lies_under_the_glyphs_and_an_underline_over_them_on_the_point_grid() {
    let drawn = render(text_shape(
        "rect",
        r#"lIns="0" tIns="45720" rIns="0" bIns="0""#,
        &para(
            r#"u="sng"><a:highlight><a:srgbClr val="FFFF00"/></a:highlight>"#,
            "Lined",
        ),
    ));
    let flat: Vec<&Item> = all(&drawn)
        .into_iter()
        .map(|(_, i)| i)
        .filter(|i| !matches!(i, Item::Group(_)))
        .collect();
    let index = |pred: &dyn Fn(&Item) -> bool| flat.iter().position(|i| pred(i)).expect("found");
    let paint_of = |i: &Item| match i {
        Item::Path(PathItem { fill: Some(f), .. }) => Some(f.paint.clone()),
        _ => None,
    };
    let highlight = index(&|i| paint_of(i) == Some(Paint::Solid(colour("FFFF00"))));
    let glyphs = index(&|i| matches!(i, Item::Glyphs(_)));
    let underline = flat
        .iter()
        .rposition(|i| paint_of(i) == Some(Paint::Solid(colour("000000"))))
        .expect("an underline");
    assert!(highlight < glyphs && glyphs < underline);
    let Item::Path(line) = flat[underline] else {
        unreachable!()
    };
    let top = line.path.control_bounds().y;
    let below = (top - 3.6 * PX_PER_PT) / PX_PER_PT;
    assert!((below - below.round()).abs() < 0.01, "{below} pt");
}

/// `a:fld type="slidenum"` prints the slide's number, not its stored text.
#[test]
fn a_slide_number_field_prints_the_slides_number() {
    let paragraphs = r#"<a:p><a:fld id="{1}" type="slidenum"><a:rPr lang="en-US" sz="1800"/><a:t>&lt;#&gt;</a:t></a:fld></a:p>"#;
    let drawn = render(text_shape("rect", "", paragraphs));
    assert_eq!(runs(&drawn)[0].text(), "1");
}

/// A flipped shape mirrors its geometry and not its words: the words'
/// composed transform has no mirror.
#[test]
fn a_flipped_shape_draws_its_words_unflipped() {
    let slide =
        text_shape("rect", "", &para(">", "x")).replace("<a:xfrm>", r#"<a:xfrm flipH="1">"#);
    let drawn = render(slide);
    let (at, _) = all(&drawn)
        .into_iter()
        .find(|(_, i)| matches!(i, Item::Glyphs(_)))
        .expect("a run");
    let [a, _, _, d, _, _] = at.matrix();
    assert!(a > 0.0 && d > 0.0, "{at:?}");
}

/// A rounded rectangle's own text rectangle insets its words further than
/// `a:bodyPr` does, as the layout measured them.
#[test]
fn a_rounded_rectangle_insets_its_words_by_its_text_rectangle() {
    let x_of = |geometry| begins_across(text_shape(geometry, r#"lIns="0""#, &para(">", "x")));
    assert!(x_of("rect").abs() < 1e-9);
    // min(400, 200) * 16667 / 100000 * 0.29289 = 9.76 px.
    assert!(
        (x_of("roundRect") - 9.763).abs() < 0.01,
        "{}",
        x_of("roundRect")
    );
}

/// PowerPoint 16.114 for Mac set the words of a shape whose sketch stores an ellipse in the
/// ellipse's text rectangle, with the sketched path or a rectangle preset in the shape's own
/// place (`testing/powerpoint-probes/sketched-outlines`, `sk-text` slides 1, 2 and 4).
#[test]
fn a_sketched_shape_sets_its_words_in_its_stored_geometrys_text_rectangle() {
    let words = || text_shape("rect", r#"lIns="0""#, &para(">", "x"));
    let ellipse = begins_across(text_shape("ellipse", r#"lIns="0""#, &para(">", "x")));
    assert!(ellipse > 50.0, "{ellipse}");
    let stored = r#"<a:ln><a:extLst><a:ext uri="{C807C97D-BFC1-408E-A445-0C87EB9F89A2}"><ask:lineSketchStyleProps xmlns:ask="http://schemas.microsoft.com/office/drawing/2018/sketchyshapes" sd="1219033472"><a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom><ask:type><ask:lineSketchScribble/></ask:type></ask:lineSketchStyleProps></a:ext></a:extLst></a:ln>"#;
    let rect = r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#;
    let custom = r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="l" t="t" r="r" b="b"/><a:pathLst><a:path w="100" h="100" fill="none" extrusionOk="0"><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="100" y="0"/></a:lnTo><a:lnTo><a:pt x="100" y="100"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom>"#;
    for own in [custom, rect] {
        let x = begins_across(words().replace(rect, &format!("{own}{stored}")));
        assert!((x - ellipse).abs() < 1e-9, "{own}: {x} against {ellipse}");
    }
}

/// A bullet stating its own colour keeps it; one stating none takes its
/// first run's fill.
#[test]
fn a_bullet_takes_its_own_colour_or_its_runs() {
    let bulleted = |bu_clr: &str| {
        format!(
            r#"<a:p><a:pPr>{bu_clr}<a:buFont typeface="Arial"/><a:buChar char="&#8226;"/></a:pPr><a:r><a:rPr lang="en-US" sz="1800"><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:rPr><a:t>x</a:t></a:r></a:p>"#
        )
    };
    let own = render(text_shape(
        "rect",
        "",
        &bulleted(r#"<a:buClr><a:srgbClr val="FF0000"/></a:buClr>"#),
    ));
    let colours: Vec<_> = runs(&own).iter().map(|r| fill_colour(r)).collect();
    assert_eq!(colours, [Some(colour("FF0000")), Some(colour("0000FF"))]);
    let follows = render(text_shape("rect", "", &bulleted("")));
    assert_eq!(fill_colour(runs(&follows)[0]), Some(colour("0000FF")));
}

/// A vertical body is laid out down the frame: its words are turned a
/// quarter clockwise.
#[test]
fn a_vertical_body_turns_its_words_a_quarter() {
    let drawn = render(text_shape("rect", r#"vert="vert""#, &para(">", "x")));
    let (at, _) = all(&drawn)
        .into_iter()
        .find(|(_, i)| matches!(i, Item::Glyphs(_)))
        .expect("a run");
    let [a, b, ..] = at.matrix();
    assert!(a.abs() < 1e-9 && (b - 1.0).abs() < 1e-9, "{at:?}");
}

/// The same slide draws the same list and the same faces.
#[test]
fn the_same_slide_draws_the_same_list() {
    let slide = text_shape("rect", "", &para(r#"b="1" u="dbl">"#, "Twice the same"));
    let fonts = Fonts::new();
    let deck = Fixture {
        slide,
        ..Fixture::default()
    }
    .deck();
    let draw = || render_slide(&deck, 0, &fonts.options()).expect("a slide");
    assert_eq!(draw(), draw());
}

/// Every face a run names is one the rendered faces hold.
#[test]
fn every_run_names_a_face_the_rendered_faces_hold() {
    let drawn = render(text_shape("rect", "", &para(">", "abc")));
    for run in runs(&drawn) {
        assert!(drawn.faces.as_slice().get(run.face().index()).is_some());
    }
}

/// Words on a 3D shape lie on its face: the scene's turn is a group round
/// the glyph runs alone, the body's items carrying it already.
#[test]
fn words_on_a_turned_3d_face_take_the_faces_turn() {
    let scene = r#"<a:solidFill><a:srgbClr val="4472C4"/></a:solidFill><a:scene3d><a:camera prst="orthographicFront"><a:rot lat="600000" lon="1200000" rev="0"/></a:camera><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#;
    let shape = |rest: &str| {
        rect_shape(2, (0, 0, 400, 200), "", rest).replace(
            "</p:sp>",
            &format!(
                "<p:txBody><a:bodyPr/><a:lstStyle/>{}</p:txBody></p:sp>",
                para(">", "x")
            ),
        )
    };
    // The shape's group: its body's items, then its words.
    let words = |drawn: &Rendered| {
        let Some(Item::Group(shape)) = drawn.list.items.last() else {
            panic!("the shape's group");
        };
        shape.items.last().cloned().expect("the words")
    };
    let drawn = render(shape(scene));
    let turned = words(&drawn);
    let Item::Group(on_face) = &turned else {
        panic!("the words in a group: {turned:?}");
    };
    assert_ne!(on_face.transform, Affine::IDENTITY);
    let mut inside = Vec::new();
    walk(&on_face.items, Affine::IDENTITY, &mut inside);
    assert!(inside.iter().any(|(_, i)| matches!(i, Item::Glyphs(_))));
    assert!(!inside.iter().any(|(_, i)| matches!(i, Item::Path(_))));
    // The body is drawn beside the words, not under their group.
    let Some(Item::Group(shape_group)) = drawn.list.items.last() else {
        panic!("the shape's group");
    };
    let body = &shape_group.items[..shape_group.items.len() - 1];
    let mut under_body = Vec::new();
    walk(body, Affine::IDENTITY, &mut under_body);
    assert!(under_body.iter().any(|(_, i)| matches!(i, Item::Path(_))));
    assert!(!under_body.iter().any(|(_, i)| matches!(i, Item::Glyphs(_))));
    // A flat shape's words take no turn of their own.
    let flat = words(&render(shape(
        r#"<a:solidFill><a:srgbClr val="4472C4"/></a:solidFill>"#,
    )));
    assert!(!matches!(&flat, Item::Group(g) if g.transform != Affine::IDENTITY));
}

/// A picture bullet of 2 by 2 truecolour pixels is drawn as the one colour
/// PowerPoint averages it to, as every other picture is.
#[test]
fn a_picture_bullet_draws_the_averaged_picture() {
    let bulleted = r#"<a:p><a:pPr><a:buBlip><a:blip r:embed="rIdP"/></a:buBlip></a:pPr><a:r><a:rPr lang="en-US" sz="1800"/><a:t>x</a:t></a:r></a:p>"#;
    let fonts = Fonts::new();
    let drawn = render_slide(
        &Fixture {
            slide: text_shape("rect", "", bulleted),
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
    assert!(
        all(&drawn)
            .iter()
            .any(|(_, i)| matches!(i, Item::Picture(_)))
    );
    let images = drawn.list.images();
    assert_eq!(images.len(), 1);
    assert_eq!(pixels_of(&images[0]), vec![[128, 128, 128, 255]; 4]);
}

/// A picture bullet is drawn from a file the deck holds released too: a deck opened from a
/// folder or a package holds its files released until something loads them.
#[test]
fn a_picture_bullet_draws_a_file_the_deck_holds_released() {
    use typecore_model::assets::{AssetId, AssetSource, Assets};

    struct Folder(Vec<u8>);
    impl AssetSource for Folder {
        fn read(&self, path: &str) -> Result<Vec<u8>, String> {
            (path == "four.png")
                .then(|| self.0.clone())
                .ok_or_else(|| format!("no file {path}"))
        }
    }
    let bulleted = r#"<a:p><a:pPr><a:buBlip><a:blip r:embed="rIdP"/></a:buBlip></a:pPr><a:r><a:rPr lang="en-US" sz="1800"/><a:t>x</a:t></a:r></a:p>"#;
    let png = four_colour_png();
    let mut deck = Fixture {
        slide: text_shape("rect", "", bulleted),
        slide_rels: vec![Relationship {
            id: "rIdP".into(),
            kind: RelKind::Image,
            target: RelTarget::Asset("media/four.png".into()),
        }],
        ..Fixture::default()
    }
    .deck();
    let mut released = Assets::new();
    released.insert_released(
        "media/four.png".into(),
        AssetId::of(&png),
        png.len(),
        Arc::new(Folder(png.clone())),
        "four.png".into(),
    );
    assert!(released.get("media/four.png").is_none());
    deck.assets = released;
    let drawn = render_slide(&deck, 0, &Fonts::new().options()).expect("a slide");
    let images = drawn.list.images();
    assert_eq!(images.len(), 1);
    assert_eq!(pixels_of(&images[0]), vec![[128, 128, 128, 255]; 4]);
}

/// Drawing a slide's text K times keeps no reference to the caller's faces
/// once each drawing is dropped; a drawing holds them while it lives.
#[test]
fn drawing_text_k_times_holds_nothing_of_the_faces() {
    let face = Arc::new(dejavu());
    let mut resolver = BufferFontResolver::new();
    resolver.insert_arc("Calibri", face.clone());
    resolver.insert_arc("Arial", face.clone());
    let fonts = Fonts::of(resolver);
    let slide = text_shape(
        "rect",
        "",
        &para(">", "Held for as long as the drawing lives"),
    );
    let before = Arc::strong_count(&face);
    let first = render_in(slide.clone(), &fonts);
    assert!(
        Arc::strong_count(&face) > before,
        "the drawing holds the face"
    );
    for _ in 0..32 {
        assert_eq!(render_in(slide.clone(), &fonts), first);
    }
    drop(first);
    assert_eq!(Arc::strong_count(&face), before);
}

/// One paragraph holding `o_math`'s content as PowerPoint writes an equation: the `a14:m`
/// in an `mc:Choice`, the words a reader without equations shows in the `mc:Fallback`.
fn equation_paragraph(o_math: &str) -> String {
    format!(
        concat!(
            r#"<a:p><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
            r#"<mc:Choice xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" Requires="a14">"#,
            r#"<a14:m xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">"#,
            r#"<m:oMath>{}</m:oMath></a14:m></mc:Choice><mc:Fallback><a:r><a:rPr lang="en-US" sz="2000"/>"#,
            r#"<a:t>an equation this reader cannot set</a:t></a:r></mc:Fallback></mc:AlternateContent></a:p>"#
        ),
        o_math
    )
}

/// A fraction without its denominator draws nothing, neither the equation nor its fallback
/// words, and is not reported as left out: PowerPoint 16.113.4 draws nothing for it either.
#[test]
fn a_fraction_with_no_denominator_draws_nothing_and_not_its_fallback_words() {
    let numerator = "<m:num><m:r><m:t>1</m:t></m:r></m:num>";
    let whole = render(text_shape(
        "rect",
        "",
        &equation_paragraph(&format!(
            "<m:f>{numerator}<m:den><m:r><m:t>2</m:t></m:r></m:den></m:f>"
        )),
    ));
    assert!(
        !runs(&whole).is_empty(),
        "a whole fraction draws its digits"
    );
    let refused = render(text_shape(
        "rect",
        "",
        &equation_paragraph(&format!("<m:f>{numerator}</m:f>")),
    ));
    assert!(refused.not_drawn.is_empty(), "{:?}", refused.not_drawn);
    let empty = render(text_shape("rect", "", "<a:p/>"));
    assert_eq!(
        refused.list, empty.list,
        "the slide draws what an empty one draws"
    );
}

/// A body's insets are any numbers a deck states: at either end of the 64-bit range they are
/// added to the geometry's own text rectangle without overflowing, and the shape still draws.
#[test]
fn insets_at_the_edge_of_the_range_do_not_overflow() {
    for inset in ["9223372036854775807", "-9223372036854775808"] {
        let body = format!(r#"lIns="{inset}" tIns="{inset}" rIns="{inset}" bIns="{inset}""#);
        // A rounded rectangle has a text rectangle of its own, which the insets are added to.
        let drawn = render(text_shape("roundRect", &body, &para(">", "Words")));
        assert!(!drawn.list.items.is_empty(), "{inset}");
    }
}
