//! The notes page PowerPoint prints: the notes master's decoration, the
//! page's placeholders, the slide image, and a long note's further pages.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Item, Paint};
use typecore_model::schema::a;
use typeslides_text::applied::shape_text_body;

use typeslides_model::resolve::Scope;

use super::*;
use crate::notes::render_notes_page;
use crate::notes::split::split;
use crate::slide::RenderOptions;
use crate::slide::drawer_tests::text::Fonts;

/// The page's own placeholders: the slide image and the body, stating no
/// box of their own (they take the master's by type, whatever their `idx`).
fn page_shapes(paragraphs: &[&str]) -> String {
    [
        placeholder(2, "sldImg", 2, "", ""),
        placeholder(3, "body", 1, "", &body_of(paragraphs)),
    ]
    .concat()
}

/// Whether `page` draws the red line [`master_shapes`] frames its slide image with.
fn framed_in_red(page: &Rendered) -> bool {
    let mut items = Vec::new();
    walk(&page.list.items, Affine::IDENTITY, &mut items);
    let red = Paint::Solid(ResolvedColor::new(Rgb::new(0xC0, 0, 0), 1.0));
    items.iter().any(
        |(_, i)| matches!(i, Item::Path(p) if p.stroke.as_ref().is_some_and(|s| s.paint == red)),
    )
}

/// A slide with no notes page is printed with the master's slide image and
/// number (`probes/notes.pptx` slide 5); the master's shapes that are not
/// placeholders are drawn on every page, its body is not.
#[test]
fn a_slide_without_a_notes_page_takes_the_masters_image_and_number() {
    let deck = deck(&master_shapes(), "", None);
    let pages = render_notes_page(&deck, 0, &Fonts::new().options()).expect("a page");
    assert_eq!(pages.len(), 1);
    let keys = keys(&pages[0]);
    assert_eq!(
        keys,
        vec![
            "notesMaster/0",
            "notesMaster/1/slide",
            "notesMaster/1",
            "notesMaster/3"
        ]
    );
}

/// A page of many slide image placeholders draws the slide in sixteen of them; the others keep
/// their frame, and each is reported.
#[test]
fn a_page_draws_the_slide_in_sixteen_of_its_placeholders() {
    let images: String = (0..40)
        .map(|n| placeholder(n + 2, "sldImg", n + 2, "", ""))
        .collect();
    let deck = deck(&master_shapes(), "", Some(&images));
    let pages = render_notes_page(&deck, 0, &Fonts::new().options()).expect("a page");
    let keys = keys(&pages[0]);
    let ending = |end: &str| keys.iter().filter(|key| key.ends_with(end)).count();
    assert_eq!(ending("/slide"), 16);
    assert_eq!(ending("/39"), 1);
    assert_eq!(pages[0].not_drawn.len(), 40 - 16);
}

/// A page stating `showMasterSp` 0 is drawn without the master's shapes, and its own placeholders
/// still take the master's box and frame (PowerPoint 16.114,
/// `testing/powerpoint-probes/handouts/make_master_shapes.py`).
#[test]
fn a_page_hiding_the_masters_shapes_draws_its_own_alone() {
    let mut deck = deck(&master_shapes(), "", Some(&page_shapes(&["A note."])));
    let drawn = |deck: &Deck| {
        render_notes_page(deck, 0, &Fonts::new().options())
            .expect("a page")
            .remove(0)
    };
    let shown = keys(&drawn(&deck));
    assert!(shown.contains(&"notesMaster/0".to_owned()), "{shown:?}");
    let slide = Arc::make_mut(&mut deck.slides[0]);
    if let Some(notes) = &mut slide.notes {
        notes.notes.show_master_sp = Some(false);
    }
    let own: Vec<String> = shown
        .into_iter()
        .filter(|k| !k.starts_with("notesMaster/"))
        .collect();
    assert_eq!(own.len(), 3, "the slide, its frame and the note: {own:?}");
    let hidden = drawn(&deck);
    assert_eq!(keys(&hidden), own);
    assert!(framed_in_red(&hidden));
}

/// A page placeholder stating no outline or fill takes the master's: the
/// red frame round the master's slide image is drawn round the page's.
#[test]
fn a_page_placeholder_takes_the_masters_frame() {
    let deck = deck(&master_shapes(), "", Some(&page_shapes(&["A note."])));
    let pages = render_notes_page(&deck, 0, &Fonts::new().options()).expect("a page");
    assert!(framed_in_red(&pages[0]));
}

/// The slide's picture is the slide drawn whole, scaled into the slide
/// image's box and cut to the slide, in front of the frame's shape.
#[test]
fn the_slide_picture_is_scaled_into_its_box_before_the_frame() {
    let deck = deck(&master_shapes(), "", Some(&page_shapes(&["A note."])));
    let pages = render_notes_page(&deck, 0, &Fonts::new().options()).expect("a page");
    let keys = keys(&pages[0]);
    let picture = keys
        .iter()
        .position(|k| k == "notes:slide/0/slide")
        .expect("the picture");
    let frame = keys
        .iter()
        .position(|k| k == "notes:slide/0")
        .expect("the frame");
    assert!(picture < frame, "{keys:?}");
    let Item::Group(g) = &pages[0].list.items[picture + 1] else {
        panic!("the picture's group");
    };
    // 528 by 297 px holding the 960 by 540 px slide.
    let [sx, _, _, sy, tx, ty] = g.transform.matrix();
    assert!((sx - 528.0 / 960.0).abs() < 1e-9 && (sy - 297.0 / 540.0).abs() < 1e-9);
    assert_eq!((tx, ty), (96.0, 72.0));
    assert!(g.clip.is_some());
    assert!(!g.items.is_empty(), "the slide's background at least");
}

