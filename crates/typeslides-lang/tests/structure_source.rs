//! The source of a value a component that reads the deck structure writes
//! (`docs/design/deck-inputs.md`, 「출처」): computed numbers, an agenda's section names at
//! their `Section`, a footnote list's texts at their first `Footnote`.

use std::path::Path;
use typeslides_lang::SLIDES_LANG;

use typecore_doc::Files;
use typecore_lang::{Chip, ComputedReason, value_source};
use typecore_registry::{Child, Node};
use typeslides_doc::{ENTRY, evaluate, read_folder};

const CONTENTS: &str = r#"import { Agenda, Footnote, Footnotes, Slide, SlideRef, SourceList, TextBox, Title } from "@typeslides/components";

export default function Contents() {
  return (
    <Slide layout="title-content" key="contents">
      <Title>차례</Title>
      <Agenda key="agenda" frame={{ x: "1.27cm", y: "4.45cm", width: "12cm", height: "6cm" }} />
      <TextBox key="note" frame={{ x: "14cm", y: "4.45cm", width: "16cm", height: "3cm" }}>
        매출은 12% 늘었다<Footnote key="mark" id="filings">2025 사업보고서</Footnote> <SlideRef key="ref" to="summary" />
      </TextBox>
      <Footnotes key="notes" frame={{ x: "1.27cm", y: "16cm", width: "30cm", height: "2cm" }} />
      <SourceList key="sources" frame={{ x: "1.27cm", y: "12cm", width: "30cm", height: "2cm" }} />
    </Slide>
  );
}
"#;

fn deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .unwrap();
    files.insert("slides/contents.tsx".into(), CONTENTS.as_bytes().to_vec());
    let entry = String::from_utf8(files[ENTRY].clone()).unwrap();
    let entry = entry
        .replacen(
            "import Summary from \"./slides/summary\";",
            "import Summary from \"./slides/summary\";\nimport Contents from \"./slides/contents\";",
            1,
        )
        .replacen("<Cover />", "<Cover />\n      <Contents />", 1);
    files.insert(ENTRY.into(), entry.into_bytes());
    files
}

fn find<'t>(node: &'t Node, key: &str) -> Option<&'t Node> {
    if node.key.as_deref() == Some(key) {
        return Some(node);
    }
    node.children.iter().find_map(|c| match c {
        Child::Node(n) => find(n, key),
        _ => None,
    })
}

#[test]
fn structure_values_are_computed_or_found_where_their_text_was_written() {
    let files = deck();
    let tree = evaluate(&files, ENTRY).unwrap().root;
    let source = |key: &str, path: &[&str]| {
        let element = find(&tree, key).unwrap_or_else(|| panic!("no {key}"));
        let p: Vec<String> = path.iter().map(|s| s.to_string()).collect();
        value_source(&SLIDES_LANG, &files, &tree, &element.path.to_string(), &p).unwrap()
    };
    let computed = Chip::Computed {
        reason: ComputedReason::Structure,
    };
    assert_eq!(source("mark", &["number"]).chip, computed);
    assert_eq!(source("ref", &["text"]).chip, computed);
    assert_eq!(source("agenda", &["items", "1", "number"]).chip, computed);
    assert_eq!(source("notes", &["items", "0", "number"]).chip, computed);

    let name = source("agenda", &["items", "1"]);
    assert_eq!(name.chip, Chip::Set);
    let at = name.written.expect("the section's name literal");
    assert_eq!((at.file.as_str(), at.line), ("deck.tsx", 19));
    let deck = String::from_utf8(files[ENTRY].clone()).unwrap();
    let line = deck.lines().nth(at.line as usize - 1).unwrap();
    assert!(line.contains("name=\"실적\""), "{line}");

    for list in ["notes", "sources"] {
        let text = source(list, &["items", "0"]);
        let at = text.written.expect("the footnote's text literal");
        assert_eq!(at.file, "slides/contents.tsx");
        let line = CONTENTS.lines().nth(at.line as usize - 1).unwrap();
        assert!(line.contains("2025 사업보고서"), "{line}");
    }
    assert_eq!(source("sources", &["items", "5"]).chip, Chip::Default);
}

#[test]
fn a_listed_text_is_found_at_the_first_footnote_on_a_slide_of_its_id_that_states_one() {
    let mut files = deck();
    // One with no text and one in the slide's notes stand before it.
    let contents = CONTENTS
        .replacen("SourceList, TextBox", "SourceList, Notes, P, TextBox", 1)
        .replacen(
            "      <Title>",
            "      <Notes><P>메모<Footnote id=\"filings\">메모의 출처</Footnote></P></Notes>\n      <Title>",
            1,
        )
        .replacen(
            "        매출은",
            "        재고<Footnote key=\"bare\" id=\"filings\" /> 매출은",
            1,
        );
    files.insert("slides/contents.tsx".into(), contents.clone().into_bytes());
    let tree = evaluate(&files, ENTRY).unwrap().root;
    let notes = find(&tree, "notes").unwrap().path.to_string();
    let path = ["items".to_string(), "0".to_string()];
    let text = value_source(&SLIDES_LANG, &files, &tree, &notes, &path).unwrap();
    let at = text.range.expect("the footnote's text literal");
    assert_eq!(&contents[at], "2025 사업보고서");
}
