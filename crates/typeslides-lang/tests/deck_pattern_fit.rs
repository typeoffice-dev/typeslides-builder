//! The slide patterns a deck declares in its own `components/` folder, and the designs of a
//! kit's copy, beside the library's (`docs/design/component-model.md`, slide patterns and
//! 「실시간 편집 경로」): they are found, placed, measured, filled and swapped as a library pattern
//! is, their roles are paired with placeholders from the design tree, and an edit re-reads only
//! the pattern whose files it changes.

use crate::common;

use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use typeslides_lang::SLIDES_LANG;

use common::app_fonts;
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_lang::ast::{AstEdit, lower};
use typecore_registry::{Child, Node};
use typeslides_doc::ENTRY;
use typeslides_lang::{
    DeckContext, FillRequest, PatternHit, PatternOrigin, Placement, UnitChoice, UnitKind, UnitTo,
    built, describe_deck, pairings_read, pattern_candidates, pattern_fill, pattern_fit_in,
    pattern_layout, pattern_layout_in, patterns_by_name, run, search_patterns, search_patterns_in,
    slide_content_units, swap_pattern_edits,
};
use typeslides_registry::Registry;
use typeslides_registry::contract::{RecordCache, SampleSpec};

/// The pairings and records read are counted for the whole process, and the drawings are kept
/// by content for it: the tests of this file run one at a time, so the counts one test reads
/// are its own.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

const ENTRY_TEXT: &str = r#"import { Presentation } from "@typeslides/components";
import { ExampleMaster } from "./masters/master";
import Cover from "./slides/cover";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Cover />
  </Presentation>
);
"#;

const DUEL: &str = r#"{
  "id": "Duel",
  "version": 1,
  "level": "slide",
  "summary": "Two sides set against each other.",
  "gallery": "text",
  "intents": ["equal-comparison"],
  "keywords": ["versus", "sides"],
  "roles": [
    { "name": "title", "kind": "text", "required": true, "chars": 60 },
    { "name": "first", "kind": "list", "required": true, "min": 1, "max": 4,
      "items": [{ "name": "", "kind": "text", "required": true, "chars": 30 }] },
    { "name": "second", "kind": "list", "required": true, "min": 1, "max": 6,
      "items": [{ "name": "", "kind": "text", "required": true, "chars": 30 }] }
  ],
  "placeholders": { "fills": ["title", "body", "body"] },
  "defaultDesign": "sides",
  "mappings": [{ "target": "Spotlight", "pairs": [["title", "title"], ["first", "points"]] }]
}
"#;

const DUEL_SIDES: &str = r#"{ "component": "Duel", "id": "sides", "version": 1, "form": { "tree": "sides.tsx" }, "requiresContract": 1, "layoutType": "twoObj" }
"#;

/// The design puts each role in the body the helper module names, so no role name says which.
const DUEL_MODULE: &str = r#"import { Placeholder, Title } from "@typeslides/components";
import { first as firstBody, second as secondBody } from "../../../lib/bodies";

export default function Sides({ title, first, second }) {
  return (
    <>
      <Title>{title}</Title>
      <Placeholder type="body" idx={secondBody} items={second} />
      <Placeholder type="body" idx={firstBody} items={first} />
    </>
  );
}
"#;

const BODIES: &str = "export const first = 2;\nexport const second = 1;\n";
const BODIES_SWAPPED: &str = "export const first = 1;\nexport const second = 2;\n";

const SPOTLIGHT: &str = r#"{
  "id": "Spotlight",
  "version": 1,
  "level": "slide",
  "summary": "One point in the light.",
  "gallery": "text",
  "intents": ["focal-claim"],
  "keywords": ["highlight"],
  "roles": [
    { "name": "title", "kind": "text", "required": true, "chars": 60 },
    { "name": "points", "kind": "list", "required": true, "min": 1, "max": 5,
      "items": [{ "name": "", "kind": "text", "required": true, "chars": 40 }] }
  ],
  "placeholders": { "fills": ["title", "body"] },
  "defaultDesign": "plain"
}
"#;

