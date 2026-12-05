//! Team libraries (`docs/design/component-model.md`, library components and document
//! components, and versions): copying a published version of a team component into a deck,
//! which then builds it as a document component, and raising a version from the deck's copy.

use std::path::Path;

use typecore_doc::Files;
use typecore_registry::{Child, Node, SourceEdit};
use typeslides_doc::{CONFIG, ENTRY, build, evaluate, read_folder};
use typeslides_lang::{
    blocks_in, deck_component_cards, team_components, team_copy_edits, team_raise_edits,
};
use typeslides_registry::Registry;
use typeslides_registry::contract::DeckComponents;

const CONTRACT_V1: &str = r#"{
  "id": "Badge",
  "version": 1,
  "level": "block",
  "label": "배지",
  "summary": "A labelled badge.",
  "gallery": "shape",
  "keywords": [],
  "roles": [{ "name": "label", "kind": "text", "required": true }],
  "defaultDesign": "basic"
}
"#;

const DESIGN_V1: &str = r#"{
  "component": "Badge",
  "id": "basic",
  "version": 1,
  "form": { "tree": "basic.tsx" },
  "requiresContract": 1
}
"#;

const MODULE_V1: &str = r#"import { P, R, Shape } from "@typeslides/components";

export default function Basic({ label, frame }) {
  return (
    <Shape geometry="ellipse" frame={frame}>
      <P><R>{label}</R></P>
    </Shape>
  );
}
"#;

/// A team folder holding version 1 of `Badge`, published and current.
fn team() -> Files {
    [
        ("components/Badge/component.json", CONTRACT_V1),
        ("components/Badge/component.1.json", CONTRACT_V1),
        ("components/Badge/designs/basic.json", DESIGN_V1),
        ("components/Badge/designs/basic.1.json", DESIGN_V1),
        ("components/Badge/designs/basic.tsx", MODULE_V1),
        ("components/Badge/designs/basic.1.tsx", MODULE_V1),
        ("components/Badge/strings/en.ftl", "component = Badge\n"),
    ]
    .into_iter()
    .map(|(p, t)| (p.to_string(), t.as_bytes().to_vec()))
    .collect()
}

/// The quarterly deck with a slide calling `Badge`.
fn deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    files.insert(
        "slides/extra.tsx".into(),
        br#"import { Slide, Title } from "@typeslides/components";
import { Badge } from "../components";

export default function Extra() {
  return (
    <Slide layout="title-content" key="extra">
      <Title>Extra</Title>
      <Badge key="b" frame={{ x: "2cm", y: "5cm", width: "4cm", height: "4cm" }} label="New" />
    </Slide>
  );
}
"#
        .to_vec(),
    );
    let text = String::from_utf8(files["deck.tsx"].clone()).unwrap();
    let text = text
        .replacen(
            "import Summary from \"./slides/summary\";",
            "import Summary from \"./slides/summary\";\nimport Extra from \"./slides/extra\";",
            1,
        )
        .replacen("<Summary />", "<Extra />\n        <Summary />", 1);
    files.insert("deck.tsx".into(), text.into_bytes());
    files
}

/// `files` with `edits` applied: each makes a file or replaces a file's whole text.
fn apply(files: &mut Files, edits: &[SourceEdit]) {
    for e in edits {
        assert_eq!((e.line, e.column), (1, 1), "{e:?}");
        assert_eq!(e.create, !files.contains_key(&e.file), "{e:?}");
        files.insert(e.file.clone(), e.text.clone().into_bytes());
    }
}

fn text(files: &Files, path: &str) -> String {
    String::from_utf8(files[path].clone()).unwrap()
}

#[test]
fn a_team_folder_lists_its_published_versions() {
    let listed = team_components(&team()).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].component, "Badge");
    assert_eq!(listed[0].label.as_deref(), Some("배지"));
    assert_eq!(listed[0].versions, [1]);
    assert_eq!(listed[0].designs["basic"], [1]);
}

