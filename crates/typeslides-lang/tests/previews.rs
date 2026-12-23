//! Sample builds and design previews (`docs/design/component-model.md`, conformance checks
//! and live editing path): every design of the library builds as a sample through the
//! authoring build; a build error fails the design with its own code; a preview draws the
//! designs of a call from the deck's masters alone and is kept until a master changes.

use crate::common;

use std::collections::BTreeMap;
use std::path::Path;
use typeslides_lang::SLIDES_LANG;

use common::app_fonts;
use typecore_author::offset;
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_ooxml::write_fragment;
use typecore_registry::{Code, Node, Prop};
use typeslides_doc::{DeckModel, ENTRY, evaluate, read_folder};
use typeslides_doc::{SourceEdit, build};
use typeslides_lang::{
    PreviewCache, PreviewRequest, PreviewSource, SampleDeck, build_samples, design_diagnostics,
    design_previews,
};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::Registry;
use typeslides_registry::contract::SampleSpec;

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

fn tree(files: &Files) -> Node {
    evaluate(files, ENTRY).expect("the deck evaluates").root
}

#[test]
fn every_design_of_the_library_builds_as_a_sample_on_the_deck_masters() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let files = quarterly();
    let tree = tree(&files);
    let fonts = app_fonts();
    let mut built = 0;
    let mut broken = Vec::new();
    for contract in registry.contracts() {
        let results = build_samples(
            &registry,
            &SampleDeck {
                files: &files,
                tree: &tree,
                fonts: Some(&fonts),
            },
            contract.id,
            &[],
            &SampleSpec::default(),
            &BTreeMap::new(),
        )
        .expect("the samples build");
        for r in results {
            built += 1;
            if !r.failures.is_empty() {
                broken.push((r.component.clone(), r.design.clone(), r.failures));
            }
        }
    }
    assert!(built >= 25, "{built} designs built");
    assert!(broken.is_empty(), "{broken:#?}");
}

/// The XML of the slide at `index`, which is what a drawing of it is made from.
fn slide_xml(built: &Built, index: usize) -> String {
    let deck_model = DeckModel::of(built);
    write_fragment(&deck_model.deck.slides[index].slide, "p:sld")
}

fn steps(
    files: &Files,
    tree: &Node,
    source: &PreviewSource,
    component: &str,
    designs: &[&str],
    settings: &BTreeMap<String, Prop>,
    cache: &mut PreviewCache<String>,
) -> Vec<typeslides_lang::DesignPreview<String>> {
    let fonts = app_fonts();
    design_previews(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &SampleDeck {
            files,
            tree,
            fonts: Some(&fonts),
        },
        &PreviewRequest {
            source,
            component,
            designs,
            settings,
        },
        cache,
        &mut slide_xml,
    )
    .expect("the previews draw")
}

#[test]
fn a_build_error_fails_the_design_with_the_errors_own_code() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let files = quarterly();
    let tree = tree(&files);
    let fonts = app_fonts();
    let settings = BTreeMap::from([("width".to_string(), Prop::String("wide".into()))]);
    let results = build_samples(
        &registry,
        &SampleDeck {
            files: &files,
            tree: &tree,
            fonts: Some(&fonts),
        },
        "KpiTile",
        &["basic"],
        &SampleSpec::default(),
        &settings,
    )
    .expect("the sample builds");
    let codes: Vec<Option<Code>> = results[0].failures.iter().map(|f| f.code).collect();
    assert!(!codes.is_empty(), "{results:#?}");
    assert!(codes.iter().all(|c| c.is_some()), "{results:#?}");
    // The same call without the bad setting builds.
    let ok = build_samples(
        &registry,
        &SampleDeck {
            files: &files,
            tree: &tree,
            fonts: Some(&fonts),
        },
        "KpiTile",
        &["basic"],
        &SampleSpec::default(),
        &BTreeMap::new(),
    )
    .expect("the sample builds");
    assert!(ok[0].failures.is_empty(), "{ok:#?}");
}

