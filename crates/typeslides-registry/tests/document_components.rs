//! Document components' records, the designs `raise` chooses among, and the SmartArt layout
//! map (`docs/design/component-model.md`, library components and document components, and
//! import).

use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_registry::{Code, Node, Prop, object};
use typeslides_registry::contract::{
    CONTRACT_INVALID, DESIGN_INVALID, DeckComponents, Drawn, RecordCache, SampleSpec, SmartArtSwap,
    Subject,
};
use typeslides_registry::{Pins, Registry};

const CONTRACT: &str = r#"{
  "id": "Card",
  "version": 1,
  "level": "block",
  "label": "카드",
  "summary": "A card.",
  "gallery": "shape",
  "keywords": [],
  "roles": [
    { "name": "title", "kind": "text", "required": true },
    { "name": "note", "kind": "text" },
    { "name": "points", "kind": "list", "max": 5, "items": [{ "name": "", "kind": "text", "required": true }] }
  ],
  "defaultDesign": "basic"
}"#;

const BASIC: &str = r#"{ "component": "Card", "id": "basic", "version": 1, "form": { "tree": "basic.tsx" }, "requiresContract": 1, "renders": ["note", "points"], "limits": { "points": 3 } }"#;

const LOUD: &str = r#"{ "component": "Card", "id": "loud", "version": 1, "label": "강조", "form": { "values": { "base": "basic", "values": { "fill": { "scheme": "accent2" } } } }, "requiresContract": 1 }"#;

fn deck(extra: &[(&str, &str)]) -> DeckComponents {
    let mut files = vec![
        ("components/Card/component.json", CONTRACT),
        ("components/Card/designs/basic.json", BASIC),
        (
            "components/Card/designs/basic.tsx",
            "export default function Basic() { return null; }",
        ),
        ("components/Card/designs/loud.json", LOUD),
        ("components/Card/strings/ko.ftl", "component = 카드\n"),
        ("components/index.ts", "export const Card = \"Card\";\n"),
        (
            "components/Header.tsx",
            "export function Header() { return null; }",
        ),
    ];
    files.extend_from_slice(extra);
    DeckComponents::of_paths(
        Registry::shared(),
        files.iter().map(|(p, t)| (*p, t.as_bytes())),
    )
}

#[test]
fn a_deck_folder_reads_as_its_components() {
    let deck = deck(&[]);
    assert_eq!(deck.findings(), &[]);
    let tags: Vec<&str> = deck.iter().map(|c| c.tag.as_str()).collect();
    assert_eq!(tags, ["Card"], "a module of components/ is no component");
    assert_eq!(deck.label("Card"), Some("카드"));
    assert_eq!(deck.design_label("Card", "loud"), Some("강조"));
    assert_eq!(deck.strings("Card", "ko"), Some("component = 카드\n"));
    assert_eq!(deck.strings("Card", "en"), None);
    let registry = Registry::shared();
    assert_eq!(deck.design_ids(registry, "Card"), ["basic", "loud"]);
    let drawing = deck.drawing(registry, "Card", "loud").unwrap().unwrap();
    assert_eq!(
        drawing.drawn,
        Drawn::Tree {
            module: "components/Card/designs/basic.tsx"
        }
    );
    assert_eq!(drawing.limits, [("points", 3)]);
    assert!(drawing.hidden.is_empty());
    assert_eq!(drawing.values.len(), 1);
}

