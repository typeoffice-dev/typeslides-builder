//! Every published version of the library's contracts and designs, blocks and slide patterns alike, draws as it did when it
//! was published (`docs/design/component-model.md`, 「검증」, 버전): the example of each
//! design version, a call that states every role ([`Registry::sample_call`]), is built on a new deck, and the hash of
//! its display list is committed in `library_versions.hashes`. A version is never changed
//! once published, so a line of the file never changes; a version added brings its lines, and
//! a version added without its summary of what changed fails the table check.
//!
//! The hashes are those of the app font set TypeCORE's `scripts/fetch-fonts.py` fetches. After a version
//! is published, `TYPESLIDES_BLESS_LIBRARY_HASHES=1 cargo test -p typeslides-doc --test all
//! library_versions::` writes the lines the new version adds. A renderer correction measured
//! against PowerPoint can move what a published version draws: the commit that makes it
//! deletes the lines it moves, writes them again the same way, and names the correction.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use sha2::{Digest, Sha256};
use typecore_font::{CjkPlatform, default_font_mapping};
use typecore_registry::{Child, Node, Prop};
use typeslides_doc::{DeckModel, ENTRY, build, read_folder, text_resolver};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::Registry;
use typeslides_registry::contract::{DesignForm, Level, RoleKind, SampleSpec};
use typeslides_registry::pins;
use typeslides_render::{RenderOptions, TextFonts, render_slide};

const HASHES: &str = "tests/library_versions.hashes";

