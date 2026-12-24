//! The notes pane: the body placeholder's paragraphs set at the pane's width in its one size
//! and colour, keyed and counted as the notes page keys and counts them.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{DisplayList, Item, Paint};
use typecore_font::{BufferFontResolver, FontFace};
use typecore_render::boxes::text::SlideText;

use super::text::{deck_with, inked, long_note, pages_of};
use super::*;
use crate::notes::{NotesPaneOptions, notes_text, render_notes_pane};
use crate::slide::drawer_tests::text::Fonts;

/// The notes pane at `width` px, set in Arial at 13 pt with a 12 px inset.
fn pane_of(deck: &Deck, width: f64) -> Rendered {
    let pane = NotesPaneOptions {
        width,
        inset: 12.0,
        font_size_pt: 13.0,
        font_family: Some("Arial".to_owned()),
        font_family_ea: None,
        colour: None,
    };
    render_notes_pane(deck, 0, &pane, &Fonts::new().options()).expect("the pane")
}

/// The pane's colour draws every word, whatever colour the run resolves to,
/// as PowerPoint's notes pane draws its text in the pane's text colour.
#[test]
fn the_notes_pane_draws_its_words_in_the_pane_colour() {
    let deck = deck_with("Revenue fell in the north.");
    let white = ResolvedColor::new(Rgb::new(255, 255, 255), 1.0);
    let pane = NotesPaneOptions {
        width: 900.0,
        inset: 12.0,
        font_size_pt: 13.0,
        font_family: Some("Arial".to_owned()),
        font_family_ea: None,
        colour: Some(white),
    };
    let rendered = render_notes_pane(&deck, 0, &pane, &Fonts::new().options()).expect("the pane");
    let fills = text_fills(&rendered.list);
    assert!(!fills.is_empty(), "the words are drawn");
    assert!(fills.iter().all(|c| *c == white), "{fills:?}");
    let plain = text_fills(&pane_of(&deck, 900.0).list);
    assert!(plain.iter().all(|c| *c != white), "{plain:?}");
}

/// A note searched in the pane finds every occurrence with the boxes the
/// pane draws it in and the excerpt a list of results shows, as a slide's
/// words are found.
#[test]
fn the_notes_pane_finds_a_query_with_its_boxes_and_its_excerpt() {
    let deck = deck_with("Revenue fell in the north.\nCosts fell faster than revenue did.");
    let wide = pane_of(&deck, 900.0);
    let hits = SlideText::new(&wide.list, &wide.text).search("fell");
    assert_eq!(hits.len(), 2, "{hits:?}");
    // The body placeholder is the first shape of the notes page.
    let key = format!("notes:{}/0", deck.slides[0].key);
    for hit in &hits {
        assert_eq!(hit.key, key);
        assert_eq!(hit.boxes.len(), 1, "{hit:?}");
        let b = hit.boxes[0];
        assert!(b.x >= 12.0 && b.y >= 0.0, "{b:?}");
        assert!(
            b.x + b.width <= wide.list.bounds().width
                && b.y + b.height <= wide.list.bounds().height,
            "{b:?} is outside the pane"
        );
    }
    assert_eq!(hits[0].excerpt.before, "Revenue ");
    assert_eq!(hits[0].excerpt.matched, "fell");
    assert!(hits[1].boxes[0].y > hits[0].boxes[0].y, "{hits:?}");
}

/// The pane wraps the note at its width and grows with the lines it takes,
/// finding the same occurrences at every width.
#[test]
fn the_notes_pane_wraps_at_its_width_and_is_as_tall_as_its_lines() {
    let deck = deck_with(&long_note());
    let wide = pane_of(&deck, 900.0);
    let narrow = pane_of(&deck, 300.0);
    assert_eq!(narrow.list.bounds().width, 300.0);
    assert!(
        narrow.list.bounds().height > wide.list.bounds().height * 2.0,
        "{} against {}",
        narrow.list.bounds().height,
        wide.list.bounds().height
    );
    let found = |r: &Rendered| {
        SlideText::new(&r.list, &r.text)
            .search("sentence")
            .into_iter()
            .map(|h| h.excerpt.matched.replace(' ', ""))
            .collect::<Vec<_>>()
    };
    assert_eq!(found(&wide).len(), 90);
    assert_eq!(found(&wide), found(&narrow));
    assert_eq!(inked(&wide), inked(&narrow));
}

