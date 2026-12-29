//! Team libraries (`docs/design/component-model.md`, library components and document
//! components, and versions): copying a published version of a team component into a deck,
//! which then builds it as a document component, and raising a version from the deck's copy.

use std::path::Path;

use typecore_doc::Files;
use typecore_lang::ast::{AstEdit, lower};
use typecore_lang::edited;
use typecore_registry::{Child, Node, SourceEdit};
use typeslides_doc::{CONFIG, ENTRY, build, evaluate, read_folder};
use typeslides_lang::{
    RaiseBlocked, RaisedVersion, SLIDES_LANG, blocks_in, deck_component_cards, team_components,
    team_copy_edits, team_raise_blocked, team_raise_edits, team_upgrade_edits,
    updatable_team_items,
};
use typeslides_registry::Registry;
use typeslides_registry::contract::DeckComponents;

pub(super) const CONTRACT_V1: &str = r#"{
  "id": "Badge",
  "version": 1,
  "level": "block",
  "label": "배지",
  "summary": "A labelled badge.",
  "gallery": "shape",
  "keywords": [],
  "roles": [{ "name": "label", "kind": "text", "required": true }],
  "settings": [
    { "name": "tone", "type": "string", "description": "Its tone." },
    { "name": "size", "type": "string", "description": "Its size." }
  ],
  "defaultDesign": "basic"
}
"#;

/// The setting of [`CONTRACT_V1`] its version 2 has no more.
const SIZE: &str = r#",
    { "name": "size", "type": "string", "description": "Its size." }"#;

pub(super) const DESIGN_V1: &str = r#"{
  "component": "Badge",
  "id": "basic",
  "version": 1,
  "form": { "tree": "basic.tsx" },
  "requiresContract": 1
}
"#;

pub(super) const MODULE_V1: &str = r#"import { P, R, Shape } from "@typeslides/components";

export default function Basic({ label, frame }) {
  return (
    <Shape geometry="ellipse" frame={frame}>
      <P><R>{label}</R></P>
    </Shape>
  );
}
"#;

