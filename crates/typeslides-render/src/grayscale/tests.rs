use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, DisplayList, FaceRef, Fill, FillRule, GlyphRun, LinearGradient, Path, PathItem, Plane,
    PlaneOutline, PlanePaint, Point, Rect, Sight, Solid, Spread, Stroke, Warp,
};
use typecore_render::fill::stops::gradient_stops;
use typecore_render::spec::fill::{GradientKind, GradientSpec, Mirror, Stop};

use super::*;
use crate::slide::{RenderOptions, render_slide};
use crate::table::tests::{frame_at, tbl, tc};
use crate::test_support::{Fixture, rect_shape, with_columns, with_picture};

fn rgb(hex: u32) -> ResolvedColor {
    ResolvedColor::new(
        Rgb::new((hex >> 16) as u8, (hex >> 8) as u8, hex as u8),
        1.0,
    )
}

fn grey(c: ResolvedColor) -> u8 {
    assert!(c.rgb.r == c.rgb.g && c.rgb.g == c.rgb.b, "{c:?}");
    c.rgb.r
}

/// The fills and lines PowerPoint 16.114 showed in grayscale
/// (`testing/powerpoint-probes/bw-modes`, slides 1, 5, 6 and 7).
#[test]
fn modes_tone_fills_and_lines_as_measured() {
    use BlackWhiteMode as M;
    let cases: [(Option<M>, u32, u8, u8); 10] = [
        (None, 0xFF0000, 0x36, 0x00),
        (Some(M::Auto), 0x00B050, 0x84, 0x00),
        (Some(M::Gray), 0xFF0000, 0x36, 0x36),
        (Some(M::LtGray), 0x00B050, 0xC1, 0xC1),
        (Some(M::LtGray), 0x000000, 0x80, 0x80),
        (Some(M::InvGray), 0xFF0000, 0xC9, 0xC9),
        (Some(M::GrayWhite), 0x000000, 0xFF, 0xA0),
        (Some(M::BlackWhite), 0x000000, 0xFF, 0x00),
        (Some(M::Black), 0xFFFFFF, 0x00, 0x00),
        (Some(M::Gray), 0x5B9BD5, 0x92, 0x92),
    ];
    for (mode, colour, fill, line) in cases {
        let Rules {
            fill: f, line: l, ..
        } = rules(ColourMode::Grayscale, Shown::Shape(mode.as_ref())).expect("drawn");
        assert_eq!(grey(f.of(rgb(colour))), fill, "{mode:?} fill {colour:06X}");
        assert_eq!(grey(l.of(rgb(colour))), line, "{mode:?} line {colour:06X}");
    }
    let shape = |mode| rules(ColourMode::Grayscale, Shown::Shape(Some(mode)));
    assert_eq!(shape(&M::Hidden), None);
    let kept = shape(&M::Clr).expect("drawn");
    let parts = [kept.fill, kept.line, kept.picture];
    assert_eq!(parts, [Tone::Keep; 3]);
}

/// The fill, the line, the picture and the text PowerPoint 16.114 printed in black and white
/// alone, of an element filled ED7D31 under a line of 4472C4 with words in 70AD47 and of a
/// red picture; a shape filled with that picture prints it as its fill. The two frames state
/// every mode and are drawn alike.
#[test]
fn modes_tone_a_black_and_white_print_as_measured() {
    use BlackWhiteMode as M;
    let modes: [(Option<M>, [u8; 4]); 10] = [
        (None, [0xFF, 0x00, 0x46, 0x00]),
        (Some(M::Auto), [0xFF, 0x00, 0x46, 0x00]),
        (Some(M::Gray), [0x8F, 0x6E, 0x46, 0x99]),
        (Some(M::LtGray), [0xC7, 0xB7, 0xA3, 0xCC]),
        (Some(M::InvGray), [0x70, 0x91, 0xB9, 0x66]),
        (Some(M::GrayWhite), [0xFF, 0xA0, 0xFF, 0xA0]),
        (Some(M::BlackGray), [0x8F, 0x00, 0x46, 0x00]),
        (Some(M::BlackWhite), [0xFF, 0x00, 0xFF, 0x00]),
        (Some(M::Black), [0x00, 0x00, 0x00, 0x00]),
        (Some(M::White), [0xFF, 0xFF, 0xFF, 0xFF]),
    ];
    let colours = [0xED7D31, 0x4472C4, 0xDC1E1E, 0x70AD47];
    let printed = |shown| {
        let r = rules(ColourMode::BlackAndWhite, shown).expect("drawn");
        let tones = [r.fill, r.line, r.picture, r.text];
        std::array::from_fn(|n| grey(tones[n].of(rgb(colours[n]))))
    };
    for (mode, want) in &modes {
        let got: [u8; 4] = printed(Shown::Picture(mode.as_ref()));
        assert_eq!(got, *want, "{mode:?}");
        let shape = rules(ColourMode::BlackAndWhite, Shown::Shape(mode.as_ref())).expect("drawn");
        assert_eq!(shape.picture, shape.fill, "{mode:?}");
    }
    assert_eq!(printed(Shown::Shape(None))[2], 0xFF);
    assert_eq!(printed(Shown::Chart), [0x8F, 0x6E, 0x46, 0x00]);
    assert_eq!(printed(Shown::Table), [0xFF, 0x00, 0x46, 0x00]);
    let shape = |mode| rules(ColourMode::BlackAndWhite, Shown::Shape(Some(mode)));
    assert_eq!(shape(&M::Clr), Some(Rules::all(Tone::Keep)));
    assert_eq!(shape(&M::Hidden), None);
}

