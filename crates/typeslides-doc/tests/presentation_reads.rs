//! A difference in the presentation marks every slide, or no slide draws differently for it:
//! each field of `p:presentation` changed alone either answers that every slide is redrawn
//! ([`presentation_redraws`]), or leaves every slide of the feature deck drawn as before.

use crate::common;

use std::path::Path;
use std::sync::Arc;

use typecore_doc::Files;
use typecore_font::{AppFonts, CjkPlatform, default_font_mapping};
use typecore_ooxml::Value;
use typeslides_doc::{
    DeckModel, ENTRY, build, changes_between, drawn_changes_between, presentation_redraws,
    read_folder, text_resolver,
};
use typeslides_model::deck::Deck;
use typeslides_model::schema::p;
use typeslides_render::{RenderOptions, Rendered, TextFonts, render_slide};

/// `value` set where it was unset, unset where it was set.
fn toggle<T: Default>(value: &mut Option<T>) {
    *value = match value {
        Some(_) => None,
        None => Some(T::default()),
    };
}

/// `value` set to the value `written` reads as where it was unset, unset where it was set.
fn toggle_to<T: Value>(value: &mut Option<T>, written: &str) {
    *value = match value {
        Some(_) => None,
        None => Some(T::parse(written).expect("the value reads")),
    };
}

/// A change of one field of the presentation, with the field's name.
type Change = (&'static str, fn(&mut p::Presentation));

/// A change of each field of the presentation, by the field's name. Every field is named once.
fn changes() -> Vec<Change> {
    // Every field is named here, so a field the presentation gains fails to build this test
    // until a change of it is listed below.
    let p::Presentation {
        server_zoom: _,
        first_slide_num: _,
        show_special_pls_on_title_sld: _,
        rtl: _,
        remove_personal_info_on_save: _,
        compat_mode: _,
        strict_first_and_last_chars: _,
        embed_true_type_fonts: _,
        save_subset_fonts: _,
        auto_compress_pictures: _,
        bookmark_id_seed: _,
        conformance: _,
        sld_master_id_lst: _,
        notes_master_id_lst: _,
        handout_master_id_lst: _,
        sld_id_lst: _,
        sld_sz: _,
        notes_sz: _,
        smart_tags: _,
        embedded_font_lst: _,
        cust_show_lst: _,
        photo_album: _,
        cust_data_lst: _,
        kinsoku: _,
        default_text_style: _,
        modify_verifier: _,
        ext_lst: _,
        unknown: _,
    } = p::Presentation::default();
    vec![
        ("serverZoom", |p| toggle_to(&mut p.server_zoom, "50000")),
        ("firstSlideNum", |p| {
            p.first_slide_num = Some(p.first_slide_num.unwrap_or(1) + 4);
        }),
        ("showSpecialPlsOnTitleSld", |p| {
            toggle(&mut p.show_special_pls_on_title_sld);
        }),
        ("rtl", |p| toggle(&mut p.rtl)),
        ("removePersonalInfoOnSave", |p| {
            toggle(&mut p.remove_personal_info_on_save);
        }),
        ("compatMode", |p| toggle(&mut p.compat_mode)),
        ("strictFirstAndLastChars", |p| {
            toggle(&mut p.strict_first_and_last_chars);
        }),
        ("embedTrueTypeFonts", |p| {
            toggle(&mut p.embed_true_type_fonts)
        }),
        ("saveSubsetFonts", |p| toggle(&mut p.save_subset_fonts)),
        ("autoCompressPictures", |p| {
            toggle(&mut p.auto_compress_pictures)
        }),
        ("bookmarkIdSeed", |p| {
            p.bookmark_id_seed = Some(p.bookmark_id_seed.unwrap_or(1) + 7);
        }),
        ("conformance", |p| toggle_to(&mut p.conformance, "strict")),
        ("sldMasterIdLst", |p| toggle(&mut p.sld_master_id_lst)),
        ("notesMasterIdLst", |p| toggle(&mut p.notes_master_id_lst)),
        ("handoutMasterIdLst", |p| {
            toggle(&mut p.handout_master_id_lst)
        }),
        ("sldIdLst", |p| toggle(&mut p.sld_id_lst)),
        ("sldSz", |p| toggle(&mut p.sld_sz)),
        ("notesSz", |p| toggle(&mut p.notes_sz)),
        ("smartTags", |p| toggle(&mut p.smart_tags)),
        ("embeddedFontLst", |p| toggle(&mut p.embedded_font_lst)),
        ("custShowLst", |p| toggle(&mut p.cust_show_lst)),
        ("photoAlbum", |p| toggle(&mut p.photo_album)),
        ("custDataLst", |p| toggle(&mut p.cust_data_lst)),
        ("kinsoku", |p| toggle(&mut p.kinsoku)),
        ("defaultTextStyle", |p| toggle(&mut p.default_text_style)),
        ("modifyVerifier", |p| toggle(&mut p.modify_verifier)),
        ("extLst", |p| toggle(&mut p.ext_lst)),
        ("unknown", |p| p.unknown.order.push(0)),
    ]
}

/// Every slide of `deck` drawn, its words in the app font set.
fn drawn(deck: &Deck, files: &Files, fonts: &Arc<AppFonts>) -> Vec<Rendered> {
    let resolver = text_resolver(deck, files, fonts).expect("the chain builds");
    let mapping = default_font_mapping();
    let options = RenderOptions {
        text: Some(TextFonts {
            resolver: resolver.as_ref(),
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        ..RenderOptions::default()
    };
    (0..deck.slides.len())
        .map(|i| render_slide(deck, i, &options).expect("the slide draws"))
        .collect()
}

/// The fields of the presentation whose change alone marks no slide, each such change having
/// left every slide of the deck at `path` drawn as before.
fn unmarked_in(path: &str) -> Vec<&'static str> {
    let fonts = common::app_fonts();
    let files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).expect("the deck reads");
    let built = build(&files, ENTRY, Some(&fonts)).expect("the deck builds");
    let deck = DeckModel::of(&built).deck.as_ref().clone();
    let before = drawn(&deck, &files, &fonts);
    let mut unmarked = Vec::new();
    for (name, change) in changes() {
        let mut changed = deck.clone();
        change(&mut changed.presentation);
        assert_ne!(
            changed.presentation, deck.presentation,
            "{name}: the change changes the field"
        );
        if presentation_redraws(&deck.presentation, &changed.presentation) {
            continue;
        }
        let after = drawn(&changed, &files, &fonts);
        for (i, (a, b)) in before.iter().zip(&after).enumerate() {
            assert!(
                a == b,
                "{path}: {name}: slide {} draws differently, though no slide is marked",
                i + 1
            );
        }
        unmarked.push(name);
    }
    unmarked
}

/// The settings no slide reads mark none; the ones a slide's applied values or drawing read
/// mark every slide. The quarterly deck draws slide numbers, footers and dates.
#[test]
fn a_presentation_field_marks_every_slide_or_draws_no_slide_differently() {
    let unread = [
        "serverZoom",
        "removePersonalInfoOnSave",
        "saveSubsetFonts",
        "autoCompressPictures",
        "bookmarkIdSeed",
        "conformance",
        "smartTags",
        "custShowLst",
        "photoAlbum",
        "custDataLst",
        "modifyVerifier",
    ];
    for path in [
        "../../testing/feature-deck/deck",
        "../../testing/decks/quarterly",
    ] {
        assert_eq!(unmarked_in(path), unread, "{path}");
    }
}

/// The quarterly deck with its entry's `from` written as `to`.
fn quarterly_with(from: &str, to: &str) -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the deck reads");
    let entry = String::from_utf8(files[ENTRY].clone()).expect("the entry reads");
    assert!(entry.contains(from), "the entry holds {from}");
    files.insert(ENTRY.into(), entry.replace(from, to).into_bytes());
    files
}