#[test]
fn a_design_names_what_draws_it_and_the_values_laid_on_the_way() {
    let registry = Registry::shared();
    let deck = deck(&[
        (
            "components/Card/designs/calm.json",
            r#"{ "component": "Card", "id": "calm", "version": 1, "form": { "values": { "base": "loud", "values": { "line": "none" } } }, "requiresContract": 1 }"#,
        ),
        (
            "components/KeyMessage/designs/dusk.json",
            r#"{ "component": "KeyMessage", "id": "dusk", "version": 1, "form": { "values": { "base": "subtle", "values": { "fill": { "scheme": "tx2" } } } }, "requiresContract": 1 }"#,
        ),
        (
            "components/KpiTile/designs/tall.json",
            r#"{ "component": "KpiTile", "id": "tall", "version": 1, "form": { "tree": "tall.tsx" }, "requiresContract": 1, "settings": [{ "name": "ruleColor", "type": "Color", "description": "The rule's color." }] }"#,
        ),
        (
            "components/KpiTile/designs/tall.tsx",
            "export default function Tall() { return null; }",
        ),
        (
            "kits/harbor/components/KpiTile/designs/figure.json",
            r#"{ "component": "KpiTile", "id": "figure", "version": 1, "form": { "tree": "figure.tsx" }, "requiresContract": 1 }"#,
        ),
        (
            "kits/harbor/components/KpiTile/designs/figure.tsx",
            "export default function Figure() { return null; }",
        ),
        (
            "components/KpiTile/designs/quay.json",
            r#"{ "component": "KpiTile", "id": "quay", "version": 1, "form": { "values": { "base": "harbor/figure", "values": { "valueSize": "36pt" } } }, "requiresContract": 1 }"#,
        ),
    ]);
    assert_eq!(deck.findings(), &[]);
    let pins = Pins::default();
    let stated = |component: &str, design: &str| {
        let basis = registry.basis(&deck, &pins, component, design).unwrap();
        let values: Vec<String> = basis
            .values
            .iter()
            .map(|(setting, value)| format!("{setting}={value}"))
            .collect();
        (basis.base, values)
    };
    // A values design of the deck over another: what draws them both, the values of both.
    assert_eq!(
        stated("Card", "calm"),
        (
            "basic".to_owned(),
            vec![
                r#"fill={"scheme":"accent2"}"#.to_owned(),
                r#"line="none""#.to_owned()
            ]
        )
    );
    // Over a values design of the library: the library's drawing design, the nearer value of a
    // setting both state.
    assert_eq!(
        stated("KeyMessage", "dusk"),
        (
            "band".to_owned(),
            vec![
                r#"color={"scheme":"tx1"}"#.to_owned(),
                r#"fill={"scheme":"tx2"}"#.to_owned()
            ]
        )
    );
    assert_eq!(stated("KeyMessage", "band"), ("band".to_owned(), vec![]));
    // A design of a kit is named as a call names it.
    assert_eq!(
        stated("KpiTile", "quay"),
        (
            "harbor/figure".to_owned(),
            vec![r#"valueSize="36pt""#.to_owned()]
        )
    );
    // The settings a value may be stated for: the contract's, and those of what draws.
    let tall = registry.basis(&deck, &pins, "KpiTile", "tall").unwrap();
    assert!(tall.has_setting("valueSize") && tall.has_setting("ruleColor"));
    assert!(!tall.has_setting("upColor"), "a setting of another design");
    // The first contract version with the settings named; a deck component has one version.
    let chart = registry.basis(&deck, &pins, "BarChart", "basic").unwrap();
    assert_eq!(chart.requires(registry, &["truncatedAxis"]), 1);
    assert_eq!(chart.requires(registry, &["truncatedAxis", "descr"]), 2);
    let calm = registry.basis(&deck, &pins, "Card", "calm").unwrap();
    assert_eq!(calm.requires(registry, &["fill"]), 1);
    assert!(registry.basis(&deck, &pins, "Card", "nowhere").is_err());
    assert!(registry.basis(&deck, &pins, "Nowhere", "basic").is_err());
}

#[test]
fn each_record_rule_is_library_invalid_with_its_check() {
    let cases: &[(&str, &str, &str, &str)] = &[
        (
            "components/Card/designs/plain.json",
            r#"{ "component": "Card", "id": "plain", "version": 1, "form": { "tree": "plain.tsx" }, "requiresContract": 1, "renders": ["title"] }"#,
            DESIGN_INVALID,
            "no optional role",
        ),
        (
            "components/Card/designs/wide.json",
            r#"{ "component": "Card", "id": "wide", "version": 1, "form": { "values": { "base": "basic", "values": {} } }, "requiresContract": 1, "limits": { "points": 9 } }"#,
            DESIGN_INVALID,
            "above the contract",
        ),
        (
            "components/Card/designs/native.json",
            r#"{ "component": "Card", "id": "native", "version": 1, "form": { "native": "kpi_tile" }, "requiresContract": 1 }"#,
            DESIGN_INVALID,
            "registry expansion",
        ),
        (
            "components/Card/designs/lost.json",
            r#"{ "component": "Card", "id": "lost", "version": 1, "form": { "values": { "base": "nowhere", "values": {} } }, "requiresContract": 1 }"#,
            DESIGN_INVALID,
            "no base",
        ),
        (
            "components/Card/designs/orphan.tsx",
            "export default function Orphan() { return null; }",
            DESIGN_INVALID,
            "no design record",
        ),
        (
            "components/Shape/component.json",
            r#"{ "id": "Shape", "version": 1, "level": "block", "summary": "x", "gallery": "shape", "keywords": [], "roles": [], "defaultDesign": "basic" }"#,
            CONTRACT_INVALID,
            "a name of its own",
        ),
        (
            "components/Stray/designs/basic.json",
            r#"{ "component": "Stray", "id": "basic", "version": 1, "form": { "tree": "basic.tsx" }, "requiresContract": 1 }"#,
            CONTRACT_INVALID,
            "no component.json",
        ),
        (
            "components/KpiTile/designs/basic.json",
            r#"{ "component": "KpiTile", "id": "basic", "version": 1, "form": { "values": { "base": "headline", "values": {} } }, "requiresContract": 1 }"#,
            DESIGN_INVALID,
            "library design",
        ),
        (
            "components/Card/designs/broken.json",
            "{ \"component\": ",
            DESIGN_INVALID,
            "broken.json",
        ),
    ];
    for (path, text, check, says) in cases {
        let deck = deck(&[(path, text)]);
        let found: Vec<_> = deck
            .findings()
            .iter()
            .filter(|d| d.message.contains(says))
            .collect();
        assert_eq!(found.len(), 1, "{path}: {:#?}", deck.findings());
        assert_eq!(found[0].code, Code::LibraryInvalid);
        assert_eq!(found[0].actual.as_deref(), Some(*check), "{path}");
    }
}

#[test]
fn a_call_names_the_deck_design_it_draws_through() {
    let deck = deck(&[
        (
            "components/KpiTile/designs/boxed.json",
            r#"{ "component": "KpiTile", "id": "boxed", "version": 1, "form": { "tree": "boxed.tsx" }, "requiresContract": 1 }"#,
        ),
        (
            "components/KpiTile/designs/boxed.tsx",
            "export default function Boxed() { return null; }",
        ),
    ]);
    let registry = Registry::shared();
    let card = Node::new("Card");
    assert_eq!(
        deck.call_of(registry, &card),
        Some(("Card", "basic".to_string()))
    );
    let loud = Node::new("Card").prop("design", "loud".into());
    assert_eq!(
        deck.call_of(registry, &loud),
        Some(("Card", "loud".to_string()))
    );
    let kpi = Node::new("KpiTile").prop("design", "boxed".into());
    assert_eq!(
        deck.call_of(registry, &kpi),
        Some(("KpiTile", "boxed".to_string()))
    );
    // A library design stays the library's to expand.
    let headline = Node::new("KpiTile").prop("design", "headline".into());
    assert_eq!(deck.call_of(registry, &headline), None);
    assert_eq!(deck.call_of(registry, &Node::new("KpiTile")), None);
    let mut ids = deck.design_ids(registry, "KpiTile");
    assert_eq!(ids.remove(0), "basic", "the library's default first");
    assert!(ids.contains(&"boxed".to_string()));
    let imports = deck.runtime_imports(["Card", "KpiTile", "Slide"]);
    assert_eq!(
        imports,
        [
            ".typeslides/components/Card.js",
            ".typeslides/components/KpiTile.js"
        ]
    );
    let modules = deck.runtime_modules(registry);
    let card_module = &modules[".typeslides/components/Card.js"];
    assert!(
        card_module.contains("import design0 from \"../../components/Card/designs/basic.tsx\";"),
        "{card_module}"
    );
    assert!(
        card_module.contains("\"loud\": { draw: design0"),
        "{card_module}"
    );
    assert!(
        modules[".typeslides/components.js"].contains("deckComponents([\"Card\",\"KpiTile\"])")
    );
}

/// A `Diagram` node whose data model holds the document point and `points` (`(id, text,
/// parent)`) and whose layout definition is `layout`.
fn diagram(layout: &str, points: &[(&str, &str, &str)]) -> Node {
    let mut pts = vec![object([("modelId", "doc".into()), ("type", "doc".into())])];
    let mut cxns = Vec::new();
    for (i, (id, text, parent)) in points.iter().enumerate() {
        pts.push(object([
            ("modelId", (*id).into()),
            (
                "t",
                object([(
                    "p",
                    Prop::List(vec![object([(
                        "r",
                        Prop::List(vec![object([("t", (*text).into())])]),
                    )])]),
                )]),
            ),
        ]));
        cxns.push(object([
            ("modelId", format!("c{i}").as_str().into()),
            ("srcId", (*parent).into()),
            ("destId", (*id).into()),
            ("srcOrd", Prop::Number(i as f64)),
        ]));
    }
    let model = Node::new("DataModelRoot")
        .prop("ptLst", object([("pt", Prop::List(pts))]))
        .prop("cxnLst", object([("cxn", Prop::List(cxns))]));
    let definition = Node::new("DiagramDefinition").prop("uniqueId", layout.into());
    Node::new("Diagram")
        .keyed("d")
        .prop(
            "graphicFrame",
            object([(
                "xfrm",
                object([
                    (
                        "off",
                        object([("x", Prop::Number(10.0)), ("y", Prop::Number(20.0))]),
                    ),
                    (
                        "ext",
                        object([("cx", Prop::Number(300.0)), ("cy", Prop::Number(400.0))]),
                    ),
                ]),
            )]),
        )
        .child(model)
        .child(definition)
}

const LAYOUT: &str = "urn:microsoft.com/office/officeart/2005/8/layout/";

#[test]
fn an_imported_smartart_becomes_the_component_its_layout_maps_to() {
    let registry = Registry::shared();
    let process = diagram(
        &format!("{LAYOUT}chevron1"),
        &[
            ("a", "Plan", "doc"),
            ("b", "Build", "doc"),
            ("c", "Ship", "doc"),
        ],
    );
    let SmartArtSwap::Component {
        component,
        design,
        call,
        ..
    } = registry.smartart_component(&process)
    else {
        panic!("chevron1 is mapped")
    };
    assert_eq!((component, design), ("ProcessSteps", "chevron"));
    assert_eq!(
        call.props.get("items"),
        Some(&Prop::List(vec![
            "Plan".into(),
            "Build".into(),
            "Ship".into()
        ]))
    );
    assert_eq!(call.key.as_deref(), Some("d"));
    assert_eq!(
        call.props.get("design"),
        Some(&Prop::String("chevron".into()))
    );
    // A hierarchy keeps its tree; a radial diagram puts its first point in the middle.
    let org = diagram(
        &format!("{LAYOUT}orgChart1"),
        &[("a", "CEO", "doc"), ("b", "CFO", "a"), ("c", "CTO", "a")],
    );
    let SmartArtSwap::Component { call, .. } = registry.smartart_component(&org) else {
        panic!("orgChart1 is mapped")
    };
    assert_eq!(
        call.props.get("items"),
        Some(&Prop::List(vec![object([
            ("text", "CEO".into()),
            ("items", Prop::List(vec!["CFO".into(), "CTO".into()])),
        ])]))
    );
    let hub = diagram(
        &format!("{LAYOUT}radial1"),
        &[("a", "Core", "doc"), ("b", "One", "a"), ("c", "Two", "a")],
    );
    let SmartArtSwap::Component { call, .. } = registry.smartart_component(&hub) else {
        panic!("radial1 is mapped")
    };
    assert_eq!(call.props.get("center"), Some(&Prop::String("Core".into())));
    // A layout the map does not name has no component.
    let other = diagram(&format!("{LAYOUT}gear1"), &[("a", "x", "doc")]);
    assert_eq!(
        registry.smartart_component(&other),
        SmartArtSwap::NoComponent {
            layout: Some(format!("{LAYOUT}gear1"))
        }
    );
    // Every entry names a design its component has.
    for entry in registry.smartart_layouts() {
        assert!(
            registry.design(entry.component, entry.design).is_some(),
            "{entry:?}"
        );
    }
}

/// A deck contract `tag` whose one component role, written as children, accepts `accepts`.
fn holder(tag: &str, accepts: &str) -> String {
    format!(
        r#"{{ "id": "{tag}", "version": 1, "level": "block", "summary": "A holder.", "gallery": "shape", "keywords": [],
  "roles": [{{ "name": "inner", "kind": "component", "required": true, "children": true, "accepts": ["{accepts}"] }}],
  "defaultDesign": "basic" }}"#
    )
}

