//! Sample builds and design previews (`docs/design/component-model.md`, conformance checks
//! and live editing path): every design of the library builds as a sample through the
//! authoring build; a build error fails the design with its own code; a preview draws one
//! design from the deck's master alone, is kept until what it was drawn from changes, and
//! draws the call an insert or a swap writes.

use crate::common;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use typeslides_lang::SLIDES_LANG;

use common::app_fonts;
use typecore_author::offset;
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_model::assets::{AssetError, DocumentFiles, FileBytes};
use typecore_ooxml::write_fragment;
use typecore_registry::{Code, Node, Prop};
use typeslides_doc::{DeckModel, ENTRY, evaluate, read_folder};
use typeslides_doc::{SourceEdit, build};
use typeslides_lang::{
    DesignPreview, PreviewCache, PreviewRequest, PreviewSource, PreviewWork, SampleDeck,
    build_samples, design_diagnostics, design_facets, design_preview, new_call, preview_frame,
};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::Registry;
use typeslides_registry::contract::{
    DeckComponents, Direction, Level, SampleRoles, SampleSpec, SampleValues,
};
use typeslides_registry::variants::slide_size;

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
pub fn slide_xml(built: &Built, index: usize) -> String {
    let deck_model = DeckModel::of(built);
    write_fragment(&deck_model.deck.slides[index].slide, "p:sld")
}

/// One design of `component` drawn for each of `designs`, or for all of the component's where
/// it names none.
fn steps(
    files: &dyn DocumentFiles,
    tree: &Node,
    source: &PreviewSource,
    component: &str,
    designs: &[&str],
    settings: &BTreeMap<String, Prop>,
    cache: &mut PreviewCache<String>,
) -> Vec<DesignPreview<String>> {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let designs = match designs {
        [] => registry.designs(component).iter().map(|d| d.id).collect(),
        named => named.to_vec(),
    };
    let fonts = app_fonts();
    designs
        .into_iter()
        .map(|design| {
            design_preview(
                &registry,
                &SampleDeck {
                    files,
                    tree,
                    fonts: Some(&fonts),
                },
                &PreviewRequest {
                    source,
                    component,
                    design,
                    settings,
                    layout: None,
                },
                cache,
                &mut |built| slide_xml(built, 0),
            )
            .expect("the preview draws")
        })
        .collect()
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
        roles: SampleRoles::Required,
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

/// `xml` without its attributes `name`.
pub fn without(xml: &str, name: &str) -> String {
    let attribute = format!(" {name}=\"");
    let mut out = String::new();
    let mut rest = xml;
    while let Some(at) = rest.find(&attribute) {
        out.push_str(&rest[..at]);
        let after = &rest[at + attribute.len()..];
        rest = &after[after.find('"').map_or(0, |q| q + 1)..];
    }
    out.push_str(rest);
    out
}

/// The shapes of a slide's XML, without their ids, in order.
pub fn shapes(xml: &str) -> Vec<String> {
    let doc = roxmltree::Document::parse(xml).expect("the slide parses");
    doc.descendants()
        .filter(|n| matches!(n.tag_name().name(), "sp" | "graphicFrame" | "pic" | "cxnSp"))
        .map(|n| without(&xml[n.range()], "id"))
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
        frame: None,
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
fn a_setting_of_no_value_is_drawn_as_the_call_without_it() {
    let files = with_tile();
    let mut without = files.clone();
    let text = String::from_utf8(files[SUMMARY].clone()).expect("UTF-8");
    let bare = text.replacen(" upColor=\"#1B5E20\"", "", 1);
    assert_ne!(bare, text);
    without.insert(SUMMARY.into(), bare.into_bytes());
    let drawn = |files: &Files, settings: &BTreeMap<String, Prop>| {
        let tree = tree(files);
        let source = PreviewSource::Element {
            element: path_of(&tree, "kpi").expect("the call"),
            frame: None,
        };
        let mut cache = PreviewCache::new();
        let made = steps(
            files,
            &tree,
            &source,
            "KpiTile",
            &["basic"],
            settings,
            &mut cache,
        );
        shapes(&made[0].drawn)
    };
    let none = BTreeMap::new();
    let taken_out = BTreeMap::from([("upColor".to_string(), Prop::Null)]);
    assert_eq!(drawn(&files, &taken_out), drawn(&without, &none));
    assert_ne!(drawn(&files, &none), drawn(&without, &none));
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
    let element = PreviewSource::Element {
        element: path,
        frame: None,
    };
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

/// What a gallery's tile and an insert hold: the required roles, an example's values.
fn example() -> SampleSpec {
    SampleSpec {
        roles: SampleRoles::Required,
        values: SampleValues::Example,
        ..SampleSpec::default()
    }
}

/// A deck's files that say which of them are read.
struct Told<'f> {
    files: &'f Files,
    read: RefCell<BTreeSet<String>>,
}

impl DocumentFiles for Told<'_> {
    fn paths(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        self.files.paths()
    }

    fn contains(&self, path: &str) -> bool {
        self.files.contains(path)
    }

    fn read(&self, path: &str) -> Result<FileBytes<'_>, AssetError> {
        self.read.borrow_mut().insert(path.to_string());
        self.files.read(path)
    }
}