const SPOTLIGHT_PLAIN: &str = r#"{ "component": "Spotlight", "id": "plain", "version": 1, "form": { "tree": "plain.tsx" }, "requiresContract": 1, "layoutType": "obj" }
"#;

const SPOTLIGHT_MODULE: &str = r#"import { Placeholder, Title } from "@typeslides/components";

export default function Plain({ title, points }) {
  return (
    <>
      <Title>{title}</Title>
      <Placeholder type="body" idx={1} items={points} />
    </>
  );
}
"#;

fn package() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/components")
}

/// A deck on the shared master with the deck patterns `Duel` and `Spotlight`.
fn deck() -> Files {
    let mut files = Files::new();
    for name in ["master.tsx", "theme.ts"] {
        let bytes = std::fs::read(package().join("catalog/examples/_shared").join(name))
            .expect("the shared master");
        files.insert(format!("masters/{name}"), bytes);
    }
    files.insert(
        "slides/cover.tsx".into(),
        std::fs::read(package().join("catalog/examples/Cover.tsx")).expect("the cover pattern"),
    );
    files.insert(ENTRY.into(), ENTRY_TEXT.as_bytes().to_vec());
    for (path, text) in [
        (
            "components/index.ts",
            "export const Duel = \"Duel\";\nexport const Spotlight = \"Spotlight\";\n",
        ),
        ("components/Duel/component.json", DUEL),
        ("components/Duel/designs/sides.json", DUEL_SIDES),
        ("components/Duel/designs/sides.tsx", DUEL_MODULE),
        ("components/Spotlight/component.json", SPOTLIGHT),
        ("components/Spotlight/designs/plain.json", SPOTLIGHT_PLAIN),
        ("components/Spotlight/designs/plain.tsx", SPOTLIGHT_MODULE),
        ("lib/bodies.ts", BODIES),
    ] {
        files.insert(path.into(), text.as_bytes().to_vec());
    }
    files
}

fn context(files: &Files) -> DeckContext {
    let fonts = app_fonts();
    let (built, tree) = built(run(files, ENTRY, Some(&fonts))).expect("the deck builds");
    describe_deck(&built, &tree, files, Some(&fonts))
}

fn hit<'h>(hits: &'h [PatternHit], id: &str) -> &'h PatternHit {
    hits.iter()
        .find(|h| h.id == id)
        .unwrap_or_else(|| panic!("no pattern {id}"))
}

fn label(hit: &PatternHit, role: &str) -> Option<String> {
    let fit = hit.deck.as_ref().expect("a hit against a deck");
    fit.slots
        .iter()
        .find(|s| s.name == role)
        .unwrap_or_else(|| panic!("no slot {role}"))
        .placeholder
        .clone()
}

fn replaced(files: &Files, path: &str, text: &str) -> Files {
    let mut out = files.clone();
    out.insert(path.into(), text.as_bytes().to_vec());
    out
}

#[test]
fn a_deck_pattern_is_found_beside_the_library_patterns() {
    let _serial = serial();
    let files = deck();
    let context = context(&files);
    let hits = search_patterns_in(&context, &files, "", None, usize::MAX);
    let library = search_patterns("", None, usize::MAX);
    assert_eq!(hits.len(), library.len() + 2);
    let duel = hit(&hits, "Duel");
    assert_eq!(duel.origin, PatternOrigin::Deck);
    assert_eq!(
        (duel.example.as_deref(), duel.schema.as_deref()),
        (None, None)
    );
    assert_eq!(duel.layout, "twoObj");
    assert_eq!(duel.designs, ["sides"]);
    assert_eq!(duel.fills, ["title", "body", "body"]);
    assert_eq!(
        hit(&hits, "TwoOptions").origin,
        PatternOrigin::Library,
        "a library pattern keeps its origin"
    );
    // The words of a deck pattern's contract find it like a library pattern's.
    let found = search_patterns_in(&context, &files, "versus sides", None, 3);
    assert_eq!(found.first().map(|h| h.id.as_str()), Some("Duel"));
    // A pattern search without a deck knows no deck pattern.
    assert!(library.iter().all(|h| h.id != "Duel"));
}

