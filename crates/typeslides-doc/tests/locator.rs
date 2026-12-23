//! Locators over the quarterly deck: the TSX form names a slide and an element by the file,
//! the slide's key and the element's key (its place where it has none); the package form by
//! the slide's identifier in the slide list and the shape's number. Each is read back and
//! found again, after the slides are reordered and when another slide changes.

use std::collections::BTreeMap;
use std::path::Path;

use typecore_doc::Built;
use typecore_doc::Files;
use typecore_model::language::Language;
use typeslides_doc::{
    DeckModel, DeckOrigin, ENTRY, ElementMatch, Locator, LocatorElement, LocatorError, LocatorWork,
    SlideMatch, build, element_default_name, element_text, export_pptx, import_pptx, key_location,
    locate, locator_work, read_folder, resolve,
};

const FOLDER: DeckOrigin<'static> = DeckOrigin::Folder;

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

fn slide(built: &Built, key: &str) -> usize {
    let deck_model = DeckModel::of(built);
    deck_model
        .deck
        .slides
        .iter()
        .position(|s| s.key == key)
        .unwrap_or_else(|| panic!("no slide {key}"))
}

/// The location of the element keyed `key` on slide `slide`.
fn keyed(built: &Built, slide: usize, key: &str) -> Vec<usize> {
    let deck_model = DeckModel::of(built);
    let wanted = Locator {
        key: Some(deck_model.deck.slides[slide].key.clone()),
        element: Some(LocatorElement::Key(key.to_string())),
        ..Locator::default()
    };
    resolve(built, &wanted, &FOLDER)
        .expect("the element resolves")
        .element
        .expect("an element")
        .0
}

#[test]
fn a_keyed_element_is_named_by_its_file_slide_and_key() {
    let b = built(&quarterly());
    let s = slide(&b, "summary");
    let at = keyed(&b, s, "points");
    let locator = locate(&b, s, &at, &FOLDER).expect("located");
    let text = locator.to_string();
    let hash = locator.hash.clone().unwrap();
    assert_eq!(hash.len(), 12);
    assert_eq!(
        text,
        format!("slides/summary.tsx:7#summary/points  (slide 7, element 2, @{hash})")
    );
    let back: Locator = text.parse().expect("reads");
    assert_eq!(back, locator);
    let found = resolve(&b, &back, &FOLDER).unwrap();
    assert_eq!((found.slide, found.slide_by), (s, SlideMatch::KeyAndHash));
    assert_eq!(found.same_content, Some(true));
    assert_eq!(found.element, Some((at, ElementMatch::Key)));
}

#[test]
fn a_slide_is_named_without_an_element() {
    let b = built(&quarterly());
    let s = slide(&b, "summary");
    let text = locate(&b, s, &[], &FOLDER).unwrap().to_string();
    assert!(
        text.starts_with("slides/summary.tsx:5#summary  (slide 7, @"),
        "{text}"
    );
    let found = resolve(&b, &text.parse().unwrap(), &FOLDER).unwrap();
    assert_eq!((found.slide, found.element), (s, None));
}

#[test]
fn an_element_without_a_key_is_named_by_its_place() {
    let b = built(&quarterly());
    let s = slide(&b, "summary");
    let text = locate(&b, s, &[0], &FOLDER).unwrap().to_string();
    assert!(
        text.starts_with("slides/summary.tsx:6#summary/1  (slide 7, element 1, @"),
        "{text}"
    );
    let found = resolve(&b, &text.parse().unwrap(), &FOLDER).unwrap();
    assert_eq!(found.element, Some((vec![0], ElementMatch::Place)));
}

#[test]
fn a_member_of_a_group_is_found_by_its_key_and_its_node_key() {
    let b = built(&quarterly());
    let s = slide(&b, "motion");
    let inner = keyed(&b, s, "inner");
    assert_eq!(inner.len(), 2);
    let key = format!("motion/{}.{}", inner[0], inner[1]);
    let b_model = DeckModel::of(&b);
    assert_eq!(key_location(&b_model.deck, s, &key), Some(inner.clone()));
    assert_eq!(key_location(&b_model.deck, s, "corporate/3"), None);
    let text = locate(&b, s, &inner, &FOLDER).unwrap().to_string();
    assert!(
        text.contains(&format!("element {}.{}", inner[0] + 1, inner[1] + 1)),
        "{text}"
    );
    let found = resolve(&b, &text.parse().unwrap(), &FOLDER).unwrap();
    assert_eq!(found.element, Some((inner, ElementMatch::Key)));
}

