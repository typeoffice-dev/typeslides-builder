//! The block an insert from a gallery writes (`docs/design/component-model.md`, live editing
//! path): it stands where it is put, at the size its contract's insert and its content give
//! it, whichever prop places it.

use std::collections::BTreeMap;
use std::path::Path;

use crate::common::app_fonts;
use typecore_doc::Files;
use typecore_registry::{Child, Node, Prop};
use typeslides_doc::{ENTRY, Evaluated, Renewed, build_evaluated, evaluate, read_folder};
use typeslides_lang::{SampleDeck, new_block, preview_frame};
use typeslides_registry::Registry;
use typeslides_registry::contract::{Level, SampleRoles, SampleSpec, SampleValues};
use typeslides_registry::variants::slide_size;

const CM: f64 = 360_000.0;

const BADGE: &str = r#"{
  "id": "Badge",
  "version": 1,
  "level": "block",
  "summary": "A labelled badge.",
  "gallery": "shape",
  "keywords": [],
  "roles": [{ "name": "label", "kind": "text", "required": true }],
  "insert": { "width": "5cm", "height": "3cm" },
  "defaultDesign": "framed"
}
"#;

/// A design that draws in the box its call states.
const FRAMED: &str = r#"import { P, R, Shape } from "@typeslides/components";

export default function Framed({ label, frame, width, height }) {
  return (
    <Shape geometry="ellipse" frame={frame} width={width} height={height}>
      <P><R>{label}</R></P>
    </Shape>
  );
}
"#;

/// A design that draws at a place of its own, whatever its call states.
const FIXED: &str = r#"import { P, R, Shape } from "@typeslides/components";

export default function Fixed({ label }) {
  return (
    <Shape geometry="rect" frame={{ x: "9cm", y: "7cm", width: "6cm", height: "2cm" }}>
      <P><R>{label}</R></P>
    </Shape>
  );
}
"#;

fn record(id: &str) -> String {
    format!(
        r#"{{ "component": "Badge", "id": "{id}", "version": 1, "form": {{ "tree": "{id}.tsx" }}, "requiresContract": 1 }}"#
    )
}

/// The quarterly deck with a component of its own in two designs.
fn deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    for (path, text) in [
        (
            "components/index.ts",
            "export const Badge = \"Badge\";\n".to_string(),
        ),
        ("components/Badge/component.json", BADGE.to_string()),
        ("components/Badge/designs/framed.json", record("framed")),
        ("components/Badge/designs/framed.tsx", FRAMED.to_string()),
        ("components/Badge/designs/fixed.json", record("fixed")),
        ("components/Badge/designs/fixed.tsx", FIXED.to_string()),
    ] {
        files.insert(path.into(), text.into_bytes());
    }
    files
}

fn tree(files: &Files) -> Node {
    evaluate(files, ENTRY).expect("the deck evaluates").root
}

/// What a gallery inserts: the required roles, an example's values.
fn example() -> SampleSpec {
    SampleSpec {
        roles: SampleRoles::Required,
        values: SampleValues::Example,
        ..SampleSpec::default()
    }
}

/// `tree` with a slide on its first slide's layout holding `call`, the last of its last
/// section.
fn with_slide(tree: &Node, call: Node) -> Evaluated {
    fn layout(node: &Node) -> Option<Prop> {
        node.children.iter().find_map(|c| match c {
            Child::Node(n) if n.component == "Slide" => n.props.get("layout").cloned(),
            Child::Node(n) => layout(n),
            Child::Text(_) => None,
        })
    }
    let layout = layout(tree).expect("a slide names its layout");
    let mut root = tree.clone();
    let section = root.children.iter_mut().rev().find_map(|c| match c {
        Child::Node(n) if n.component == "Section" => Some(&mut **n),
        _ => None,
    });
    section
        .expect("the deck has sections")
        .children
        .push(Child::from(
            Node::new("Slide")
                .keyed("inserted")
                .prop("layout", layout)
                .child(call.keyed("block")),
        ));
    root.assign_paths();
    Evaluated {
        root,
        diagnostics: Vec::new(),
        renewed: Renewed::whole(),
    }
}

#[test]
fn a_new_block_stands_where_it_is_put_at_the_size_it_was_measured_at() {
    let registry = Registry::shared();
    let files = deck();
    let tree = tree(&files);
    let fonts = app_fonts();
    let deck = SampleDeck {
        files: &files,
        tree: &tree,
        fonts: Some(&fonts),
    };
    let slide = slide_size(&tree).expect("the deck states its size");
    let (x, y) = (3.0 * CM, 4.0 * CM);
    let mut wrong = Vec::new();
    for contract in registry.contracts().filter(|c| c.level == Level::Block) {
        let design = (contract.id, contract.default_design);
        let block = new_block(registry, &deck, design, &example(), &BTreeMap::new(), None)
            .expect("a block");
        if block.width > slide.0 - 4.0 * CM || block.height > slide.1 - 4.0 * CM {
            wrong.push(format!("{} passes the slide's margin", contract.id));
        }
        let call = block.at(x, y);
        // One way of standing: its box, or its inset.
        if call.props.contains_key("frame") == call.props.contains_key("inset") {
            wrong.push(format!("{}: {:?}", contract.id, call.props));
        }
        let built = build_evaluated(&with_slide(&tree, call), &files, Some(&fonts))
            .expect("the deck builds");
        let Some(at) = preview_frame(&built) else {
            wrong.push(format!("{} draws no block", contract.id));
            continue;
        };
        let near = |a: i64, b: f64| (a as f64 - b).abs() <= 3_600.0;
        if !(near(at.x, x)
            && near(at.y, y)
            && near(at.cx, block.width)
            && near(at.cy, block.height))
        {
            wrong.push(format!(
                "{}: {at:?} where {}×{} was asked",
                contract.id, block.width, block.height
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_component_of_the_deck_is_placed_by_its_frame_where_its_design_draws_in_it() {
    let files = deck();
    let tree = tree(&files);
    let fonts = app_fonts();
    let deck = SampleDeck {
        files: &files,
        tree: &tree,
        fonts: Some(&fonts),
    };
    let placed = |design: &str| {
        new_block(
            Registry::shared(),
            &deck,
            ("Badge", design),
            &example(),
            &BTreeMap::new(),
            None,
        )
        .expect("a block")
        .at(3.0 * CM, 4.0 * CM)
        .props
    };
    let length = |s: &str| Prop::String(s.to_string());
    let framed = placed("framed");
    assert_eq!(
        framed.get("frame"),
        Some(&Prop::Object(BTreeMap::from([
            ("x".to_string(), length("3cm")),
            ("y".to_string(), length("4cm")),
            ("width".to_string(), length("5cm")),
            ("height".to_string(), length("3cm")),
        ])))
    );
    assert!(!framed.contains_key("width"), "{framed:?}");
    // A place its design would not take is not written.
    let fixed = placed("fixed");
    for prop in ["frame", "position", "inset"] {
        assert!(!fixed.contains_key(prop), "{prop}: {fixed:?}");
    }
}

#[test]
fn a_slide_pattern_is_no_block() {
    let files = deck();
    let tree = tree(&files);
    let deck = SampleDeck {
        files: &files,
        tree: &tree,
        fonts: None,
    };
    let refused = new_block(
        Registry::shared(),
        &deck,
        ("Cover", "centered"),
        &example(),
        &BTreeMap::new(),
        None,
    )
    .expect_err("a pattern fills its slide");
    assert!(refused.to_string().contains("Cover"), "{refused}");
}
