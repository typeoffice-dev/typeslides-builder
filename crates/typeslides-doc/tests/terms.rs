//! The deck glossary (`docs/design/deck-inputs.md`, 「덱 용어집」) read from the deck's files
//! and held against a built deck: `glossary-invalid`, `term-variant`, `term-spelling-split`
//! and `term-translation`, and what a review that keeps its reading of the slides does when
//! one slide or the glossary changes.

use std::path::Path;

use typecore_doc::Built;
use typecore_doc::Files;
use typecore_doc::terms::{check_translations, read_glossary};
use typecore_registry::glossary::GlossaryFile;
use typeslides_doc::{
    Code, Diagnostic, ENTRY, GLOSSARY, PRESENTATION_VARIANTS, TermReview, build, deck_config,
    read_folder,
};

/// The translation check of `files` against `glossary`, by the deck config's variants.
fn translations(files: &Files, glossary: &GlossaryFile) -> Vec<Diagnostic> {
    let variants = deck_config(files).ok().and_then(|c| c.variants);
    check_translations(files, glossary, &PRESENTATION_VARIANTS, variants.as_ref())
}

fn folder(relative: &str) -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)).unwrap()
}

/// The quarterly deck with its slides replaced by `slides`, in a presentation of the corporate
/// master, and the glossary `glossary` when given.
fn deck(slides: &str, glossary: Option<&str>) -> Files {
    let mut files = folder("../../testing/decks/quarterly");
    let entry = format!(
        "// typecore: imported\n\
         import {{ Notes, P, Presentation, R, Slide, TextBox }} from \"@typeslides/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n{slides}\n  </Presentation>\n);\n"
    );
    files.insert("deck.tsx".into(), entry.into_bytes());
    if let Some(glossary) = glossary {
        files.insert(GLOSSARY.into(), glossary.as_bytes().to_vec());
    }
    files
}

/// A slide holding `paragraphs`, one text box each.
fn slide(key: &str, paragraphs: &[&str]) -> String {
    let boxes: String = paragraphs
        .iter()
        .enumerate()
        .map(|(i, text)| {
            format!(
                "      <TextBox key=\"box{i}\" frame={{{{ x: \"2cm\", y: \"{}cm\", width: \"20cm\", height: \"1.5cm\" }}}}><P><R>{text}</R></P></TextBox>\n",
                2 + 2 * i
            )
        })
        .collect();
    format!("    <Slide layout=\"title-content\" key=\"{key}\">\n{boxes}    </Slide>")
}

fn built(files: &Files) -> Built {
    build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"))
}

fn reviewed(files: &Files) -> Vec<Diagnostic> {
    let glossary = read_glossary(files, GLOSSARY).unwrap_or_default();
    TermReview::default().review(&built(files), glossary.as_ref())
}

fn of(found: &[Diagnostic], code: Code) -> Vec<&Diagnostic> {
    found.iter().filter(|d| d.code == code).collect()
}

const GLOSSARY_TEXT: &str = r#"{
  "terms": [
    { "use": "매출", "avoid": ["수익", "매상"], "note": "손익계산서의 매출액", "translations": { "en": "revenue" } },
    { "use": "TypeSlides", "avoid": ["Typeslides"], "caseSensitive": true, "keep": true }
  ]
}"#;

#[test]
fn a_deck_without_a_glossary_has_none_and_a_valid_one_reads() {
    let files = deck(&slide("a", &["text"]), None);
    assert_eq!(read_glossary(&files, GLOSSARY), Ok(None));
    let files = deck(&slide("a", &["text"]), Some(GLOSSARY_TEXT));
    let glossary = read_glossary(&files, GLOSSARY)
        .unwrap()
        .expect("a glossary");
    assert_eq!(glossary.terms.len(), 2);
    assert_eq!(glossary.terms[0].translations["en"], "revenue");
}

#[test]
fn the_folder_reader_keeps_the_glossary_file() {
    let root = std::env::temp_dir().join(format!("typeslides-glossary-{}", std::process::id()));
    std::fs::create_dir_all(root.join(".typeslides")).unwrap();
    std::fs::write(root.join(GLOSSARY), GLOSSARY_TEXT).unwrap();
    std::fs::write(root.join(".typeslides/other.json"), "{}").unwrap();
    let files = read_folder(&root).unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    assert!(files.contains_key(GLOSSARY));
    assert!(!files.contains_key(".typeslides/other.json"));
}