/// A slide without a notes page gives an empty pane its insets tall; a body holding one empty
/// paragraph takes that paragraph's line and draws nothing.
/// A slide without notes gives the empty body its first letter of notes gives it: no words,
/// one line of the pane's size, keyed as an authored notes page keys its body; the letters
/// composed into that key are drawn in it.
#[test]
fn a_slide_without_notes_gives_the_empty_body_its_first_letter_goes_into() {
    use crate::notes::render_notes_pane_composing;
    use typecore_render::element_style::Composing;
    use typecore_render::text::Composed;
    use typecore_text::editing::{TextPos, TextSpan};

    let deck = deck(&master_shapes(), "", None);
    let pane = pane_of(&deck, 400.0);
    let body = format!("notes:{}/1", deck.slides[0].key);
    assert_eq!(keys(&pane), vec![body.clone()]);
    assert!(pane.list.bounds().height > 24.0);
    assert!(runs(&pane).is_empty());
    let edits = [Composed {
        range: TextSpan {
            start: TextPos::new(0, 0),
            end: TextPos::new(0, 0),
        },
        text: "A",
    }];
    let composing = Composing {
        key: &body,
        cell: None,
        edits: &edits,
        refit: false,
        crop: None,
    };
    let pane_options = NotesPaneOptions {
        width: 400.0,
        inset: 12.0,
        font_size_pt: 13.0,
        font_family: Some("Arial".to_owned()),
        font_family_ea: None,
        colour: None,
    };
    let fonts = Fonts::new();
    let drawn = render_notes_pane_composing(&deck, 0, &pane_options, &composing, &fonts.options())
        .expect("a drawing")
        .expect("the body");
    let words: String = runs(&drawn).into_iter().map(|(_, r)| r.text()).collect();
    assert_eq!(words, "A");
    let empty = pane_of(&deck_with(""), 400.0);
    assert!(empty.list.bounds().height > 24.0);
    assert!(runs(&empty).is_empty());
}