/// The shadow of C00000 and the glow of 00B050 PowerPoint 16.114 printed round a shape of each
/// mode, in grayscale and in black and white alone; an inner shadow and a shadow of words print
/// as the outer one.
#[test]
fn modes_tone_shadows_and_glows_as_measured() {
    use BlackWhiteMode as M;
    let modes: [(Option<M>, [u8; 2], [u8; 2]); 10] = [
        (None, [0x29, 0x84], [0x00, 0xFF]),
        (Some(M::Auto), [0x29, 0x84], [0x00, 0xFF]),
        (Some(M::Gray), [0x29, 0x84], [0x29, 0x84]),
        (Some(M::LtGray), [0x94, 0xC1], [0x94, 0xC1]),
        (Some(M::InvGray), [0xD6, 0x7B], [0xD6, 0x7B]),
        (Some(M::GrayWhite), [0xA0, 0xFF], [0xA0, 0xFF]),
        (Some(M::BlackGray), [0x29, 0x84], [0x29, 0x84]),
        (Some(M::BlackWhite), [0x00, 0xFF], [0x00, 0xFF]),
        (Some(M::Black), [0x00, 0x00], [0x00, 0x00]),
        (Some(M::White), [0xFF, 0xFF], [0xFF, 0xFF]),
    ];
    let toned = |output, mode: Option<&M>| {
        let r = rules(output, Shown::Shape(mode)).expect("drawn");
        [(0xC00000, r.shadow), (0x00B050, r.glow)].map(|(c, tone)| grey(tone.of(rgb(c))))
    };
    for (mode, grayscale, black_and_white) in &modes {
        let mode = mode.as_ref();
        assert_eq!(
            toned(ColourMode::Grayscale, mode),
            *grayscale,
            "{mode:?} grayscale"
        );
        let got = toned(ColourMode::BlackAndWhite, mode);
        assert_eq!(got, *black_and_white, "{mode:?} black and white");
    }
}

/// A run of words in `colour` whose baseline starts at `x`, 20.
fn words(colour: u32, x: f64) -> Item {
    let face = DisplayList::new(100.0, 100.0)
        .expect("a list")
        .add_face(FaceRef {
            family: "Calibri".into(),
            weight: 400,
            italic: false,
        })
        .expect("a face");
    let mut run =
        GlyphRun::new(face, 12.0, Point::new(x, 20.0), String::new(), Vec::new()).expect("a run");
    run.fill = Some(solid(colour));
    Item::Glyphs(run)
}

fn solid(colour: u32) -> Fill {
    Fill {
        paint: Paint::Solid(rgb(colour)),
        rule: FillRule::NonZero,
    }
}

/// The box `x`, `y`, `width` by `height` filled with `colour`.
fn filled(colour: u32, (x, y, width, height): (f64, f64, f64, f64)) -> Item {
    let path = Path::rect(Rect::new(x, y, width, height)).expect("a box");
    Item::Path(PathItem::filled(path, solid(colour)))
}