#[test]
fn an_entry_that_does_not_read_is_glossary_invalid_at_that_entry() {
    let text = "{\n  \"terms\": [\n    { \"use\": \"매출\" },\n    { \"use\": \"이익\",\n      \"avoids\": [\"x\"] }\n  ]\n}";
    let files = deck(&slide("a", &["text"]), Some(text));
    let invalid = read_glossary(&files, GLOSSARY).unwrap_err();
    assert_eq!(invalid.len(), 1, "{invalid:#?}");
    let d = &invalid[0];
    assert_eq!(d.code, Code::GlossaryInvalid);
    assert!(d.message.contains("terms[1]"), "{}", d.message);
    let source = d.source.as_ref().expect("a place");
    assert_eq!(source.file, GLOSSARY);
    // The unknown field is on the fifth line, inside the second entry.
    assert_eq!(source.line, 5, "{d:#?}");
}

#[test]
fn a_file_that_is_not_a_glossary_is_invalid_at_the_place_it_stops_reading() {
    let files = deck(&slide("a", &["text"]), Some("{\n  \"words\": []\n}"));
    let invalid = read_glossary(&files, GLOSSARY).unwrap_err();
    assert_eq!(invalid[0].code, Code::GlossaryInvalid);
    assert_eq!(invalid[0].source.as_ref().map(|s| s.line), Some(2));
}

#[test]
fn terms_that_contradict_each_other_are_invalid() {
    let cases = [
        r#"{ "terms": [ { "use": "a" }, { "use": "a" } ] }"#,
        r#"{ "terms": [ { "use": "a", "avoid": ["b"] }, { "use": "b" } ] }"#,
        r#"{ "terms": [ { "use": "b" }, { "use": "a", "avoid": ["b"] } ] }"#,
        r#"{ "terms": [ { "use": "a", "avoid": ["a"] } ] }"#,
        r#"{ "terms": [ { "use": " " } ] }"#,
        r#"{ "terms": [ { "use": "a", "avoid": [""] } ] }"#,
        r#"{ "terms": [ { "use": "a", "translations": { "en us": "x" } } ] }"#,
        r#"{ "terms": [ { "use": "a", "translations": { "en": "" } } ] }"#,
    ];
    for text in cases {
        let files = deck(&slide("a", &["text"]), Some(text));
        let invalid = read_glossary(&files, GLOSSARY).unwrap_err();
        assert_eq!(invalid[0].code, Code::GlossaryInvalid, "{text}");
    }
}

#[test]
fn an_avoided_spelling_is_a_term_variant_at_the_element_that_writes_it() {
    let files = deck(
        &slide(
            "a",
            &[
                "수익은 늘었다",
                "수익률은 같다",
                "매상과 매출",
                "Typeslides 소개",
            ],
        ),
        Some(GLOSSARY_TEXT),
    );
    let found = reviewed(&files);
    let variants = of(&found, Code::TermVariant);
    let actual: Vec<&str> = variants
        .iter()
        .filter_map(|d| d.actual.as_deref())
        .collect();
    // `수익률` is another word, and `Typeslides` is avoided in this case only.
    assert_eq!(actual, ["수익", "매상", "Typeslides"], "{variants:#?}");
    assert_eq!(variants[0].expected, ["매출"]);
    let source = variants[0].source.as_ref().expect("a place");
    assert_eq!(source.file, "deck.tsx");
    let text = String::from_utf8(files["deck.tsx"].clone()).unwrap();
    let line = text.lines().position(|l| l.contains("수익은")).unwrap() + 1;
    assert_eq!(source.line as usize, line);
    assert_eq!(
        variants[0].element.as_ref().and_then(|e| e.key.as_deref()),
        Some("box0")
    );
}

#[test]
fn a_term_variant_reads_the_notes_and_skips_the_term_itself() {
    let slides = "    <Slide layout=\"title-content\" key=\"a\">\n      <Notes><P>수익을 먼저 말한다.</P></Notes>\n    </Slide>";
    let files = deck(slides, Some(GLOSSARY_TEXT));
    let found = reviewed(&files);
    assert_eq!(of(&found, Code::TermVariant).len(), 1, "{found:#?}");
    // An avoided spelling inside the term's own spelling is not an occurrence.
    let glossary = r#"{ "terms": [ { "use": "매출액", "avoid": ["매출"], "match": "prefix" } ] }"#;
    let files = deck(
        &slide("a", &["매출액이 늘었다", "매출 계획"]),
        Some(glossary),
    );
    let found = reviewed(&files);
    let hits = of(&found, Code::TermVariant);
    assert_eq!(hits.len(), 1, "{hits:#?}");
    assert_eq!(hits[0].actual.as_deref(), Some("매출"));
}

