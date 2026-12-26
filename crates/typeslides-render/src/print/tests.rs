//! The pages of a print drawn from decks written as XML.

use std::sync::Arc;

use typecore_draw::{Affine, Item, Paint, Point, Rect};
use typecore_font::{
    AppFonts, ArrivingSource, CjkPlatform, FontReport, deck_resolver, default_font_mapping,
};
use typecore_render::error::RenderError;
use typecore_render::text::TextFonts;
use typeslides_model::deck::{Deck, HandoutMaster};
use typeslides_model::read_part;

use super::{Paper, PrintRun, PrintSetup, PrintShape};
use crate::grayscale::ColourMode;
use crate::slide::drawer_tests::text::{Fonts, all};
use crate::slide::{HandoutSlides, RenderOptions, Rendered};
use crate::test_support::{Fixture, NS, rect_shape};
use crate::units::PX_PER_PT;

/// A4 upright, in points.
const A4: (f64, f64) = (595.0, 842.0);

/// A deck of `count` slides of 720 by 405 points, each a red box.
fn deck(count: usize) -> Deck {
    let mut deck = Fixture {
        slide: rect_shape(
            2,
            (0, 0, 960, 540),
            "",
            r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#,
        ),
        ..Fixture::default()
    }
    .deck();
    let first = deck.slides[0].clone();
    deck.slides = (0..count)
        .map(|at| {
            let mut slide = first.clone();
            Arc::make_mut(&mut slide).key = format!("slide{at}");
            slide
        })
        .collect();
    deck
}

fn setup(shape: PrintShape, (width, height): (f64, f64)) -> PrintSetup {
    PrintSetup {
        shape,
        paper: Paper::points(width, height),
        fit: true,
        frame: false,
        numbers: false,
    }
}

/// The left, top, right and bottom edges of `at` in points.
fn edges(at: Rect) -> [f64; 4] {
    [at.x, at.y, at.right(), at.bottom()].map(|v| v / PX_PER_PT)
}

/// Checks `found` against `read`, each in points; PowerPoint lays a page in whole ones.
#[track_caller]
fn stands(found: Rect, read: [f64; 4]) {
    let found = edges(found);
    assert!(
        found.iter().zip(read).all(|(f, r)| (f - r).abs() < 1.0),
        "{found:?} against {read:?}"
    );
}

/// Where each group directly in `items` draws a page of `size` px.
fn placed(items: &[Item], (width, height): (f64, f64)) -> Vec<Rect> {
    items
        .iter()
        .filter_map(|item| match item {
            Item::Group(g) => Some(g.transform.covering(Rect::new(0.0, 0.0, width, height))),
            _ => None,
        })
        .collect()
}

#[test]
fn a_page_stands_in_the_middle_of_the_paper_as_large_as_a_printer_draws_it() {
    let wide = (720.0 * PX_PER_PT, 405.0 * PX_PER_PT);
    let slides = setup(PrintShape::Slides, A4);
    // Fitted, or too large for the paper: as large as there is room for.
    stands(slides.placed(wide), [18.0, 263.8, 577.0, 578.2]);
    let plain = PrintSetup {
        fit: false,
        ..slides
    };
    stands(plain.placed(wide), [18.0, 263.8, 577.0, 578.2]);
    // Smaller than the paper: at its own size unless it is fitted.
    let small = (360.0 * PX_PER_PT, 270.0 * PX_PER_PT);
    stands(plain.placed(small), [117.5, 286.0, 477.5, 556.0]);
    stands(slides.placed(small), [18.0, 211.4, 577.0, 630.6]);
    // A handout's page is as large as the paper takes whether or not it is to be fitted.
    let handout = PrintSetup {
        fit: false,
        ..setup(PrintShape::Handouts(HandoutSlides::Six), A4)
    };
    let page = (540.0 * PX_PER_PT, 720.0 * PX_PER_PT);
    stands(handout.placed(page), [18.0, 48.5, 577.0, 793.5]);
    // Along the paper's long side a printer leaves more white than across it.
    let tall = (540.0 * PX_PER_PT, 960.0 * PX_PER_PT);
    stands(slides.placed(tall), [77.0, 29.5, 517.0, 812.5]);
    let lying = setup(PrintShape::Slides, (A4.1, A4.0));
    stands(lying.placed(wide), [41.0, 83.5, 801.0, 511.0]);
    let square = (720.0 * PX_PER_PT, 540.0 * PX_PER_PT);
    stands(lying.placed(square), [48.3, 18.0, 793.7, 577.0]);
}