/// A team folder holding version 1 of `Badge`, published and current.
pub(super) fn team() -> Files {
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

/// The quarterly deck.
pub(super) fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

/// The quarterly deck with a slide calling `Badge`.
pub(super) fn deck() -> Files {
    let mut files = quarterly();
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
pub(super) fn apply(files: &mut Files, edits: &[SourceEdit]) {
    for e in edits {
        assert_eq!((e.line, e.column), (1, 1), "{e:?}");
        assert_eq!(e.create, !files.contains_key(&e.file), "{e:?}");
        files.insert(e.file.clone(), e.text.clone().into_bytes());
    }
}

pub(super) fn text(files: &Files, path: &str) -> String {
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
    assert_eq!((same.version, same.designs["basic"]), (Some(1), 1));
    // A design edited in the deck becomes its version 2; the contract stays at 1.
    let edited = text(&deck, "components/Badge/designs/basic.tsx").replace("ellipse", "rect");
    deck.insert(
        "components/Badge/designs/basic.tsx".into(),
        edited.clone().into_bytes(),
    );
    let raised = team_raise_edits(&deck, "acme", &team, "Badge", "Square corners.").unwrap();
    assert_eq!((raised.version, raised.designs["basic"]), (Some(1), 2));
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

/// `team` with version 2 of `Badge`: its `label` is called `text`, `tone` "soft" is "quiet", and it
/// has no `size`; and with version 2 of its design, which takes that contract.
pub(super) fn raised(mut team: Files) -> Files {
    let contract = CONTRACT_V1
        .replace("\"version\": 1", "\"version\": 2")
        .replace("\"name\": \"label\"", "\"name\": \"text\"")
        .replace(SIZE, "")
        .replace(
            "\"defaultDesign\"",
            r#""changes": {
    "summary": "The label is a text.",
    "renames": [{ "from": "label", "to": "text" }],
    "removed": ["size"],
    "values": [{ "prop": "tone", "from": "soft", "to": "quiet" }]
  },
  "defaultDesign""#,
        );
    let design = DESIGN_V1
        .replace("\"version\": 1", "\"version\": 2")
        .replace(
            "\"requiresContract\": 1",
            "\"changes\": { \"summary\": \"Square corners.\" },\n  \"requiresContract\": 2",
        );
    let module = MODULE_V1
        .replace("label", "text")
        .replace("ellipse", "rect");
    for (path, text) in [
        ("components/Badge/component.json", &contract),
        ("components/Badge/component.2.json", &contract),
        ("components/Badge/designs/basic.json", &design),
        ("components/Badge/designs/basic.2.json", &design),
        ("components/Badge/designs/basic.tsx", &module),
        ("components/Badge/designs/basic.2.tsx", &module),
    ] {
        team.insert(path.into(), text.clone().into_bytes());
    }
    team
}

#[test]
fn a_newer_version_of_the_team_folder_is_told_for_the_components_the_deck_takes_from_it() {
    let mut deck = deck();
    let copy = team_copy_edits(&deck, "acme", &team(), "Badge", 1).unwrap();
    apply(&mut deck, &copy.edits);
    let tree = evaluate(&deck, ENTRY).unwrap().root;
    let told = |deck: &Files, library: &str, team: &Files| {
        updatable_team_items(deck, &tree, library, team).unwrap()
    };
    assert!(told(&deck, "acme", &team()).is_empty());
    assert_eq!(told(&deck, "acme", &raised(team())), ["Badge"]);
    // The folder of another library says nothing of it.
    assert!(told(&deck, "other", &raised(team())).is_empty());
    // A design the folder publishes beside the one the deck has is new to the deck.
    let mut more = team();
    let round = DESIGN_V1.replace("\"id\": \"basic\"", "\"id\": \"round\"");
    let round = round.replace("basic.tsx", "round.tsx");
    more.insert(
        "components/Badge/designs/round.1.json".into(),
        round.into_bytes(),
    );
    more.insert(
        "components/Badge/designs/round.1.tsx".into(),
        MODULE_V1.into(),
    );
    assert_eq!(told(&deck, "acme", &more), ["Badge"]);
}

#[test]
fn a_team_component_moves_with_its_copy_its_pins_and_its_calls() {
    let mut deck = deck();
    let copy = team_copy_edits(&deck, "acme", &team(), "Badge", 1).unwrap();
    apply(&mut deck, &copy.edits);
    let tree = evaluate(&deck, ENTRY).unwrap().root;
    let team = raised(team());
    let moved = team_upgrade_edits(&deck, &tree, "acme", &team, "Badge", None).unwrap();
    let upgrade = &moved.upgrade;
    assert_eq!((upgrade.from, upgrade.to), (1, 2));
    assert_eq!(upgrade.designs.len(), 1);
    assert_eq!((upgrade.designs[0].from, upgrade.designs[0].to), (1, 2));
    assert!(upgrade.manual.is_empty(), "{:?}", upgrade.manual);
    assert_eq!(
        upgrade.changes,
        [
            "Badge@2: The label is a text.",
            "Badge/basic@2: Square corners."
        ]
    );
    let steps: Vec<_> = moved
        .steps
        .iter()
        .map(|step| (step.design.as_deref(), step.version))
        .collect();
    assert_eq!(steps, [(None, 2), (Some("basic"), 2)]);
    assert!(moved.findings.is_empty(), "{:?}", moved.findings);

    let [AstEdit::RenameProp { from, to, .. }] = &upgrade.edits[..] else {
        panic!("{:?}", upgrade.edits);
    };
    assert_eq!((from.as_str(), to.as_str()), ("label", "text"));
    let calls = lower(&SLIDES_LANG, &deck, Some(&tree), &upgrade.edits).unwrap();
    let (mut deck, _) = edited(&deck, &calls).unwrap();
    apply(&mut deck, &moved.copy);
    assert!(text(&deck, "slides/extra.tsx").contains("text=\"New\""));
    assert!(text(&deck, "components/Badge/designs/basic.tsx").contains("rect"));
    let config: serde_json::Value = serde_json::from_str(&text(&deck, CONFIG)).unwrap();
    let pinned = serde_json::json!({ "team": "acme", "version": 2 });
    assert_eq!(config["library"]["Badge"], pinned);
    assert_eq!(config["library"]["Badge/basic"], pinned);
    build(&deck, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    // The deck stands at the newest version now.
    let tree = evaluate(&deck, ENTRY).unwrap().root;
    let left = updatable_team_items(&deck, &tree, "acme", &team).unwrap();
    assert!(left.is_empty(), "{left:?}");
}

/// `team` with each file of version 2 of `Badge` holding `to` for `from`.
fn rewritten(mut team: Files, from: &str, to: &str) -> Files {
    for path in ["component.json", "component.2.json"] {
        let path = format!("components/Badge/{path}");
        let record = text(&team, &path);
        assert!(record.contains(from), "{record}");
        team.insert(path, record.replace(from, to).into_bytes());
    }
    team
}

/// Names that would write code of their own into the deck, or a call that does not read.
pub(super) const NO_NAMES: [&str; 5] = [
    "a={alert(1)} b",
    "a/><Shape",
    "a {...evil} b",
    "",
    "two words",
];

#[test]
fn a_new_name_the_version_has_not_leaves_the_call_as_it_is_and_is_told() {
    let mut deck = deck();
    let copy = team_copy_edits(&deck, "acme", &team(), "Badge", 1).unwrap();
    apply(&mut deck, &copy.edits);
    let tree = evaluate(&deck, ENTRY).unwrap().root;
    for name in NO_NAMES.into_iter().chain(["caption"]) {
        let to = format!("\"to\": {}", serde_json::Value::from(name));
        let team = rewritten(raised(team()), "\"to\": \"text\"", &to);
        let moved = team_upgrade_edits(&deck, &tree, "acme", &team, "Badge", None).unwrap();
        let upgrade = &moved.upgrade;
        assert!(upgrade.edits.is_empty(), "{name:?}: {:?}", upgrade.edits);
        let [left] = &upgrade.manual[..] else {
            panic!("{name:?}: {:?}", upgrade.manual);
        };
        assert_eq!(left.prop, "label");
        assert!(left.reason.contains("has no prop"), "{}", left.reason);
        let [finding] = &moved.findings[..] else {
            panic!("{name:?}: {:?}", moved.findings);
        };
        let file = finding.source.as_ref().map(|at| at.file.as_str());
        assert_eq!(file, Some("components/Badge/component.2.json"));
        assert!(moved.steps[0].changes.renames.is_empty(), "it is no rename");

        let calls = lower(&SLIDES_LANG, &deck, Some(&tree), &upgrade.edits).unwrap();
        assert!(calls.is_empty(), "{calls:?}");
        let written = moved.copy.iter().map(|edit| edit.file.as_str());
        let outside: Vec<&str> = written
            .filter(|file| !file.starts_with("components/Badge/") && *file != CONFIG)
            .collect();
        assert!(outside.is_empty(), "{outside:?}");
    }
}

#[test]
fn a_component_whose_own_names_are_none_is_copied_into_no_deck() {
    let mut deck = deck();
    let copy = team_copy_edits(&deck, "acme", &team(), "Badge", 1).unwrap();
    apply(&mut deck, &copy.edits);
    let tree = evaluate(&deck, ENTRY).unwrap().root;
    for name in NO_NAMES {
        // The contract and its list of changes agree on the name.
        let quoted = serde_json::Value::from(name).to_string();
        let team = rewritten(raised(team()), "\"text\" }", &format!("{quoted} }}"));
        let team = rewritten(team, "\"name\": \"text\"", &format!("\"name\": {quoted}"));
        let refused = team_upgrade_edits(&deck, &tree, "acme", &team, "Badge", None);
        let refused = refused.expect_err("refused").to_string();
        assert!(refused.contains("is no name of a prop"), "{refused}");
        let refused = team_copy_edits(&deck, "acme", &team, "Badge", 2);
        assert!(refused.is_err(), "{name:?}");
    }
    // The name of its folder is written as code too.
    let tag = "Badge = 1; const X";
    let renamed: Files = team()
        .into_iter()
        .map(|(path, bytes)| (path.replace("Badge", tag), bytes))
        .collect();
    let refused = team_copy_edits(&deck, "acme", &renamed, tag, 1).expect_err("refused");
    assert!(refused.to_string().contains("no name of a component"));
}

/// Ways a module names one that no copy of it brings, with what it names: a module of the deck and
/// a package that is neither of the two, by a binding, by a type, for its effect alone, exported
/// again, by a call and by one whose string is put together.
pub(super) const BEYOND: [(&str, &str); 7] = [
    ("import { Seal } from \"../../index\";", "../../index"),
    ("import type { Tone } from \"../tone\";", "../tone"),
    ("import \"../../../theme\";", "../../../theme"),
    ("export { tones } from \"../tone\";", "../tone"),
    ("import React from \"react\";", "react"),
    ("const { tones } = await import(\"../tone\");", "../tone"),
    (
        "const { tones } = await import(`../${'tone'}`);",
        "`../${'tone'}`",
    ),
];

#[test]
fn a_design_that_imports_beyond_the_packages_is_published_by_no_deck_and_copied_into_none() {
    let mut deck = deck();
    let copy = team_copy_edits(&deck, "acme", &team(), "Badge", 1).unwrap();
    apply(&mut deck, &copy.edits);
    // The deck has the modules named: what a design draws with here is of this deck alone.
    let seal = "export const Seal = \"Seal\";\nexport const Badge = \"Badge\";\n";
    deck.insert(
        "components/Badge/tone.tsx".into(),
        b"export type Tone = string;\nexport const tones = [];\n".to_vec(),
    );
    deck.insert("components/index.ts".into(), seal.as_bytes().to_vec());
    let tree = evaluate(&deck, ENTRY).unwrap().root;
    for (import, specifier) in BEYOND {
        let module = format!("{import}\n{MODULE_V1}");

        let mut own = deck.clone();
        own.insert(
            "components/Badge/designs/basic.tsx".into(),
            module.clone().into_bytes(),
        );
        let blocked = RaiseBlocked::ImportScope {
            design: "basic".into(),
            specifier: specifier.into(),
        };
        for team in [team(), Files::new()] {
            let why = team_raise_blocked(&own, "acme", &team, "Badge").unwrap();
            assert_eq!(why.as_ref(), Some(&blocked), "{import}");
            let refused = team_raise_edits(&own, "acme", &team, "Badge", "Mine.");
            let refused = refused.expect_err(import).to_string();
            assert!(refused.contains(specifier), "{import}: {refused}");
        }

        let mut team = raised(team());
        team.insert(
            "components/Badge/designs/basic.2.tsx".into(),
            module.into_bytes(),
        );
        let refused = team_copy_edits(&deck, "acme", &team, "Badge", 2).expect_err(import);
        assert!(refused.to_string().contains(specifier), "{refused}");
        let moved = team_upgrade_edits(&deck, &tree, "acme", &team, "Badge", None);
        assert!(moved.is_err(), "{import}");
        // The version before has none of it.
        assert!(team_copy_edits(&deck, "acme", &team, "Badge", 1).is_ok());
    }
}

#[test]
fn a_new_name_in_letters_outside_ascii_is_carried() {
    let mut deck = deck();
    let copy = team_copy_edits(&deck, "acme", &team(), "Badge", 1).unwrap();
    apply(&mut deck, &copy.edits);
    let tree = evaluate(&deck, ENTRY).unwrap().root;
    let team = rewritten(raised(team()), "\"text\" }", "\"제목\" }");
    let mut team = rewritten(team, "\"name\": \"text\"", "\"name\": \"제목\"");
    let module = MODULE_V1.replace("label", "제목").into_bytes();
    team.insert("components/Badge/designs/basic.2.tsx".into(), module);
    let moved = team_upgrade_edits(&deck, &tree, "acme", &team, "Badge", None).unwrap();
    assert!(moved.findings.is_empty(), "{:?}", moved.findings);
    assert!(moved.upgrade.manual.is_empty(), "{:?}", moved.upgrade);
    let calls = lower(&SLIDES_LANG, &deck, Some(&tree), &moved.upgrade.edits).unwrap();
    let (mut deck, _) = edited(&deck, &calls).unwrap();
    apply(&mut deck, &moved.copy);
    assert!(text(&deck, "slides/extra.tsx").contains("제목=\"New\""));
    build(&deck, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn a_component_of_another_library_and_a_version_the_folder_lacks_are_refused() {
    let mut deck = deck();
    let copy = team_copy_edits(&deck, "acme", &team(), "Badge", 1).unwrap();
    apply(&mut deck, &copy.edits);
    let tree = evaluate(&deck, ENTRY).unwrap().root;
    let asked = |library: &str, to: Option<u32>| {
        team_upgrade_edits(&deck, &tree, library, &team(), "Badge", to)
            .expect_err("refused")
            .to_string()
    };
    assert!(asked("other", None).contains("takes no Badge"));
    assert!(asked("acme", Some(2)).contains("versions 1 to 1"));
}

#[test]
fn a_name_the_deck_s_copy_has_no_more_is_told_with_the_version_raised() {
    let mut deck = deck();
    let team = team();
    let copy = team_copy_edits(&deck, "acme", &team, "Badge", 1).unwrap();
    apply(&mut deck, &copy.edits);
    let contract = CONTRACT_V1.replace("\"name\": \"label\"", "\"name\": \"text\"");
    deck.insert(
        "components/Badge/component.json".into(),
        contract.into_bytes(),
    );
    let raised = team_raise_edits(&deck, "acme", &team, "Badge", "A text.").unwrap();
    assert_eq!(raised.version, Some(2));
    let contract = RaisedVersion {
        design: None,
        version: 2,
    };
    assert_eq!(
        raised.raised,
        [contract],
        "the design is as it was published"
    );
    let mut team = team.clone();
    apply(&mut team, &raised.team);
    let record: serde_json::Value =
        serde_json::from_str(&text(&team, "components/Badge/component.2.json")).unwrap();
    assert_eq!(record["changes"]["removed"], serde_json::json!(["label"]));
}

#[test]
fn a_raise_writes_the_versions_before_the_current_files_and_a_record_after_what_it_names() {
    let mut deck = deck();
    let copy = team_copy_edits(&deck, "acme", &team(), "Badge", 1).unwrap();
    apply(&mut deck, &copy.edits);
    for (path, was, is) in [
        ("components/Badge/component.json", "\"tone\"", "\"mood\""),
        ("components/Badge/designs/basic.tsx", "ellipse", "rect"),
        ("components/Badge/strings/en.ftl", "Badge", "Label"),
    ] {
        let edited = text(&deck, path).replace(was, is);
        deck.insert(path.into(), edited.into_bytes());
    }
    let written = |team: &Files| -> Vec<(String, bool)> {
        let raised = team_raise_edits(&deck, "acme", team, "Badge", "Square.").unwrap();
        let of = |design: Option<&str>, version| RaisedVersion {
            design: design.map(str::to_owned),
            version,
        };
        let next = if team.is_empty() { 1 } else { 2 };
        assert_eq!(raised.raised, [of(None, next), of(Some("basic"), next)]);
        let file = |edit: SourceEdit| {
            let file = edit
                .file
                .strip_prefix("components/Badge/")
                .unwrap()
                .to_owned();
            (file, edit.create)
        };
        raised.team.into_iter().map(file).collect()
    };
    let of = |files: [(&str, bool); 7]| files.map(|(file, new)| (file.to_owned(), new));
    assert_eq!(
        written(&team()),
        of([
            ("designs/basic.2.tsx", true),
            ("designs/basic.2.json", true),
            ("component.2.json", true),
            ("designs/basic.tsx", false),
            ("strings/en.ftl", false),
            ("designs/basic.json", false),
            ("component.json", false),
        ])
    );
    let first = written(&Files::new());
    assert!(first.iter().all(|(_, new)| *new), "{first:?}");
    assert_eq!(first[0].0, "designs/basic.1.tsx");
}

#[test]
fn a_deck_publishes_over_no_newer_version_and_no_other_component_of_the_name() {
    let mut deck = deck();
    let copy = team_copy_edits(&deck, "acme", &team(), "Badge", 1).unwrap();
    apply(&mut deck, &copy.edits);
    let blocked = |deck: &Files, library: &str, team: &Files| {
        team_raise_blocked(deck, library, team, "Badge").unwrap()
    };
    assert_eq!(blocked(&deck, "acme", &team()), None);
    let newer = raised(team());
    assert_eq!(blocked(&deck, "acme", &newer), Some(RaiseBlocked::Behind));
    let refused = team_raise_edits(&deck, "acme", &newer, "Badge", "Mine.");
    assert!(refused.expect_err("refused").to_string().contains("newer"));
    // Another library may publish a component of the name; an empty one takes it.
    assert_eq!(blocked(&deck, "other", &team()), Some(RaiseBlocked::Taken));
    assert_eq!(blocked(&deck, "other", &Files::new()), None);
}

const BOXED: &str = "components/KpiTile/designs/boxed.tsx";

/// The quarterly deck with a design `boxed` of the library's `KpiTile`, and a call of it.
pub(super) fn with_design() -> Files {
    let mut files = deck();
    let slide = text(&files, "slides/extra.tsx")
        .replace(
            "import { Badge } from \"../components\";",
            "import { KpiTile } from \"@typeslides/library\";",
        )
        .replace("<Badge key=\"b\"", "<KpiTile key=\"b\" design=\"boxed\"")
        .replace("label=\"New\"", "label=\"Revenue\" value=\"$41M\"");
    let record = r#"{ "component": "KpiTile", "id": "boxed", "version": 1, "label": "상자", "form": { "tree": "boxed.tsx" }, "requiresContract": 1 }
"#;
    let module = r#"import { P, R, Shape } from "@typeslides/components";

export default function Boxed({ label, value, frame }) {
  return (
    <Shape geometry="rect" frame={frame}>
      <P><R>{label}</R></P>
      <P><R>{value}</R></P>
    </Shape>
  );
}
"#;
    for (path, text) in [
        ("slides/extra.tsx", slide.as_str()),
        ("components/KpiTile/designs/boxed.json", record),
        (BOXED, module),
    ] {
        files.insert(path.into(), text.as_bytes().to_vec());
    }
    files
}

#[test]
fn a_design_the_deck_made_for_a_library_component_is_published_and_moved_alone() {
    let mut first = with_design();
    let item = "KpiTile/boxed";
    let pins = |files: &Files| {
        let config: serde_json::Value = serde_json::from_str(&text(files, CONFIG)).unwrap();
        config["library"].clone()
    };
    let mut pinned = pins(&first);
    let mut team = Files::new();
    let raised = team_raise_edits(&first, "acme", &team, item, "Boxed.").unwrap();
    assert_eq!((raised.version, raised.designs["boxed"]), (None, 1));
    apply(&mut team, &raised.team);
    apply(&mut first, &raised.deck);
    pinned[item] = serde_json::json!({ "team": "acme", "version": 1 });
    assert_eq!(pins(&first), pinned);

    // Another deck takes it, and the first raises its next version.
    let mut second = with_design();
    second.remove("components/KpiTile/designs/boxed.json");
    second.remove(BOXED);
    let copy = team_copy_edits(&second, "acme", &team, item, 1).unwrap();
    apply(&mut second, &copy.edits);
    assert_eq!(text(&second, BOXED), text(&first, BOXED));
    let tree = evaluate(&second, ENTRY).unwrap().root;
    assert!(
        updatable_team_items(&second, &tree, "acme", &team)
            .unwrap()
            .is_empty()
    );
    let rounded = text(&first, BOXED).replace("\"rect\"", "\"roundRect\"");
    first.insert(BOXED.into(), rounded.clone().into_bytes());
    let next = team_raise_edits(&first, "acme", &team, item, "Round corners.").unwrap();
    apply(&mut team, &next.team);
    let behind = updatable_team_items(&second, &tree, "acme", &team).unwrap();
    assert_eq!(behind, [item]);
    let moved = team_upgrade_edits(&second, &tree, "acme", &team, item, None).unwrap();
    assert_eq!(
        (moved.upgrade.from, moved.upgrade.to),
        (1, 1),
        "the library's"
    );
    assert_eq!(moved.version, 2);
    assert_eq!(moved.upgrade.changes, ["KpiTile/boxed@2: Round corners."]);
    assert!(moved.upgrade.edits.is_empty() && moved.upgrade.manual.is_empty());
    apply(&mut second, &moved.copy);
    assert_eq!(text(&second, BOXED), rounded);
    build(&second, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    // A library component itself is no team's to publish.
    assert!(team_raise_edits(&first, "acme", &team, "KpiTile", "Mine.").is_err());
}