#[test]
fn two_spellings_of_one_word_are_a_split_unless_a_term_states_them() {
    let slides = [
        slide(
            "a",
            &["send e-mail today", "write an email", "write an email"],
        ),
        slide(
            "b",
            &[
                "데이터 베이스 구축",
                "데이터베이스 설계",
                "데이터베이스 운영",
            ],
        ),
    ]
    .join("\n");
    let files = deck(&slides, None);
    let found = reviewed(&files);
    let splits = of(&found, Code::TermSpellingSplit);
    let actual: Vec<&str> = splits.iter().filter_map(|d| d.actual.as_deref()).collect();
    assert_eq!(actual, ["e-mail", "데이터 베이스"], "{splits:#?}");
    assert_eq!(splits[0].expected, ["email"]);
    assert_eq!(splits[0].severity, typeslides_doc::Severity::Info);
    // A glossary term that states a spelling takes the key out of the comparison.
    let glossary = r#"{ "terms": [ { "use": "email", "avoid": ["e-mail"] } ] }"#;
    let files = deck(&slides, Some(glossary));
    let found = reviewed(&files);
    let actual: Vec<&str> = of(&found, Code::TermSpellingSplit)
        .iter()
        .filter_map(|d| d.actual.as_deref())
        .collect();
    assert_eq!(actual, ["데이터 베이스"]);
    assert_eq!(of(&found, Code::TermVariant).len(), 1);
}

#[test]
fn equal_counts_have_no_majority_and_a_capital_at_the_start_is_not_a_split() {
    let files = deck(&slide("a", &["an e-mail", "an email"]), None);
    assert!(of(&reviewed(&files), Code::TermSpellingSplit).is_empty());
    let files = deck(
        &slide("a", &["Revenue grew", "the revenue grew", "revenue held"]),
        None,
    );
    assert!(of(&reviewed(&files), Code::TermSpellingSplit).is_empty());
}

/// The deck config naming the language options `ids`, each in its own language.
fn languages(ids: &[&str]) -> Vec<u8> {
    let options: Vec<String> = ids
        .iter()
        .map(|id| format!(r#"{{ "id": "{id}", "label": "{id}", "lang": "{id}" }}"#))
        .collect();
    format!(
        r#"{{ "variants": {{ "language": [{}] }} }}"#,
        options.join(", ")
    )
    .into_bytes()
}

#[test]
fn a_translation_that_lacks_the_terms_spelling_is_a_term_translation() {
    let paragraphs = [
        "매출은 늘었다",
        "TypeSlides 소개",
        "TypeSlides 소개",
        "매출은 늘었다",
    ];
    let mut files = deck(&slide("a", &paragraphs), Some(GLOSSARY_TEXT));
    let key = |i: usize| {
        format!(
            "deck.tsx#default/Presentation[0]/Slide[\\\"a\\\"]/TextBox[\\\"box{i}\\\"]/P[0]@$text"
        )
    };
    let variant = format!(
        r#"{{
  "texts": {{
    "{}": {{ "source": "<1>매출은 늘었다</1>", "text": "<1>Sales grew</1>" }},
    "{}": {{ "source": "<1>TypeSlides 소개</1>", "text": "<1>Introducing TypeSlides</1>" }},
    "{}": {{ "source": "<1>TypeSlides 소개</1>", "text": "<1>Introducing Type Slides</1>" }},
    "{}": {{ "source": "<1>매출은 늘었다</1>", "text": "<1>Revenue grew</1>" }},
    "deck.tsx#default/Presentation[0]/Slide[\"gone\"]/TextBox[0]/P[0]@$text": {{ "source": "매출", "text": "Sales" }}
  }}
}}"#,
        key(0),
        key(1),
        key(2),
        key(3)
    );
    files.insert(".typeslides/config.json".into(), languages(&["en", "ja"]));
    files.insert(
        "variants/language/en.json".into(),
        variant.clone().into_bytes(),
    );
    let glossary = read_glossary(&files, GLOSSARY).unwrap().unwrap();
    let found = translations(&files, &glossary);
    assert_eq!(found.len(), 2, "{found:#?}");
    assert!(found.iter().all(|d| d.code == Code::TermTranslation));
    assert_eq!(found[0].expected, ["revenue"]);
    assert_eq!(
        found[0].source.as_ref().unwrap().file,
        "variants/language/en.json"
    );
    assert_eq!(found[0].source.as_ref().unwrap().line, 3);
    // The kept spelling changed.
    assert!(found[1].message.contains("keeps"), "{}", found[1].message);
    assert_eq!(found[1].source.as_ref().unwrap().line, 5);
    // The source text compared is the paragraph's now, through its key: the paragraph no
    // longer writes 매출, so its translation owes no "revenue".
    let mut changed = files.clone();
    let text = String::from_utf8(changed["deck.tsx"].clone()).unwrap();
    changed.insert(
        "deck.tsx".into(),
        text.replacen("매출은 늘었다", "비용은 줄었다", 1)
            .into_bytes(),
    );
    assert_eq!(translations(&changed, &glossary).len(), 1);
    // A language the term has no translation into holds nothing to compare.
    let mut files2 = files.clone();
    files2.remove("variants/language/en.json");
    files2.insert(
        "variants/language/ja.json".into(),
        variant.clone().into_bytes(),
    );
    let found = translations(&files2, &glossary);
    assert_eq!(found.len(), 1, "only the kept spelling: {found:#?}");
    // A file of a language the settings do not name is the variant check's to report.
    let mut files3 = files.clone();
    files3.insert(".typeslides/config.json".into(), languages(&["ja"]));
    assert!(translations(&files3, &glossary).is_empty());
}