#[test]
fn the_slide_is_found_after_the_slides_are_reordered_and_a_change_is_reported() {
    let files = quarterly();
    let before = built(&files);
    let s = slide(&before, "summary");
    let locator = locate(&before, s, &keyed(&before, s, "table"), &FOLDER).unwrap();
    let reordered = edited(&files, "deck.tsx", "      <Results />\n", "");
    let reordered = edited(
        &reordered,
        "deck.tsx",
        "      <Summary />\n",
        "      <Summary />\n      <Results />\n",
    );
    let after = built(&reordered);
    let found = resolve(&after, &locator, &FOLDER).unwrap();
    assert_ne!(found.slide, s);
    assert_eq!(found.slide_by, SlideMatch::KeyAndHash);
    let other = built(&edited(
        &files,
        "slides/results.tsx",
        "분기 실적",
        "연간 실적",
    ));
    assert_eq!(
        resolve(&other, &locator, &FOLDER).unwrap().slide_by,
        SlideMatch::KeyAndHash
    );
    let own = built(&edited(
        &files,
        "slides/summary.tsx",
        "재고 회전 개선",
        "재고 회전 유지",
    ));
    let found = resolve(&own, &locator, &FOLDER).unwrap();
    assert_eq!(
        (found.slide_by, found.same_content),
        (SlideMatch::Key, Some(false))
    );
    let mut renamed = locator.clone();
    renamed.key = Some("renamed".into());
    assert_eq!(
        resolve(&before, &renamed, &FOLDER).unwrap().slide_by,
        SlideMatch::Hash
    );
}

#[test]
fn a_package_names_the_slide_by_its_identifier_and_the_shape_by_its_number() {
    let exported = export_pptx(&quarterly(), ENTRY, None).expect("exports");
    let imported = import_pptx(&exported).expect("imports");
    assert_eq!(
        imported.slide_ids.get("slide7"),
        Some(&262),
        "{:?}",
        imported.slide_ids
    );
    let b = built(&imported.files);
    let origin = DeckOrigin::Package {
        file: "quarterly.pptx",
        slide_ids: &imported.slide_ids,
    };
    let locator = locate(&b, 6, &[1], &origin).unwrap();
    let text = locator.to_string();
    let Some(LocatorElement::Shape(shape)) = locator.element else {
        panic!("{text}")
    };
    assert!(
        text.starts_with(&format!(
            "quarterly.pptx#sld262/sp{shape} \"TextBox {}\"  (slide 7, @",
            shape - 1
        )),
        "{text}"
    );
    let slide_only = locate(&b, 6, &[], &origin).unwrap().to_string();
    assert!(
        slide_only.starts_with("quarterly.pptx#sld262  (slide 7, @"),
        "{slide_only}"
    );
    // The slide list renumbered: the identifier finds no slide and the hash finds it.
    let moved: BTreeMap<String, u32> = imported
        .slide_ids
        .iter()
        .map(|(k, id)| (k.clone(), id + 100))
        .collect();
    let again = DeckOrigin::Package {
        file: "quarterly.pptx",
        slide_ids: &moved,
    };
    let found = resolve(&b, &text.parse().unwrap(), &again).unwrap();
    assert_eq!(found.slide_by, SlideMatch::Hash);
    assert_eq!(found.element, Some((vec![1], ElementMatch::Shape)));
    let found = resolve(&b, &text.parse().unwrap(), &origin).unwrap();
    assert_eq!(found.slide_by, SlideMatch::KeyAndHash);
}

