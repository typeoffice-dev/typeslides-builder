//! A glossary term in kana waits for the word dictionary and is found once it arrives. Its own
//! test binary: installing the dictionary changes what every test of the process sees.

#[path = "../../typeslides-model/tests/typecore/mod.rs"]
mod typecore;

use std::path::Path;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Files;
use typecore_doc::terms::read_glossary;
use typeslides_doc::{Code, Diagnostic, ENTRY, GLOSSARY, TermReview, build};
use typeslides_doc::{install_dictionary, read_folder};

fn deck(slide: &str, glossary: &str) -> Files {
    let mut files = read_folder_quarterly();
    let entry = format!(
        "// typecore: imported\n\
         import {{ P, Presentation, R, Slide, TextBox }} from \"@typeslides/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n{slide}\n  </Presentation>\n);\n"
    );
    files.insert("deck.tsx".into(), entry.into_bytes());
    files.insert(GLOSSARY.into(), glossary.as_bytes().to_vec());
    files
}

fn read_folder_quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .unwrap()
}

fn of(found: &[Arc<Diagnostic>], code: Code) -> Vec<&Diagnostic> {
    found
        .iter()
        .map(AsRef::as_ref)
        .filter(|d| d.code == code)
        .collect()
}

fn built(files: &Files) -> Built {
    build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"))
}

/// The committed blob of `typeslides-text`.
fn dictionary_blob() -> Vec<u8> {
    let path = typecore::crate_dir("typecore-text").join("data/cjk-dictionary.blob");
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn a_term_in_kana_waits_for_the_dictionary_and_is_found_once_it_arrives() {
    let glossary = r#"{ "terms": [
        { "use": "売上", "avoid": ["収益"] },
        { "use": "매출", "avoid": ["수익"] }
    ] }"#;
    let slide = "    <Slide layout=\"title-content\" key=\"a\">\n      <TextBox key=\"k\" frame={{ x: \"2cm\", y: \"2cm\", width: \"20cm\", height: \"1.5cm\" }}><P><R>収益は増えた</R></P></TextBox>\n      <TextBox key=\"h\" frame={{ x: \"2cm\", y: \"4cm\", width: \"20cm\", height: \"1.5cm\" }}><P><R>수익은 늘었다</R></P></TextBox>\n    </Slide>";
    let files = deck(slide, glossary);
    let parsed = read_glossary(&files, GLOSSARY).unwrap();
    let mut review = TermReview::default();
    let built = built(&files);

    // Without the dictionary the Korean term is found as in every build, the kana term waits.
    let before = review.review_with(&built, parsed.as_ref(), false);
    assert!(review.pending());
    let actual: Vec<&str> = of(&before, Code::TermVariant)
        .iter()
        .filter_map(|d| d.actual.as_deref())
        .collect();
    assert_eq!(actual, ["수익"]);

    // The dictionary arrives: the next review reads the deck again and finds both.
    install_dictionary(dictionary_blob()).expect("the pinned blob installs");
    let after = review.review_with(&built, parsed.as_ref(), true);
    assert!(!review.pending());
    let actual: Vec<&str> = of(&after, Code::TermVariant)
        .iter()
        .filter_map(|d| d.actual.as_deref())
        .collect();
    assert_eq!(actual, ["収益", "수익"]);
    // What it finds is what a review that began with the dictionary finds.
    assert_eq!(
        after,
        TermReview::default().review_with(&built, parsed.as_ref(), true)
    );
}
