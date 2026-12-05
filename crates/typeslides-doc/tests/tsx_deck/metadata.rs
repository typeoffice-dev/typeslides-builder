//! What the component metadata decides in a build: the children a structure component
//! takes, the schema props a library component merges, and the declarations `typeslides types`
//! writes for a deck.

use super::*;
use typecore_doc::Files;
use typeslides_doc::{DECK_TYPES, deck_types};

/// The quarterly deck with `old` in `file` replaced by `new`.
fn edited(file: &str, old: &str, new: &str) -> Files {
    let mut sources = read_folder(&deck_folder()).unwrap();
    let source = sources.get_mut(file).unwrap();
    let text = String::from_utf8(source.clone()).unwrap();
    assert!(text.contains(old), "{file} holds no {old}");
    *source = text.replace(old, new).into_bytes();
    sources
}

/// Every slide part's XML.
fn slides(bytes: &[u8]) -> Vec<String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut xml = String::new();
        if f.name_raw().starts_with(b"ppt/slides/slide") && f.read_to_string(&mut xml).is_ok() {
            out.push(xml);
        }
    }
    out
}

#[test]
fn a_structure_component_takes_only_what_its_slots_take() {
    let sources = edited(
        "slides/results.tsx",
        "<Title>분기 실적</Title>",
        "<Title>분기 실적</Title><P>loose</P>",
    );
    let error = export_pptx(&sources, ENTRY, None).expect_err("a paragraph in a slide");
    assert!(
        error.to_string().contains("a Slide does not take P"),
        "{error}"
    );

    let notes = "<Notes>\n        <P>전년 대비 수치를 먼저 말한다.</P>\n      </Notes>";
    let sources = edited("slides/results.tsx", notes, &format!("{notes}{notes}"));
    let error = export_pptx(&sources, ENTRY, None).expect_err("two notes pages");
    assert!(
        error.to_string().contains("a Slide takes one Notes"),
        "{error}"
    );

    let sources = edited(
        "deck.tsx",
        "<Cover />",
        "<Cover /><CustomShow name=\"inner\" slides={[\"cover\"]} />",
    );
    let error = export_pptx(&sources, ENTRY, None).expect_err("a custom show in a section");
    assert!(
        error
            .to_string()
            .contains("a Section does not take CustomShow"),
        "{error}"
    );
}

#[test]
fn a_text_box_merges_its_shape_props_over_what_it_writes() {
    let sources = edited(
        "slides/motion.tsx",
        r#"<TextBox key="plain" frame={{ x: "1cm", y: "5cm", width: "8cm", height: "2cm" }}>채우기 없음</TextBox>"#,
        r#"<TextBox key="plain" frame={{ x: "1cm", y: "5cm", width: "8cm", height: "2cm" }} shape={{ nvSpPr: { cNvPr: { descr: "merged" } } }}>채우기 없음</TextBox>"#,
    );
    let bytes = export_pptx(&sources, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let slide = slides(&bytes)
        .into_iter()
        .find(|x| x.contains("descr=\"merged\""))
        .expect("the description is written");
    let at = slide.find("descr=\"merged\"").unwrap();
    let shape = &slide[slide[..at].rfind("<p:sp>").unwrap()..];
    let shape = &shape[..shape.find("</p:sp>").unwrap()];
    assert!(shape.contains("txBox=\"1\""), "{shape}");
}

#[test]
fn the_committed_deck_types_are_current() {
    let sources = read_folder(&deck_folder()).unwrap();
    assert!(
        !sources.contains_key(DECK_TYPES),
        "the folder read leaves the declarations out of the deck"
    );
    let text = deck_types(&sources, ENTRY).unwrap_or_else(|e| panic!("{e}"));
    assert!(text.contains("\"title-content\": true;"), "{text}");
    assert!(text.contains("\"accent1\": true;") && text.contains("\"bg1\": true;"));
    assert!(!text.contains("phClr"), "{text}");
    let committed = std::fs::read_to_string(deck_folder().join(DECK_TYPES)).unwrap_or_default();
    assert!(
        committed == text,
        "testing/decks/quarterly/{} is stale: run `typeslides types testing/decks/quarterly`",
        DECK_TYPES
    );
}

/// `docs/design/components.md` shows files of this deck under 「덱의 형태」, each in a code
/// block whose first line names it; each must be the file as it is.
#[test]
fn the_design_documents_deck_excerpt_is_this_deck() {
    let doc = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/components.md"),
    )
    .unwrap();
    let section = doc.split("\n## 덱의 형태\n").nth(1).unwrap();
    let section = section.split("\n## ").next().unwrap();
    let mut shown = 0;
    for block in section.split("```tsx\n").skip(1) {
        let block = block.split("```").next().unwrap();
        let (first, body) = block.split_once('\n').unwrap();
        let path = first.strip_prefix("// ").expect("a block names its file");
        let file = std::fs::read_to_string(deck_folder().join(path)).unwrap();
        assert_eq!(
            body, file,
            "components.md shows {path} otherwise than the file"
        );
        shown += 1;
    }
    assert!(shown > 0, "no file is shown");
}