#[test]
fn a_deck_pattern_roles_are_paired_with_placeholders_from_its_design_tree() {
    let _serial = serial();
    let files = deck();
    let context = context(&files);
    let hits = search_patterns_in(&context, &files, "", None, usize::MAX);
    let duel = hit(&hits, "Duel");
    // The design writes `second` in the body of idx 1 and `first` in the body of idx 2, the
    // reverse of the roles' order: the slot labels follow the tree, not the names or the order.
    assert_eq!(label(duel, "title").as_deref(), Some("title"));
    assert_eq!(label(duel, "second").as_deref(), Some("body"));
    assert_eq!(label(duel, "first").as_deref(), Some("body#2"));
    let fit = duel.deck.as_ref().expect("fit");
    assert_eq!(fit.layout.placement, Placement::Placed);
    assert_eq!(fit.layout.layout.as_deref(), Some("twoObj"));
    // A pattern of one body is placed on the layout of its design's type.
    let spotlight = hit(&hits, "Spotlight");
    assert_eq!(label(spotlight, "points").as_deref(), Some("body"));
    assert_eq!(
        spotlight
            .deck
            .as_ref()
            .expect("fit")
            .layout
            .layout
            .as_deref(),
        Some("obj")
    );
    // The deck's pairing is the library's reading of a design: the same tree in the library
    // pairs the same way.
    let two = hit(&hits, "TwoOptions");
    assert_eq!(label(two, "left").as_deref(), Some("body"));
    assert_eq!(label(two, "right").as_deref(), Some("body#2"));
}

#[test]
fn the_layout_of_a_deck_pattern_is_asked_by_its_id() {
    let _serial = serial();
    let files = deck();
    let context = context(&files);
    let duel = pattern_layout_in(&context, &files, "Duel", None).expect("the deck pattern");
    assert_eq!(duel.placement, Placement::Placed);
    assert_eq!(duel.layout.as_deref(), Some("twoObj"));
    assert!(pattern_layout_in(&context, &files, "Duel", Some("no-such-design")).is_err());
    // The library's query knows no deck pattern, and still knows its own.
    assert!(pattern_layout(&context, "Duel", None).is_err());
    assert!(pattern_layout_in(&context, &files, "TwoOptions", None).is_ok());
}

#[test]
fn an_edit_re_reads_only_the_pattern_it_changes() {
    let _serial = serial();
    // The design modules are this test's own, so no other test's drawing of them is kept for its
    // first search.
    let mut files = deck();
    for path in [
        "components/Duel/designs/sides.tsx",
        "components/Spotlight/designs/plain.tsx",
    ] {
        files
            .get_mut(path)
            .expect("the design module")
            .extend_from_slice(b"\n// read by the search of one edit\n");
    }
    let context = context(&files);
    let search = |files: &Files| {
        let before = (pairings_read(), RecordCache::shared().parsed());
        let hits = search_patterns_in(&context, files, "", None, usize::MAX);
        let after = (pairings_read(), RecordCache::shared().parsed());
        (hits, after.0 - before.0, after.1 - before.1)
    };
    // The first search reads every pattern's design once; the next reads none.
    let (_, first, _) = search(&files);
    assert!(first >= 2, "the first search read {first} pairings");
    let (_, again, parsed) = search(&files);
    assert_eq!((again, parsed), (0, 0));

    // A slide edit reads no pairing and no record.
    let slide = String::from_utf8(files["slides/cover.tsx"].clone()).expect("UTF-8");
    let edited = replaced(&files, "slides/cover.tsx", &format!("{slide}\n// edited\n"));
    let (_, pairings, parsed) = search(&edited);
    assert_eq!((pairings, parsed), (0, 0), "a slide edit");

    // A slide that does not parse leaves the pairings as they were: the drawing of a pattern
    // reads no slide.
    let broken = replaced(&files, "slides/cover.tsx", "export default (<Slide");
    let (hits, pairings, _) = search(&broken);
    assert_eq!(pairings, 0, "a slide that does not parse");
    assert_eq!(label(hit(&hits, "Duel"), "second").as_deref(), Some("body"));

    // The module of one pattern: that pattern is read again, the other is not, and the pairing
    // follows the new tree.
    let tree = replaced(
        &files,
        "components/Spotlight/designs/plain.tsx",
        &SPOTLIGHT_MODULE.replace("idx={1}", "idx={2}"),
    );
    let (hits, pairings, parsed) = search(&tree);
    assert_eq!((pairings, parsed), (1, 0), "a design module edit");
    assert_eq!(
        hit(&hits, "Duel").deck.as_ref().map(|f| f.slots.len()),
        Some(3)
    );
    // The identity of the edit undone is the one kept before.
    let (_, back, _) = search(&files);
    assert_eq!(back, 0, "the edit undone");

    // The record of one pattern's design: its record is read again, and so is that pattern.
    let record = replaced(
        &files,
        "components/Duel/designs/sides.json",
        &DUEL_SIDES.replace("\"version\": 1", "\"version\": 1, \"label\": \"Sides\""),
    );
    let (_, pairings, parsed) = search(&record);
    assert_eq!((pairings, parsed), (1, 1), "a design record edit");

    // A module the design imports from outside its folder is one of the files the drawing
    // reads: a change there swaps the pairing.
    let swapped = replaced(&files, "lib/bodies.ts", BODIES_SWAPPED);
    let (hits, pairings, parsed) = search(&swapped);
    assert_eq!((pairings, parsed), (1, 0), "an imported module edit");
    let duel = hit(&hits, "Duel");
    assert_eq!(label(duel, "first").as_deref(), Some("body"));
    assert_eq!(label(duel, "second").as_deref(), Some("body#2"));
}

