//! Library versions in a deck (`docs/design/deck-inputs.md`, the versions of library
//! components): `upgrade_edits` pins the component and the designs its calls name to their new
//! versions and carries every call across what the versions renamed and remapped, leaving the
//! props the new version dropped to the author; a swap pins the design it puts in, or says the
//! component is to be updated first; the pins are written into the deck config without
//! touching the rest of it.
//!
//! The library holds one version of everything, so the registry here is the library with a
//! second version of `KpiTile` published over it.

use std::path::Path;
use typeslides_lang::SLIDES_LANG;

use typecore_author::offset;
use typecore_doc::Files;
use typecore_lang::ast::{AstEdit, LibraryPin, lower};
use typecore_registry::{Child, Node};
use typeslides_doc::{ENTRY, SlidesMemo, SlidesWork, SourceEdit, evaluate, read_folder};
use typeslides_lang::{swap_design_edits, updatable_components, upgrade_edits};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::Registry;
use typeslides_registry::contract::{Changes, Library, ValueMap};
use typeslides_registry::pins::{self, Pins};

const SUMMARY: &str = "slides/summary.tsx";
const CONFIG: &str = ".typeslides/config.json";

/// The registry whose `KpiTile` has a second version: the contract renames the role `delta`
/// to `change`, drops the setting `valueSize` and reads the trend `up` as `rising`; the
/// design `basic` renames its setting `upColor` to `risingColor`; the design `headline`
/// changes nothing a call states.
pub fn registry() -> Registry {
    let library = Library::built_in()
        .with_next_contract("KpiTile", |c| {
            let roles: Vec<_> = c
                .roles
                .iter()
                .map(|r| {
                    let mut r = *r;
                    if r.name == "delta" {
                        r.name = "change";
                    }
                    r
                })
                .collect();
            c.roles = Box::leak(roles.into_boxed_slice());
            c.settings = &[];
            c.changes = Some(Changes {
                summary: "delta is change; valueSize is gone; trend reads rising.",
                renames: &[("delta", "change")],
                removed: &["valueSize"],
                values: &[ValueMap {
                    prop: "trend",
                    from: "\"up\"",
                    to: "\"rising\"",
                }],
            });
        })
        .and_then(|l| {
            l.with_next_design("KpiTile", "basic", |d| {
                d.requires_contract = 2;
                let settings: Vec<_> = d
                    .settings
                    .iter()
                    .map(|s| {
                        let mut s = *s;
                        if s.name == "upColor" {
                            s.name = "risingColor";
                        }
                        s
                    })
                    .collect();
                d.settings = Box::leak(settings.into_boxed_slice());
                d.changes = Some(Changes {
                    summary: "upColor is risingColor.",
                    renames: &[("upColor", "risingColor")],
                    removed: &[],
                    values: &[],
                });
            })
        })
        .and_then(|l| {
            l.with_next_design("KpiTile", "headline", |d| {
                d.requires_contract = 2;
                d.changes = Some(Changes {
                    summary: "The headline is set a little larger.",
                    renames: &[],
                    removed: &[],
                    values: &[],
                });
            })
        })
        .expect("KpiTile has the designs");
    Registry::new(&PRESENTATION_COMPONENTS).using_library(library)
}

/// The quarterly deck with a figure tile on the summary slide.
pub fn deck(tile: &str) -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let text = String::from_utf8(files[SUMMARY].clone()).expect("UTF-8");
    let text = text
        .replacen("import { BulletList,", "import { BulletList, KpiTile,", 1)
        .replacen(
            "      <DateTime key=\"date\" />",
            &format!("      {tile}\n      <DateTime key=\"date\" />"),
            1,
        );
    files.insert(SUMMARY.into(), text.into_bytes());
    files
}

pub const TILE: &str = "<KpiTile key=\"kpi\" design=\"basic\" position=\"absolute\" inset=\"13cm auto auto 2cm\" width=\"6cm\" label=\"Revenue\" value=\"412\" delta=\"+18%\" trend=\"up\" upColor=\"#1B5E20\" valueSize=\"40pt\" />";

fn tree(files: &Files) -> Node {
    evaluate(files, ENTRY).expect("the deck evaluates").root
}

fn path_of(node: &Node, component: &str, key: &str) -> Option<String> {
    if node.component == component && node.key.as_deref() == Some(key) {
        return Some(node.path.to_string());
    }
    node.children.iter().find_map(|c| match c {
        Child::Node(n) => path_of(n, component, key),
        Child::Text(_) => None,
    })
}

