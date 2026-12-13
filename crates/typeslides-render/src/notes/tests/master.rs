//! The page of the notes master view.

use typecore_draw::{Affine, Item};
use typecore_render::element_style::Composing;
use typecore_render::text::Composed;
use typecore_render::ui_language::UiLanguage;
use typecore_text::editing::{TextPos, TextSpan};

use super::{deck, keys, master_shapes, runs};
use crate::slide::drawer_tests::text::{Fonts, walk};
use crate::test_support::Fixture;
use crate::{
    RenderOptions, Rendered, notes_size, render_notes_master_composing, render_notes_master_page,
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
    let drawn = render_notes_master_page(&deck, &options).expect("a page");
    assert_eq!(
        keys(&drawn),
        [
            "notesMaster/0",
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
    let (width, height) = notes_size(&deck);
    assert_eq!(drawn.list.bounds().width, width);
    assert_eq!(drawn.list.bounds().height, height);
}

#[test]
fn a_deck_with_no_notes_master_shows_the_default_one_with_its_prompts() {
    let deck = Fixture::default().deck();
    let options = RenderOptions::default();
    let notes = render_notes_master_page(&deck, &options).expect("a page");
    // Header, date, slide image, body, footer and number.
    assert_eq!(
        keys(&notes),
        (0..6)
            .map(|at| format!("notesMaster/{at}"))
            .collect::<Vec<_>>()
    );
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
    let page = render_notes_master_page(&deck, &options).expect("a page");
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
    };
    let alone = render_notes_master_composing(&deck, &composing, &options)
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
        render_notes_master_composing(&deck, &elsewhere, &options)
            .expect("a drawing")
            .is_none()
    );
}