const APPLIED_ENTRY: &str = r#"import { P, Placeholder, Presentation, Slide, Title } from "@typeslides/components";
import { ExampleMaster } from "./masters/master";
import { Duel } from "./components";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Slide layout="twoObj" key="two">
      <Title>Results</Title>
      <Placeholder key="left" type="body" idx={1}><P>Revenue grew</P><P>Costs fell</P></Placeholder>
      <Placeholder key="right" type="body" idx={2}><P>Say the margin last</P></Placeholder>
    </Slide>
    <Slide layout="twoObj" key="duel">
      <Duel key="d" title="Pick" first={["A", "a1"]} second={["B", "b1"]} />
    </Slide>
  </Presentation>
);
"#;

/// The deck with a slide of loose content and a slide that calls the deck pattern `Duel`.
fn applied_deck() -> Files {
    replaced(&deck(), ENTRY, APPLIED_ENTRY)
}

const KIT_COVER: &str = r#"{ "component": "Cover", "id": "plain", "version": 1, "form": { "tree": "plain.tsx" }, "requiresContract": 1, "renders": ["subtitle"], "layoutType": "title" }
"#;

const KIT_COVER_MODULE: &str = r#"import { CenteredTitle, Subtitle } from "@typeslides/components";

export default function Plain({ title, subtitle }) {
  return (
    <>
      <CenteredTitle>{title}</CenteredTitle>
      {subtitle ? <Subtitle>{subtitle}</Subtitle> : null}
    </>
  );
}
"#;

/// [`applied_deck`] with the design `plain` of the kit `harbor` for the library's `Cover`.
fn kit_deck() -> Files {
    let mut files = applied_deck();
    let kit = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/kits/harbor/kit.json"),
    )
    .expect("the harbor kit's record");
    files.insert("kits/harbor/kit.json".into(), kit);
    files.insert(
        ".typeslides/config.json".into(),
        br#"{ "kits": { "harbor": 1 } }"#.to_vec(),
    );
    files.insert(
        "kits/harbor/patterns/Cover/designs/plain.json".into(),
        KIT_COVER.as_bytes().to_vec(),
    );
    files.insert(
        "kits/harbor/patterns/Cover/designs/plain.tsx".into(),
        KIT_COVER_MODULE.as_bytes().to_vec(),
    );
    files
}

fn path_of(node: &Node, component: &str, key: &str) -> String {
    fn find(node: &Node, component: &str, key: &str) -> Option<String> {
        if node.component == component && node.key.as_deref() == Some(key) {
            return Some(node.path.to_string());
        }
        node.children.iter().find_map(|c| match c {
            Child::Node(n) => find(n, component, key),
            Child::Text(_) => None,
        })
    }
    find(node, component, key).unwrap_or_else(|| panic!("no <{component} key={key:?}>"))
}