/// `files` with `edits` applied, a file the edits create made.
fn applied(files: &Files, edits: &[SourceEdit]) -> Files {
    let mut out = files.clone();
    let mut sorted: Vec<&SourceEdit> = edits.iter().collect();
    sorted.sort_by_key(|e| (e.file.clone(), e.line, e.column));
    for e in sorted.into_iter().rev() {
        if e.create {
            out.insert(e.file.clone(), e.text.clone().into_bytes());
            continue;
        }
        let text = String::from_utf8(out[&e.file].clone()).expect("UTF-8");
        let at = |l, c| offset(&text, l, c).expect("in the text");
        let (start, end) = (at(e.line, e.column), at(e.end_line, e.end_column));
        let mut text = text.clone();
        text.replace_range(start..end, &e.text);
        out.insert(e.file.clone(), text.into_bytes());
    }
    out
}

fn text(files: &Files, path: &str) -> String {
    String::from_utf8(files[path].clone()).expect("UTF-8")
}

fn pin_edits(pins: &[(&str, u32)]) -> Vec<AstEdit> {
    vec![AstEdit::SetLibraryPins {
        pins: pins
            .iter()
            .map(|(k, v)| LibraryPin {
                key: (*k).to_string(),
                version: *v,
            })
            .collect(),
    }]
}

/// The config `files` hold after pinning `pins` in `config`.
fn pinned(config: Option<&str>, pins: &[(&str, u32)]) -> String {
    let mut files = deck(TILE);
    match config {
        Some(config) => files.insert(CONFIG.into(), config.as_bytes().to_vec()),
        None => files.remove(CONFIG),
    };
    let edits = lower(&SLIDES_LANG, &files, None, &pin_edits(pins)).expect("lowers");
    text(&applied(&files, &edits), CONFIG)
}
#[test]
fn pins_are_written_into_the_config_and_nothing_else_of_it_changes() {
    // No config: one is made.
    assert_eq!(
        pinned(None, &[("KpiTile", 2), ("KpiTile/basic", 2)]),
        "{\n  \"library\": {\n    \"KpiTile\": 2,\n    \"KpiTile/basic\": 2\n  }\n}\n"
    );
    // A config without `library`: the object is added last, the members kept.
    assert_eq!(
        pinned(
            Some("{\n  \"lint\": { \"libraryFirstResidue\": 0.4 }\n}\n"),
            &[("KpiTile", 2)]
        ),
        "{\n  \"lint\": { \"libraryFirstResidue\": 0.4 },\n  \"library\": { \"KpiTile\": 2 }\n}\n"
    );
    assert_eq!(
        pinned(Some("{}"), &[("KpiTile", 2)]),
        "{\n  \"library\": { \"KpiTile\": 2 }\n}"
    );
    // A pin added to the object, a pin put in place, a team pin keeping its team.
    let config = "{\n  \"library\": {\n    \"Quote\": 1,\n    \"Acme\": { \"team\": \"acme\", \"version\": 3 }\n  },\n  \"variables\": \"v.ts\"\n}\n";
    assert_eq!(
        pinned(Some(config), &[("KpiTile", 2), ("Quote", 2), ("Acme", 4)]),
        "{\n  \"library\": {\n    \"Quote\": 2,\n    \"Acme\": { \"team\": \"acme\", \"version\": 4 },\n    \"KpiTile\": 2\n  },\n  \"variables\": \"v.ts\"\n}\n"
    );
    // The result is the pins the deck now states.
    let pins = Pins::of_config(&pinned(Some(config), &[("KpiTile", 2), ("Quote", 2)]));
    assert_eq!(pins.contract("KpiTile"), 2);
    assert_eq!(pins.contract("Quote"), 2);
}

#[test]
fn a_config_that_is_no_object_or_whose_library_is_no_object_is_refused() {
    for config in [
        "[]",
        "{ \"library\": 3 }",
        "{ \"library\": { \"KpiTile\": {} } }",
        "{",
    ] {
        let mut files = deck(TILE);
        files.insert(CONFIG.into(), config.as_bytes().to_vec());
        assert!(
            lower(&SLIDES_LANG, &files, None, &pin_edits(&[("KpiTile", 2)])).is_err(),
            "{config}"
        );
    }
}

