//! `deck_diff` over the quarterly deck and copies of it with one change: elements paired by
//! key and by creation ID, the slides whose hashes are equal left unread, moves, and the
//! parts an element shows compared as part of it.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_model::parts::{ChartDrawing, ThemeOverride};
use typecore_model::schema::a;
use typecore_ooxml::Emu;
use typeslides_doc::SlideDiff;
use typeslides_doc::{
    DeckDiff, DeckModel, ENTRY, Memo, SlideChange, build, deck_diff, import_pptx, read_folder,
    slide_difference,
};
use typeslides_model::deck::Deck;
use typeslides_model::schema::{p, p188};
use typeslides_pptx::{assemble, disassemble, read, write};

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

fn edited(files: &Files, file: &str, from: &str, to: &str) -> Files {
    let mut files = files.clone();
    let text = String::from_utf8(files[file].clone()).expect("UTF-8");
    assert!(text.contains(from), "{from} is not in {file}");
    files.insert(file.into(), text.replacen(from, to, 1).into_bytes());
    files
}

fn built(files: &Files) -> Built {
    build(files, ENTRY, None).expect("the deck builds")
}

const SUMMARY: &str = "slides/summary.tsx";

/// The one slide that differs, and the diff.
fn one_slide(diff: &DeckDiff) -> &SlideDiff {
    assert_eq!(diff.slides.len(), 1, "{diff:#?}");
    &diff.slides[0]
}

#[test]
fn a_deck_built_twice_has_no_difference_and_compares_no_slide() {
    let files = quarterly();
    let diff = deck_diff(&built(&files), &built(&files));
    assert!(diff.slides.is_empty(), "{diff:#?}");
    assert_eq!(diff.order, None);
    assert_eq!(diff.compared, 0);
}

#[test]
fn a_text_change_is_one_field_of_its_keyed_element_and_reads_one_slide() {
    let files = quarterly();
    let after = edited(&files, SUMMARY, "매출 12% 증가", "매출 15% 증가");
    let diff = deck_diff(&built(&files), &built(&after));
    assert_eq!(diff.compared, 1, "the other slides' hashes are equal");
    let slide = one_slide(&diff);
    assert_eq!(slide.slide, "summary");
    assert_eq!(slide.change, SlideChange::Changed);
    assert!(
        slide.added.is_empty() && slide.removed.is_empty(),
        "{slide:#?}"
    );
    let [element] = slide.changed.as_slice() else {
        panic!("{slide:#?}")
    };
    assert_eq!(element.after.key.as_deref(), Some("points"));
    assert_eq!(element.moved, None);
    let [field] = element.fields.as_slice() else {
        panic!("{element:#?}")
    };
    assert!(
        field.difference.path.0.starts_with("txBody/p")
            && field.difference.path.0.ends_with("#text"),
        "{field:?}"
    );
    assert_eq!(field.difference.left, "매출 12% 증가");
    assert_eq!(field.difference.right, "매출 15% 증가");
}

#[test]
fn an_element_without_a_key_is_paired_by_its_creation_id() {
    let files = quarterly();
    let after = edited(
        &files,
        SUMMARY,
        "<Title>요약</Title>",
        "<Title>요약 정리</Title>",
    );
    let diff = deck_diff(&built(&files), &built(&after));
    let slide = one_slide(&diff);
    let [element] = slide.changed.as_slice() else {
        panic!("{slide:#?}")
    };
    assert_eq!(element.after.key, None);
    assert!(
        element.after.id.is_some(),
        "an authored element has a creation ID"
    );
    assert_eq!(element.before.id, element.after.id);
    assert!(
        slide.added.is_empty() && slide.removed.is_empty(),
        "{slide:#?}"
    );
}