#[test]
fn a_step_is_a_slide_a_handout_page_or_the_whole_outline() {
    use HandoutSlides as H;
    let deck = deck(1);
    let slides = [0, 1, 2, 3, 4, 5, 6];
    let run = |shape| PrintRun::new(&deck, &slides, setup(shape, A4));
    assert_eq!(run(PrintShape::Slides).steps(), 7);
    assert_eq!(run(PrintShape::Notes).slides_of(3), [3]);
    let six = run(PrintShape::Handouts(H::Six));
    assert_eq!((six.steps(), six.slides_of(1)), (2, &[6][..]));
    assert_eq!(run(PrintShape::Handouts(H::Two)).slides_of(3), [6]);
    let outline = run(PrintShape::Handouts(H::Outline));
    assert_eq!((outline.steps(), outline.slides_of(0)), (1, &slides[..]));
    assert_eq!(outline.slides_of(1), [0; 0]);
    let none = PrintRun::new(&deck, &[], setup(PrintShape::Handouts(H::Outline), A4));
    assert_eq!(none.steps(), 0);
}

#[test]
fn a_slide_is_drawn_on_the_sheet_where_it_is_placed() {
    let deck = deck(2);
    let setup = setup(PrintShape::Slides, A4);
    let pages = PrintRun::new(&deck, &[1], setup)
        .draw(0, &RenderOptions::default())
        .expect("a page");
    let [page] = &pages[..] else {
        panic!("one page");
    };
    let sheet = Rect::new(0.0, 0.0, A4.0 * PX_PER_PT, A4.1 * PX_PER_PT);
    assert_eq!(page.list.bounds(), sheet);
    let at = placed(&page.list.items, (960.0, 540.0));
    let [at] = at[..] else { panic!("one slide") };
    stands(at, [18.0, 263.8, 577.0, 578.2]);
}

/// The deck's pages in `shape` on A4 upright, drawn with `options`.
fn pages(
    deck: &Deck,
    setup: PrintSetup,
    slides: &[usize],
    options: &RenderOptions<'_>,
) -> Vec<Rendered> {
    let run = PrintRun::new(deck, slides, setup);
    (0..run.steps())
        .flat_map(|at| run.draw(at, options).expect("pages"))
        .collect()
}

/// The words of `page` and where each run of them starts on the paper, in points. A bold the
/// face does not have is a stroke over the words, which is left out.
fn words(page: &Rendered) -> Vec<(String, (f64, f64))> {
    all(page)
        .into_iter()
        .filter_map(|(at, item)| match item {
            Item::Glyphs(run) if run.fill.is_some() => {
                let start = at.apply(run.origin());
                Some((
                    run.text().to_owned(),
                    (start.x / PX_PER_PT, start.y / PX_PER_PT),
                ))
            }
            _ => None,
        })
        .collect()
}

/// The [`words`] of a page of the handout master without the number of the page, which the
/// master draws first.
fn words_over_the_master(page: &Rendered) -> Vec<(String, (f64, f64))> {
    words(page).split_off(1)
}

/// The boxes the strokes of `page` run round on the paper, in points, with their widths there.
fn strokes(page: &Rendered) -> Vec<([f64; 4], f64)> {
    let on_paper = |at: Affine, r: Rect| edges(at.covering(r));
    all(page)
        .into_iter()
        .filter_map(|(at, item)| match item {
            Item::Path(p) => p.stroke.as_ref().map(|s| {
                let along = at.apply(Point::new(1.0, 0.0));
                let from = at.apply(Point::new(0.0, 0.0));
                let scale = libm::hypot(along.x - from.x, along.y - from.y);
                (
                    on_paper(at, p.path.control_bounds()),
                    s.width() * scale / PX_PER_PT,
                )
            }),
            _ => None,
        })
        .collect()
}

#[test]
fn a_framed_slide_has_a_line_just_inside_its_edges() {
    let deck = deck(1);
    let framed = PrintSetup {
        frame: true,
        ..setup(PrintShape::Slides, A4)
    };
    let page = &pages(&deck, framed, &[0], &RenderOptions::default())[0];
    let [(at, width)] = strokes(page)[..] else {
        panic!("one line");
    };
    assert!((width - 1.0).abs() < 1e-6, "{width}");
    let read = [18.5, 264.3, 576.5, 577.7];
    assert!(
        at.iter().zip(read).all(|(f, r)| (f - r).abs() < 0.6),
        "{at:?}"
    );
}

#[test]
fn a_handout_numbers_its_slides_under_their_boxes() {
    let deck = deck(3);
    let fonts = Fonts::new();
    let numbered = PrintSetup {
        numbers: true,
        ..setup(PrintShape::Handouts(HandoutSlides::Six), A4)
    };
    let page = &pages(&deck, numbered, &[0, 2], &fonts.options())[0];
    let found = words_over_the_master(page);
    let texts: Vec<&str> = found.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(texts, ["1", "3"]);
    // PowerPoint 16.114 printed the numbers at the left of the slides, 13.7 pt under them.
    for ((_, (x, y)), read) in found.iter().zip([(57.0, 283.2), (309.0, 283.2)]) {
        assert!((x - read.0).abs() < 1.0, "{x} against {}", read.0);
        assert!((y - read.1).abs() < 1.5, "{y} against {}", read.1);
    }
}