#[test]
fn a_copied_team_component_builds_as_a_document_component() {
    let mut deck = deck();
    let copy = team_copy_edits(&deck, "acme", &team(), "Badge", 1).unwrap();
    apply(&mut deck, &copy.edits);
    assert_eq!(text(&deck, "components/Badge/component.json"), CONTRACT_V1);
    assert_eq!(text(&deck, "components/Badge/designs/basic.tsx"), MODULE_V1);
    assert!(text(&deck, "components/index.ts").contains("export const Badge = \"Badge\";"));
    let config: serde_json::Value = serde_json::from_str(&text(&deck, CONFIG)).unwrap();
    assert_eq!(
        config["library"]["Badge"],
        serde_json::json!({ "team": "acme", "version": 1 })
    );
    assert_eq!(
        config["library"]["Badge/basic"],
        serde_json::json!({ "team": "acme", "version": 1 })
    );
    let cards = deck_component_cards(&deck);
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].label.as_deref(), Some("배지"));
    assert!(cards[0].own);
    assert_eq!(cards[0].locales, ["en"]);
    assert_eq!(cards[0].designs[0].form, "tree");
    // The call of the copy builds, as no call of a component the deck lacks does.
    build(&deck, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    // A version the folder has not published is refused.
    assert!(team_copy_edits(&deck, "acme", &team(), "Badge", 2).is_err());
}

#[test]
fn raising_a_version_publishes_what_the_deck_changed() {
    let mut deck = deck();
    let team = team();
    let copy = team_copy_edits(&deck, "acme", &team, "Badge", 1).unwrap();
    apply(&mut deck, &copy.edits);
    // The same files publish nothing new.
    let same = team_raise_edits(&deck, "acme", &team, "Badge", "No change.").unwrap();
    assert!(same.team.is_empty(), "{:?}", same.team);
    assert_eq!((same.version, same.designs["basic"]), (1, 1));
    // A design edited in the deck becomes its version 2; the contract stays at 1.
    let edited = text(&deck, "components/Badge/designs/basic.tsx").replace("ellipse", "rect");
    deck.insert(
        "components/Badge/designs/basic.tsx".into(),
        edited.clone().into_bytes(),
    );
    let raised = team_raise_edits(&deck, "acme", &team, "Badge", "Square corners.").unwrap();
    assert_eq!((raised.version, raised.designs["basic"]), (1, 2));
    let mut team = team.clone();
    apply(&mut team, &raised.team);
    assert_eq!(text(&team, "components/Badge/designs/basic.2.tsx"), edited);
    assert_eq!(text(&team, "components/Badge/designs/basic.tsx"), edited);
    let record: serde_json::Value =
        serde_json::from_str(&text(&team, "components/Badge/designs/basic.2.json")).unwrap();
    assert_eq!(record["version"], 2);
    assert_eq!(record["changes"]["summary"], "Square corners.");
    assert_eq!(
        text(&team, "components/Badge/designs/basic.1.tsx"),
        MODULE_V1
    );
    apply(&mut deck, &raised.deck);
    let config: serde_json::Value = serde_json::from_str(&text(&deck, CONFIG)).unwrap();
    assert_eq!(config["library"]["Badge/basic"]["version"], 2);
    assert_eq!(config["library"]["Badge"]["version"], 1);
    build(&deck, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(team_components(&team).unwrap()[0].designs["basic"], [1, 2]);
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
fn a_deck_component_call_is_a_block_with_its_design() {
    let mut deck = deck();
    let copy = team_copy_edits(&deck, "acme", &team(), "Badge", 1).unwrap();
    apply(&mut deck, &copy.edits);
    let tree = evaluate(&deck, ENTRY).unwrap().root;
    let slide = find(&tree, "extra").unwrap().path.to_string();
    let components = DeckComponents::of_files(Registry::shared(), &deck);
    let read = |p: &str| deck.get(p).map(|b| String::from_utf8_lossy(b).into_owned());
    let blocks = blocks_in(
        &tree,
        &slide,
        Registry::shared(),
        Some(&components),
        &read,
        None,
    )
    .unwrap();
    let badge = blocks
        .blocks
        .iter()
        .find(|b| b.component == "Badge")
        .unwrap_or_else(|| panic!("{blocks:#?}"));
    let design = badge.design.as_ref().unwrap();
    assert_eq!(
        (design.contract.as_str(), design.design.as_str()),
        ("Badge", "basic")
    );
    // The call and what its design drew are one block.
    assert_eq!(badge.nodes.len(), 4, "{badge:#?}");
    assert!(badge.blocks.is_empty(), "{badge:#?}");
}