#[test]
fn an_inserted_element_is_added_and_one_taken_out_removed() {
    let files = quarterly();
    let added = edited(
        &files,
        SUMMARY,
        "<DateTime key=\"date\" />",
        "<DateTime key=\"date\" />\n      <TextBox key=\"note\" frame={{ x: \"1cm\", y: \"15cm\", width: \"8cm\", height: \"2cm\" }}>메모</TextBox>",
    );
    let added = edited(
        &added,
        SUMMARY,
        "import { BulletList,",
        "import { TextBox, BulletList,",
    );
    let diff = deck_diff(&built(&files), &built(&added));
    let slide = one_slide(&diff);
    let keys: Vec<_> = slide.added.iter().map(|e| e.key.as_deref()).collect();
    assert_eq!(keys, [Some("note")], "{slide:#?}");
    assert!(slide.removed.is_empty(), "{slide:#?}");
    // Every element after the inserted one keeps its pair.
    assert!(
        slide
            .changed
            .iter()
            .all(|e| e.fields.is_empty() || e.moved.is_some()),
        "{slide:#?}"
    );

    let diff = deck_diff(&built(&added), &built(&files));
    let slide = one_slide(&diff);
    let keys: Vec<_> = slide.removed.iter().map(|e| e.key.as_deref()).collect();
    assert_eq!(keys, [Some("note")], "{slide:#?}");
}

#[test]
fn an_element_put_after_its_siblings_is_the_one_moved() {
    let files = quarterly();
    let table_start = "      <DataTable\n";
    let text = String::from_utf8(files[SUMMARY].clone()).unwrap();
    let start = text.find(table_start).unwrap();
    let end = text[start..].find("      />\n").unwrap() + start + "      />\n".len();
    let table = &text[start..end];
    // After the last element, so the others keep their order and their places among the
    // siblings without a key, and the table alone left its place.
    let moved = text.replacen(table, "", 1).replacen(
        "      <SlideNumber key=\"number\" />\n",
        &format!("      <SlideNumber key=\"number\" />\n{table}"),
        1,
    );
    let mut after = files.clone();
    after.insert(SUMMARY.into(), moved.into_bytes());
    let diff = deck_diff(&built(&files), &built(&after));
    let slide = one_slide(&diff);
    let moved: Vec<_> = slide
        .changed
        .iter()
        .filter(|e| e.moved.is_some())
        .map(|e| e.after.key.as_deref())
        .collect();
    assert_eq!(moved, [Some("table")], "{slide:#?}");
}

#[test]
fn a_chart_value_is_a_field_of_the_chart_element() {
    let files = quarterly();
    let after = edited(
        &files,
        "slides/charts.tsx",
        "[12, 15, 18, 21]",
        "[12, 15, 18, 25]",
    );
    let diff = deck_diff(&built(&files), &built(&after));
    let slide = one_slide(&diff);
    assert_eq!(slide.slide, "charts");
    let [element] = slide.changed.as_slice() else {
        panic!("{slide:#?}")
    };
    assert_eq!(element.after.key.as_deref(), Some("revenue"));
    assert!(
        element
            .fields
            .iter()
            .all(|f| f.difference.path.0.starts_with("chart/")),
        "{element:#?}"
    );
    assert!(
        element
            .fields
            .iter()
            .any(|f| f.difference.left == "21" && f.difference.right == "25"),
        "{element:#?}"
    );
}

/// The deck of the corpus at `path`.
fn corpus(path: &str) -> Deck {
    let decks = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/decks");
    let bytes = fs::read(decks.join(path)).unwrap();
    disassemble(&read(&bytes).unwrap()).unwrap().deck
}

/// The paths told for the one slide that differs once `change` is made to `deck`, each deck
/// imported from its file: those of the slide before those of its elements.
fn told(deck: &Deck, change: impl FnOnce(&mut Deck)) -> Vec<String> {
    let imported = |deck: &Deck| {
        let package = write(&assemble(deck).unwrap()).unwrap();
        built(&import_pptx(&package).unwrap().files)
    };
    let mut after = deck.clone();
    change(&mut after);
    let diff = deck_diff(&imported(deck), &imported(&after));
    let slide = one_slide(&diff);
    assert!(
        slide.added.is_empty() && slide.removed.is_empty(),
        "{slide:#?}"
    );
    let elements = slide.changed.iter().flat_map(|element| &element.fields);
    let fields = slide.fields.iter().chain(elements);
    fields
        .map(|field| field.difference.path.0.clone())
        .collect()
}