/// The lines a page of three slides has beside its first slide, as PowerPoint 16.114 printed them:
/// for slides and handout pages of `slide` and `page` points on `paper`, from `left` to `right`,
/// seven of them `apart` from `first` down.
#[test]
fn a_page_of_three_has_lines_to_write_on_beside_each_slide() {
    let lying = (A4.1, A4.0);
    let wide = (960.0, 540.0);
    let cases = [
        (wide, (540.0, 720.0), A4, (309.5, 538.0), (155.0, 18.0)),
        (
            (720.0, 540.0),
            (540.0, 720.0),
            A4,
            (314.5, 532.0),
            (142.0, 23.0),
        ),
        (wide, (720.0, 540.0), lying, (100.5, 294.0), (377.5, 15.0)),
        (wide, (540.0, 864.0), A4, (307.5, 508.0), (150.0, 16.0)),
    ];
    for (slide, page, paper, across, (first, apart)) in cases {
        let mut deck = deck(4);
        let size = |(x, y): (f64, f64)| format!(r#"cx="{}" cy="{}""#, x * 12_700.0, y * 12_700.0);
        deck.presentation = read_part(
            format!(
                "<p:presentation {NS}><p:sldSz {}/><p:notesSz {}/></p:presentation>",
                size(slide),
                size(page)
            )
            .as_bytes(),
        )
        .expect("a presentation");
        let setup = setup(PrintShape::Handouts(HandoutSlides::Three), paper);
        let drawn = pages(&deck, setup, &[0, 1, 2, 3], &RenderOptions::default());
        let lines = |page: &Rendered| {
            let rows = strokes(page).into_iter().map(|(at, width)| {
                assert!((width - 1.0).abs() < 1e-6, "{width}");
                at
            });
            rows.collect::<Vec<_>>()
        };
        assert_eq!(lines(&drawn[0]).len(), 3, "{slide:?} {page:?}");
        let [at] = lines(&drawn[1])[..] else {
            panic!("the lines of one slide");
        };
        let want = [across.0, first, across.1, first + 6.0 * apart];
        assert!(
            at.iter().zip(want).all(|(f, r)| (f - r).abs() < 0.8),
            "{at:?} against {want:?}"
        );
    }
}

/// A placeholder of the kind `ph` states, holding `paragraphs`, each `(a:pPr, words)`.
fn holding(id: u32, ph: &str, paragraphs: &[(&str, &str)]) -> String {
    let paragraphs: String = paragraphs
        .iter()
        .map(|(properties, text)| {
            format!(r#"<a:p>{properties}<a:r><a:rPr lang="en-US" sz="4400"/><a:t>{text}</a:t></a:r></a:p>"#)
        })
        .collect();
    let body = format!("<p:txBody><a:bodyPr/><a:lstStyle/>{paragraphs}</p:txBody></p:sp>");
    rect_shape(id, (0, 0, 400, 200), ph, "").replacen("</p:sp>", &body, 1)
}

/// A deck of `count` slides alike, each holding `shapes`.
fn outlined(count: usize, shapes: String) -> Deck {
    let first = Fixture {
        slide: shapes,
        ..Fixture::default()
    }
    .deck();
    let mut deck = deck(count);
    for slide in &mut deck.slides {
        Arc::make_mut(slide).slide = first.slides[0].slide.clone();
    }
    deck
}

const TITLE: &str = r#"<p:ph type="title"/>"#;

#[test]
fn an_outline_holds_the_words_of_titles_and_bodies_in_one_size() {
    let shapes = [
        holding(2, TITLE, &[("", "Head")]),
        holding(
            3,
            r#"<p:ph idx="1"/>"#,
            &[
                (r#"<a:pPr><a:buChar char="-"/></a:pPr>"#, "One"),
                (
                    r#"<a:pPr lvl="1"><a:buAutoNum type="arabicPeriod"/></a:pPr>"#,
                    "Two",
                ),
            ],
        ),
        holding(4, "", &[("", "Loose")]),
    ]
    .concat();
    let deck = outlined(1, shapes);
    let fonts = Fonts::new();
    let outline = setup(PrintShape::Handouts(HandoutSlides::Outline), A4);
    let pages = pages(&deck, outline, &[0], &fonts.options());
    let [page] = &pages[..] else {
        panic!("one page");
    };
    let found = words_over_the_master(page);
    let texts: Vec<&str> = found.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(texts, ["1", "Head", "-", "One", "1.", "Two"]);
    let at = |text: &str| found.iter().find(|(t, _)| t == text).expect("words").1;
    // Read on PowerPoint 16.114's page: a title 124 pt in on a baseline 123.5 pt down, its body's
    // words 6 pt further in and 27.6 pt lower, the next paragraph 25.4 pt lower and a level in.
    for (text, read) in [
        ("Head", (124.0, 123.5)),
        ("-", (124.0, 151.1)),
        ("One", (130.0, 151.1)),
        ("1.", (136.0, 176.5)),
    ] {
        let (x, y) = at(text);
        assert!((x - read.0).abs() < 1.5, "{text}: {x} against {}", read.0);
        assert!((y - read.1).abs() < 1.5, "{text}: {y} against {}", read.1);
    }
}

#[test]
fn an_outline_goes_on_over_the_foot_of_a_page() {
    let shapes = [
        holding(2, TITLE, &[("", "Head")]),
        holding(
            3,
            r#"<p:ph idx="1"/>"#,
            &["One", "Two", "Three"].map(|words| ("<a:pPr><a:buNone/></a:pPr>", words)),
        ),
    ]
    .concat();
    let deck = outlined(9, shapes);
    let fonts = Fonts::new();
    let outline = setup(PrintShape::Handouts(HandoutSlides::Outline), A4);
    let slides: Vec<usize> = (0..9).collect();
    let pages = pages(&deck, outline, &slides, &fonts.options());
    assert!(pages.len() > 1);
    let lines: usize = pages
        .iter()
        .map(|page| words_over_the_master(page).len())
        .sum();
    assert_eq!(
        lines,
        9 * 5,
        "a number, a title and three paragraphs a slide"
    );
    for page in &pages {
        let last = words_over_the_master(page)
            .iter()
            .map(|(_, (_, y))| *y)
            .fold(0.0, f64::max);
        assert!(last < 717.5, "the last line stands at {last}");
    }
}

#[test]
fn a_black_and_white_print_loses_the_fill_of_a_slides_shapes() {
    let deck = deck(1);
    let options = RenderOptions {
        colour: ColourMode::BlackAndWhite,
        ..RenderOptions::default()
    };
    let page = &pages(&deck, setup(PrintShape::Slides, A4), &[0], &options)[0];
    let fills: Vec<[u8; 3]> = all(page)
        .into_iter()
        .filter_map(|(_, item)| match item {
            Item::Path(p) => match p.fill.as_ref().map(|f| &f.paint) {
                Some(Paint::Solid(c)) => Some([c.rgb.r, c.rgb.g, c.rgb.b]),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert!(!fills.is_empty());
    assert!(fills.iter().all(|c| *c == [0xFF; 3]), "{fills:?}");
}

/// The slides of a handout stand on its master, so a master whose words wait for a font leaves
/// nothing to print them on: the print tells the font, and slides alone are printed.
#[test]
fn a_handout_waits_for_the_fonts_of_its_masters_words() {
    let mut deck = deck(1);
    let named = holding(2, "", &[("", "\u{8CC7}\u{6599}")]).replace(
        r#"sz="4400"/>"#,
        r#"sz="1200"><a:ea typeface="Noto Sans JP"/></a:rPr>"#,
    );
    let tree = r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"#;
    let map = r#"<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>"#;
    let master = format!(
        "<p:handoutMaster {NS}><p:cSld><p:spTree>{tree}{named}</p:spTree></p:cSld>{map}</p:handoutMaster>"
    );
    deck.handout_master = Some(HandoutMaster {
        master: read_part(master.as_bytes()).expect("a handout master"),
        rels: Vec::new(),
        theme: deck.masters[0].theme.clone(),
        theme_rels: Vec::new(),
    });
    let none_arrived = Arc::new(AppFonts::new(ArrivingSource::new()).expect("the lock reads"));
    let report = Arc::new(FontReport::new());
    let resolver = deck_resolver(&[], &none_arrived, &report).expect("no deck faces to parse");
    let mapping = default_font_mapping();
    let options = RenderOptions {
        text: Some(TextFonts {
            resolver: &resolver,
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        ..RenderOptions::default()
    };
    let drawn = |shape| PrintRun::new(&deck, &[0], setup(shape, A4)).draw(0, &options);
    match drawn(PrintShape::Handouts(HandoutSlides::Six)) {
        Err(RenderError::Waiting(groups)) => {
            assert!(groups.iter().any(|g| g == "sans-jp"), "{groups:?}");
        }
        other => panic!("the master's words were drawn: {other:?}"),
    }
    assert!(drawn(PrintShape::Slides).is_ok());
}