#[test]
fn an_update_pins_the_component_and_its_designs_and_carries_each_call_across() {
    let files = deck(TILE);
    let registry = registry();
    let tree = tree(&files);
    let upgrade = upgrade_edits(&registry, &files, &tree, "KpiTile", None).expect("the update");
    assert_eq!((upgrade.from, upgrade.to), (1, 2));
    assert_eq!(upgrade.designs.len(), 1);
    assert_eq!(
        (
            upgrade.designs[0].design.as_str(),
            upgrade.designs[0].from,
            upgrade.designs[0].to
        ),
        ("basic", 1, 2)
    );
    // The headline design is not called, so its pin does not move.
    assert_eq!(
        upgrade.changes,
        [
            "KpiTile@2: delta is change; valueSize is gone; trend reads rising.",
            "KpiTile/basic@2: upColor is risingColor."
        ]
    );
    // valueSize has no home in version 2; the call keeps it and the author is told.
    assert_eq!(upgrade.manual.len(), 1);
    assert_eq!(upgrade.manual[0].prop, "valueSize");
    let edits = lower(&SLIDES_LANG, &files, Some(&tree), &upgrade.edits).expect("the edits lower");
    let after = applied(&files, &edits);
    let source = text(&after, SUMMARY);
    for wanted in [
        " change=\"+18%\"",
        " risingColor=\"#1B5E20\"",
        " trend=\"rising\"",
        " valueSize=\"40pt\"",
    ] {
        assert!(source.contains(wanted), "{wanted} in {source}");
    }
    assert!(
        !source.contains(" delta=") && !source.contains(" upColor="),
        "{source}"
    );
    let pins = Pins::of_config(&text(&after, CONFIG));
    assert_eq!(
        (pins.contract("KpiTile"), pins.design("KpiTile", "basic")),
        (2, 2)
    );
    assert_eq!(pins.design("KpiTile", "headline"), 1);
}

#[test]
fn an_update_moves_every_call_once_even_where_one_source_line_builds_several() {
    // A function component that builds two tiles from one line.
    let mut files = deck("<Tiles />");
    let source = text(&files, SUMMARY).replacen(
        "export default",
        "function Tiles() {\n  return (<>\n    <KpiTile key=\"a\" label=\"A\" value=\"1\" delta=\"+1%\" />\n    <KpiTile key=\"b\" label=\"B\" value=\"2\" delta=\"+2%\" />\n  </>);\n}\n\nexport default",
        1,
    );
    files.insert(SUMMARY.into(), source.into_bytes());
    let registry = registry();
    let tree = tree(&files);
    let upgrade = upgrade_edits(&registry, &files, &tree, "KpiTile", None).expect("the update");
    let edits = lower(&SLIDES_LANG, &files, Some(&tree), &upgrade.edits).expect("the edits lower");
    let after = applied(&files, &edits);
    let source = text(&after, SUMMARY);
    assert!(
        source.contains("change=\"+1%\"") && source.contains("change=\"+2%\""),
        "{source}"
    );
    assert!(!source.contains("delta="), "{source}");
}

#[test]
fn a_prop_stated_where_a_rewrite_cannot_reach_it_is_left_to_the_author() {
    let files =
        deck("<KpiTile key=\"kpi\" {...{ label: \"Revenue\", value: \"1\", delta: \"+1%\" }} />");
    let registry = registry();
    let tree = tree(&files);
    let upgrade = upgrade_edits(&registry, &files, &tree, "KpiTile", None).expect("the update");
    assert!(
        upgrade.manual.iter().any(|m| m.prop == "delta"),
        "{:?}",
        upgrade.manual
    );
    assert!(
        upgrade
            .edits
            .iter()
            .all(|e| !matches!(e, AstEdit::RenameProp { .. })),
        "{:?}",
        upgrade.edits
    );
}

#[test]
fn an_update_the_component_cannot_make_is_refused_and_one_already_made_changes_nothing() {
    let files = deck(TILE);
    let registry = registry();
    let tree = tree(&files);
    let beyond = upgrade_edits(&registry, &files, &tree, "KpiTile", Some(3)).expect_err("refused");
    assert!(beyond.to_string().contains("versions 1 to 2"), "{beyond}");
    let ghost = upgrade_edits(&registry, &files, &tree, "Ghost", None).expect_err("refused");
    assert!(
        ghost.to_string().contains("no library component"),
        "{ghost}"
    );
    // A deck already at version 2 of both has nothing to carry.
    let mut current = files.clone();
    current.insert(
        CONFIG.into(),
        br#"{ "library": { "KpiTile": 2, "KpiTile/basic": 2 } }"#.to_vec(),
    );
    let upgrade = upgrade_edits(&registry, &current, &tree, "KpiTile", None).expect("the update");
    assert!(
        upgrade.edits.is_empty() && upgrade.manual.is_empty(),
        "{upgrade:?}"
    );
    // A team component's new version is the editor's to fetch.
    let mut team = files.clone();
    team.insert(
        CONFIG.into(),
        br#"{ "library": { "KpiTile": { "team": "acme", "version": 1 } } }"#.to_vec(),
    );
    let refused = upgrade_edits(&registry, &team, &tree, "KpiTile", None).expect_err("refused");
    assert!(refused.to_string().contains("team component"), "{refused}");
}

