//! The queries over a variant build (`docs/design/deck-inputs.md`, 「내보내기와 질의」): the deck
//! context names the axes and options, and a value's source names the variant file and key a
//! value came from.

use typecore_doc::Files;
use typecore_lang::value_source_in;
use typecore_registry::{Child, Node};
use typeslides_doc::{ENTRY, VariantSelection, build_selected, evaluate_variant};
use typeslides_lang::SLIDES_LANG;
use typeslides_lang::describe_deck;

const MASTER: &str = include_str!("../../../testing/eval/decks/new/master.tsx");
const THEME: &str = include_str!("../../../testing/eval/decks/new/theme.ts");

const DECK: &str = r#"import { Presentation, Section, Shape, Slide } from "@typeslides/components";
import { DefaultMaster } from "./master";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <DefaultMaster />
    <Section name="Main">
      <Slide layout="blank" key="one">
        <Shape key="badge" geometry="ellipse" frame={{ x: "2cm", y: "2cm", width: "4cm", height: "4cm" }} />
      </Slide>
    </Section>
  </Presentation>
);
"#;

const GEOMETRY: &str =
    "deck.tsx#default/Presentation[0]/Section[1]/Slide[\"one\"]/Shape[\"badge\"]@geometry";

fn files() -> Files {
    let exec = serde_json::json!({ "values": { GEOMETRY: "rect" } }).to_string();
    Files::from([
        ("deck.tsx".into(), DECK.into()),
        ("master.tsx".into(), MASTER.into()),
        ("theme.ts".into(), THEME.into()),
        (
            ".typeslides/config.json".into(),
            r#"{ "variants": { "audience": [{ "id": "exec", "label": "Executives" }] } }"#.into(),
        ),
        ("variants/audience/exec.json".into(), exec.into_bytes()),
    ])
}

fn find<'n>(node: &'n Node, key: &str) -> Option<&'n Node> {
    if node.key.as_deref() == Some(key) {
        return Some(node);
    }
    node.children.iter().find_map(|c| match c {
        Child::Node(n) => find(n, key),
        Child::Text(_) => None,
    })
}

#[test]
fn a_value_a_variant_file_gave_names_the_file_and_the_key() {
    let files = files();
    let selection = VariantSelection::parse("audience=exec").unwrap();
    let evaluated = evaluate_variant(&files, ENTRY, &selection).unwrap_or_else(|e| panic!("{e}"));
    let tree = &evaluated.evaluated.root;
    let badge = find(tree, "badge").expect("the badge");
    let element = badge.path.to_string();
    let path = ["geometry".to_string()];
    let source = value_source_in(
        &SLIDES_LANG,
        &files,
        tree,
        &element,
        &path,
        &evaluated.overrides,
    )
    .unwrap();
    let variant = source.variant.expect("the value came from a variant file");
    assert_eq!(variant.file, "variants/audience/exec.json");
    assert_eq!(variant.key, GEOMETRY);
    // The literal is the source's, where it is written.
    assert_eq!(source.written.expect("written").file, "deck.tsx");
    // A value no variant gave names none.
    let path = ["frame".to_string(), "x".to_string()];
    let source = value_source_in(
        &SLIDES_LANG,
        &files,
        tree,
        &element,
        &path,
        &evaluated.overrides,
    )
    .unwrap();
    assert_eq!(source.variant, None);

    let built = build_selected(&evaluated, &files, None).unwrap_or_else(|e| panic!("{e}"));
    let context = describe_deck(&built, tree, &files, None);
    assert_eq!(context.variants.len(), 1);
    assert_eq!(context.variants[0].options[0].id, "exec");
}
