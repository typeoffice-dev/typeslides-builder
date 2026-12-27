//! The catalog's examples, the slide patterns' among them, build with nothing found: each one
//! becomes a deck with the catalog's shared master (`catalog/examples/_shared`), or is a deck
//! of its own when it writes a `Presentation`, and is exported and read back; and each builds
//! in the authoring profile with no diagnostic of its build or its review
//! (`docs/design/agent-authoring.md`, 「기계 검사」, 패턴 빌드). Every authoring component has
//! its example, and every pattern record names its example.

use crate::common;

use std::path::{Path, PathBuf};

use typecore_doc::Files;
use typecore_registry::{Child, Node};
use typeslides_doc::{Code, ENTRY, Severity, build, evaluate, export_pptx, read_folder, review};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::Registry;
use typeslides_registry::meta::Tier;
use typeslides_registry::structure::DeckStructure;

fn catalog() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/components/catalog")
}

/// The deck a slide module stands in: the shared master and the module's one slide.
const WRAPPER: &str = r#"import { Presentation } from "@typeslides/components";
import { ExampleMaster } from "./_shared/master";
import Example from "./example";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Example />
  </Presentation>
);
"#;

/// The deck `source` builds: itself with the shared files when it writes a
/// `Presentation`, else the wrapper around it.
fn deck_of(source: &str) -> Files {
    let shared = read_folder(&catalog().join("examples/_shared")).unwrap();
    let mut files: Files = shared
        .into_iter()
        .map(|(path, bytes)| (format!("_shared/{path}"), bytes))
        .collect();
    // The deck pins the newest library, as a new deck does.
    files.insert(
        ".typeslides/config.json".to_string(),
        format!(
            "{{ \"library\": {} }}",
            Registry::shared().newest_pins().to_json()
        )
        .into_bytes(),
    );
    if source.contains("<Presentation") {
        files.insert(ENTRY.to_string(), source.as_bytes().to_vec());
    } else {
        files.insert("example.tsx".to_string(), source.as_bytes().to_vec());
        files.insert(ENTRY.to_string(), WRAPPER.as_bytes().to_vec());
    }
    files
}

/// The `.tsx` files of a catalog folder, by stem.
fn modules(folder: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = std::fs::read_dir(catalog().join(folder))
        .unwrap()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let stem = path.file_stem()?.to_str()?.to_string();
            (path.extension()? == "tsx").then(|| (stem, std::fs::read_to_string(&path).unwrap()))
        })
        .collect();
    out.sort();
    out
}

fn builds(label: &str, source: &str) -> Result<(), String> {
    let bytes = export_pptx(&deck_of(source), ENTRY, None).map_err(|e| format!("{label}: {e}"))?;
    let package = typeslides_pptx::read(&bytes).map_err(|e| format!("{label}: {e}"))?;
    if !package.findings.is_empty() {
        return Err(format!("{label}: {:?}", package.findings));
    }
    Ok(())
}

#[test]
fn every_example_builds_with_nothing_found() {
    let failures: Vec<String> = modules("examples")
        .iter()
        .filter_map(|(name, source)| builds(name, source).err())
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_authoring_component_has_its_example_and_every_example_its_component() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let authoring: Vec<String> = registry
        .metas()
        .into_iter()
        .filter(|m| m.tier == Tier::Authoring)
        .map(|m| {
            assert_eq!(m.examples, [format!("catalog/examples/{}.tsx", m.name)]);
            m.name.to_string()
        })
        .collect();
    let examples: Vec<String> = modules("examples").into_iter().map(|(n, _)| n).collect();
    let missing: Vec<&String> = authoring.iter().filter(|n| !examples.contains(n)).collect();
    let stray: Vec<&String> = examples.iter().filter(|n| !authoring.contains(n)).collect();
    assert!(missing.is_empty(), "no example: {missing:?}");
    assert!(stray.is_empty(), "no component: {stray:?}");
}