#[test]
fn every_part_a_chart_or_a_diagram_relates_is_compared_with_it() {
    let paths = told(&corpus("shapecrawler/005-chart.pptx"), |deck| {
        let chart = &mut deck.charts[0];
        chart.style.as_mut().expect("a chart style").id = Some(1);
        chart.colors.as_mut().expect("its colors").id = Some(1);
        chart.user_shapes = Some(ChartDrawing::default());
        let own = chart.theme_override.as_mut().expect("a theme override");
        let colors = own.styles.clr_scheme.as_mut().expect("its color scheme");
        colors.name = Some("Other".into());
    });
    assert_eq!(
        paths,
        [
            "chart/chartStyle@id",
            "chart/colorStyle@id",
            "chart/themeOverride/clrScheme@name",
            "chart/userShapes"
        ]
    );
    let paths = told(&corpus("tika/testPPT_diagramData.pptx"), |deck| {
        let diagram = &mut deck.diagrams[0];
        let version = || Some("1.0".to_string());
        diagram.layout.as_mut().expect("a layout").min_ver = version();
        diagram.style.as_mut().expect("a style").min_ver = version();
        diagram.colors.as_mut().expect("its colors").min_ver = version();
    });
    assert_eq!(
        paths,
        [
            "diagram/layoutDef@minVer",
            "diagram/styleDef@minVer",
            "diagram/colorsDef@minVer"
        ]
    );
}

#[test]
fn every_part_beside_a_slide_is_compared_with_it() {
    let mut deck = corpus("powerpoint/comments-modern.pptx");
    let from = corpus("shapecrawler/autoshape-case012.pptx");
    let notes = from.slides.iter().find_map(|slide| slide.notes.clone());
    Arc::make_mut(&mut deck.slides[0]).notes = notes;
    deck.notes_master = from.notes_master;
    let elements = deck.masters[0].theme.theme_elements.as_deref();
    let colors = elements.and_then(|elements| elements.clr_scheme.clone());
    let mut own = ThemeOverride::default();
    own.styles.clr_scheme = Some(colors.expect("the theme's colors"));
    let paths = told(&deck, |deck| {
        let slide = Arc::make_mut(&mut deck.slides[0]);
        slide.theme_override = Some(own.clone());
        slide.notes.as_mut().expect("its notes").theme_override = Some(own);
        slide.comments[0].status = Some(p188::CommentStatus::Closed);
        slide.legacy_comments.push(p::Comment {
            author_id: Some(0),
            idx: Some(1),
            text: Some("Seen".into()),
            pos: Some(Box::new(a::Point2D {
                x: Some(Emu(0)),
                y: Some(Emu(0)),
                ..Default::default()
            })),
            ..Default::default()
        });
    });
    assert_eq!(
        paths,
        [
            "comments/cm[0]@status",
            "themeOverride",
            "legacyComments",
            "notes/themeOverride"
        ]
    );
}

#[test]
fn a_slide_moved_in_the_deck_differs_in_order_alone() {
    let files = quarterly();
    let after = edited(
        &files,
        ENTRY,
        "      <Results />\n      <Charts />\n",
        "      <Charts />\n      <Results />\n",
    );
    let diff = deck_diff(&built(&files), &built(&after));
    let order = diff.order.as_ref().expect("the order differs");
    assert_eq!(order.before[1], "results");
    assert_eq!(order.after[1], "charts");
    assert!(diff.slides.is_empty(), "{diff:#?}");
}

#[test]
fn a_slide_added_lists_its_elements() {
    let files = quarterly();
    let after = edited(
        &files,
        ENTRY,
        "      <Summary />\n",
        "      <Summary />\n      <Slide layout=\"title-content\" key=\"extra\"><Title>더</Title></Slide>\n",
    );
    let after = edited(
        &after,
        ENTRY,
        "import { CustomShow, Presentation, Section }",
        "import { CustomShow, Presentation, Section, Slide, Title }",
    );
    let diff = deck_diff(&built(&files), &built(&after));
    let slide = diff
        .slides
        .iter()
        .find(|s| s.slide == "extra")
        .expect("the new slide");
    assert_eq!(slide.change, SlideChange::Added);
    assert_eq!(slide.added.len(), 1, "{slide:#?}");
}

