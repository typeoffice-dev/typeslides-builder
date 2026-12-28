//! The block an insert from a gallery writes (`docs/design/component-model.md`, live editing
//! path): it stands where it is put, at the size its contract's insert and its content give
//! it, whichever prop places it.

use std::collections::BTreeMap;
use std::path::Path;

use crate::common::app_fonts;
use typecore_doc::Files;
use typecore_registry::{Child, Node, Prop};
use typeslides_author::print_element;
use typeslides_doc::{ENTRY, Evaluated, Renewed, build, build_evaluated, evaluate, read_folder};
use typeslides_lang::{
    PreviewCache, PreviewRequest, PreviewSource, SampleDeck, design_preview, new_block,
    preview_frame,
};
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

/// The designs of `Tag`, each with what its function takes of its call's place and how it hands
/// that to the one element it draws.
const TAGS: [(&str, &str, &str); 4] = [
    ("whole", "...place", "{...place}"),
    ("framed", "frame", "frame={frame}"),
    (
        "inset",
        "position, inset",
        "position={position} inset={inset}",
    ),
    ("nowhere", "name", "name={name}"),
];

fn tag_module(takes: &str, hands: &str) -> String {
    format!(
        r#"import {{ P, R, Shape }} from "@typeslides/components";

export default function Drawn({{ label, {takes} }}) {{
  return (
    <Shape geometry="rect" {hands}>
      <P><R>{{label}}</R></P>
    </Shape>
  );
}}
"#
    )
}

/// The contract of `Badge` for `Tag`, which states no size for a new block.
fn tag() -> String {
    BADGE.replace("Badge", "Tag").replace(
        "  \"insert\": { \"width\": \"5cm\", \"height\": \"3cm\" },\n",
        "",
    )
}

fn record(id: &str) -> String {
    format!(
        r#"{{ "component": "Badge", "id": "{id}", "version": 1, "form": {{ "tree": "{id}.tsx" }}, "requiresContract": 1 }}"#
    )
}

/// The quarterly deck with two components of its own, `Badge` and `Tag`.
fn deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    for (path, text) in [
        (
            "components/index.ts",
            "export const Badge = \"Badge\";\nexport const Tag = \"Tag\";\n".to_string(),
        ),
        ("components/Badge/component.json", BADGE.to_string()),
        ("components/Badge/designs/framed.json", record("framed")),
        ("components/Badge/designs/framed.tsx", FRAMED.to_string()),
        ("components/Badge/designs/fixed.json", record("fixed")),
        ("components/Badge/designs/fixed.tsx", FIXED.to_string()),
        ("components/Badge/designs/alone.json", record("alone")),
        (
            "components/Badge/designs/alone.tsx",
            FRAMED
                .replace(", width, height", "")
                .replace(" width={width} height={height}", ""),
        ),
        ("components/Tag/component.json", tag()),
    ] {
        files.insert(path.into(), text.into_bytes());
    }
    for (design, takes, hands) in TAGS {
        let at = format!("components/Tag/designs/{design}");
        let record = record(design).replace("Badge", "Tag");
        files.insert(format!("{at}.json"), record.into_bytes());
        files.insert(format!("{at}.tsx"), tag_module(takes, hands).into_bytes());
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

/// The deck `files` with `call`, one of its component `Tag`, written alone in its last slide:
/// the function of a design of the deck runs when the deck is evaluated.
fn holding(files: &Files, call: &Node) -> Files {
    let slide = format!(
        r#"import {{ Slide }} from "@typeslides/components";
import {{ Tag }} from "../components";

export default function Summary() {{
  return (
    <Slide layout="title-content" key="summary">
      {}
    </Slide>
  );
}}
"#,
        print_element(call)
    );
    let mut files = files.clone();
    files.insert("slides/summary.tsx".into(), slide.into_bytes());
    files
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
    // The size its contract states, for a function that takes the `frame` alone too.
    for design in ["framed", "alone"] {
        let framed = placed(design);
        assert_eq!(
            framed.get("frame"),
            Some(&Prop::Object(BTreeMap::from([
                ("x".to_string(), length("3cm")),
                ("y".to_string(), length("4cm")),
                ("width".to_string(), length("5cm")),
                ("height".to_string(), length("3cm")),
            ]))),
            "{design}"
        );
        assert!(!framed.contains_key("width"), "{design}: {framed:?}");
    }
    // A place its design would not take is not written.
    let fixed = placed("fixed");
    for prop in ["frame", "position", "inset"] {
        assert!(!fixed.contains_key(prop), "{prop}: {fixed:?}");
    }
}

/// A length its contract leaves out is the content's, whichever props of its call's place the
/// design's function takes, and a gallery's tile shows the block as large as an insert makes it.
#[test]
fn a_component_of_the_deck_that_states_no_size_is_as_large_as_its_content() {
    assert!(!tag().contains("insert"), "{}", tag());
    let files = deck();
    let tree = tree(&files);
    let fonts = app_fonts();
    let deck = SampleDeck {
        files: &files,
        tree: &tree,
        fonts: Some(&fonts),
    };
    let (registry, none) = (Registry::shared(), BTreeMap::new());
    let block = |design: &str| new_block(registry, &deck, ("Tag", design), &example(), &none, None);
    let slide = slide_size(&tree).expect("the deck states its size");
    let near = |a: i64, b: f64| (a as f64 - b).abs() <= 3_600.0;
    let (x, y) = (3.0 * CM, 4.0 * CM);
    let whole = block("whole").expect("a block");
    for (design, stated) in [("whole", "frame"), ("framed", "frame"), ("inset", "inset")] {
        let block = block(design).unwrap_or_else(|e| panic!("{design}: {e}"));
        let size = (block.width, block.height);
        assert!(size.0 > 0.0 && size.0 < slide.0 / 2.0, "{design}: {size:?}");
        assert!(size.1 > 0.0 && size.1 < slide.1 / 2.0, "{design}: {size:?}");
        assert_eq!(size, (whole.width, whole.height), "{design}");

        let call = block.at(x, y);
        for prop in ["frame", "inset"] {
            let states = call.props.contains_key(prop);
            assert_eq!(states, prop == stated, "{design}: {:?}", call.props);
        }
        let built = build(&holding(&files, &call), ENTRY, Some(&fonts));
        let at = preview_frame(&built.expect("the deck builds")).expect("the block");
        let stands = near(at.x, x) && near(at.y, y) && near(at.cx, size.0) && near(at.cy, size.1);
        assert!(stands, "{design}: {at:?} where {size:?} was asked");

        let source = PreviewSource::Sample(example());
        let request = PreviewRequest {
            source: &source,
            component: "Tag",
            design,
            settings: &none,
            layout: None,
        };
        let mut cache = PreviewCache::new();
        let tile = design_preview(registry, &deck, &request, &mut cache, &mut preview_frame);
        let tile = tile.expect("the tile draws").drawn.expect("the block");
        assert_eq!((tile.cx as f64, tile.cy as f64), size, "{design}");
    }
    // One that takes nothing of its place would stand nowhere on a slide.
    let refused = block("nowhere").expect_err("refused").to_string();
    assert!(refused.contains("draws nothing to place"), "{refused}");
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
