//! The pages of the notes master view and the handout master view.

use typecore_draw::{Affine, Group, Item};
use typecore_render::element_style::Composing;
use typecore_render::text::Composed;
use typecore_render::ui_language::UiLanguage;
use typecore_text::editing::{TextPos, TextSpan};
use typeslides_registry::kinds::PageMaster;

use super::{body_of, boxed, deck, deck_of, keys, master_shapes, placeholder, runs};
use crate::slide::drawer_tests::text::{Fonts, walk};
use crate::test_support::{Fixture, rect_shape};
use crate::{
    RenderOptions, Rendered, notes_size, page_master_placeholders, render_page_master,
    render_page_master_composing, slide_size,
};

/// The words drawn under the top-level group keyed `key`.
fn words_of(drawn: &Rendered, key: &str) -> String {
    let group: Vec<Item> = drawn
        .list
        .items
        .iter()
        .filter(
            |i| matches!(i, Item::Group(g) if g.key.as_ref().is_some_and(|k| k.as_str() == key)),
        )
        .cloned()
        .collect();
    let mut out = Vec::new();
    walk(&group, Affine::IDENTITY, &mut out);
    out.into_iter()
        .filter_map(|(_, i)| match i {
            Item::Glyphs(run) => Some(run.text()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_notes_masters_page_draws_its_own_shapes_as_the_pages_elements() {
    let deck = deck(&master_shapes(), "", None);
    let options = RenderOptions {
        edit_geometry: true,
        ..RenderOptions::default()
    };
    let drawn = render_page_master(&deck, PageMaster::Notes, &options).expect("a page");
    assert_eq!(
        keys(&drawn),
        [
            "notesMaster/0",
            "notesMaster/1/slide",
            "notesMaster/1",
            "notesMaster/2",
            "notesMaster/3"
        ]
    );
    assert_eq!(
        drawn.elements.len(),
        4,
        "{:?}",
        drawn.elements.iter().map(|e| &e.key).collect::<Vec<_>>()
    );
    assert!(
        drawn.elements.iter().all(|e| e.own_part),
        "every element is the page's own"
    );
    let image = drawn.elements.iter().find(|e| e.key == "notesMaster/1");
    assert!(
        image.is_some_and(|e| e.fills),
        "a press inside the slide image reaches it"
    );
    let (width, height) = notes_size(&deck);
    assert_eq!(drawn.list.bounds().width, width);
    assert_eq!(drawn.list.bounds().height, height);
}

#[test]
fn a_deck_with_no_page_masters_shows_the_default_ones_with_their_prompts() {
    let deck = Fixture::default().deck();
    let fonts = Fonts::new();
    let options = RenderOptions {
        ui_language: UiLanguage::Korean,
        ..fonts.options()
    };
    let notes = render_page_master(&deck, PageMaster::Notes, &options).expect("a page");
    // Header, date, slide image with the picture under it, body, footer and number.
    assert_eq!(
        keys(&notes),
        [
            "notesMaster/0",
            "notesMaster/1",
            "notesMaster/2/slide",
            "notesMaster/2",
            "notesMaster/3",
            "notesMaster/4",
            "notesMaster/5"
        ]
    );
    let handout = render_page_master(&deck, PageMaster::Handout, &options).expect("a page");
    // Header, date, footer and number.
    assert_eq!(
        keys(&handout),
        (0..4)
            .map(|at| format!("handoutMaster/{at}"))
            .collect::<Vec<_>>()
    );
    assert_eq!(words_of(&handout, "handoutMaster/0"), "머리글");
    assert_eq!(words_of(&handout, "handoutMaster/2"), "바닥글");
    assert_eq!(words_of(&handout, "handoutMaster/3"), "\u{2039}#\u{203a}");
    let (width, height) = notes_size(&deck);
    assert_eq!(
        (handout.list.bounds().width, handout.list.bounds().height),
        (width, height)
    );
}

/// The group of `drawn`'s page keyed `key`.
fn group<'a>(drawn: &'a Rendered, key: &str) -> &'a Group {
    drawn
        .list
        .items
        .iter()
        .find_map(|i| match i {
            Item::Group(g) if g.key.as_ref().is_some_and(|k| k.as_str() == key) => Some(g),
            _ => None,
        })
        .expect("a group of the page")
}

/// The slide image of the notes master shows the first slide master's page: its shapes and the
/// text its placeholders hold, in the box, and no prompt of a placeholder holding none.
#[test]
fn the_slide_image_shows_the_first_slide_masters_page_without_prompts() {
    let fixture = Fixture {
        master: [
            rect_shape(
                9,
                (0, 0, 100, 100),
                "",
                r#"<a:solidFill><a:srgbClr val="DDDDDD"/></a:solidFill>"#,
            ),
            placeholder(
                2,
                "title",
                0,
                &boxed((40, 40, 800, 100)),
                &body_of(&["Style"]),
            ),
            placeholder(3, "ftr", 3, &boxed((40, 600, 300, 40)), &body_of(&[""])),
        ]
        .concat(),
        ..Fixture::default()
    };
    let deck = deck_of(fixture, &master_shapes(), "", None);
    let fonts = Fonts::new();
    let options = RenderOptions {
        ui_language: UiLanguage::Korean,
        edit_geometry: true,
        text_geometry: true,
        ..fonts.options()
    };
    let drawn = render_page_master(&deck, PageMaster::Notes, &options).expect("a page");
    assert_eq!(words_of(&drawn, "notesMaster/1/slide"), "Style");

    let picture = group(&drawn, "notesMaster/1/slide");
    let placed = |i: &Item| match i {
        Item::Group(g) => g.key.is_some(),
        _ => false,
    };
    assert!(!picture.items.iter().any(placed), "nothing in it is keyed");
    // The slide's corner stands at the box's, and its width fills the box's.
    let [across, _, _, _, x, y] = picture.transform.matrix();
    assert_eq!((x, y), (96.0, 72.0));
    assert!((across * slide_size(&deck).0 - 528.0).abs() < 0.01);
    assert!(
        drawn
            .elements
            .iter()
            .all(|e| e.key.starts_with("notesMaster/")),
        "nothing in it is an element of the page"
    );
    assert!(drawn.text.iter().all(|t| t.key.starts_with("notesMaster/")));
}

/// The view outlines the placeholders of the page masters, but the slide image, whose frame is
/// drawn, and none of them offers anything to insert.
#[test]
fn the_page_masters_placeholders_are_outlined_but_the_slide_image() {
    let deck = Fixture::default().deck();
    let marks = page_master_placeholders(&deck, PageMaster::Notes);
    let outlined: Vec<(&str, bool)> = marks.iter().map(|m| (m.key.as_str(), m.outlined)).collect();
    assert_eq!(
        outlined,
        [
            ("notesMaster/0", true),
            ("notesMaster/1", true),
            ("notesMaster/2", false),
            ("notesMaster/3", true),
            ("notesMaster/4", true),
            ("notesMaster/5", true)
        ]
    );
    assert!(marks.iter().all(|m| m.offer.is_none()));
    let handout = page_master_placeholders(&deck, PageMaster::Handout);
    assert_eq!(handout.len(), 4);
    assert!(handout.iter().all(|m| m.outlined && m.offer.is_none()));
    let header = handout[0].frame.expect("a box");
    assert_eq!((header.x, header.y), (0.0, 0.0));
    assert!((header.width - 312.0).abs() < 0.01, "{header:?}");
}

#[test]
fn the_notes_masters_empty_body_shows_its_prompt_and_types_the_words_alone() {
    let deck = deck(&master_shapes(), "", None);
    let fonts = Fonts::new();
    let options = RenderOptions {
        ui_language: UiLanguage::Korean,
        text_geometry: true,
        ..fonts.options()
    };
    let page = render_page_master(&deck, PageMaster::Notes, &options).expect("a page");
    assert_eq!(words_of(&page, "notesMaster/2"), "텍스트를 입력하십시오.");
    // The body's own empty words are recorded, where the caret stands; none of the prompt's.
    let body: Vec<_> = page
        .text
        .iter()
        .filter(|t| t.key == "notesMaster/2")
        .collect();
    assert_eq!(body.len(), 1);
    assert!(body[0].boxes.is_empty(), "a prompt records no words");

    let edits = [Composed {
        range: TextSpan {
            start: TextPos::new(0, 0),
            end: TextPos::new(0, 0),
        },
        text: "Typed",
    }];
    let composing = Composing {
        key: "notesMaster/2",
        cell: None,
        edits: &edits,
        refit: false,
        crop: None,
    };
    let alone = render_page_master_composing(&deck, PageMaster::Notes, &composing, &options)
        .expect("a drawing")
        .expect("the body");
    assert_eq!(keys(&alone), ["notesMaster/2"]);
    let words: String = runs(&alone).into_iter().map(|(_, r)| r.text()).collect();
    assert_eq!(words, "Typed");

    let elsewhere = Composing {
        key: "notesMaster/9",
        ..composing
    };
    assert!(
        render_page_master_composing(&deck, PageMaster::Notes, &elsewhere, &options)
            .expect("a drawing")
            .is_none()
    );
}