struct Deck {
    files: Files,
    built: Built,
    tree: Node,
    context: DeckContext,
}

fn deck_of(files: Files) -> Deck {
    let fonts = app_fonts();
    let (built, tree) = built(run(&files, ENTRY, Some(&fonts))).expect("the deck builds");
    let context = describe_deck(&built, &tree, &files, Some(&fonts));
    Deck {
        files,
        built,
        tree,
        context,
    }
}

fn candidates(deck: &Deck) -> Vec<typeslides_lang::PatternCandidate> {
    let slide = path_of(&deck.tree, "Slide", "two");
    pattern_candidates(
        Registry::shared(),
        &deck.files,
        &deck.built,
        &deck.tree,
        &deck.context,
        &slide,
    )
    .expect("the candidates")
}

#[test]
fn the_candidates_of_a_slide_include_the_deck_patterns_and_the_kit_designs() {
    let _serial = serial();
    let deck = deck_of(kit_deck());
    let found = candidates(&deck);
    let of = |pattern: &str, design: &str| {
        found
            .iter()
            .find(|c| c.pattern == pattern && c.design == design)
            .unwrap_or_else(|| panic!("no candidate {pattern} {design}: {found:#?}"))
    };
    // A deck pattern is placed on the layout of its design's type and takes the slide's units.
    let spotlight = of("Spotlight", "plain");
    assert_eq!(spotlight.layout.as_deref(), Some("obj"));
    assert!(spotlight.moved >= 3, "{spotlight:#?}");
    // The first list of `Duel` takes every item, so its required second list takes none and
    // the pattern is left out, as a library pattern in that case is.
    assert!(found.iter().all(|c| c.pattern != "Duel"), "{found:#?}");
    // Chosen by name it is there after those that take the slide, with what it lacks.
    let named = patterns_by_name(
        Registry::shared(),
        &deck.files,
        &deck.built,
        &deck.tree,
        &deck.context,
        &path_of(&deck.tree, "Slide", "two"),
    )
    .expect("the patterns");
    assert_eq!(named[..found.len()], found[..]);
    let duel = named.iter().find(|c| c.pattern == "Duel");
    let unfilled = &duel.expect("the pattern").unfilled;
    let unfilled: Vec<&str> = unfilled.iter().map(|u| u.role.as_str()).collect();
    assert_eq!(unfilled, ["second"]);
    // A kit's design of a library pattern is a candidate beside the library's own designs.
    assert_eq!(of("Cover", "harbor/plain").layout.as_deref(), Some("title"));
    assert!(
        found
            .iter()
            .any(|c| c.pattern == "Cover" && c.design == "centered")
    );
}