#[test]
fn a_named_shape_reads_back_with_its_quoted_name() {
    let text = r#"deck.pptx#sld258/sp7 "Title 1"  (slide 3, @3f9a12c0b1de)"#;
    let l: Locator = format!("fix this: {text} please").parse().unwrap();
    assert_eq!(l.file.as_deref(), Some("deck.pptx"));
    assert_eq!(l.slide_id, Some(258));
    assert_eq!(l.element, Some(LocatorElement::Shape(7)));
    assert_eq!(l.name.as_deref(), Some("Title 1"));
    assert_eq!(
        (l.slide, l.hash.as_deref()),
        (Some(3), Some("3f9a12c0b1de"))
    );
    assert_eq!(l.to_string(), text);
}

#[test]
fn a_string_of_the_earlier_field_form_still_resolves() {
    let b = built(&quarterly());
    let s = slide(&b, "summary");
    let l: Locator = "sg: slide=7 key=summary element=points at=1"
        .parse()
        .unwrap();
    let found = resolve(&b, &l, &FOLDER).unwrap();
    assert_eq!(found.slide, s);
    assert_eq!(found.element.map(|e| e.1), Some(ElementMatch::Key));
}

#[test]
fn an_elements_text_is_its_paragraphs_and_a_tables_rows_of_cells() {
    let b = built(&quarterly());
    let s = slide(&b, "summary");
    let b_model = DeckModel::of(&b);
    let points = element_text(&b_model.deck, s, &keyed(&b, s, "points")).unwrap();
    assert_eq!(
        points,
        "매출 12% 증가\n신규 고객\n국내 40곳\n해외 12곳\n재고 회전 개선"
    );
    let table = element_text(&b_model.deck, s, &keyed(&b, s, "table")).unwrap();
    assert_eq!(
        table,
        "구분\t상반기\t\n제품 A\t12\t15\n\t18\t21\n합계\t30\t36"
    );
    let kind = |key: &str| {
        element_default_name(&b_model.deck, s, &keyed(&b, s, key))
            .map(|name| name.kind(Language::Korean))
    };
    assert_eq!(kind("table"), Some("표"));
}

#[test]
fn what_matches_nothing_or_is_no_locator_is_an_error() {
    let b = built(&quarterly());
    assert!(matches!(
        "no locator here".parse::<Locator>(),
        Err(LocatorError::Syntax(_))
    ));
    assert!(matches!(
        "x.tsx#".parse::<Locator>(),
        Err(LocatorError::Syntax(_))
    ));
    let none: Locator = "x.tsx#missing  (slide 99)".parse().unwrap();
    assert_eq!(resolve(&b, &none, &FOLDER), Err(LocatorError::NoSlide));
    let s = slide(&b, "summary");
    let gone: Locator = "x.tsx#summary/missing".parse().unwrap();
    assert_eq!(
        resolve(&b, &gone, &FOLDER),
        Err(LocatorError::NoElement { slide: s })
    );
}

/// A pasted text is read as a locator once and resolved once, and a locator that states a
/// content hash costs one hash per slide of the deck, whatever the text around it; a locator
/// that states none costs no hash.
#[test]
fn one_locator_is_read_once_resolved_once_and_hashes_each_slide_once() {
    let b = built(&quarterly());
    let b_model = DeckModel::of(&b);
    let slides = b_model.deck.slides.len() as u64;
    let s = slide(&b, "summary");
    let at = keyed(&b, s, "points");
    let copied = locate(&b, s, &at, &FOLDER).expect("the element has a locator");
    assert!(copied.hash.is_some());

    let before = locator_work();
    let text = format!("please fix {copied} today");
    let read: Locator = text.parse().expect("the pasted text holds the locator");
    let found = resolve(&b, &read, &FOLDER).expect("the locator resolves");
    let after = locator_work();
    assert_eq!(found.slide, s);
    assert_eq!(
        (
            after.reads - before.reads,
            after.resolutions - before.resolutions
        ),
        (1, 1)
    );
    assert_eq!(after.hashes - before.hashes, slides, "one hash per slide");

    let unhashed = Locator { hash: None, ..read };
    let before = locator_work();
    resolve(&b, &unhashed, &FOLDER).expect("it still resolves");
    let after = locator_work();
    assert_eq!(
        after,
        LocatorWork {
            resolutions: before.resolutions + 1,
            ..before
        },
        "no hash is computed where the locator states none"
    );
}