#[test]
fn the_tiles_of_a_gallery_set_one_stage_build_one_call_each_and_read_no_slide() {
    let files = quarterly();
    let tree = tree(&files);
    let told = Told {
        files: &files,
        read: RefCell::default(),
    };
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let source = PreviewSource::Sample(example());
    let none = BTreeMap::new();
    let mut cache = PreviewCache::new();
    let tiles: Vec<(&str, &str)> = registry
        .contracts()
        .filter(|c| c.level == Level::Block)
        .map(|c| (c.id, c.default_design))
        .collect();
    assert!(tiles.len() >= 20, "{tiles:?}");
    for _ in 0..2 {
        for (component, design) in &tiles {
            steps(
                &told,
                &tree,
                &source,
                component,
                &[*design],
                &none,
                &mut cache,
            );
        }
    }
    assert_eq!(
        cache.work(),
        PreviewWork {
            stages: 1,
            built: tiles.len(),
        }
    );
    let read = told.read.into_inner();
    assert!(
        read.iter().all(|path| !path.starts_with("slides/")),
        "{read:?}"
    );
}

#[test]
fn a_block_stands_in_the_corner_of_the_stage_at_the_size_an_insert_gives_it() {
    let files = quarterly();
    let tree = tree(&files);
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let fonts = app_fonts();
    let deck = SampleDeck {
        files: &files,
        tree: &tree,
        fonts: Some(&fonts),
    };
    let slide = slide_size(&tree).expect("the deck states its size");
    let source = PreviewSource::Sample(example());
    let mut cache = PreviewCache::new();
    let mut wrong = Vec::new();
    for contract in registry.contracts().filter(|c| c.level == Level::Block) {
        let preview = design_preview(
            &registry,
            &deck,
            &PreviewRequest {
                source: &source,
                component: contract.id,
                design: contract.default_design,
                settings: &BTreeMap::new(),
                layout: None,
            },
            &mut cache,
            &mut preview_frame,
        )
        .expect("the preview draws");
        let Some(frame) = preview.drawn else {
            wrong.push(format!("{} draws no block", contract.id));
            continue;
        };
        let margin = 720_000;
        let inside = frame.x == margin
            && frame.y == margin
            && frame.cx > 0
            && frame.cy > 0
            && frame.x + frame.cx <= slide.0 as i64 - margin
            && frame.y + frame.cy <= slide.1 as i64 - margin;
        if !inside {
            wrong.push(format!("{}: {frame:?} on {slide:?}", contract.id));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

const PICTURE_CARD: &str = r#"{
  "id": "PictureCard",
  "version": 1,
  "level": "block",
  "summary": "A picture over its name.",
  "gallery": "picture",
  "keywords": [],
  "roles": [
    { "name": "picture", "kind": "picture", "required": true },
    { "name": "caption", "kind": "text", "required": true }
  ],
  "insert": { "width": "6cm", "height": "8cm" },
  "defaultDesign": "basic"
}
"#;

const PICTURE_CARD_BASIC: &str = r#"{ "component": "PictureCard", "id": "basic", "version": 1, "form": { "tree": "basic.tsx" }, "requiresContract": 1 }
"#;

const PICTURE_CARD_MODULE: &str = r#"import { Box, P, Picture, R, Shape } from "@typeslides/components";
import { FILL } from "../../shades";

export default function Basic({ picture, caption }) {
  return (
    <Box display="flex" flexDirection="column" width="100%" height="100%">
      <Picture src={picture} width="4cm" height="4cm" />
      <Shape geometry="rect" fill={FILL} height="1cm"><P><R>{caption}</R></P></Shape>
    </Box>
  );
}
"#;

/// A design of the deck's own for the library's tile: the library's with its value smaller.
const SMALL_TILE: &str = r#"{ "component": "KpiTile", "id": "small", "version": 1, "label": "작게", "form": { "values": { "base": "basic", "values": { "valueSize": "20pt" } } }, "requiresContract": 1 }
"#;

/// The quarterly deck with a component and a design of its own.
fn with_own() -> Files {
    let mut files = quarterly();
    for (path, text) in [
        (
            "components/index.ts",
            "export const PictureCard = \"PictureCard\";\n",
        ),
        (
            "components/shades.ts",
            "export const FILL = { scheme: \"bg2\" };\n",
        ),
        ("components/PictureCard/component.json", PICTURE_CARD),
        (
            "components/PictureCard/designs/basic.json",
            PICTURE_CARD_BASIC,
        ),
        (
            "components/PictureCard/designs/basic.tsx",
            PICTURE_CARD_MODULE,
        ),
        ("components/KpiTile/designs/small.json", SMALL_TILE),
    ] {
        files.insert(path.into(), text.as_bytes().to_vec());
    }
    files
}

fn replaced(files: &Files, path: &str, from: &str, to: &str) -> Files {
    let mut out = files.clone();
    let text = String::from_utf8(out[path].clone()).expect("UTF-8");
    assert!(text.contains(from), "{path} holds {from:?}");
    out.insert(path.into(), text.replacen(from, to, 1).into_bytes());
    out
}

#[test]
fn a_component_and_a_design_of_the_deck_draw_until_a_file_their_drawing_reads_changes() {
    let files = with_own();
    let deck = tree(&files);
    let source = PreviewSource::Sample(example());
    let none = BTreeMap::new();
    let mut cache = PreviewCache::new();
    let mut tile = |files: &Files, component: &str, design: &str| {
        steps(
            files,
            &deck,
            &source,
            component,
            &[design],
            &none,
            &mut cache,
        )
        .remove(0)
    };
    let card = tile(&files, "PictureCard", "basic");
    assert_eq!((card.cached, card.version), (false, None));
    assert_eq!(shapes(&card.drawn).len(), 2, "{}", card.drawn);
    // The deck's values design draws the library's with its values.
    let small = tile(&files, "KpiTile", "small");
    let basic = tile(&files, "KpiTile", "basic");
    assert_eq!((small.version, basic.version), (None, Some(1)));
    assert_ne!(small.drawn, basic.drawn);
    assert!(small.drawn.contains("sz=\"2000\""), "{}", small.drawn);
    // A slide is no file of the drawing; the module the design imports, its own module and the
    // picture it shows are.
    let slide = replaced(&files, "slides/cover.tsx", "분기", "반기");
    assert!(tile(&slide, "PictureCard", "basic").cached);
    let shade = replaced(&files, "components/shades.ts", "bg2", "accent1");
    let shaded = tile(&shade, "PictureCard", "basic");
    assert!(!shaded.cached);
    assert_ne!(shaded.drawn, card.drawn);
    let module = "components/PictureCard/designs/basic.tsx";
    assert!(
        !tile(
            &replaced(&files, module, "4cm", "3cm"),
            "PictureCard",
            "basic"
        )
        .cached
    );
    let mut pictured = files.clone();
    pictured.insert("img/logo.png".into(), files["media/photo.png"].clone());
    assert!(!tile(&pictured, "PictureCard", "basic").cached);
    assert!(tile(&pictured, "PictureCard", "basic").cached);
    assert!(tile(&pictured, "KpiTile", "small").cached);
}

#[test]
fn a_design_of_the_deck_is_told_apart_by_what_it_draws_as_the_librarys_are() {
    let files = with_own();
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let components = DeckComponents::of_files(&registry, &files);
    let facets = |component: &str, design: &str| {
        design_facets(&registry, &components, &files, component, design).expect("the facets")
    };
    // A component of the deck, drawn by its own module: a column of a picture and its name.
    let card = facets("PictureCard", "basic");
    assert_eq!(card.direction, Direction::Vertical);
    assert_eq!(card.pictures, ["picture"]);
    // A design that states values of the library's draws what that design draws.
    let small = facets("KpiTile", "small");
    assert_eq!(small, facets("KpiTile", "basic"));
    assert!(!small.renders.is_empty(), "{small:?}");
    assert!(design_facets(&registry, &components, &files, "KpiTile", "none").is_err());
}

#[test]
fn a_new_call_pins_a_newest_version_only_where_no_call_of_the_deck_would_change() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let newest = registry
        .contract("LineChart")
        .expect("the contract")
        .version;
    assert!(newest > 1);
    let pins = |files: &Files, component: &str| {
        let tree = tree(files);
        let deck = SampleDeck {
            files,
            tree: &tree,
            fonts: None,
        };
        let design = registry
            .contract(component)
            .expect("the contract")
            .default_design;
        new_call(
            &registry,
            &deck,
            component,
            design,
            &example(),
            &BTreeMap::new(),
        )
        .expect("a call")
        .pins
        .into_iter()
        .map(|p| (p.key, p.version))
        .collect::<Vec<_>>()
    };
    let config = ".typeslides/config.json";
    let mut plain = quarterly();
    plain.remove(config);
    // The version an unpinned call builds at needs no pin.
    assert_eq!(pins(&plain, "KpiTile"), []);
    assert_eq!(
        pins(&plain, "LineChart"),
        [("LineChart".to_string(), newest)]
    );
    let mut pinned = plain.clone();
    pinned.insert(
        config.into(),
        br#"{ "library": { "LineChart": 1 } }"#.to_vec(),
    );
    assert_eq!(pins(&pinned, "LineChart"), []);
    // A call of the deck builds at version 1 and would move with the pin.
    let called = replaced(
        &replaced(
            &plain,
            SUMMARY,
            "import { BulletList,",
            "import { LineChart, BulletList,",
        ),
        SUMMARY,
        "      <DateTime key=\"date\" />",
        "      <LineChart key=\"lines\" design=\"basic\" frame={{ x: \"2cm\", y: \"13cm\", width: \"6cm\", height: \"4cm\" }} categories={[\"1\"]} series={[{ name: \"a\", values: [1] }]} />\n      <DateTime key=\"date\" />",
    );
    assert_eq!(pins(&called, "LineChart"), []);
}