#[test]
fn the_samples_of_a_contract_draw_apart_and_come_from_the_cache_the_second_time() {
    let files = quarterly();
    let tree = tree(&files);
    let mut cache = PreviewCache::new();
    let source = PreviewSource::Sample(SampleSpec::default());
    let none = BTreeMap::new();
    let first = steps(&files, &tree, &source, "KpiTile", &[], &none, &mut cache);
    assert_eq!(
        first.iter().map(|p| p.design.as_str()).collect::<Vec<_>>(),
        ["basic", "headline"]
    );
    assert!(first.iter().all(|p| !p.cached));
    assert_ne!(first[0].drawn, first[1].drawn);
    let second = steps(&files, &tree, &source, "KpiTile", &[], &none, &mut cache);
    assert!(second.iter().all(|p| p.cached));
    assert_eq!(
        first.iter().map(|p| &p.drawn).collect::<Vec<_>>(),
        second.iter().map(|p| &p.drawn).collect::<Vec<_>>()
    );
    // A setting, a role left out and a count of items each draw again.
    let wider = BTreeMap::from([("valueSize".to_string(), Prop::String("30pt".into()))]);
    let changed = steps(
        &files,
        &tree,
        &source,
        "KpiTile",
        &["basic"],
        &wider,
        &mut cache,
    );
    assert!(!changed[0].cached);
    assert_ne!(changed[0].drawn, first[0].drawn);
    let required = PreviewSource::Sample(SampleSpec {
        roles: typeslides_registry::contract::SampleRoles::Required,
        ..SampleSpec::default()
    });
    let fewer = steps(
        &files,
        &tree,
        &required,
        "KpiTile",
        &["basic"],
        &none,
        &mut cache,
    );
    assert!(!fewer[0].cached);
    assert_ne!(fewer[0].drawn, first[0].drawn);
    let three = PreviewSource::Sample(SampleSpec {
        items: Some(3),
        ..SampleSpec::default()
    });
    let items = |source: &PreviewSource, cache: &mut PreviewCache<String>| {
        steps(&files, &tree, source, "ProcessSteps", &[], &none, cache)
    };
    let four = items(&PreviewSource::Sample(SampleSpec::default()), &mut cache);
    let fewer_items = items(&three, &mut cache);
    assert_ne!(four[0].drawn, fewer_items[0].drawn);
}

#[test]
fn a_change_of_a_master_throws_the_cache_away_and_a_change_of_a_slide_does_not() {
    let files = quarterly();
    let mut cache = PreviewCache::new();
    let source = PreviewSource::Sample(SampleSpec::default());
    let none = BTreeMap::new();
    let tree = tree(&files);
    steps(
        &files,
        &tree,
        &source,
        "KpiTile",
        &["basic"],
        &none,
        &mut cache,
    );
    assert_eq!(cache.len(), 1);
    // Another text on a slide: the masters are what they were.
    let mut edited = files.clone();
    let cover = String::from_utf8(edited["slides/cover.tsx"].clone()).expect("UTF-8");
    edited.insert(
        "slides/cover.tsx".into(),
        cover.replacen("분기", "반기", 1).into_bytes(),
    );
    assert_ne!(edited["slides/cover.tsx"], files["slides/cover.tsx"]);
    let after_slide = steps(
        &edited,
        &tree_of(&edited),
        &source,
        "KpiTile",
        &["basic"],
        &none,
        &mut cache,
    );
    assert!(after_slide[0].cached);
    // The master's theme changes: the drawing is made again.
    let mut themed = files.clone();
    let theme = String::from_utf8(themed["theme.ts"].clone()).expect("UTF-8");
    themed.insert(
        "theme.ts".into(),
        theme.replacen("1F4E79", "1F4E7A", 1).into_bytes(),
    );
    let after_theme = steps(
        &themed,
        &tree_of(&themed),
        &source,
        "KpiTile",
        &["basic"],
        &none,
        &mut cache,
    );
    assert!(!after_theme[0].cached);
    // What was drawn on the old masters is gone, not kept beside the new drawing.
    assert_eq!(cache.len(), 1);
}

fn tree_of(files: &Files) -> Node {
    tree(files)
}

const SUMMARY: &str = "slides/summary.tsx";

/// The quarterly deck with a figure tile in its `basic` design on the summary slide.
fn with_tile() -> Files {
    let mut files = quarterly();
    let text = String::from_utf8(files[SUMMARY].clone()).expect("UTF-8");
    let text = text
        .replacen(
            "import { BulletList,",
            "import { BulletList, KpiTile,",
            1,
        )
        .replacen(
            "      <DateTime key=\"date\" />",
            "      <KpiTile key=\"kpi\" design=\"basic\" position=\"absolute\" inset=\"13cm auto auto 2cm\" width=\"6cm\" label=\"매출\" value=\"412억\" delta=\"+18%\" upColor=\"#1B5E20\" />\n      <DateTime key=\"date\" />",
            1,
        );
    files.insert(SUMMARY.into(), text.into_bytes());
    files
}

fn path_of(node: &Node, key: &str) -> Option<String> {
    if node.key.as_deref() == Some(key) {
        return Some(node.path.to_string());
    }
    node.children.iter().find_map(|c| match c {
        typecore_registry::Child::Node(n) => path_of(n, key),
        typecore_registry::Child::Text(_) => None,
    })
}

/// The shapes of a slide's XML, without their ids, in order.
fn shapes(xml: &str) -> Vec<String> {
    let doc = roxmltree::Document::parse(xml).expect("the slide parses");
    doc.descendants()
        .filter(|n| matches!(n.tag_name().name(), "sp" | "graphicFrame" | "pic" | "cxnSp"))
        .map(|n| {
            let text = &xml[n.range()];
            let mut out = String::new();
            let mut rest = text;
            while let Some(at) = rest.find(" id=\"") {
                out.push_str(&rest[..at]);
                let after = &rest[at + 5..];
                rest = &after[after.find('"').map_or(0, |q| q + 1)..];
            }
            out.push_str(rest);
            out
        })
        .collect()
}