#[test]
fn a_slide_is_filled_into_a_deck_pattern_and_a_kit_design() {
    let _serial = serial();
    let deck = deck_of(kit_deck());
    let slide = path_of(&deck.tree, "Slide", "two");
    let unit = |element: &str, to: UnitTo| UnitChoice {
        element: format!("{slide}/{element}"),
        path: Vec::new(),
        to,
    };
    let role = |r: &str| UnitTo::Role { role: r.into() };
    let request = |pattern: &str, design: Option<&str>, units: Vec<UnitChoice>| FillRequest {
        slide: slide.clone(),
        pattern: pattern.into(),
        design: design.map(str::to_string),
        units,
    };
    let fill = |request: &FillRequest| {
        pattern_fill(
            Registry::shared(),
            &deck.files,
            &deck.built,
            &deck.tree,
            request,
            &SampleSpec::default(),
        )
    };
    let written = |fill: &typeslides_lang::PatternFill| {
        let edits = lower(&SLIDES_LANG, &deck.files, Some(&deck.tree), &fill.edits)
            .expect("the edits lower");
        let files = common::applied(&deck.files, &edits);
        String::from_utf8(files[ENTRY].clone()).expect("UTF-8")
    };
    let spotlight = fill(&request(
        "Spotlight",
        None,
        vec![
            unit("Title[0]", role("title")),
            unit("Placeholder[\"left\"]/P[0]", role("points")),
            unit("Placeholder[\"left\"]/P[1]", role("points")),
        ],
    ))
    .expect("the fill");
    assert_eq!(
        (spotlight.design.as_str(), spotlight.layout.as_str()),
        ("plain", "obj")
    );
    let text = written(&spotlight);
    assert!(
        text.contains("<Spotlight design=\"plain\" title=\"Results\" points={[\"Revenue grew\", \"Costs fell\"]} />"),
        "{text}"
    );
    let err = fill(&request(
        "Spotlight",
        None,
        vec![unit("Title[0]", role("headline"))],
    ))
    .expect_err("no such role");
    assert!(err.to_string().contains("has no role headline"), "{err}");
    let err = fill(&request("Spotlight", Some("no-such"), Vec::new())).expect_err("no design");
    assert!(err.to_string().contains("has no design"), "{err}");
    // A kit's design of a library pattern is written as a call names it.
    let cover = fill(&request(
        "Cover",
        Some("harbor/plain"),
        vec![unit("Title[0]", role("title"))],
    ))
    .expect("the fill");
    assert_eq!(
        (cover.design.as_str(), cover.layout.as_str()),
        ("harbor/plain", "title")
    );
    assert!(
        written(&cover).contains("<Cover design=\"harbor/plain\" title=\"Results\" />"),
        "{}",
        written(&cover)
    );
}

#[test]
fn a_deck_pattern_call_is_swapped_to_another_pattern_by_its_mapping() {
    let _serial = serial();
    let deck = deck_of(applied_deck());
    let element = path_of(&deck.tree, "Duel", "d");
    let swap = swap_pattern_edits(
        Registry::shared(),
        &deck.files,
        &deck.built,
        &deck.tree,
        &element,
        "Spotlight",
        None,
    )
    .expect("the swap");
    assert_eq!(
        (swap.component.as_str(), swap.target.as_str()),
        ("Duel", "Spotlight")
    );
    assert_eq!(
        (swap.from.as_str(), swap.design.as_str()),
        ("sides", "plain")
    );
    // `first` is carried to `points`, `second` is carried nowhere, and the slide follows the
    // layout the new design needs.
    assert_eq!(swap.dropped, ["second"]);
    let has = |want: &dyn Fn(&AstEdit) -> bool| swap.edits.iter().any(want);
    assert!(has(
        &|e| matches!(e, AstEdit::RenameTag { to, .. } if to == "Spotlight")
    ));
    assert!(has(
        &|e| matches!(e, AstEdit::RenameProp { from, to, .. } if from == "first" && to == "points")
    ));
    assert!(has(
        &|e| matches!(e, AstEdit::SetProp { prop, value, .. } if prop == "layout" && value == "\"obj\"")
    ));
    // A pattern whose contract declares no mapping to the target is refused.
    let err = swap_pattern_edits(
        Registry::shared(),
        &deck.files,
        &deck.built,
        &deck.tree,
        &element,
        "Cover",
        None,
    )
    .expect_err("no mapping");
    assert!(err.to_string().contains("mapping"), "{err}");
}