/// A prop as the TSX expression that states it.
fn expression(prop: &Prop) -> String {
    match prop {
        Prop::Null => "null".into(),
        Prop::Bool(b) => b.to_string(),
        Prop::Number(n) => {
            serde_json::Number::from_f64(*n).map_or_else(|| "0".into(), |n| n.to_string())
        }
        Prop::String(s) => serde_json::Value::String(s.clone()).to_string(),
        Prop::List(items) => format!(
            "[{}]",
            items.iter().map(expression).collect::<Vec<_>>().join(", ")
        ),
        Prop::Object(fields) => format!(
            "{{ {} }}",
            fields
                .iter()
                .map(|(k, v)| format!(
                    "{}: {}",
                    serde_json::Value::String(k.clone()),
                    expression(v)
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// The slide module that holds the example call `node`, placed by `frame` where the
/// component takes one and by its item props where it does not.
fn slide(node: &Node, framed: bool) -> String {
    let place = if framed {
        "frame={{ x: \"2cm\", y: \"4cm\", width: \"20cm\", height: \"10cm\" }}"
    } else {
        "position=\"absolute\" inset=\"4cm auto auto 2cm\" width=\"20cm\" height=\"10cm\""
    };
    let mut props = String::new();
    for (name, value) in &node.props {
        let _ = write!(props, " {name}={{{}}}", expression(value));
    }
    let text: String = node
        .children
        .iter()
        .filter_map(|c| match c {
            Child::Text(t) => Some(t.as_str()),
            Child::Node(_) => None,
        })
        .collect();
    let tag = &node.component;
    let call = if text.is_empty() {
        format!("<{tag} key=\"sample\"{props} {place} />")
    } else {
        format!("<{tag} key=\"sample\"{props} {place}>{text}</{tag}>")
    };
    format!(
        "import {{ Slide }} from \"@typeslides/components\";\nimport {{ {tag} }} from \"@typeslides/library\";\n\nexport default function Cover() {{\n  return (\n    <Slide layout=\"title\" key=\"cover\">\n      {call}\n    </Slide>\n  );\n}}\n"
    )
}

/// A child of the example call as JSX, and the library components it names.
fn element(child: &Child, tags: &mut BTreeSet<String>) -> String {
    match child {
        Child::Text(t) => t.clone(),
        Child::Node(n) => {
            tags.insert(n.component.clone());
            let mut props = String::new();
            for (name, value) in &n.props {
                let _ = write!(props, " {name}={{{}}}", expression(value));
            }
            let inner: String = n.children.iter().map(|c| element(c, tags)).collect();
            format!("<{0}{props}>{inner}</{0}>", n.component)
        }
    }
}

/// The slide module that holds the example call `node` of a slide pattern, on the slide layout
/// `layout` its design is placed on.
fn pattern_slide(node: &Node, layout: &str) -> String {
    let mut props = String::new();
    for (name, value) in &node.props {
        let _ = write!(props, " {name}={{{}}}", expression(value));
    }
    let mut tags = BTreeSet::from([node.component.clone()]);
    let inner: String = node
        .children
        .iter()
        .map(|c| element(c, &mut tags))
        .collect();
    let tag = &node.component;
    let imports = tags.into_iter().collect::<Vec<_>>().join(", ");
    format!(
        "import {{ Slide }} from \"@typeslides/components\";\nimport {{ {imports} }} from \"@typeslides/library\";\n\nexport default function Example() {{\n  return (\n    <Slide layout=\"{layout}\" key=\"cover\">\n      <{tag} key=\"sample\"{props}>{inner}</{tag}>\n    </Slide>\n  );\n}}\n"
    )
}

/// The versions the pins name: every contract version with every design version it takes.
fn pairs(registry: &Registry) -> Vec<(String, u32, String, u32)> {
    let library = registry.library();
    let mut out = Vec::new();
    for contract in library.contracts {
        for design in library
            .designs
            .iter()
            .filter(|d| d.component == contract.id && d.requires_contract <= contract.version)
        {
            out.push((
                contract.id.to_string(),
                contract.version,
                design.id.to_string(),
                design.version,
            ));
        }
    }
    out.sort();
    out
}

/// The hash of the display list the example of design `design` at version `design_version`
/// of `component` at contract version `contract_version` draws on a new deck.
fn hash(
    registry: &Registry,
    component: &str,
    contract_version: u32,
    design: &str,
    design_version: u32,
) -> String {
    let contract = registry
        .contract_version(component, contract_version)
        .expect("the contract version");
    let design = registry
        .design_version(component, design, design_version)
        .expect("the design version");
    let mut sample = registry
        .sample_call(contract, design, &SampleSpec::default())
        .unwrap_or_else(|e| panic!("{component}/{}: {e}", design.id));
    // A picture role names a file of the deck folder: the new deck's photo.
    for role in contract
        .roles
        .iter()
        .filter(|r| r.kind == RoleKind::Picture)
    {
        sample.props.insert(
            role.name.to_string(),
            Prop::String("media/photo.png".into()),
        );
    }
    // A values design lays its values under the props a call does not state, so the example
    // leaves out the settings it lays.
    if let DesignForm::Values { values, .. } = design.form {
        for (name, _) in values {
            sample.props.remove(*name);
        }
    }
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/eval/decks/new"))
            .expect("the new deck reads");
    // A slide pattern is a whole slide, on the slide layout its design names; a block stands on
    // a slide of its own, framed or placed by its item props.
    let module = match contract.level {
        Level::Slide => pattern_slide(
            &sample,
            design
                .layout_type
                .expect("a slide-pattern design names its layout"),
        ),
        Level::Block => slide(&sample, contract.setting("frame").is_some()),
    };
    files.insert("slides/cover.tsx".into(), module.into_bytes());
    // A block's design is drawn with every other component at version 1. A slide pattern's
    // design calls library components of the versions a new deck starts with, so those stand at
    // their newest and the pattern at the version under test.
    let pinned = match contract.level {
        Level::Block => format!(
            "{{ \"library\": {{ {:?}: {contract_version}, {:?}: {design_version} }} }}",
            pins::contract_key(component),
            pins::design_key(component, design.id)
        ),
        Level::Slide => format!(
            "{{ \"library\": {} }}",
            registry
                .newest_pins()
                .clone()
                .with(
                    &pins::contract_key(component),
                    pins::Pin::Version(contract_version)
                )
                .with(
                    &pins::design_key(component, design.id),
                    pins::Pin::Version(design_version)
                )
                .to_json()
        ),
    };
    files.insert(pins::CONFIG.into(), pinned.into_bytes());
    let fonts = common::app_fonts();
    let built = build(&files, ENTRY, Some(&fonts)).unwrap_or_else(|e| {
        panic!(
            "{component}@{contract_version}/{}@{design_version}: {e}",
            design.id
        )
    });
    let deck_model = DeckModel::of(&built);
    let resolver = text_resolver(&deck_model.deck, &files, &fonts).expect("the faces resolve");
    let mapping = default_font_mapping();
    let options = RenderOptions {
        text: Some(TextFonts {
            resolver: resolver.as_ref(),
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        ..RenderOptions::default()
    };
    let rendered = render_slide(&deck_model.deck, 0, &options).expect("the slide draws");
    let mut sha = Sha256::new();
    sha.update(format!("{:?}", rendered.list).as_bytes());
    sha.finalize().iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// The committed lines, by key.
fn committed() -> BTreeMap<String, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(HASHES);
    std::fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn key(component: &str, contract: u32, design: &str, design_version: u32) -> String {
    format!("{component}@{contract}/{design}@{design_version}")
}

#[test]
fn every_version_of_every_design_draws_as_committed() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let mut now = BTreeMap::new();
    for (component, contract, design, version) in pairs(&registry) {
        now.insert(
            key(&component, contract, &design, version),
            hash(&registry, &component, contract, &design, version),
        );
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(HASHES);
    let held = committed();
    if std::env::var_os("TYPESLIDES_BLESS_LIBRARY_HASHES").is_some() {
        // A published version's line never changes: only the lines a new version adds are
        // written.
        let mut all = held.clone();
        for (k, v) in &now {
            all.entry(k.clone()).or_insert_with(|| v.clone());
        }
        let text: String = all.iter().map(|(k, v)| format!("{k} {v}\n")).collect();
        std::fs::write(&path, text).expect("the hashes write");
        return;
    }
    for (k, v) in &now {
        match held.get(k) {
            Some(h) => assert_eq!(
                h, v,
                "{k} draws differently from what it drew when published"
            ),
            None => {
                panic!("{k} has no committed hash: TYPESLIDES_BLESS_LIBRARY_HASHES=1 writes it")
            }
        }
    }
    for k in held.keys() {
        assert!(
            now.contains_key(k),
            "{k} is committed and no version of the library has it"
        );
    }
}

#[test]
fn a_version_after_the_first_states_what_it_changed_and_the_first_states_nothing() {
    let library = Registry::new(&PRESENTATION_COMPONENTS).library();
    for c in library.contracts {
        assert_eq!(
            c.changes.is_none(),
            c.version == 1,
            "contract {}@{}: every version after the first states `changes`, the first none",
            c.id,
            c.version
        );
        if let Some(changes) = c.changes {
            assert!(!changes.summary.trim().is_empty(), "{}@{}", c.id, c.version);
        }
    }
    for d in library.designs {
        assert_eq!(
            d.changes.is_none(),
            d.version == 1,
            "design {}/{}@{}: every version after the first states `changes`, the first none",
            d.component,
            d.id,
            d.version
        );
        if let Some(changes) = d.changes {
            assert!(!changes.summary.trim().is_empty());
        }
    }
}

/// The quarterly deck states `descr` on its charts and tables, which version 2 of their
/// contracts declares: the deck pins the charts' newest contract (3, which adds
/// `graphicFrame`) and the table's 2, and without the pins it builds at version 1.
#[test]
fn a_deck_that_uses_version_two_builds_pinned_and_is_refused_unpinned() {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let pins = pins::Pins::of_files(&files);
    assert_eq!(
        pins.contract("BarChart"),
        3,
        "the deck pins the charts it writes `descr` on at their newest contract"
    );
    let fonts = common::app_fonts();
    let built = build(&files, ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        built
            .diagnostics
            .iter()
            .all(|d| d.code != typeslides_doc::Code::LibraryUpdateAvailable),
        "{:?}",
        built.diagnostics
    );

    files.remove(pins::CONFIG);
    let refused = build(&files, ENTRY, Some(&fonts)).expect_err("version 1 has no `descr`");
    let text = refused.to_string();
    assert!(text.contains("has no prop descr"), "{text}");
    assert!(text.contains("library-update-available"), "{text}");
}
