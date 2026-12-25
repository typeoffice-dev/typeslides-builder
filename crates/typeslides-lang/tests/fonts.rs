//! A font replaced throughout a deck (`replace_font`): wherever the source names it, once for
//! each place of the source, and nowhere else.

use std::collections::BTreeMap;
use std::path::Path;

use typecore_doc::Files;
use typecore_lang::ast::lower;
use typecore_lang::edited;
use typecore_registry::Node;
use typeslides_doc::{ENTRY, evaluate, read_folder};
use typeslides_lang::{FontReplaced, SLIDES_LANG, fonts_named, replace_font};

const MEDIA: &str = "slides/media.tsx";
const LINK: &str = "font={{ latin: \"Calibri\", ea: \"맑은 고딕\" }}";

/// The quarterly deck, the fonts of its link written as `fonts`.
fn deck(fonts: &str) -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let text = String::from_utf8(files[MEDIA].clone()).expect("UTF-8");
    assert!(text.contains(LINK));
    files.insert(MEDIA.into(), text.replacen(LINK, fonts, 1).into_bytes());
    files
}

fn tree(files: &Files) -> Node {
    evaluate(files, ENTRY).expect("the deck evaluates").root
}

/// `files` with `replaced` carried out.
fn after(files: &Files, tree: &Node, replaced: &FontReplaced) -> Files {
    let edits = lower(&SLIDES_LANG, files, Some(tree), &replaced.edits).expect("lowers");
    edited(files, &edits).expect("applies").0
}

/// The fonts `files` names, those it names under `from` counted with `to`.
fn renamed(files: &Files, from: &str, to: &str) -> BTreeMap<String, usize> {
    let mut fonts = fonts_named(&tree(files));
    if let Some(count) = fonts.remove(from) {
        *fonts.entry(to.to_owned()).or_default() += count;
    }
    fonts
}

#[test]
fn a_font_is_replaced_wherever_the_deck_names_it() {
    let files = deck(LINK);
    let read = tree(&files);
    assert!(fonts_named(&read).contains_key("Calibri"));
    assert!(fonts_named(&read).keys().all(|font| !font.starts_with('+')));

    // Told by its name whatever the case of its letters.
    let replaced = replace_font(&files, &read, "calibri", "Verdana");
    assert_eq!(replaced.kept, Vec::<String>::new());
    let now = after(&files, &read, &replaced);
    assert_eq!(
        fonts_named(&tree(&now)),
        renamed(&files, "Calibri", "Verdana")
    );
    let media = String::from_utf8(now[MEDIA].clone()).expect("UTF-8");
    assert!(media.contains("font={{ latin: \"Verdana\", ea: \"맑은 고딕\" }}"));

    let none = replace_font(&files, &read, "No Such Font", "Verdana");
    assert_eq!(none, FontReplaced::default());
}

#[test]
fn a_name_the_source_computes_is_kept_and_counted() {
    let files = deck("font={[\"Geo\", \"rgia\"].join(\"\")}");
    let read = tree(&files);
    assert_eq!(fonts_named(&read).get("Georgia"), Some(&1));
    let replaced = replace_font(&files, &read, "Georgia", "Verdana");
    assert_eq!(replaced.edits, Vec::new());
    assert_eq!(replaced.kept.len(), 1);
}
