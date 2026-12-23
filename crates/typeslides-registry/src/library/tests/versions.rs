//! The versions a deck pins: the pinned contract and design are the ones a call is drawn and
//! checked by, a pin the library lacks is `library-version-unknown`, a library newer than the
//! deck's is `library-update-available` once per component, and a kept expansion is taken
//! again only while the versions it took are the ones the deck pins.
//!
//! The library holds one version of everything, so these tests run a library with a second
//! version of `KpiTile` published over the real tables: its contract renames nothing the
//! expansion reads, its `headline` design draws as `basic` does and needs contract 2.

use std::collections::BTreeMap;

use crate::lint::WrittenMemo;

use super::*;
use crate::PRESENTATION_COMPONENTS;
use crate::contract::{Changes, Library, ValueMap};

const SUMMARY_CONTRACT: &str = "The trend values read rising and falling.";
const SUMMARY_DESIGN: &str = "The headline design draws the change as the basic tile does.";

fn library() -> Library {
    // The headline design's second version draws through `kpi_tile`, which reads the design
    // settings of `basic`.
    let basic_settings = Registry::new(&PRESENTATION_COMPONENTS)
        .design("KpiTile", "basic")
        .expect("basic")
        .settings;
    Library::built_in()
        .with_next_contract("KpiTile", |c| {
            c.changes = Some(Changes {
                summary: SUMMARY_CONTRACT,
                renames: &[],
                removed: &[],
                values: &[ValueMap {
                    prop: "trend",
                    from: "\"up\"",
                    to: "\"rising\"",
                }],
            });
        })
        .and_then(|l| {
            l.with_next_design("KpiTile", "headline", |d| {
                d.requires_contract = 2;
                d.form = crate::contract::DesignForm::Native {
                    expansion: "kpi_tile",
                };
                d.renders = &["delta", "trend"];
                d.settings = basic_settings;
                d.changes = Some(Changes {
                    summary: SUMMARY_DESIGN,
                    renames: &[],
                    removed: &[],
                    values: &[],
                });
            })
        })
        .expect("KpiTile has a headline design")
}

fn registry() -> Registry {
    Registry::new(&PRESENTATION_COMPONENTS).using_library(library())
}

fn pinned(entries: &[(&str, u32)]) -> Pins {
    Pins::from_entries(
        entries
            .iter()
            .map(|(k, v)| ((*k).to_string(), pins::Pin::Version(*v))),
    )
    .expect("pins")
}

fn expand_at(registry: &Registry, node: &Node, pins: &Pins) -> Result<Node, Box<Diagnostic>> {
    let deck = themed_deck("ED7D31", vec![slide_of("s", vec![node.clone()])]);
    let (tree, found) = registry.expand_tree_pinned(&deck, pins);
    match found.into_iter().find(|f| f.severity == Severity::Error) {
        Some(f) => Err(Box::new(f)),
        None => Ok(tree),
    }
}

#[test]
fn an_unpinned_call_is_drawn_by_version_one_though_the_library_has_two() {
    let r = registry();
    assert_eq!(r.contract("KpiTile").map(|c| c.version), Some(2));
    let (contract, design) = r
        .call_design_with(&kpi(Some("headline")), &Pins::default())
        .expect("resolves");
    assert_eq!((contract.version, design.version), (1, 1));
    // Version 1 of the headline design draws the figure above its label: two children, as
    // the library of one version draws it.
    let drawn = |r: &Registry| {
        let deck = themed_deck("ED7D31", slide_of_headline());
        r.expand_tree_pinned(&deck, &Pins::default()).0
    };
    assert_eq!(drawn(&r), drawn(&Registry::new(&PRESENTATION_COMPONENTS)));
}

fn slide_of_headline() -> Vec<Node> {
    vec![slide_of("s", vec![kpi(Some("headline"))])]
}