#[test]
fn the_applying_queries_read_no_pairing_a_slide_edit_does_not_leave_warm() {
    let _serial = serial();
    let deck = deck_of(kit_deck());
    let _ = candidates(&deck);
    let reads = || (pairings_read(), RecordCache::shared().parsed());
    // The kit design's pairing is read once, from the files of its copy.
    let before = reads();
    let again = candidates(&deck);
    assert_eq!(reads(), before, "a second query reads nothing");
    assert!(!again.is_empty());
    let fit =
        pattern_fit_in(&deck.context, &deck.files, "Cover", Some("harbor/plain")).expect("the fit");
    assert_eq!(reads(), before, "the fit of a kit design is kept");
    let label = |role: &str| {
        fit.slots
            .iter()
            .find(|s| s.name == role)
            .and_then(|s| s.placeholder.clone())
    };
    assert_eq!(label("title").as_deref(), Some("ctrTitle"));
    assert_eq!(label("subtitle").as_deref(), Some("subTitle"));
    // A slide edit changes the units and reads no pairing and no record.
    let slide = String::from_utf8(deck.files[ENTRY].clone()).expect("UTF-8");
    let edited = deck_of(replaced(
        &deck.files,
        ENTRY,
        &slide.replace("Revenue grew", "Revenue fell"),
    ));
    let before = reads();
    let _ = candidates(&edited);
    assert_eq!(reads(), before, "a slide edit");
    // The module of the kit's design: that design is read again, and the library's and the
    // deck's patterns are not.
    let module = replaced(
        &deck.files,
        "kits/harbor/patterns/Cover/designs/plain.tsx",
        &KIT_COVER_MODULE.replace("CenteredTitle", "Title"),
    );
    let moved = deck_of(module);
    let before = reads();
    let _ = candidates(&moved);
    let after = reads();
    assert_eq!(
        (after.0 - before.0, after.1 - before.1),
        (1, 0),
        "a kit module edit"
    );
    // The module of a deck pattern: that pattern is read again. The edit is this test's own, so
    // no other test's drawing of the same text is kept for it.
    let module = replaced(
        &deck.files,
        "components/Spotlight/designs/plain.tsx",
        &format!("{SPOTLIGHT_MODULE}\n// edited by the applying queries\n"),
    );
    let moved = deck_of(module);
    let before = reads();
    let _ = candidates(&moved);
    let after = reads();
    assert_eq!(
        (after.0 - before.0, after.1 - before.1),
        (1, 0),
        "a deck pattern edit"
    );
}

#[test]
fn the_content_of_a_deck_component_call_is_read_through_its_contract() {
    let _serial = serial();
    let entry = APPLIED_ENTRY.replace(
        "    <Slide layout=\"twoObj\" key=\"duel\">",
        "    <Slide layout=\"title\" key=\"cover\">\n      <Cover key=\"c\" design=\"harbor/plain\" title=\"Harbor\" />\n    </Slide>\n    <Slide layout=\"twoObj\" key=\"duel\">",
    )
    .replace(
        "import { Duel } from \"./components\";",
        "import { Duel } from \"./components\";\nimport { Cover } from \"@typeslides/library\";",
    );
    let deck = deck_of(replaced(&kit_deck(), ENTRY, &entry));
    let units = |slide: &str| {
        let slide = path_of(&deck.tree, "Slide", slide);
        slide_content_units(&deck.files, &deck.tree, &slide).expect("the units")
    };
    // The title of a deck pattern's call is a unit of the call, written where the call writes it,
    // not of the placeholder its design draws it into.
    let duel = path_of(&deck.tree, "Duel", "d");
    let title = units("duel")
        .into_iter()
        .find(|u| u.kind == UnitKind::Title)
        .expect("a title unit");
    assert_eq!(
        (title.element.as_str(), title.path.as_slice()),
        (duel.as_str(), ["title".to_string()].as_slice())
    );
    assert_eq!(title.text, "Pick");
    assert!(title.key.is_some(), "{title:?}");
    // So is the title of a call of a library pattern drawn through a kit's design.
    let cover = path_of(&deck.tree, "Cover", "c");
    let title = units("cover")
        .into_iter()
        .find(|u| u.kind == UnitKind::Title)
        .expect("a title unit");
    assert_eq!(
        (title.element.as_str(), title.text.as_str()),
        (cover.as_str(), "Harbor")
    );
    // The units cost no pairing and no record once the deck's components are read.
    let reads = || (pairings_read(), RecordCache::shared().parsed());
    let before = reads();
    let _ = units("duel");
    let _ = units("cover");
    assert_eq!(reads(), before);
    let slide = String::from_utf8(deck.files[ENTRY].clone()).expect("UTF-8");
    let edited = replaced(
        &deck.files,
        ENTRY,
        &slide.replace("Say the margin last", "Say it"),
    );
    let _ = slide_content_units(&edited, &deck.tree, &path_of(&deck.tree, "Slide", "duel"))
        .expect("the units");
    assert_eq!(reads(), before, "a slide edit");
}