/// The solid colours the glyphs of `list` are filled with, in order.
fn text_fills(list: &DisplayList) -> Vec<ResolvedColor> {
    fn walk(items: &[Item], out: &mut Vec<ResolvedColor>) {
        for item in items {
            match item {
                Item::Glyphs(run) => {
                    if let Some(Paint::Solid(c)) = run.fill.as_ref().map(|f| &f.paint) {
                        out.push(*c);
                    }
                }
                Item::Group(group) => walk(&group.items, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&list.items, &mut out);
    out
}

/// A line break of the notes stays one: the notes text holds it as `\u{b}`,
/// the pane breaks the line there, and a search does not run across it.
#[test]
fn a_line_break_in_the_notes_breaks_the_panes_line_and_stops_a_search() {
    let br =
        r#"</a:t></a:r><a:br/><a:r><a:rPr lang="en-US"><a:latin typeface="Arial"/></a:rPr><a:t>"#;
    let deck = deck_with(&format!("first al{br}pha second"));
    let notes = &deck.slides[0].notes.as_ref().expect("notes").notes;
    assert_eq!(
        notes_text(notes).as_deref(),
        Some("first al\u{b}pha second")
    );
    let pane = pane_of(&deck, 900.0);
    let text = SlideText::new(&pane.list, &pane.text);
    assert!(text.search("alpha").is_empty());
    let al = text.search("first al");
    let pha = text.search("pha second");
    assert_eq!((al.len(), pha.len()), (1, 1));
    assert!(
        pha[0].boxes[0].y > al[0].boxes[0].y,
        "the words after the break stand on the next line: {al:?} {pha:?}"
    );
    // A page of the notes text draws its number and every word, the break none.
    let pages = pages_of(&deck);
    assert_eq!(inked(&pages[0]), "1firstalphasecond");
}

/// A notes page whose body holds a centred bold run 40 pt red, an empty paragraph, and an
/// underlined bulleted point.
fn formatted() -> Deck {
    let arial = r#"<a:latin typeface="Arial"/>"#;
    let body = format!(
        concat!(
            "<p:txBody><a:bodyPr/><a:lstStyle/>",
            r#"<a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="4000" b="1">"#,
            r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>{arial}</a:rPr>"#,
            "<a:t>Centred bold</a:t></a:r></a:p>",
            r#"<a:p><a:endParaRPr lang="en-US">{arial}</a:endParaRPr></a:p>"#,
            r#"<a:p><a:pPr marL="342900" indent="-342900"><a:buFont typeface="Arial"/>"#,
            r#"<a:buChar char="&#8226;"/></a:pPr><a:r><a:rPr lang="en-US" u="sng">{arial}</a:rPr>"#,
            "<a:t>Underlined point</a:t></a:r></a:p>",
            "</p:txBody>"
        ),
        arial = arial
    );
    let page = placeholder(3, "body", 1, &boxed((72, 400, 576, 480)), &body);
    deck(&master_shapes(), "", Some(&page))
}

/// The pane draws the body's bold, its bullet with its indent, its alignment across the
/// column and its empty paragraph as a blank line, every word at the pane's one size, as
/// PowerPoint 16.114's notes pane does; the run's own size is not drawn.
#[test]
fn the_pane_draws_bold_bullets_alignment_and_empty_paragraphs_at_one_size() {
    let deck = formatted();
    let pane = pane_of(&deck, 900.0);
    let drawn = runs(&pane);
    let size = 13.0 * 96.0 / 72.0;
    assert!(!drawn.is_empty());
    for (_, run) in &drawn {
        assert!(
            (run.size() - size).abs() < 1e-6,
            "{} at {}",
            run.text(),
            run.size()
        );
    }
    assert!(
        drawn.iter().any(|(_, r)| r.text() == "\u{2022}"),
        "the bullet is drawn"
    );
    // The fixture's Arial has no bold face: bold is drawn emboldened, an outlined copy under
    // the glyphs.
    let outlined = |text: &str| {
        drawn
            .iter()
            .any(|(_, r)| r.text().contains(text) && r.stroke.is_some())
    };
    assert!(outlined("Centred"), "the bold run is emboldened");
    assert!(!outlined("Underlined"), "the plain run is not");
    // The pane draws no box of its own, so a path is the underline.
    fn paths(items: &[Item]) -> usize {
        items
            .iter()
            .map(|i| match i {
                Item::Path(_) => 1,
                Item::Group(g) => paths(&g.items),
                _ => 0,
            })
            .sum()
    }
    assert!(paths(&pane.list.items) > 0, "the underline is drawn");
    let text = SlideText::new(&pane.list, &pane.text);
    let centred = text.search("Centred bold")[0].boxes[0];
    let middle = centred.x + centred.width / 2.0;
    assert!(
        (middle - 450.0).abs() < 2.0,
        "centred across the column: {centred:?}"
    );
    let point = text.search("Underlined")[0].boxes[0];
    assert!(
        point.y - centred.y > 1.5 * centred.height,
        "the empty paragraph keeps its line: {centred:?} {point:?}"
    );
    assert!(
        point.x > centred.x.min(12.0) + 20.0,
        "the point is indented: {point:?}"
    );
}

/// The pane's body drawn with words not built yet: keyed as the notes page keys the body, its
/// words as the edits leave them; nothing for a key naming another shape.
#[test]
fn the_pane_draws_its_body_with_the_words_not_built_yet() {
    use crate::notes::render_notes_pane_composing;
    use typecore_render::element_style::Composing;
    use typecore_render::text::Composed;
    use typecore_text::editing::{TextPos, TextSpan};

    let deck = deck_with("A note.");
    let fonts = Fonts::new();
    let options = fonts.options();
    let pane = NotesPaneOptions {
        width: 600.0,
        inset: 12.0,
        font_size_pt: 13.0,
        font_family: None,
        font_family_ea: None,
        colour: None,
    };
    let body = format!("notes:{}/0", deck.slides[0].key);
    let edits = [Composed {
        range: TextSpan {
            start: TextPos::new(0, 2),
            end: TextPos::new(0, 2),
        },
        text: "short ",
    }];
    let composing = Composing {
        key: &body,
        cell: None,
        edits: &edits,
        refit: false,
        crop: None,
    };
    let drawn = render_notes_pane_composing(&deck, 0, &pane, &composing, &options)
        .expect("a drawing")
        .expect("the body");
    assert_eq!(keys(&drawn), vec![body.clone()]);
    let words: String = runs(&drawn).into_iter().map(|(_, r)| r.text()).collect();
    assert_eq!(words, "A short note.");
    let number = format!("notes:{}/1", deck.slides[0].key);
    let elsewhere = Composing {
        key: &number,
        ..composing
    };
    assert!(
        render_notes_pane_composing(&deck, 0, &pane, &elsewhere, &options)
            .expect("a drawing")
            .is_none()
    );
}

/// Words composed into the pane that add lines make the pane as tall as the same words built:
/// the list reaches the foot of the composed lines, so none of them is drawn past it.
#[test]
fn composed_words_that_add_lines_make_the_pane_as_tall_as_them() {
    use crate::notes::render_notes_pane_composing;
    use typecore_render::element_style::Composing;
    use typecore_render::text::Composed;
    use typecore_text::editing::{TextPos, TextSpan};

    let note = long_note();
    let deck = deck_with("A note.");
    let built = deck_with(&format!("A {note}note."));
    let fonts = Fonts::new();
    let options = fonts.options();
    let pane = NotesPaneOptions {
        width: 300.0,
        inset: 12.0,
        font_size_pt: 13.0,
        font_family: Some("Arial".to_owned()),
        font_family_ea: None,
        colour: None,
    };
    let body = format!("notes:{}/0", deck.slides[0].key);
    let edits = [Composed {
        range: TextSpan {
            start: TextPos::new(0, 2),
            end: TextPos::new(0, 2),
        },
        text: &note,
    }];
    let composing = Composing {
        key: &body,
        cell: None,
        edits: &edits,
        refit: false,
        crop: None,
    };
    let composed = render_notes_pane_composing(&deck, 0, &pane, &composing, &options)
        .expect("a drawing")
        .expect("the body");
    let whole = render_notes_pane(&built, 0, &pane, &options).expect("the pane");
    assert_eq!(inked(&composed), inked(&whole));
    assert_eq!(composed.list.bounds(), whole.list.bounds());
}

/// A face of the font fixtures, read whole.
fn fixture(file: &str) -> FontFace {
    FontFace::from_bytes(crate::typecore_dir::fixture_face(file), 0).expect("the face parses")
}

/// A note whose one run states a Latin face and an East Asian face of its own, drawn in the
/// pane with `latin` and `east_asian` as its faces, and the face each word is drawn in. The
/// pane's faces are DejaVu Sans (「Pane Sans」) and Typecore Test Vert Static (「Pane EA」); the run's
/// are Slideglance Test Mtx Sample (「Run Latin」) and Typecore Test Vert Variable (「Run EA」).
fn stated_faces(latin: Option<&str>, east_asian: Option<&str>) -> Vec<(String, String)> {
    let mut resolver = BufferFontResolver::new();
    resolver.insert("Pane Sans", fixture("DejaVuSans.ttf"));
    resolver.insert("Run Latin", fixture("TypecoreTest-MtxSample.ttf"));
    resolver.insert("Pane EA", fixture("TypecoreTest-VertStatic.ttf"));
    resolver.insert("Run EA", fixture("TypecoreTest-VertVariable.ttf"));
    let fonts = Fonts::of(resolver);
    let body = concat!(
        "<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang=\"ko-KR\">",
        "<a:latin typeface=\"Run Latin\"/><a:ea typeface=\"Run EA\"/>",
        "<a:cs typeface=\"Run Latin\"/></a:rPr><a:t>Revenue \u{65e5}</a:t></a:r></a:p>",
        "</p:txBody>"
    );
    let page = placeholder(3, "body", 1, &boxed((72, 400, 576, 480)), body);
    let deck = deck(&master_shapes(), "", Some(&page));
    let pane = NotesPaneOptions {
        width: 900.0,
        inset: 12.0,
        font_size_pt: 13.0,
        font_family: latin.map(str::to_owned),
        font_family_ea: east_asian.map(str::to_owned),
        colour: None,
    };
    let rendered = render_notes_pane(&deck, 0, &pane, &fonts.options()).expect("the pane");
    assert!(rendered.not_drawn.is_empty(), "{:?}", rendered.not_drawn);
    runs(&rendered)
        .into_iter()
        .map(|(_, run)| {
            let face = &rendered.faces.as_slice()[run.face().index()];
            (
                run.text().trim().to_owned(),
                face.family_name().unwrap_or_default(),
            )
        })
        .filter(|(text, _)| !text.is_empty())
        .collect()
}

/// The pane draws a run in its own faces, the Latin face for the Latin words and the East
/// Asian face for the East Asian ones, whatever faces the run states, as PowerPoint 16.114's
/// notes pane draws every run in its UI face (PowerPoint 16.114에서 측정); a pane that names no
/// face draws the faces the run states.
#[test]
fn the_pane_draws_a_run_in_its_own_faces_whatever_faces_the_run_states() {
    let drawn = stated_faces(Some("Pane Sans"), Some("Pane EA"));
    let face_of = |drawn: &[(String, String)], text: &str| {
        drawn
            .iter()
            .find(|(t, _)| t == text)
            .map(|(_, face)| face.clone())
            .unwrap_or_else(|| panic!("「{text}」 is drawn: {drawn:?}"))
    };
    assert_eq!(face_of(&drawn, "Revenue"), "DejaVu Sans", "{drawn:?}");
    assert_eq!(
        face_of(&drawn, "\u{65e5}"),
        "Typecore Test Vert Static",
        "{drawn:?}"
    );
    let stated = stated_faces(None, None);
    assert_eq!(
        face_of(&stated, "Revenue"),
        "Slideglance Test Mtx Sample",
        "{stated:?}"
    );
    assert_eq!(
        face_of(&stated, "\u{65e5}"),
        "Typecore Test Vert Variable",
        "{stated:?}"
    );
}