fn holder_design(tag: &str) -> String {
    format!(
        r#"{{ "component": "{tag}", "id": "basic", "version": 1, "form": {{ "tree": "basic.tsx" }}, "requiresContract": 1 }}"#
    )
}

/// The deck of the holders `pairs`, `(tag, the tag its role accepts)`.
fn holders(pairs: &[(&str, &str)]) -> DeckComponents {
    let files: Vec<(String, String)> = pairs
        .iter()
        .flat_map(|(tag, accepts)| {
            [
                (
                    format!("components/{tag}/component.json"),
                    holder(tag, accepts),
                ),
                (
                    format!("components/{tag}/designs/basic.json"),
                    holder_design(tag),
                ),
                (
                    format!("components/{tag}/designs/basic.tsx"),
                    "export default function Basic() { return null; }".to_string(),
                ),
            ]
        })
        .collect();
    DeckComponents::of_paths(
        Registry::shared(),
        files.iter().map(|(p, t)| (p.as_str(), t.as_bytes())),
    )
}

/// The cycle findings of `deck`, `(file, message)`.
fn cycles(deck: &DeckComponents) -> Vec<(String, String)> {
    deck.findings()
        .iter()
        .filter(|d| d.actual.as_deref() == Some(CONTRACT_INVALID))
        .map(|d| (d.source.as_ref().unwrap().file.clone(), d.message.clone()))
        .collect()
}