#[test]
fn a_pinned_design_version_is_the_one_that_draws() {
    let r = registry();
    let both = pinned(&[("KpiTile", 2), ("KpiTile/headline", 2)]);
    let (contract, design) = r
        .call_design_with(&kpi(Some("headline")), &both)
        .expect("resolves");
    assert_eq!((contract.version, design.version), (2, 2));
    let drawn = |pins: &Pins| {
        let deck = themed_deck("ED7D31", vec![slide_of("s", vec![kpi(Some("headline"))])]);
        let (tree, found) = r.expand_tree_pinned(&deck, pins);
        assert!(
            found.iter().all(|f| f.severity != Severity::Error),
            "{found:#?}"
        );
        tree
    };
    // Version 2 of headline expands through kpi_tile, which draws three children, not two.
    assert_ne!(drawn(&both), drawn(&Pins::default()));
}

#[test]
fn a_design_that_needs_a_newer_contract_than_the_one_pinned_is_design_needs_contract() {
    let r = registry();
    let found = expand_at(
        &r,
        &kpi(Some("headline")),
        &pinned(&[("KpiTile/headline", 2)]),
    )
    .expect_err("refused");
    assert_eq!(found.code, Code::DesignNeedsContract);
    assert_eq!(found.actual.as_deref(), Some("1"));
    assert_eq!(found.expected, ["2"]);
    // Pinning the contract too lets the design in.
    assert!(
        expand_at(
            &r,
            &kpi(Some("headline")),
            &pinned(&[("KpiTile", 2), ("KpiTile/headline", 2)])
        )
        .is_ok()
    );
}

#[test]
fn the_pinned_contract_is_what_checks_a_calls_props() {
    // Version 2 of the contract drops `valueSize`, which version 1 takes.
    let r = Registry::new(&PRESENTATION_COMPONENTS).using_library(
        Library::built_in()
            .with_next_contract("KpiTile", |c| {
                c.settings = &[];
                c.changes = Some(Changes {
                    summary: "Drops valueSize.",
                    renames: &[],
                    removed: &["valueSize"],
                    values: &[],
                });
            })
            .expect("KpiTile"),
    );
    let mut call = kpi(None);
    call.props.insert("valueSize".into(), s("40pt"));
    assert!(expand_at(&r, &call, &Pins::default()).is_ok());
    assert!(expand_at(&r, &call, &pinned(&[("KpiTile", 1)])).is_ok());
    let refused = expand_at(&r, &call, &pinned(&[("KpiTile", 2)])).expect_err("refused");
    assert_eq!(refused.code, Code::PropUnknown);
}

#[test]
fn a_pin_the_library_lacks_is_library_version_unknown_at_its_key() {
    let r = registry();
    let config = "{\n  \"library\": {\n    \"KpiTile\": 3,\n    \"KpiTile/nope\": 1,\n    \"Ghost\": 1,\n    \"Pyramid\": 1\n  }\n}\n";
    let pins = Pins::of_config(config);
    let found = r.pin_findings(&pins, Some(config));
    let at = |d: &Diagnostic| d.source.as_ref().map(|s| (s.file.clone(), s.line));
    assert_eq!(found.len(), 3, "{found:#?}");
    assert!(found.iter().all(|d| d.code == Code::LibraryVersionUnknown));
    // The keys come in key order: Ghost, KpiTile, KpiTile/nope.
    assert_eq!(at(&found[0]), Some((pins::CONFIG.to_string(), 5)));
    assert_eq!(at(&found[1]), Some((pins::CONFIG.to_string(), 3)));
    assert_eq!(found[1].expected, ["2"]);
    assert_eq!(found[1].actual.as_deref(), Some("3"));
    assert_eq!(at(&found[2]), Some((pins::CONFIG.to_string(), 4)));
}

#[test]
fn a_team_pin_is_not_the_librarys_to_judge() {
    let config = r#"{ "library": { "Ghost": { "team": "acme", "version": 9 } } }"#;
    let pins = Pins::of_config(config);
    assert!(registry().pin_findings(&pins, Some(config)).is_empty());
    assert_eq!(pins.contract("Ghost"), 1, "a team pin builds nothing here");
}