/// The page's body takes the master body's box and `p:notesStyle`, which
/// stands for every master text style a notes page has.
#[test]
fn the_body_takes_the_masters_box_and_the_notes_style() {
    let style = r#"<p:notesStyle><a:lvl1pPr><a:defRPr sz="2400"/></a:lvl1pPr></p:notesStyle>"#;
    let deck = deck(&master_shapes(), style, Some(&page_shapes(&["Hello"])));
    let pages = render_notes_page(&deck, 0, &Fonts::new().options()).expect("a page");
    let hello = runs(&pages[0])
        .into_iter()
        .find(|(_, r)| r.text() == "Hello")
        .expect("the note's words");
    assert!((hello.1.size() - 24.0 * 96.0 / 72.0).abs() < 1e-9);
    let origin = hello.0.apply(hello.1.origin());
    assert!(origin.x > 72.0 && origin.x < 72.0 + 20.0, "{origin:?}");
    assert!(origin.y > 400.0 && origin.y < 460.0, "{origin:?}");
}

/// A note longer than its body goes on to further pages: those hold no
/// slide image, and their body keeps the master body's left and runs from
/// 0.75 in below the page's top. Every paragraph is drawn once.
#[test]
fn a_long_note_goes_on_to_further_pages_without_the_slide_image() {
    let lines: Vec<String> = (1..=60)
        .map(|n| format!("Paragraph {n} of a long note."))
        .collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let deck = deck(&master_shapes(), "", Some(&page_shapes(&refs)));
    let pages = render_notes_page(&deck, 0, &Fonts::new().options()).expect("pages");
    assert!(pages.len() > 1, "{} pages", pages.len());
    assert!(keys(&pages[0]).iter().any(|k| k.ends_with("/slide")));
    for page in &pages[1..] {
        assert!(
            !keys(page).iter().any(|k| k.ends_with("/slide")),
            "{:?}",
            keys(page)
        );
    }
    let drawn: Vec<String> = pages
        .iter()
        .flat_map(|p| runs(p).into_iter().map(|(_, r)| r.text().to_owned()))
        .filter(|t| t.starts_with("Paragraph"))
        .collect();
    assert_eq!(drawn, lines);
    let first_on_second = runs(&pages[1])
        .into_iter()
        .find(|(_, r)| r.text().starts_with("Paragraph"))
        .expect("the second page's words");
    let y = first_on_second.0.apply(first_on_second.1.origin()).y;
    assert!(y > 72.0 && y < 72.0 + 40.0, "{y}");
}

/// Without fonts the note is one page and its words are reported.
#[test]
fn without_fonts_a_note_is_one_page() {
    let deck = deck(&master_shapes(), "", Some(&page_shapes(&["A note."])));
    let pages = render_notes_page(&deck, 0, &RenderOptions::default()).expect("a page");
    assert_eq!(pages.len(), 1);
    assert!(!pages[0].not_drawn.is_empty());
}

/// A paragraph broken across pages is cut at the character the line starts
/// at, a run spanning the cut split in two; its tail opens with no space
/// before it and no bullet.
#[test]
fn a_paragraph_is_cut_inside_a_run() {
    let xml = format!(
        r#"<p:txBody {NS}><a:bodyPr/><a:p><a:r><a:t>abc</a:t></a:r><a:r><a:t>defg</a:t></a:r></a:p><a:p><a:r><a:t>next</a:t></a:r></a:p></p:txBody>"#
    );
    let body: a::TextBody = read_part(xml.as_bytes()).expect("a body");
    let deck = deck(&master_shapes(), "", Some(&page_shapes(&["x"])));
    let scope = Scope::notes(&deck, 0).expect("a scope");
    let shape: p::Shape = read_part(
        format!(r#"<p:sp {NS}><p:nvSpPr><p:cNvPr id="3" name="b"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/>{}</p:sp>"#, xml.replace(&format!("<p:txBody {NS}>"), "<p:txBody>"))
            .as_bytes(),
    )
    .expect("a shape");
    let measured = shape_text_body(&scope, &shape)
        .expect("text")
        .expect("a body")
        .paragraphs;
    let (kept, rest) = split(&body.p, &measured, (0, 5));
    let texts = |p: &a::TextParagraph| {
        p.choice
            .iter()
            .filter_map(|c| match c {
                a::TextParagraphChoiceChoice::R(r) => r.t.clone(),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(kept.len(), 1);
    assert_eq!(texts(&kept[0]), ["abc", "de"]);
    assert_eq!(rest.len(), 2);
    assert_eq!(texts(&rest[0]), ["fg"]);
    let p_pr = rest[0].p_pr.as_deref().expect("properties");
    assert!(matches!(
        p_pr.choice_4,
        Some(a::TextParagraphPropertiesChoice4Choice::BuNone(_))
    ));
    assert_eq!(texts(&rest[1]), ["next"]);
    let (kept, rest) = split(&body.p, &measured, (1, 0));
    assert_eq!((kept.len(), rest.len()), (1, 1));
    assert!(
        rest[0].p_pr.is_none(),
        "a paragraph moved whole keeps its own properties"
    );
}