/// A run of words in `colour` from `x` on over a solid of its own, whose sides are `side`.
fn raised_words(colour: u32, x: f64, side: u32) -> Item {
    let area = Rect::new(x, 10.0, 10.0, 12.0);
    let plane = |paint, near| Plane {
        outline: PlaneOutline::Quad(area.corners()),
        sight: Sight::lying([0.0, 0.0, near]),
        paint,
        shading: None,
        beneath: false,
    };
    let planes = vec![
        plane(PlanePaint::Drawing, 0.0),
        plane(PlanePaint::Colour(rgb(side)), -1.0),
    ];
    let solid = Solid::new(planes, Vec::new()).expect("a solid");
    let drawing = Group::new(vec![words(colour, x)]);
    Item::Warp(Warp::over(drawing, area, solid).expect("words over it"))
}

/// The greys of `item`'s paints in grayscale, an element of `mode`.
fn greys_of(item: Item, mode: Option<BlackWhiteMode>) -> Vec<u8> {
    let shown = Shown::Shape(mode.as_ref());
    let drawn = element(item, ColourMode::Grayscale, shown, false)
        .expect("toned")
        .expect("drawn");
    let mut out = Vec::new();
    paints(&[drawn], &mut out);
    out.into_iter().map(|(_, c)| grey(c)).collect()
}

/// Words of 70AD47 over their shape's fill print 999999 under every mode; over no fill they
/// print as a line of the mode does.
#[test]
fn words_print_by_what_they_lie_on() {
    use BlackWhiteMode as M;
    let body = || Item::Group(Group::new(vec![words(0x70AD47, 10.0)]));
    for mode in [None, Some(M::Black), Some(M::White), Some(M::LtGray)] {
        let ground = filled(0x4472C4, (0.0, 0.0, 50.0, 50.0));
        let shape = Item::Group(Group::new(vec![ground, body()]));
        assert_eq!(greys_of(shape, mode.clone())[1], 0x99, "{mode:?}");
    }
    let unfilled = [
        (None, 0x00),
        (Some(M::Gray), 0x99),
        (Some(M::LtGray), 0xCC),
        (Some(M::Black), 0x00),
    ];
    for (mode, want) in unfilled {
        let shape = Item::Group(Group::new(vec![body()]));
        assert_eq!(greys_of(shape, mode.clone()), [want], "{mode:?}");
    }
}

/// A hidden shape is not drawn, its words are: 999999 for 70AD47 in grayscale and nothing in
/// black and white alone.
#[test]
fn a_hidden_shapes_words_are_printed_in_grayscale_alone() {
    let shape = || {
        let ground = filled(0x4472C4, (0.0, 0.0, 50.0, 50.0));
        let body = Item::Group(Group::new(vec![words(0x70AD47, 10.0)]));
        Item::Group(Group::new(vec![ground, body]))
    };
    assert_eq!(greys_of(shape(), Some(BlackWhiteMode::Hidden)), [0x99]);
    let shown = Shown::Shape(Some(&BlackWhiteMode::Hidden));
    let printed = element(shape(), ColourMode::BlackAndWhite, shown, false);
    assert_eq!(printed.expect("toned"), None);
    let bare = filled(0x4472C4, (0.0, 0.0, 50.0, 50.0));
    let printed = element(bare, ColourMode::Grayscale, shown, false);
    assert_eq!(printed.expect("toned"), None);
}

/// Words raised in a scene of their own are words: each run prints by what it lies on and is no
/// ground for the next, the sides that state a colour take the tone of a shadow, and a hidden shape
/// keeps them.
#[test]
fn words_with_a_depth_of_their_own_print_as_words() {
    let shape = |ground: Option<Item>| {
        let runs = [10.0, 30.0].map(|x| raised_words(0x70AD47, x, 0xC00000));
        let body = Item::Group(Group::new(runs.into()));
        Item::Group(Group::new(ground.into_iter().chain([body]).collect()))
    };
    let ground = || Some(filled(0x4472C4, (0.0, 0.0, 50.0, 50.0)));
    assert_eq!(greys_of(shape(None), None), [0x00, 0x29, 0x00, 0x29]);
    let over = greys_of(shape(ground()), Some(BlackWhiteMode::Black));
    assert_eq!(over, [0x00, 0x99, 0x00, 0x99, 0x00]);
    let hidden = greys_of(shape(ground()), Some(BlackWhiteMode::Hidden));
    assert_eq!(hidden, [0x99, 0x29, 0x99, 0x29]);
}