/// What `after` holds that `before` does not, as multisets of shapes.
fn added(before: &[String], after: &[String]) -> Vec<String> {
    let mut left: Vec<&String> = before.iter().collect();
    let mut out = Vec::new();
    for shape in after {
        match left.iter().position(|b| *b == shape) {
            Some(i) => {
                left.swap_remove(i);
            }
            None => out.push(shape.clone()),
        }
    }
    out
}

#[test]
fn a_preview_of_a_call_draws_the_call_as_the_deck_does_after_the_swap() {
    let files = with_tile();
    let tree = tree(&files);
    let path = path_of(&tree, "kpi").expect("the call");
    let mut cache = PreviewCache::new();
    let source = PreviewSource::Element {
        element: path.clone(),
    };
    let none = BTreeMap::new();
    let previews = steps(
        &files,
        &tree,
        &source,
        "KpiTile",
        &["basic", "headline"],
        &none,
        &mut cache,
    );
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let fonts = app_fonts();
    let bare = build(&quarterly(), ENTRY, Some(&fonts)).expect("builds");
    // The summary slide is the deck's last.
    let at = |built: &Built| DeckModel::of(built).deck.slides.len().checked_sub(1);
    let without = shapes(&slide_xml(&bare, at(&bare).expect("the summary slide")));
    for preview in &previews {
        let swap = typeslides_lang::swap_design_edits(
            &registry,
            None,
            &files,
            &tree,
            &path,
            &preview.design,
        )
        .expect("the swap");
        let edits = typecore_lang::ast::lower(&SLIDES_LANG, &files, Some(&tree), &swap.edits)
            .expect("lowers");
        let mut swapped = files.clone();
        let mut by_file: Vec<&SourceEdit> = edits.iter().collect();
        by_file.sort_by_key(|e| (e.file.clone(), e.line, e.column));
        for e in by_file.into_iter().rev() {
            let text = String::from_utf8(swapped[&e.file].clone()).expect("UTF-8");
            let at = |l, c| offset(&text, l, c).expect("in the text");
            let (start, end) = (at(e.line, e.column), at(e.end_line, e.end_column));
            let mut text = text.clone();
            text.replace_range(start..end, &e.text);
            swapped.insert(e.file.clone(), text.into_bytes());
        }
        let built = build(&swapped, ENTRY, Some(&fonts)).expect("builds");
        let index = at(&built).expect("the summary slide");
        // The tile's shapes are the slide's with it and without it.
        let with = shapes(&slide_xml(&built, index));
        let real = added(&without, &with);
        let shown = shapes(&preview.drawn);
        assert!(
            !real.is_empty(),
            "no shape of the tile in {}",
            preview.design
        );
        assert_eq!(shown, real, "design {}", preview.design);
    }
    assert_ne!(previews[0].drawn, previews[1].drawn);
}

#[test]
fn letting_go_of_the_selection_drops_its_drawings_and_keeps_the_samples() {
    let files = with_tile();
    let tree = tree(&files);
    let path = path_of(&tree, "kpi").expect("the call");
    let mut cache = PreviewCache::new();
    let none = BTreeMap::new();
    let sample = PreviewSource::Sample(SampleSpec::default());
    steps(
        &files,
        &tree,
        &sample,
        "KpiTile",
        &["basic"],
        &none,
        &mut cache,
    );
    let element = PreviewSource::Element { element: path };
    steps(&files, &tree, &element, "KpiTile", &[], &none, &mut cache);
    assert_eq!(cache.len(), 3);
    cache.release_selection();
    assert_eq!(cache.len(), 1);
    let again = steps(
        &files,
        &tree,
        &sample,
        "KpiTile",
        &["basic"],
        &none,
        &mut cache,
    );
    assert!(again[0].cached);
}

#[test]
fn a_design_that_conforms_gives_no_diagnostic_and_one_that_does_not_gives_its_check() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let files = quarterly();
    let tree = tree(&files);
    let fonts = app_fonts();
    let deck = SampleDeck {
        files: &files,
        tree: &tree,
        fonts: Some(&fonts),
    };
    for contract in registry.contracts() {
        for design in registry.designs(contract.id) {
            let found =
                design_diagnostics(&registry, &deck, contract.id, design).expect("the checks run");
            assert!(
                found.is_empty(),
                "{} {}: {found:#?}",
                contract.id,
                design.id
            );
        }
    }
    // The tile's basic design says it draws no optional role, while it draws the change.
    let basic = registry.design("KpiTile", "basic").expect("a design");
    let broken: &'static typeslides_registry::contract::DesignMeta =
        Box::leak(Box::new(typeslides_registry::contract::DesignMeta {
            renders: &[],
            ..*basic
        }));
    let found = design_diagnostics(&registry, &deck, "KpiTile", broken).expect("the checks run");
    assert!(
        found.iter().any(|d| d.code == Code::LibraryInvalid
            && d.actual.as_deref() == Some("design-renders-mismatch")),
        "{found:#?}"
    );
}