#[test]
fn the_components_a_deck_calls_that_have_a_newer_version_are_listed() {
    let files = deck(TILE);
    let registry = registry();
    let tree = tree(&files);
    assert!(
        updatable_components(&registry, &tree, &Pins::default()).contains(&"KpiTile".to_string())
    );
    assert!(updatable_components(&registry, &tree, registry.newest_pins()).is_empty());
    let plain = Registry::new(&PRESENTATION_COMPONENTS);
    assert!(updatable_components(&plain, &tree, plain.newest_pins()).is_empty());
}

#[test]
fn a_swap_pins_the_design_it_puts_in_or_asks_for_the_component_to_be_updated_first() {
    let files = deck(TILE);
    let registry = registry();
    let tree = tree(&files);
    let path = path_of(&tree, "KpiTile", "kpi").expect("the call");
    let with_config = |config: &str| {
        let mut f = files.clone();
        f.insert(CONFIG.into(), config.as_bytes().to_vec());
        f
    };
    // The deck pins no contract, so version 1 does not take version 2 of the headline.
    let refused =
        swap_design_edits(&registry, None, &files, &tree, &path, "headline").expect_err("refused");
    assert!(
        refused.to_string().contains("design-needs-contract"),
        "{refused}"
    );
    // Pinned at contract 2 the swap puts the design in and pins it in the same edits.
    let at_two = with_config(r#"{ "library": { "KpiTile": 2 } }"#);
    let swap =
        swap_design_edits(&registry, None, &at_two, &tree, &path, "headline").expect("swaps");
    assert!(swap.edits.contains(&AstEdit::SetLibraryPins {
        pins: vec![LibraryPin {
            key: pins::design_key("KpiTile", "headline"),
            version: 2
        }]
    }));
    // A design the deck pins is put in at the version it pins, with no new pin.
    let pinned = with_config(r#"{ "library": { "KpiTile": 2, "KpiTile/headline": 2 } }"#);
    let swap =
        swap_design_edits(&registry, None, &pinned, &tree, &path, "headline").expect("swaps");
    assert!(
        swap.edits
            .iter()
            .all(|e| !matches!(e, AstEdit::SetLibraryPins { .. }))
    );
}

#[test]
fn a_pin_edit_that_moves_no_version_rebuilds_no_slide_and_comes_to_the_full_outcome() {
    use typecore_lang::Edits;
    use typeslides_lang::{EditRequest, LiveDeck, apply_edit};
    /// The work the presentation's own step of `live`'s build did so far.
    fn slides_of(live: &LiveDeck) -> SlidesWork {
        live.part_memo::<SlidesMemo>()
            .expect("the live deck keeps the presentation's step")
            .work()
    }

    let files = deck(TILE);
    let request = EditRequest {
        edits: Edits::Ast(pin_edits(&[("KpiTile", 1), ("KpiTile/basic", 1)])),
        expect: None,
    };
    let mut live = LiveDeck::new(files.clone(), ENTRY, None);
    let before = live.work();
    let slides_before = slides_of(&live);
    let outcome = live.apply_edit(&[], &request, None).expect("applies");
    let (full, kept) = apply_edit(&files, ENTRY, None, &request, None).expect("applies");
    assert!(outcome.accepted && full.accepted, "{outcome:?}");
    assert_eq!(outcome.check, full.check);
    assert_eq!(Some(live.files()), kept.as_ref());
    // Version 1 pinned where version 1 builds changes no expansion and no slide: every
    // slide and every expansion is taken from the build before.
    let work = live.work();
    let slides_work = slides_of(&live);
    assert_eq!(
        work.parts.parts_built - before.parts.parts_built,
        0,
        "{work:?}"
    );
    assert_eq!(
        slides_work.subtrees_expanded - slides_before.subtrees_expanded,
        0,
        "{slides_work:?}"
    );
    assert!(
        work.parts.parts_reused > before.parts.parts_reused,
        "{work:?}"
    );
    let pins = Pins::of_config(&text(live.files(), CONFIG));
    assert_eq!(pins.pinned_contract("KpiTile"), Some(1));
}

#[test]
fn a_pin_the_library_lacks_is_refused_and_leaves_the_deck_as_it_was() {
    use typecore_lang::Edits;
    use typeslides_lang::{EditRequest, LiveDeck};

    let files = deck(TILE);
    let request = EditRequest {
        edits: Edits::Ast(pin_edits(&[("KpiTile", 9)])),
        expect: None,
    };
    let mut live = LiveDeck::new(files.clone(), ENTRY, None);
    let outcome = live.apply_edit(&[], &request, None).expect("applies");
    assert!(!outcome.accepted);
    assert!(
        outcome
            .refused_by
            .iter()
            .any(|d| d.code == typeslides_doc::Code::LibraryVersionUnknown),
        "{:?}",
        outcome.refused_by
    );
    assert_eq!(live.files(), &files);
}