/// A gradient from C00000 to 0070C0 prints from 292929 to 5E5E5E by the easing of two stops, and
/// a piece of a face takes the tone of its fill round its edge too.
#[test]
fn a_gradient_runs_between_the_tones_of_its_ends() {
    let gradient = |from: u32, to: u32| {
        let end = |position, colour| Stop {
            position,
            color: rgb(colour),
        };
        let spec = GradientSpec {
            stops: vec![end(0.0, from), end(1.0, to)],
            angle: 0.0,
            scaled: false,
            kind: GradientKind::Linear,
            center: None,
            start: None,
            overlays: false,
            tile_rect: None,
            flip: Mirror::default(),
            rotate_with_shape: true,
        };
        let stops = gradient_stops(&spec).expect("stops").expect("some");
        Paint::Linear(Box::new(LinearGradient {
            start: Point::new(0.0, 0.0),
            end: Point::new(50.0, 0.0),
            stops,
            spread: Spread::Pad,
            transform: Affine::IDENTITY,
        }))
    };
    let mut toned = gradient(0xC00000, 0x0070C0);
    paint(&mut toned, Tone::Grey).expect("toned");
    assert_eq!(toned, gradient(0x292929, 0x5E5E5E));

    let mut piece = filled(0xC00000, (0.0, 0.0, 50.0, 50.0));
    if let Item::Path(p) = &mut piece {
        p.stroke = Some(Stroke::new(Paint::Solid(rgb(0xC00000)), 0.5).expect("a line"));
    }
    assert_eq!(greys_of(piece, None), [0x29, 0x29]);
}

/// A run of 0000FF over a highlight of FFFF00 prints 121212 on EDEDED with its underline, and
/// the run after it black with its own, a heavy one that reaches its baseline.
#[test]
fn a_highlight_is_the_ground_of_its_run_alone() {
    let line = |x| filled(0x0000FF, (x, 19.5, 20.0, 2.0));
    let body = vec![
        filled(0xFFFF00, (10.0, 10.0, 20.0, 13.0)),
        words(0x0000FF, 10.0),
        line(10.0),
        words(0x0000FF, 30.5),
        line(30.5),
    ];
    let shape = Item::Group(Group::new(vec![Item::Group(Group::new(body))]));
    assert_eq!(greys_of(shape, None), [0xED, 0x12, 0x12, 0x00, 0x00]);
}

/// The paints of the drawn slide's items, in order, groups opened: of a solid what lies over it,
/// then the colours its planes have of their own.
fn paints(items: &[Item], out: &mut Vec<(bool, ResolvedColor)>) {
    for item in items {
        match item {
            Item::Path(p) => {
                if let Some(Paint::Solid(c)) = p.fill.as_ref().map(|f| &f.paint) {
                    out.push((true, *c));
                }
                if let Some(Paint::Solid(c)) = p.stroke.as_ref().map(|s| &s.paint) {
                    out.push((false, *c));
                }
            }
            Item::Glyphs(run) => {
                if let Some(Paint::Solid(c)) = run.fill.as_ref().map(|f| &f.paint) {
                    out.push((true, *c));
                }
            }
            Item::Group(g) => paints(&g.items, out),
            Item::Warp(warp) => {
                paints(&warp.source().items, out);
                if let Surface::Solid(solid) = warp.surface() {
                    let own = solid.planes().iter().filter_map(|plane| match plane.paint {
                        PlanePaint::Colour(c) => Some((true, c)),
                        PlanePaint::Drawing => None,
                    });
                    out.extend(own);
                }
            }
            Item::Picture(_) => {}
        }
    }
}