/// The sample call of `tag`'s default design in `deck`.
fn sample_of(deck: &DeckComponents, tag: &str) -> Result<Node, String> {
    let registry = Registry::shared();
    let drawing = deck
        .drawing(registry, tag, "basic")
        .expect("the design")
        .expect("it resolves");
    Subject::of_deck(registry, deck, &drawing).sample_call(&SampleSpec::default())
}

#[test]
fn a_contract_whose_component_role_accepts_itself_is_refused_and_has_no_sample() {
    let deck = holders(&[("Loop", "Loop")]);
    assert_eq!(
        cycles(&deck),
        [(
            "components/Loop/component.json".to_string(),
            "its component roles accept a call of itself: Loop → Loop".to_string()
        )]
    );
    let err = sample_of(&deck, "Loop").expect_err("no sample");
    assert!(err.contains("Loop → Loop"), "{err}");
}

#[test]
fn two_contracts_accepting_each_other_are_both_refused_and_have_no_sample() {
    let deck = holders(&[("Ping", "Pong"), ("Pong", "Ping")]);
    assert_eq!(
        cycles(&deck),
        [
            (
                "components/Ping/component.json".to_string(),
                "its component roles accept a call of itself: Ping → Pong → Ping".to_string()
            ),
            (
                "components/Pong/component.json".to_string(),
                "its component roles accept a call of itself: Pong → Ping → Pong".to_string()
            ),
        ]
    );
    let err = sample_of(&deck, "Ping").expect_err("no sample");
    assert!(err.contains("Ping → Pong → Ping"), "{err}");
}