/// A custom show added, changed or removed marks no slide, so no slide is drawn again.
#[test]
fn a_custom_show_added_changed_or_removed_marks_no_slide() {
    const SHOW: &str = "    <CustomShow name=\"요약\" slides={[\"cover\", \"results\"]} />\n";
    let before = build(&quarterly_with(SHOW, SHOW), ENTRY, None).expect("the deck builds");
    for (what, to) in [
        (
            "added",
            "    <CustomShow name=\"요약\" slides={[\"cover\", \"results\"]} />\n    <CustomShow name=\"전체\" slides={[\"cover\"]} />\n",
        ),
        (
            "changed",
            "    <CustomShow name=\"요약 2\" slides={[\"cover\", \"plan\"]} />\n",
        ),
        ("removed", ""),
    ] {
        let after = build(&quarterly_with(SHOW, to), ENTRY, None).expect("the deck builds");
        assert_ne!(
            DeckModel::of(&before).deck.presentation,
            DeckModel::of(&after).deck.presentation,
            "{what}: the presentation differs"
        );
        let applied = changes_between(&before, &after);
        let drawn = drawn_changes_between(&before, &after, &applied);
        assert!(!applied.all && !drawn.all, "{what}: every slide marked");
        assert!(drawn.is_empty(), "{what}: {drawn:?}");
    }
}

/// The size of the notes and handout pages as the entry states it; the portrait page where it
/// states none.
#[test]
fn a_stated_notes_size_stands_in_place_of_the_portrait_page() {
    const OPEN: &str = "<Presentation ";
    let size = |entry: &str| {
        let built = build(&quarterly_with(OPEN, entry), ENTRY, None).expect("the deck builds");
        let size = DeckModel::of(&built).deck.presentation.notes_sz.clone();
        let size = size.expect("a presentation has a notes size");
        [size.cx, size.cy].map(|side| side.expect("both sides").0)
    };
    assert_eq!(size(OPEN), [6_858_000, 9_144_000]);
    assert_eq!(
        size("<Presentation notesSize={{ width: \"25.4cm\", height: \"19.05cm\" }} "),
        [9_144_000, 6_858_000]
    );
}