#[test]
fn a_config_that_is_not_pins_gives_none() {
    for text in [
        "{",
        r#"{ "library": 3 }"#,
        r#"{ "library": { "KpiTile": 0 } }"#,
        r#"{ "library": { "a/b/c": 1 } }"#,
        r#"{ "library": { "KpiTile": "two" } }"#,
    ] {
        assert!(Pins::of_config(text).is_empty(), "{text}");
    }
}

#[test]
fn a_newer_version_is_announced_once_per_component_at_its_first_call() {
    let r = registry();
    let deck = themed_deck(
        "ED7D31",
        vec![
            slide_of("a", vec![kpi(Some("headline")), kpi(None)]),
            slide_of("b", vec![kpi(Some("basic"))]),
        ],
    );
    let notes = r.update_notices(&deck, &Pins::default());
    assert_eq!(notes.len(), 1, "{notes:#?}");
    assert_eq!(notes[0].code, Code::LibraryUpdateAvailable);
    assert_eq!(
        notes[0].expected,
        [
            format!("KpiTile@2: {SUMMARY_CONTRACT}"),
            format!("KpiTile/headline@2: {SUMMARY_DESIGN}"),
        ]
    );
    // At the first call of the component, which names the headline design.
    fn first_call(node: &Node) -> Option<&Node> {
        if node.component == "KpiTile" {
            return Some(node);
        }
        node.children.iter().find_map(|c| match c {
            Child::Node(n) => first_call(n),
            _ => None,
        })
    }
    let first = first_call(&deck).expect("a call");
    assert_eq!(first.props.get("design"), Some(&s("headline")));
    assert_eq!(
        notes[0].element.as_ref().map(|e| &e.path),
        Some(&first.path)
    );
    // The deck up to date, and the deck that does not call the component, hear nothing.
    assert!(
        r.update_notices(
            &deck,
            &pinned(&[
                ("KpiTile", 2),
                ("KpiTile/headline", 2),
                ("KpiTile/basic", 1)
            ])
        )
        .is_empty()
    );
    let other = themed_deck("ED7D31", vec![slide_of("a", vec![quadrant()])]);
    assert!(r.update_notices(&other, &Pins::default()).is_empty());
    // The one version behind says only what is behind.
    let notes = r.update_notices(&deck, &pinned(&[("KpiTile", 2)]));
    assert_eq!(
        notes[0].expected,
        [format!("KpiTile/headline@2: {SUMMARY_DESIGN}")]
    );
}

#[test]
fn a_library_with_one_version_announces_nothing() {
    let deck = themed_deck("ED7D31", vec![slide_of("a", vec![kpi(None)])]);
    assert!(
        Registry::new(&PRESENTATION_COMPONENTS)
            .update_notices(&deck, &Pins::default())
            .is_empty()
    );
}

/// The slides of the kept-expansion tests: one that calls the library component and one that
/// does not.
fn slides() -> Vec<Node> {
    vec![
        slide_of("tile", vec![kpi(Some("headline"))]),
        slide_of(
            "plain",
            vec![call(
                "TextBox",
                object([]),
                vec![Child::Text("note".into())],
            )],
        ),
    ]
}