#[test]
fn a_sample_nesting_past_its_limit_stops_with_why() {
    // A chain of ten holders, the last holding a text box: no cycle, and deeper than a sample
    // nests.
    let tags: Vec<String> = (0..10).map(|i| format!("Nest{i}")).collect();
    let pairs: Vec<(&str, &str)> = tags
        .iter()
        .enumerate()
        .map(|(i, t)| {
            (
                t.as_str(),
                tags.get(i + 1).map_or("Callout", String::as_str),
            )
        })
        .collect();
    let deck = holders(&pairs);
    assert_eq!(cycles(&deck), []);
    let err = sample_of(&deck, "Nest0").expect_err("too deep");
    assert!(err.contains("nests calls 8 contracts deep"), "{err}");
}

fn folder() -> BTreeMap<String, Vec<u8>> {
    [
        ("components/Card/component.json", CONTRACT),
        ("components/Card/designs/basic.json", BASIC),
        (
            "components/Card/designs/basic.tsx",
            "export default () => null;",
        ),
        ("components/Card/designs/loud.json", LOUD),
        ("components/Card/strings/ko.ftl", "component = 카드\n"),
        ("slides/summary.tsx", "export default () => null;"),
    ]
    .into_iter()
    .map(|(p, t)| (p.to_string(), t.as_bytes().to_vec()))
    .collect()
}