/// One slide asked for alone is told as the difference of the decks tells it: changed, added,
/// removed, or not at all.
#[test]
fn the_difference_of_one_slide_is_what_the_decks_tell_of_it() {
    let files = quarterly();
    let after = edited(&files, SUMMARY, "매출 12% 증가", "매출 15% 증가");
    let after = edited(
        &after,
        ENTRY,
        "      <Results />\n",
        "      <Slide layout=\"title-content\" key=\"extra\"><Title>더</Title></Slide>\n",
    );
    let after = edited(
        &after,
        ENTRY,
        "import { CustomShow, Presentation, Section }",
        "import { CustomShow, Presentation, Section, Slide, Title }",
    );
    let after = edited(&after, ENTRY, "[\"cover\", \"results\"]", "[\"cover\"]");
    let (before, after) = (built(&files), built(&after));
    let diff = deck_diff(&before, &after);
    let told: Vec<(&str, SlideChange)> = diff
        .slides
        .iter()
        .map(|slide| (slide.slide.as_str(), slide.change))
        .collect();
    assert_eq!(
        told,
        [
            ("extra", SlideChange::Added),
            ("summary", SlideChange::Changed),
            ("results", SlideChange::Removed),
        ]
    );
    for slide in &diff.slides {
        assert_eq!(
            slide_difference(&before, &after, &slide.slide).as_ref(),
            Some(slide)
        );
    }
    assert_eq!(slide_difference(&before, &after, "cover"), None);
    assert_eq!(slide_difference(&before, &after, "nowhere"), None);
}

/// The memoized build carries the hash of every slide it took from the build before, and the
/// hashes equal a full build's.
#[test]
fn an_edit_through_the_memo_keeps_the_hashes_of_the_slides_it_did_not_write() {
    let files = quarterly();
    let mut memo = Memo::default();
    let first = memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    let after = edited(&files, SUMMARY, "매출 12% 증가", "매출 15% 증가");
    let changed = Changed::Files([SUMMARY.to_string()].into_iter().collect());
    let second = memo.build(&after, ENTRY, None, &changed).unwrap();
    let full = built(&after);
    assert_eq!(second.parts, full.parts);
    let summary = DeckModel::of(&full)
        .deck
        .slides
        .iter()
        .position(|s| s.key == "summary")
        .unwrap();
    for i in 0..first.parts.len() {
        let (a, b) = (first.parts.hash_at(i), second.parts.hash_at(i));
        assert_eq!(a == b, i != summary, "slide {i}");
    }
}

/// The memo names the slides a build made anew: every slide of the first build, the slide an
/// edit wrote and no other, and none for a build that gave the kept build again.
#[test]
fn the_memo_names_the_slides_a_build_made_anew() {
    let files = quarterly();
    let mut memo = Memo::default();
    let first = memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    let every: Vec<usize> = (0..DeckModel::of(&first).deck.slides.len()).collect();
    assert_eq!(memo.fresh_slides(), every.as_slice(), "the first build");
    let after = edited(&files, SUMMARY, "매출 12% 증가", "매출 15% 증가");
    let changed = Changed::Files([SUMMARY.to_string()].into_iter().collect());
    let second = memo.build(&after, ENTRY, None, &changed).unwrap();
    let summary = DeckModel::of(&second)
        .deck
        .slides
        .iter()
        .position(|s| s.key == "summary")
        .unwrap();
    assert_eq!(memo.fresh_slides(), [summary], "one slide edited");
    memo.build(&after, ENTRY, None, &Changed::Files(BTreeSet::new()))
        .unwrap();
    assert!(memo.fresh_slides().is_empty(), "nothing changed");
    // Two slides put in each other's place are taken from the build before, each from the
    // other's index.
    let swapped = edited(
        &after,
        ENTRY,
        "<Plan />\n      <Motion />",
        "<Motion />\n      <Plan />",
    );
    let changed = Changed::Files([ENTRY.to_string()].into_iter().collect());
    let third = memo.build(&swapped, ENTRY, None, &changed).unwrap();
    let at = |key: &str| {
        DeckModel::of(&third)
            .deck
            .slides
            .iter()
            .position(|s| s.key == key)
            .unwrap()
    };
    let mut moved = vec![at("plan"), at("motion")];
    moved.sort_unstable();
    assert_eq!(memo.fresh_slides(), moved.as_slice(), "two slides swapped");
}