#[test]
fn every_pattern_names_its_example_and_its_example_builds_on_its_designs_layout() {
    let records: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(catalog().join("../../library/catalog/patterns.json")).unwrap(),
    )
    .unwrap();
    let records = records["patterns"].as_array().unwrap();
    let examples = modules("examples");
    assert!(records.len() >= 21, "{} patterns", records.len());
    let mut failures = Vec::new();
    for record in records {
        let id = record["id"].as_str().unwrap();
        assert_eq!(record["example"], format!("catalog/examples/{id}.tsx"));
        let Some((_, source)) = examples.iter().find(|(n, _)| n == id) else {
            failures.push(format!("{id}: no example"));
            continue;
        };
        let layout = record["designs"][0]["layoutType"].as_str().unwrap();
        if !source.contains(&format!("layout=\"{layout}\"")) {
            failures.push(format!("{id}: the example is not on a {layout} layout"));
        }
        if let Err(e) = builds(id, source) {
            failures.push(e);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The examples and patterns excused from the no-diagnostic rule for a `contrast-low` their
/// library component draws. Each listed name must still report it (a name that does not is
/// stale), so an entry leaves the list when its component is fixed. The library components
/// choose a text color that stands out from each fill, so the list is empty.
const LIBRARY_CONTRAST: &[&str] = &[];

/// The patterns whose slide is a blank layout with no title placeholder, excused from
/// `slide-title-missing`. Each listed name must still report it, so an entry leaves the list
/// when its pattern gains a title.
const UNTITLED_PATTERNS: &[&str] = &["PageField", "QuoteSlide"];

/// What building and reviewing `source` reports, but the warning that a font of the theme was
/// measured in a substitute, which says what the measuring machine holds, not what the source
/// writes, and the note an alias tag's own example carries.
fn found(label: &str, source: &str) -> Result<Vec<String>, String> {
    let files = deck_of(source);
    let fonts = common::app_fonts();
    let built = build(&files, ENTRY, Some(&fonts)).map_err(|e| format!("{label}: {e}"))?;
    let mut all = built.clone().into_diagnostics();
    all.extend(review(&built, &files, Some(&fonts)));
    let alias = Registry::new(&PRESENTATION_COMPONENTS)
        .alias(label)
        .is_some();
    Ok(all
        .iter()
        .filter(|d| !(d.code == Code::FontSubstituted && d.severity == Severity::Warning))
        .filter(|d| !(LIBRARY_CONTRAST.contains(&label) && d.code == Code::ContrastLow))
        // An alias tag's example shows the alias, which says what to write instead.
        .filter(|d| !(alias && d.code == Code::DesignAlias))
        .filter(|d| !(UNTITLED_PATTERNS.contains(&label) && d.code == Code::SlideTitleMissing))
        .map(|d| format!("{label}: {} {}", d.code, d.message))
        .collect())
}

#[test]
fn every_example_and_pattern_builds_in_the_authoring_profile_with_no_diagnostic() {
    let all: Vec<(String, String)> = modules("examples");
    // The review measures every text of a deck, so the decks are checked four at a time.
    let lanes = 4;
    let failures: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..lanes)
            .map(|lane| {
                let all = &all;
                scope.spawn(move || {
                    let mut out = Vec::new();
                    for (name, source) in all.iter().skip(lane).step_by(lanes) {
                        match found(name, source) {
                            Ok(f) => out.extend(f),
                            Err(e) => out.push(e),
                        }
                    }
                    out
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("a lane finishes"))
            .collect()
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Whether the example or pattern `name` reports `code`.
fn reports(name: &str, code: Code) -> bool {
    let fonts = common::app_fonts();
    let source = modules("examples")
        .into_iter()
        .find(|(n, _)| n == name)
        .map(|(_, s)| s)
        .unwrap_or_else(|| panic!("no module {name}"));
    let files = deck_of(&source);
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    review(&built, &files, Some(&fonts))
        .iter()
        .any(|d| d.code == code)
}

/// Whether the example or pattern `name` reports `contrast-low`.
fn reports_contrast_low(name: &str) -> bool {
    reports(name, Code::ContrastLow)
}

/// The names among `names` whose example or pattern does not report `contrast-low`.
fn stale(names: &[&str]) -> Vec<String> {
    names
        .iter()
        .filter(|name| !reports_contrast_low(name))
        .map(|name| name.to_string())
        .collect()
}

#[test]
fn every_listed_library_contrast_still_stands() {
    let stale = stale(LIBRARY_CONTRAST);
    assert!(
        stale.is_empty(),
        "{stale:?} no longer report contrast-low: take them off the list"
    );
}

#[test]
fn every_listed_untitled_pattern_still_has_no_title() {
    let stale: Vec<&str> = UNTITLED_PATTERNS
        .iter()
        .copied()
        .filter(|name| !reports(name, Code::SlideTitleMissing))
        .collect();
    assert!(
        stale.is_empty(),
        "{stale:?} report no slide-title-missing: take them off the list"
    );
}

#[test]
fn the_diagram_examples_and_the_hub_pattern_report_no_contrast_low() {
    let reporting: Vec<&str> = ["Quadrant", "HubSpoke", "Venn", "HubFactors"]
        .into_iter()
        .filter(|name| reports_contrast_low(name))
        .collect();
    assert!(
        reporting.is_empty(),
        "{reporting:?} report contrast-low against the shared theme"
    );
}

#[test]
fn a_listed_case_that_stops_reporting_is_stale() {
    // The examples of Quadrant and of the pattern HubFactors report no contrast-low, so
    // listing them is what the guard refuses.
    assert_eq!(
        stale(&["Quadrant", "HubFactors"]),
        ["Quadrant", "HubFactors"]
    );
}

/// Every node of `node`'s tree that calls `component`.
fn calls<'n>(node: &'n Node, component: &str, out: &mut Vec<&'n Node>) {
    if node.component == component {
        out.push(node);
    }
    for child in &node.children {
        if let Child::Node(n) = child {
            calls(n, component, out);
        }
    }
}

#[test]
fn every_library_component_expands_its_example_call_to_what_its_record_names() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let examples = modules("examples");
    let mut checked = 0;
    for meta in registry.metas() {
        let Some(target) = meta.expands_to else {
            continue;
        };
        if !registry.is_library(&meta.name) {
            continue;
        }
        let (_, source) = examples
            .iter()
            .find(|(n, _)| *n == meta.name)
            .unwrap_or_else(|| panic!("{} has no example", meta.name));
        let evaluated = evaluate(&deck_of(source), ENTRY).unwrap_or_else(|e| panic!("{e}"));
        // A component that reads the deck structure expands in the example deck's.
        let structure = DeckStructure::of(&registry, &evaluated.root);
        let mut found = Vec::new();
        calls(&evaluated.root, &meta.name, &mut found);
        assert!(
            !found.is_empty(),
            "{}: its example never calls it",
            meta.name
        );
        for call in found {
            let (out, _) = registry
                .expand_with(call, &structure, None)
                .unwrap_or_else(|f| panic!("{}: {f:?}", meta.name));
            assert_eq!(out.component, target, "{} expands to", meta.name);
            checked += 1;
        }
    }
    assert!(checked > 0);
}