/// A slide drawn in grayscale: the background white whatever its colour, under `hidden` too,
/// each shape by its `bwMode`, a hidden one left out; in colour nothing changes.
#[test]
fn a_slide_in_grayscale_tones_each_shape_by_its_mode() {
    let shape = |id, x, mode: &str| {
        rect_shape(
            id,
            (x, 0, 50, 50),
            "",
            r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:ln w="38100"><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></a:ln>"#,
        )
        .replacen("<p:spPr>", &format!("<p:spPr{mode}>"), 1)
    };
    let f = Fixture {
        slide: [
            shape(2, 0, ""),
            shape(3, 60, r#" bwMode="gray""#),
            shape(4, 120, r#" bwMode="hidden""#),
            shape(5, 180, r#" bwMode="clr""#),
        ]
        .concat(),
        slide_bg: r#"<p:bg bwMode="hidden"><p:bgPr><a:solidFill><a:srgbClr val="5B9BD5"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>"#.into(),
        ..Fixture::default()
    };
    let deck = f.deck();
    let grey = RenderOptions {
        colour: ColourMode::Grayscale,
        ..RenderOptions::default()
    };
    let drawn = render_slide(&deck, 0, &grey).expect("drawn");
    let mut out = Vec::new();
    paints(&drawn.list.items, &mut out);
    let hex = |c: &ResolvedColor| format!("{:02X}{:02X}{:02X}", c.rgb.r, c.rgb.g, c.rgb.b);
    let got: Vec<(bool, String)> = out.iter().map(|(f, c)| (*f, hex(c))).collect();
    let want: Vec<(bool, String)> = [
        (true, "FFFFFF"),
        (true, "363636"),
        (false, "000000"),
        (true, "363636"),
        (false, "848484"),
        (true, "FF0000"),
        (false, "00B050"),
    ]
    .iter()
    .map(|(f, c)| (*f, (*c).to_owned()))
    .collect();
    assert_eq!(got, want);
    let colour = render_slide(&deck, 0, &RenderOptions::default()).expect("drawn");
    let mut out = Vec::new();
    paints(&colour.list.items, &mut out);
    assert_eq!(hex(&out[0].1), "5B9BD5");
    assert_eq!(out.len(), 9, "four shapes and the background");
}

/// How many paths of `items` are filled with a pattern, groups opened.
fn patterned(items: &[Item]) -> usize {
    items
        .iter()
        .map(|item| match item {
            Item::Path(p) => {
                let fill = p.fill.as_ref().map(|f| &f.paint);
                usize::from(matches!(fill, Some(Paint::Pattern(_))))
            }
            Item::Group(g) => patterned(&g.items),
            Item::Glyphs(_) | Item::Picture(_) | Item::Warp(_) => 0,
        })
        .sum()
}

/// Four series that state no colour are drawn in one colour each on screen and in grayscale; in black and
/// white the first is black, the second white and the others patterned.
#[test]
fn a_chart_tells_its_series_apart_by_patterns_in_black_and_white_alone() {
    let deck = with_columns(4, None, Vec::new());
    for (colour, want) in [
        (ColourMode::Colour, 0),
        (ColourMode::Grayscale, 0),
        (ColourMode::BlackAndWhite, 2),
    ] {
        let options = RenderOptions {
            colour,
            ..RenderOptions::default()
        };
        let drawn = render_slide(&deck, 0, &options).expect("drawn");
        assert_eq!(patterned(&drawn.list.items), want, "{colour:?}");
    }
}

/// The greys the gradients of `items` run through, a bevel's strips among them, groups opened.
fn run_through(items: &[Item], out: &mut Vec<u8>) {
    for item in items {
        match item {
            Item::Path(p) => {
                if let Some(Paint::Linear(g)) = p.fill.as_ref().map(|f| &f.paint) {
                    out.extend(g.stops.as_slice().iter().map(|s| grey(s.color)));
                }
            }
            Item::Group(g) => run_through(&g.items, out),
            _ => {}
        }
    }
}

/// A bevel and an extrusion of ED7D31 are lit from the tone their shape took: white with the
/// bevel's shades, outlined in black, and black sides where the mode makes a shape white with
/// black lines; the light tone of 4472C4 under `ltGray`, whose shades fall below half grey
/// (PowerPoint 16.114 prints 37 at its right edge, and 79 at the white one's).
#[test]
fn a_shape_in_a_scene_takes_its_tone_before_it_is_lit() {
    let raised = |camera: &str, shape: &str| {
        format!(
            r#"<a:solidFill><a:srgbClr val="4472C4"/></a:solidFill><a:ln><a:noFill/></a:ln><a:scene3d><a:camera prst="{camera}"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d{shape}</a:sp3d>"#
        )
    };
    let bevel = raised("orthographicFront", r#"><a:bevelT w="190500" h="190500"/>"#);
    let block = raised(
        "isometricTopUp",
        r#" extrusionH="381000"><a:extrusionClr><a:srgbClr val="ED7D31"/></a:extrusionClr>"#,
    );
    let drawn = |rest: &str, mode: &str, colour| {
        let shape = rect_shape(2, (100, 100, 200, 100), "", rest).replacen(
            "<p:spPr>",
            &format!("<p:spPr{mode}>"),
            1,
        );
        let deck = Fixture {
            slide: shape,
            ..Fixture::default()
        }
        .deck();
        let options = RenderOptions {
            colour,
            ..RenderOptions::default()
        };
        let drawn = render_slide(&deck, 0, &options).expect("drawn");
        let mut out = Vec::new();
        // The first paint is the background's.
        paints(&drawn.list.items, &mut out);
        let greys = out.into_iter().skip(1).map(|(fill, c)| (fill, grey(c)));
        let mut shades = Vec::new();
        run_through(&drawn.list.items, &mut shades);
        (greys.collect::<Vec<_>>(), shades)
    };
    let (light, shades) = drawn(&bevel, r#" bwMode="ltGray""#, ColourMode::Grayscale);
    assert_eq!(light, [(true, 183)]);
    assert!(shades.iter().any(|g| *g < 0x80), "{shades:?}");
    for (mode, colour) in [
        ("", ColourMode::BlackAndWhite),
        (r#" bwMode="blackWhite""#, ColourMode::Grayscale),
    ] {
        let (white, shades) = drawn(&bevel, mode, colour);
        assert!(white.contains(&(true, 0xFF)), "{mode}: {white:?}");
        assert!(white.contains(&(false, 0x00)), "{mode}: {white:?}");
        assert!(shades.iter().any(|g| *g < 0x80), "{mode}: {shades:?}");
        assert!(shades.contains(&0xFF), "{mode}: {shades:?}");
        // The face, its line, and the two sides the camera sees.
        let (block, _) = drawn(&block, mode, colour);
        let black = (true, 0x00);
        assert_eq!(block, [(true, 0xFF), black, black, black], "{mode}");
    }
    let (block, _) = drawn(&block, "", ColourMode::Grayscale);
    assert!(block.iter().all(|(_, grey)| *grey != 0x00), "{block:?}");
}

/// The colours flooded in the filters of `items`, in order, groups opened.
fn flooded(items: &[Item], out: &mut Vec<ResolvedColor>) {
    for item in items {
        let Item::Group(g) = item else {
            continue;
        };
        for primitive in g.filter.iter().flat_map(|f| f.primitives()) {
            if let Primitive::Flood { color } = primitive {
                out.push(*color);
            }
        }
        flooded(&g.items, out);
    }
}

/// The colours of the shadow, the inner shadow and the glow of one shape each, and of a fill laid
/// over a fourth: PowerPoint 16.114 printed the shadows black and the glow white in black and
/// white alone.
#[test]
fn an_effects_colours_are_toned_by_what_they_are_for() {
    let effect = |id: u32, inside: &str| {
        let rest = format!(
            r#"<a:solidFill><a:srgbClr val="4472C4"/></a:solidFill><a:effectLst>{inside}</a:effectLst>"#
        );
        rect_shape(id, (i64::from(id) * 60, 0, 50, 50), "", &rest)
    };
    let red = r#"<a:srgbClr val="C00000"/>"#;
    let f = Fixture {
        slide: [
            effect(2, &format!(r#"<a:outerShdw blurRad="50800" dist="127000">{red}</a:outerShdw>"#)),
            effect(3, &format!(r#"<a:innerShdw blurRad="50800" dist="127000">{red}</a:innerShdw>"#)),
            effect(4, r#"<a:glow rad="127000"><a:srgbClr val="00B050"/></a:glow>"#),
            effect(
                5,
                r#"<a:fillOverlay blend="mult"><a:solidFill><a:srgbClr val="ED7D31"/></a:solidFill></a:fillOverlay>"#,
            ),
        ]
        .concat(),
        ..Fixture::default()
    };
    let deck = f.deck();
    let colours = |colour| {
        let options = RenderOptions {
            colour,
            ..RenderOptions::default()
        };
        let drawn = render_slide(&deck, 0, &options).expect("drawn");
        let mut out = Vec::new();
        flooded(&drawn.list.items, &mut out);
        out
    };
    let own = [0xC00000, 0xC00000, 0x00B050, 0xED7D31].map(rgb);
    assert_eq!(colours(ColourMode::Colour), own);
    let greys = |mode| colours(mode).into_iter().map(grey).collect::<Vec<_>>();
    assert_eq!(greys(ColourMode::Grayscale), [0x29, 0x29, 0x84, 0x8F]);
    assert_eq!(greys(ColourMode::BlackAndWhite), [0x00, 0x00, 0xFF, 0xFF]);
}

/// A picture's own effects draw from the picture's colours, and what they make is toned.
#[test]
fn a_recoloured_picture_is_toned_after_its_own_effects() {
    let picture = |blip: &str| {
        let slide = format!(
            r#"<p:pic><p:nvPicPr><p:cNvPr id="2" name="p2"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdP">{blip}</a:blip><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="952500" cy="476250"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#
        );
        let deck = with_picture(slide).deck();
        let options = RenderOptions {
            colour: ColourMode::Grayscale,
            ..RenderOptions::default()
        };
        render_slide(&deck, 0, &options).expect("drawn").list.items
    };
    fn filters<'a>(items: &'a [Item], out: &mut Vec<&'a Filter>) {
        for item in items {
            if let Item::Group(g) = item {
                out.extend(g.filter.as_deref());
                filters(&g.items, out);
            }
        }
    }
    let to_grey = matrix(Tone::Grey).expect("a matrix");
    let last_is_grey = |filter: &Filter| {
        matches!(
            filter.primitives().last(),
            Some(Primitive::ColorMatrix { matrix, .. }) if *matrix == to_grey
        )
    };
    let duotone = r#"<a:duotone><a:srgbClr val="1F3864"/><a:srgbClr val="FFE699"/></a:duotone>"#;
    for (blip, primitives) in [("", 1..2), (duotone, 2..usize::MAX)] {
        let items = picture(blip);
        let mut found = Vec::new();
        filters(&items, &mut found);
        let [filter] = found[..] else {
            panic!("one filter: {found:?}");
        };
        assert!(last_is_grey(filter), "{filter:?}");
        assert!(
            primitives.contains(&filter.primitives().len()),
            "{filter:?}"
        );
    }
}

/// A frame's own `bwMode` changes nothing: a table's fills and borders are in their grey
/// under every mode, `hidden` included (`bw-modes`, slide 2 of `frames`).
#[test]
fn a_table_is_drawn_in_its_greys_whatever_mode_its_frame_states() {
    let border = |tag: &str, hex: &str| {
        format!(
            r#"<a:{tag} w="38100"><a:solidFill><a:srgbClr val="{hex}"/></a:solidFill></a:{tag}>"#
        )
    };
    let cell = tc(
        "",
        &format!(
            r#"<a:tcPr>{}{}{}{}<a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></a:tcPr>"#,
            border("lnL", "FF0000"),
            border("lnR", "FF0000"),
            border("lnT", "00B050"),
            border("lnB", "00B050")
        ),
    );
    let table = tbl(">", &[80], &[(40, vec![cell])]);
    let options = RenderOptions {
        colour: ColourMode::Grayscale,
        ..RenderOptions::default()
    };
    for mode in [
        "",
        "clr",
        "invGray",
        "blackWhite",
        "black",
        "white",
        "hidden",
    ] {
        let attr = if mode.is_empty() {
            String::new()
        } else {
            format!(r#" bwMode="{mode}""#)
        };
        let f = Fixture {
            slide: frame_at((10, 10), &table).replacen(
                "<p:graphicFrame>",
                &format!("<p:graphicFrame{attr}>"),
                1,
            ),
            ..Fixture::default()
        };
        let drawn = render_slide(&f.deck(), 0, &options).expect("drawn");
        let mut out = Vec::new();
        paints(&drawn.list.items, &mut out);
        let greys = |filled: bool| {
            let mut greys: Vec<u8> = out
                .iter()
                .filter(|(fill, _)| *fill == filled)
                .map(|(_, c)| grey(*c))
                .collect();
            greys.sort_unstable();
            greys.dedup();
            greys
        };
        assert_eq!(
            greys(true),
            [0x6E, 0xFF],
            "{mode}: the cell and the background"
        );
        assert_eq!(greys(false), [0x36, 0x84], "{mode}: the borders");
    }
}
