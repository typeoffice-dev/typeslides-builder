//! Keys on import (`docs/design/import-restructuring.md`, keys): an imported deck gives every
//! shape a key, the references that name a shape by its number name it by its key, a key
//! that reads as a shape number is refused, and the deck still builds the package it was
//! read from.

use crate::common;

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use common::{n, rewrite_slides, theme};
use typecore_doc::Files;
use typecore_registry::{Child, Node, object};
use typeslides_doc::export_pptx;
use typeslides_doc::{Code, KeyRules, import_pptx, import_pptx_with};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn deck_bytes(path: &str) -> Vec<u8> {
    fs::read(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The slide and master modules of an imported deck, by path.
fn modules(files: &BTreeMap<String, Vec<u8>>) -> Vec<(&String, String)> {
    files
        .iter()
        .filter(|(p, _)| {
            p.ends_with(".tsx") && (p.starts_with("slides/") || p.starts_with("masters/"))
        })
        .map(|(p, b)| (p, String::from_utf8(b.clone()).unwrap()))
        .collect()
}

/// A part of the package as text.
fn part(package: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(package)).unwrap();
    let mut text = String::new();
    zip.by_name(name)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

/// The key of each shape number among the lines of an imported module: an element line
/// reads `<Shape key="title" nvSpPr={{ cNvPr: { id: 2, ...`, with `descr` or other fields
/// before `id` when the shape states them.
fn keys_by_number(module: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for line in module.lines() {
        let Some(key) = line
            .split(" key=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
        else {
            continue;
        };
        if let Some(id) = line
            .split("cNvPr: {")
            .nth(1)
            .and_then(|rest| rest.split(" id: ").nth(1))
            .and_then(|rest| rest.split([',', ' ']).next())
        {
            out.entry(id.to_string()).or_insert_with(|| key.to_string());
        }
    }
    out
}

/// The deck folder builds the package its model writes: the shapes' keys and references
/// change nothing the package says.
fn builds_what_the_model_writes(
    bytes: &[u8],
    files: &BTreeMap<String, Vec<u8>>,
    parts: impl Fn(&str) -> bool,
) {
    let package = typeslides_pptx::read(bytes).unwrap();
    let back = typeslides_pptx::disassemble(&package).unwrap();
    let written = typeslides_pptx::write(&typeslides_pptx::assemble(&back.deck).unwrap()).unwrap();
    let rebuilt = export_pptx(files, "deck.tsx", None).unwrap();
    let diffs: Vec<_> = typecore_ooxml_compare::diff_packages(&written, &rebuilt)
        .unwrap()
        .into_iter()
        .filter(|d| parts(&d.part))
        .collect();
    assert!(diffs.is_empty(), "{diffs:#?}");
}

const SHAPE_ELEMENTS: &[&str] = &[
    "Shape",
    "Picture",
    "Group",
    "GraphicFrame",
    "Connector",
    "Chart",
    "ExtendedChart",
    "Diagram",
    "ContentPart",
];

const DECKS: &[&str] = &[
    "testing/corpus/decks/python-pptx/test_slides.pptx",
    "testing/fixtures/content-parts.pptx",
    "testing/fixtures/embedded-objects.pptx",
    "testing/feature-deck/feature-deck.pptx",
];

#[test]
fn every_shape_of_an_imported_deck_has_a_key_that_reads_as_no_number() {
    for path in DECKS {
        let imported = import_pptx(&deck_bytes(path)).unwrap();
        let mut shapes = 0;
        for (module, text) in modules(&imported.files) {
            let mut tags = 0;
            for line in text.lines().map(str::trim_start) {
                let Some(tag) = SHAPE_ELEMENTS.iter().find(|e| {
                    line.starts_with(&format!("<{e} ")) || line.starts_with(&format!("<{e}>"))
                }) else {
                    continue;
                };
                // Alternate content branches and groups hold shapes; a shape's own
                // elements nested in its props (`pic: {`) are not lines of their own.
                let Some(key) = line
                    .strip_prefix(&format!("<{tag} key=\""))
                    .and_then(|rest| rest.split('"').next())
                else {
                    panic!(
                        "{path} {module}: no key on `{}`",
                        &line[..line.len().min(120)]
                    );
                };
                assert!(
                    !key.is_empty() && !key.bytes().all(|b| b.is_ascii_digit()),
                    "{path} {module}: key {key:?}"
                );
                tags += 1;
            }
            shapes += tags;
        }
        assert!(shapes > 0, "{path}: no shape line found");
    }
}

/// The keys of the shapes of one part, groups and alternate content included.
fn part_keys(children: &[Child], out: &mut Vec<String>) {
    for child in children {
        let Child::Node(node) = child else { continue };
        match node.component.as_str() {
            "AlternateContent" => {
                for branch in &node.children {
                    if let Child::Node(b) = branch {
                        part_keys(&b.children, out);
                    }
                }
            }
            "Group" => {
                out.extend(node.key.clone());
                part_keys(&node.children, out);
            }
            "Shape" | "Picture" | "GraphicFrame" | "Connector" | "Chart" | "ExtendedChart"
            | "Diagram" | "ContentPart" => out.extend(node.key.clone()),
            _ => {}
        }
    }
}

/// Every part's shape keys: the parts of the tree and the shapes each one holds.
fn parts(node: &Node, out: &mut Vec<(String, Vec<String>)>) {
    const PARTS: &[&str] = &[
        "Master",
        "Layout",
        "Slide",
        "Notes",
        "NotesMaster",
        "HandoutMaster",
    ];
    if PARTS.contains(&node.component.as_str()) {
        let mut keys = Vec::new();
        part_keys(&node.children, &mut keys);
        out.push((format!("{} {:?}", node.component, node.key), keys));
    }
    for child in &node.children {
        if let Child::Node(n) = child {
            parts(n, out);
        }
    }
}

#[test]
fn the_keys_of_a_part_are_unique_in_it() {
    for path in DECKS {
        let bytes = deck_bytes(path);
        let package = typeslides_pptx::read(&bytes).unwrap();
        let back = typeslides_pptx::disassemble(&package).unwrap();
        let tree = Registry::new(&PRESENTATION_COMPONENTS).deck_nodes(&back.deck);
        let mut all = Vec::new();
        parts(&tree.root, &mut all);
        assert!(!all.is_empty(), "{path}");
        let mut shapes = 0;
        for (part, keys) in all {
            let mut seen = std::collections::BTreeSet::new();
            for key in &keys {
                assert!(
                    seen.insert(key),
                    "{path} {part}: key {key:?} twice in {keys:?}"
                );
            }
            shapes += keys.len();
        }
        assert!(shapes > 0, "{path}");
    }
}

#[test]
fn a_connector_names_the_shapes_it_joins_by_their_keys() {
    let path = "testing/corpus/decks/python-pptx/test_slides.pptx";
    let bytes = deck_bytes(path);
    let imported = import_pptx(&bytes).unwrap();
    let module = String::from_utf8(imported.files["slides/slide1.tsx"].clone()).unwrap();
    let keys = keys_by_number(&module);
    let source = part(&bytes, "ppt/slides/slide1.xml");
    let mut joined = 0;
    for element in ["stCxn", "endCxn"] {
        let number = source
            .split(&format!("<a:{element} id=\""))
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .unwrap_or_else(|| panic!("the deck has no {element}"));
        let key = keys
            .get(number)
            .unwrap_or_else(|| panic!("no shape {number} among {keys:?}"));
        assert!(
            module.contains(&format!("{element}: {{ id: \"{key}\",")),
            "{element} names shape {number} by its key {key:?}"
        );
        joined += 1;
    }
    assert_eq!(joined, 2);
    builds_what_the_model_writes(&bytes, &imported.files, |_| true);
}

#[test]
fn an_animation_names_its_target_by_the_key_of_the_shape() {
    let bytes = deck_bytes("testing/feature-deck/feature-deck.pptx");
    let imported = import_pptx(&bytes).unwrap();
    let mut named = 0;
    for (module, text) in modules(&imported.files) {
        let keys = keys_by_number(&text);
        let numbers: Vec<&str> = text
            .split("spTgt: { spid: \"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect();
        for target in numbers {
            // A target is a key of the slide's shapes, or a number no shape states.
            let is_key = keys.values().any(|k| k == target);
            let is_number = target.bytes().all(|b| b.is_ascii_digit());
            assert!(
                is_key || is_number,
                "{module}: target {target:?} among {keys:?}"
            );
            if is_key {
                named += 1;
            }
        }
    }
    assert!(named > 0, "the feature deck animates shapes");
}

#[test]
fn a_reference_to_a_vml_shape_stays_as_written_and_the_deck_builds_again() {
    let path = "testing/fixtures/embedded-objects.pptx";
    let bytes = deck_bytes(path);
    let imported = import_pptx(&bytes).unwrap();
    let module = String::from_utf8(imported.files["slides/slide1.tsx"].clone()).unwrap();
    assert!(module.contains("spid: \"_x0000_s1026\""), "{module}");
    builds_what_the_model_writes(&bytes, &imported.files, |_| true);
}

/// The second slide of the deck links its audio picture's file through the relationship of
/// the video picture, so the package relates `clip.mp4` by the video and the media kinds and
/// by no audio one: the import states the video kind before the path, and the build writes
/// the kinds the package had.
#[test]
fn a_media_file_is_related_by_the_kinds_its_package_states() {
    let bytes = deck_bytes("testing/fixtures/embedded-objects.pptx");
    let imported = import_pptx(&bytes).unwrap();
    let module = String::from_utf8(imported.files["slides/slide2.tsx"].clone()).unwrap();
    assert_eq!(module.matches("\"video:").count(), 1, "{module}");
    let rebuilt = export_pptx(&imported.files, "deck.tsx", None).unwrap();
    let rels = part(&rebuilt, "ppt/slides/_rels/slide2.xml.rels");
    let related_by = |kind: &str| {
        rels.matches(&format!("{kind}\" Target=\"../media/clip.mp4\""))
            .count()
    };
    let office = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    assert_eq!(related_by(&format!("{office}/video")), 1, "{rels}");
    assert_eq!(related_by(&format!("{office}/audio")), 0, "{rels}");
    assert_eq!(
        related_by("http://schemas.microsoft.com/office/2007/relationships/media"),
        1,
        "{rels}"
    );
}

#[test]
fn the_same_package_imports_to_the_same_keys() {
    for path in DECKS {
        let bytes = deck_bytes(path);
        assert_eq!(
            import_pptx(&bytes).unwrap().files,
            import_pptx(&bytes).unwrap().files,
            "{path}"
        );
    }
}

#[test]
fn a_name_a_generator_gave_does_not_make_a_key() {
    let bytes = deck_bytes("testing/corpus/decks/python-pptx/test_slides.pptx");
    let named = import_pptx(&bytes).unwrap();
    let text = String::from_utf8(named.files["slides/slide1.tsx"].clone()).unwrap();
    // A default name (「Straight Arrow Connector 14」 of the shape numbered 15) is no name the
    // source gave: it is not written and makes no key.
    assert!(!text.contains("straight-arrow-connector"), "{text}");
    assert!(text.contains("<Connector key=\"connector-1\""), "{text}");
    // A generator's name that is no default (its number is not the shape's) makes one, unless
    // the rules name it.
    let bytes = rewrite_slides(&bytes, |xml| {
        xml.replace("Straight Arrow Connector 14", "Straight Arrow Connector 99")
    });
    let named = import_pptx(&bytes).unwrap();
    let text = String::from_utf8(named.files["slides/slide1.tsx"].clone()).unwrap();
    assert!(
        text.contains("key=\"straight-arrow-connector-99\""),
        "{text}"
    );
    let rules = KeyRules {
        generated_names: vec!["Straight Arrow Connector *".into()],
        ..KeyRules::default()
    };
    let skipped = import_pptx_with(&bytes, &rules).unwrap();
    let text = String::from_utf8(skipped.files["slides/slide1.tsx"].clone()).unwrap();
    assert!(!text.contains("straight-arrow-connector"), "{text}");
    assert!(text.contains("<Connector key=\"connector-1\""), "{text}");
    builds_what_the_model_writes(&bytes, &skipped.files, |_| true);
}

fn deck(shapes: Vec<Node>) -> Node {
    let master = Node::new("Master")
        .prop("id", "plain".into())
        .child(theme())
        .child(
            Node::new("Layout")
                .prop("id", "blank".into())
                .prop("type", "blank".into()),
        );
    let mut slide = Node::new("Slide")
        .keyed("one")
        .prop("layout", "blank".into());
    slide.children = shapes.into_iter().map(Child::from).collect();
    Node::new("Presentation").child(master).child(slide)
}

fn text_shape(key: &str, text: &str) -> Node {
    Node::new("Shape")
        .keyed(key)
        .child(Node::new("P").child(text))
}

#[test]
fn a_key_that_reads_as_a_shape_number_is_refused() {
    for key in ["2024", "0", "_x0000_s1026"] {
        let found = build_deck(
            &Registry::new(&PRESENTATION_COMPONENTS),
            &deck(vec![text_shape(key, "x")]),
            &Files::default(),
        )
        .expect_err("a numeric key is refused");
        let numeric: Vec<_> = found
            .iter()
            .filter(|d| d.code == Code::ValueInvalid && d.prop.as_deref() == Some("key"))
            .collect();
        let [only] = numeric.as_slice() else {
            panic!("{key:?}: {found:?}");
        };
        assert_eq!(only.actual.as_deref(), Some(key));
        assert_eq!(only.expected, [format!("shape-{key}")]);
    }
    // The key the diagnostic suggests builds.
    build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &deck(vec![text_shape("shape-2024", "x")]),
        &Files::default(),
    )
    .unwrap_or_else(|f| panic!("{f:?}"));
}

#[test]
fn text_that_reads_as_a_number_gets_the_component_in_front_of_it() {
    let built = build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &deck(vec![
            text_shape("a", "2024"),
            Node::new("Shape").keyed("b").prop(
                "nvSpPr",
                object([("cNvPr", object([("id", n(40.0)), ("name", "7".into())]))]),
            ),
        ]),
        &Files::default(),
    )
    .unwrap_or_else(|f| panic!("{f:?}"));
    let nodes = Registry::new(&PRESENTATION_COMPONENTS).deck_nodes(&built.deck);
    let slide = nodes
        .root
        .children
        .iter()
        .find_map(|c| match c {
            Child::Node(s) if s.component == "Slide" => Some(s),
            _ => None,
        })
        .expect("the slide");
    let keys: Vec<_> = slide
        .children
        .iter()
        .filter_map(|c| match c {
            Child::Node(s) => s.key.clone(),
            Child::Text(_) => None,
        })
        .collect();
    assert_eq!(keys, ["shape-2024", "shape-7"]);
}