#[test]
fn an_expansion_is_taken_again_only_while_the_versions_it_took_are_pinned() {
    let r = registry();
    let mut kept = Expansions::default();
    let build = |pins: &Pins, kept: &mut Expansions| {
        let deck = themed_deck("ED7D31", slides());
        let (tree, found) =
            block_on(r.expand_tree_reusing(&deck, kept, &WrittenMemo::default(), None, pins))
                .joined();
        let full = r.expand_tree_pinned(&deck, pins);
        assert_eq!((&tree, &found), (&full.0, &full.1), "the full build");
        kept.keep(&tree);
        found
    };
    let both = pinned(&[("KpiTile", 2), ("KpiTile/headline", 2)]);
    build(&Pins::default(), &mut kept);
    let (expanded, reused) = (kept.expanded, kept.reused);
    assert_eq!(reused, 0);
    // Pinning version 1 of what was unpinned changes no version: every unit is taken.
    build(&pinned(&[("KpiTile", 1)]), &mut kept);
    assert_eq!((kept.expanded, kept.reused), (expanded, expanded));
    // Pinning version 2 expands the slide that calls KpiTile again, and takes the theme, the
    // layout and the slide that does not.
    let (expanded, reused) = (kept.expanded, kept.reused);
    build(&both, &mut kept);
    assert_eq!(kept.expanded - expanded, 1, "the slide calling KpiTile");
    assert_eq!(
        kept.reused - reused,
        3,
        "the theme, the layout and the plain slide"
    );
    // The same pins again take everything.
    let (expanded, reused) = (kept.expanded, kept.reused);
    build(&both, &mut kept);
    assert_eq!((kept.expanded - expanded, kept.reused - reused), (0, 4));
    // A pin of a design the slide does not call changes nothing for it.
    let (expanded, reused) = (kept.expanded, kept.reused);
    build(
        &pinned(&[("KpiTile", 2), ("KpiTile/headline", 2), ("Pyramid", 1)]),
        &mut kept,
    );
    assert_eq!((kept.expanded - expanded, kept.reused - reused), (0, 4));
}

#[test]
fn a_deck_built_from_its_files_reads_the_pins_from_its_config() {
    let r = registry();
    // The minimal theme the tree builds with is incomplete, so the build reports every
    // finding and returns them; the pin findings stand among them.
    let deck = themed_deck("ED7D31", slides());
    let findings = |config: &str| {
        let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        files.insert(pins::CONFIG.into(), config.as_bytes().to_vec());
        match crate::build_deck(&r, &deck, &files) {
            Ok(built) => built.diagnostics,
            Err(found) => found,
        }
    };
    let count = |found: &[Diagnostic], code: Code| found.iter().filter(|d| d.code == code).count();
    let unpinned = findings("{}");
    assert_eq!(count(&unpinned, Code::LibraryUpdateAvailable), 1);
    assert_eq!(count(&unpinned, Code::LibraryVersionUnknown), 0);
    let current = findings(r#"{ "library": { "KpiTile": 2, "KpiTile/headline": 2 } }"#);
    assert_eq!(count(&current, Code::LibraryUpdateAvailable), 0);
    assert_eq!(count(&current, Code::DesignNeedsContract), 0);
    let ahead = findings(r#"{ "library": { "KpiTile": 9 } }"#);
    assert_eq!(count(&ahead, Code::LibraryVersionUnknown), 1);
    let behind = findings(r#"{ "library": { "KpiTile/headline": 2 } }"#);
    assert_eq!(count(&behind, Code::DesignNeedsContract), 1);
}

fn bar_chart(descr: bool) -> Node {
    let mut chart = call(
        "BarChart",
        object([
            ("categories", strings(&["a", "b"])),
            (
                "series",
                Prop::List(vec![object([
                    ("name", s("A")),
                    (
                        "values",
                        Prop::List(vec![Prop::Number(1.0), Prop::Number(2.0)]),
                    ),
                ])]),
            ),
        ]),
        Vec::new(),
    );
    if descr {
        chart.props.insert("descr".into(), s("Sales by quarter"));
    }
    chart
}

#[test]
fn an_expansion_shared_with_a_newer_version_may_read_a_prop_only_that_version_declares() {
    // The charts' expansion reads `descr`, which version 2 of their contracts declares: a call
    // at version 1 that states none expands, one that states it is refused by its own version.
    let r = Registry::new(&PRESENTATION_COMPONENTS);
    assert!(expand_at(&r, &bar_chart(false), &Pins::default()).is_ok());
    let refused = expand_at(&r, &bar_chart(true), &Pins::default()).expect_err("refused");
    assert_eq!(refused.code, Code::PropUnknown);
    assert_eq!(refused.prop.as_deref(), Some("descr"));
    assert!(expand_at(&r, &bar_chart(true), &pinned(&[("BarChart", 2)])).is_ok());
}