#[test]
fn an_edit_reads_the_records_it_changed_and_no_other() {
    let registry = Registry::shared();
    let cache = RecordCache::default();
    let mut files = folder();
    let first = DeckComponents::of_files_in(registry, &files, &cache);
    assert_eq!(first.findings(), &[]);
    // The contract, two design records and one strings file.
    assert_eq!(cache.parsed(), 4);

    // The same files, and an edit of a slide: nothing is read, and the components are the
    // ones made before.
    let again = DeckComponents::of_files_in(registry, &files, &cache);
    assert!(Arc::ptr_eq(&first, &again));
    files.insert(
        "slides/summary.tsx".into(),
        b"export default () => 1;".to_vec(),
    );
    let slide = DeckComponents::of_files_in(registry, &files, &cache);
    assert!(Arc::ptr_eq(&first, &slide));
    assert_eq!(cache.parsed(), 4);

    // A design's module is told by its path alone.
    files.insert(
        "components/Card/designs/basic.tsx".into(),
        b"export default () => 2;".to_vec(),
    );
    DeckComponents::of_files_in(registry, &files, &cache);
    assert_eq!(cache.parsed(), 4);

    // One record changes: that record is read, the others are not.
    let louder = LOUD.replace("accent2", "accent4");
    files.insert(
        "components/Card/designs/loud.json".into(),
        louder.into_bytes(),
    );
    let edited = DeckComponents::of_files_in(registry, &files, &cache);
    assert_eq!(cache.parsed(), 5);
    assert_ne!(first.fingerprint("Card"), edited.fingerprint("Card"));

    // Going back to the bytes read before reads nothing, and the result equals one made
    // without the cache.
    files.insert(
        "components/Card/designs/loud.json".into(),
        LOUD.as_bytes().to_vec(),
    );
    let back = DeckComponents::of_files_in(registry, &files, &cache);
    assert_eq!(cache.parsed(), 5);
    let paths = files.iter().map(|(p, b)| (p.as_str(), b.as_slice()));
    assert_eq!(*back, DeckComponents::of_paths(registry, paths));
}

#[test]
fn a_record_that_breaks_the_format_is_read_once_too() {
    let registry = Registry::shared();
    let cache = RecordCache::default();
    let mut files = folder();
    files.insert(
        "components/Card/designs/loud.json".into(),
        b"{ not json".to_vec(),
    );
    let first = DeckComponents::of_files_in(registry, &files, &cache);
    let broken = first.findings().len();
    assert!(broken > 0);
    files.insert(
        "slides/summary.tsx".into(),
        b"export default () => 3;".to_vec(),
    );
    let second = DeckComponents::of_files_in(registry, &files, &cache);
    assert_eq!(second.findings().len(), broken);
    assert_eq!(cache.parsed(), 4);
}