#[test]
fn a_review_that_keeps_its_reading_reads_a_changed_slide_and_a_changed_term_only() {
    let slide_of = |tail: &str| {
        [
            slide("a", &["수익은 늘었다"]),
            slide("b", &["다른 이야기"]),
            slide("c", &[&format!("분기 {tail}")]),
        ]
        .join("\n")
    };
    let mut files = deck(&slide_of("계획"), Some(GLOSSARY_TEXT));
    let mut review = TermReview::default();
    let glossary = read_glossary(&files, GLOSSARY).unwrap();
    let first = review.review(&built(&files), glossary.as_ref());
    assert_eq!((review.slides_read(), review.slides_reviewed()), (3, 3));
    // The same deck again reads nothing.
    let again = review.review(&built(&files), glossary.as_ref());
    assert_eq!(again, first);
    assert_eq!((review.slides_read(), review.slides_reviewed()), (3, 3));
    // One slide's text changes: that slide is read again.
    files.insert(
        "deck.tsx".into(),
        deck(&slide_of("매상"), None)["deck.tsx"].clone(),
    );
    let second = review.review(&built(&files), glossary.as_ref());
    assert_eq!((review.slides_read(), review.slides_reviewed()), (4, 4));
    assert_eq!(of(&second, Code::TermVariant).len(), 2);
    // The glossary's other term changes: no slide reads it, so none is revised.
    let edited = GLOSSARY_TEXT.replace("\"Typeslides\"", "\"Slide Glance\"");
    files.insert(GLOSSARY.into(), edited.into_bytes());
    let glossary = read_glossary(&files, GLOSSARY).unwrap();
    review.review(&built(&files), glossary.as_ref());
    assert_eq!((review.slides_read(), review.slides_reviewed()), (4, 4));
    // The first term gains an avoided spelling that one slide writes.
    let edited = GLOSSARY_TEXT.replace("\"매상\"]", "\"매상\", \"이야기\"]");
    files.insert(GLOSSARY.into(), edited.into_bytes());
    let glossary = read_glossary(&files, GLOSSARY).unwrap();
    let third = review.review(&built(&files), glossary.as_ref());
    assert_eq!((review.slides_read(), review.slides_reviewed()), (4, 5));
    assert_eq!(of(&third, Code::TermVariant).len(), 3);
    // What the review keeps is what a fresh one finds.
    let mut fresh = TermReview::default();
    assert_eq!(third, fresh.review(&built(&files), glossary.as_ref()));
}
