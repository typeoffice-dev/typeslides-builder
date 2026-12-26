//! What a swap to another component carries of a call (`docs/design/component-model.md`,
//! 「바꾸기」): the version it puts in, the place the block keeps, the tag of the deck's own
//! component, the mappings it refuses, what each component a call can become is offered with, a
//! preview of it, and the files one swap reads and writes.

use std::collections::BTreeMap;

use crate::call_frame::{drawn_at, nameless, summary};
use crate::common::{app_fonts, applied};
use crate::design_offers::Only;
use crate::previews::slide_xml;
use crate::swap_edits::{
    MAPPED, Mapped, SUMMARY, deck_with_components, mapped_deck, path_of, replaced, through_memo,
    tree,
};
use typecore_doc::{Changed, Files};
use typecore_lang::QueryError;
use typecore_lang::ast::{AstEdit, lower, node_at};
use typeslides_doc::{ENTRY, Memo, build};
use typeslides_lang::{
    ComponentOffers, ComponentSwap, DesignOffer, SLIDES_LANG, call_frame, component_offers,
    component_swap_sources, mapped_components, swap_component_edits,
};
use typeslides_registry::Registry;
use typeslides_registry::contract::DeckComponents;
use typeslides_registry::pins::{CONFIG, Pins};

/// The place on the summary slide where a test writes a call of its own.
const DATE: &str = "      <DateTime key=\"date\" />";

/// The last part of the record of the deck's component `Card`, before which it takes mappings.
const CARD_END: &str = "  \"defaultDesign\": \"basic\"";

const CARD_RECORD: &str = "components/Card/component.json";

/// The mapping test deck's call of `component`.
fn mapped(component: &str) -> &'static Mapped {
    let entry = MAPPED.iter().find(|m| m.component == component);
    entry.expect("a component the library maps to others")
}

/// The swap of the call `key` of `component` to `target`, drawn through its default design.
fn swapped(
    files: &Files,
    (component, key): (&str, &str),
    target: &str,
) -> Result<ComponentSwap, QueryError> {
    let registry = Registry::shared();
    let components = DeckComponents::of_files(registry, files);
    let root = tree(files);
    let call = path_of(&root, component, key);
    swap_component_edits(registry, &components, files, &root, &call, target, None)
}

/// What the call `key` of `component` can become.
fn offers(files: &Files, (component, key): (&str, &str)) -> ComponentOffers {
    let registry = Registry::shared();
    let components = DeckComponents::of_files(registry, files);
    let root = tree(files);
    let call = path_of(&root, component, key);
    component_offers(registry, &components, files, &root, &call).expect("the call's components")
}

/// `files` after `swap`, whose one slide is written again as the full build writes it.
fn built_after(files: &Files, swap: &ComponentSwap) -> Files {
    let mut memo = Memo::default();
    memo.build(files, ENTRY, None, &Changed::All)
        .expect("the deck builds");
    let mut after = files.clone();
    through_memo(&mut memo, &mut after, &swap.edits, 1);
    after
}

/// The line of the summary slide that calls the block `key`.
fn call_of(files: &Files, key: &str) -> String {
    let text = String::from_utf8(files[SUMMARY].clone()).expect("UTF-8");
    let named = format!("key=\"{key}\"");
    let line = text.lines().find(|l| l.contains(&named));
    line.unwrap_or_else(|| panic!("no call {key} in {text}"))
        .trim()
        .to_string()
}

/// The deck with a component `Card` of its own, whose contract declares `mappings`.
fn deck_mapping(mappings: &str) -> Files {
    let end = format!("  \"mappings\": {mappings},\n{CARD_END}");
    replaced(deck_with_components(), CARD_RECORD, CARD_END, &end)
}

/// The versions `swap` pins.
fn pinned(swap: &ComponentSwap) -> Vec<(&str, u32)> {
    let pins = swap.edits.iter().filter_map(|e| match e {
        AstEdit::SetLibraryPins { pins } => Some(pins),
        _ => None,
    });
    pins.flatten()
        .map(|p| (p.key.as_str(), p.version))
        .collect()
}

#[test]
fn a_component_new_to_the_deck_enters_at_its_newest_version_and_one_it_calls_at_the_decks() {
    let steps = mapped("ProcessSteps");
    let call = (steps.component, steps.key);
    let newest = Registry::shared().newest_pins().to_json();
    let mut others: BTreeMap<String, u32> = serde_json::from_str(&newest).expect("the pins read");
    let cycle = others.remove("Cycle").expect("a cycle's pin");
    let others = serde_json::to_string(&others).expect("the pins are written");

    // No version pinned and no call of it in the deck: the swap pins the version it writes for.
    let files = mapped_deck(steps, Some(&others));
    let swap = swapped(&files, call, "Cycle").expect("the swap");
    assert_eq!(pinned(&swap), [("Cycle", cycle)]);
    let after = built_after(&files, &swap);
    let config: serde_json::Value = serde_json::from_slice(&after[CONFIG]).expect("the config");
    assert_eq!(config["library"]["Cycle"], cycle, "{config:#}");
    assert_eq!(config["library"]["ProcessSteps"], 2, "{config:#}");

    // A deck that pins the target goes on building it at its pin.
    let swap = swapped(&mapped_deck(steps, None), call, "Cycle").expect("the swap");
    assert!(pinned(&swap).is_empty(), "{:?}", swap.edits);

    // A call of it that the deck builds at the first version would change with a pin.
    let beside = format!("      {}\n{DATE}", mapped("Cycle").call);
    let files = replaced(files, SUMMARY, DATE, &beside);
    let swap = swapped(&files, call, "Cycle").expect("the swap");
    assert!(pinned(&swap).is_empty(), "{:?}", swap.edits);
    built_after(&files, &swap);
}

#[test]
fn a_component_maps_to_those_its_contract_names_at_the_version_the_deck_builds() {
    let registry = Registry::shared();
    let of = |files: &Files, component: &str| {
        let components = DeckComponents::of_files(registry, files);
        mapped_components(registry, &components, &Pins::of_files(files), component)
    };
    let steps = mapped("ProcessSteps");
    assert_eq!(
        of(&mapped_deck(steps, None), steps.component),
        ["Cycle", "BulletList"]
    );
    // The first version of the contract, which a deck that pins none builds by, maps to none.
    let unpinned = mapped_deck(steps, Some("{}"));
    assert!(of(&unpinned, steps.component).is_empty());
    assert!(of(&unpinned, "NumberBadge").is_empty());
    assert!(of(&unpinned, "Shape").is_empty(), "no contract");

    let card = deck_mapping(
        r#"[{ "target": "Nowhere", "pairs": [] }, { "target": "Cover", "pairs": [["title", "title"]] }, { "target": "KpiTile", "pairs": [["title", "label"]] }]"#,
    );
    // Neither a component nothing declares nor a slide pattern.
    assert_eq!(of(&card, "Card"), ["KpiTile"]);
}

#[test]
fn a_block_keeps_its_place_where_the_target_takes_no_frame() {
    let files = deck_mapping(
        r#"[{ "target": "KpiTile", "pairs": [["title", "label"], ["note", "value"]] }]"#,
    );
    let turned = replaced(
        files,
        SUMMARY,
        "width: \"8cm\", height: \"3cm\" }} title=\"Revenue\"",
        "width: \"8cm\", height: \"3cm\", rotation: \"15deg\" }} title=\"Revenue\"",
    );
    let swap = swapped(&turned, ("Card", "card"), "KpiTile").expect("the swap");
    assert_eq!(swap.removed, ["ring", "frame.rotation"]);
    assert_eq!(
        (swap.from.as_str(), swap.design.as_str()),
        ("basic", "basic")
    );
    let after = built_after(&turned, &swap);
    let call = call_of(&after, "card");
    for written in [
        "<KpiTile ",
        "position=\"absolute\"",
        "inset=\"9cm auto auto 10cm\"",
        "width=\"8cm\"",
        "label=\"Revenue\"",
        "value=\"Up\"",
    ] {
        assert!(call.contains(written), "no {written} in {call}");
    }
    // The tile is as high as its content, so the height of the frame is not written.
    for left in ["frame", "ring", "height"] {
        assert!(!call.contains(left), "{left} stays in {call}");
    }
    let built = build(&after, ENTRY, Some(&app_fonts())).expect("the swapped deck builds");
    let root = tree(&after);
    let path = path_of(&root, "KpiTile", "card");
    let path = &node_at(&root, &path).expect("the tile").path;
    let stands = call_frame(&built, summary(&built), &root, path).expect("the tile's frame");
    let cm = 360_000;
    assert_eq!((stands.x, stands.y, stands.cx), (10 * cm, 9 * cm, 8 * cm));
}

/// A deck component of the shape of `Card` under other names, and what it is drawn by.
const PANEL: [(&str, &str); 3] = [
    (
        "components/Panel/component.json",
        r#"{
  "id": "Panel",
  "version": 1,
  "level": "block",
  "label": "Panel",
  "summary": "A heading over a text.",
  "gallery": "shape",
  "keywords": ["panel"],
  "roles": [
    { "name": "heading", "kind": "text", "required": true, "type": "string", "description": "The heading." },
    { "name": "text", "kind": "text", "required": true, "type": "string", "description": "The text." }
  ],
  "defaultDesign": "plain"
}
"#,
    ),
    (
        "components/Panel/designs/plain.json",
        r#"{ "component": "Panel", "id": "plain", "version": 1, "form": { "tree": "plain.tsx" }, "requiresContract": 1 }
"#,
    ),
    (
        "components/Panel/designs/plain.tsx",
        r#"import { P, R, Shape } from "@typeslides/components";

export default function Panel({ heading, text, frame, name }) {
  return (
    <Shape geometry="rect" frame={frame} name={name}>
      <P><R>{heading}</R></P>
      <P><R>{text}</R></P>
    </Shape>
  );
}
"#,
    ),
];

/// The deck with the components `Card` and `Panel` of its own, the first mapped to the second.
fn deck_with_panel() -> Files {
    let mut files = deck_mapping(
        r#"[{ "target": "Panel", "pairs": [["title", "heading"], ["note", "text"]], "warns": true }]"#,
    );
    for (path, text) in PANEL {
        files.insert(path.into(), text.as_bytes().to_vec());
    }
    let tags = "export const Card = \"Card\";\nexport const Panel = \"Panel\";\n";
    files.insert("components/index.ts".into(), tags.as_bytes().to_vec());
    files
}

#[test]
fn a_component_of_the_deck_is_written_under_the_tag_the_deck_exports() {
    let files = deck_with_panel();
    let swap = swapped(&files, ("Card", "card"), "Panel").expect("the swap");
    assert_eq!(swap.warning.as_deref(), Some("mapping-Panel"));
    assert_eq!(swap.removed, ["ring"]);
    assert!(pinned(&swap).is_empty(), "{:?}", swap.edits);
    let after = built_after(&files, &swap);
    let text = String::from_utf8_lossy(&after[SUMMARY]).into_owned();
    assert!(
        text.contains("import { Card, Panel } from \"../components\";"),
        "{text}"
    );
    let call = call_of(&after, "card");
    for written in [
        "<Panel ",
        "design=\"plain\"",
        "heading=\"Revenue\"",
        "text=\"Up\"",
        "frame={{ x: \"10cm\", y: \"9cm\", width: \"8cm\", height: \"3cm\" }}",
    ] {
        assert!(call.contains(written), "no {written} in {call}");
    }
}

#[test]
fn a_mapping_that_cannot_carry_the_call_is_refused_and_not_offered() {
    let rows = "    { \"name\": \"rows\", \"kind\": \"list\", \"items\": [{ \"name\": \"lane\", \"kind\": \"text\" }], \"type\": { \"array\": { \"object\": [{ \"name\": \"lane\", \"type\": \"string\" }] } }, \"description\": \"The rows.\" }";
    for (target, pairs, why) in [
        (
            "KpiTile",
            r#"[["title", "label"]]"#,
            "carries nothing of this call to value, which the target requires",
        ),
        (
            "KeyMessage",
            r#"[["title", "body"]]"#,
            "carries title to body, which the target takes another way",
        ),
        (
            "BulletList",
            r#"[["rows", "items"], ["rows-lane", "items-text"]]"#,
            "carries rows-lane to items-text, which writes the items of rows anew",
        ),
        (
            "Cover",
            r#"[["title", "title"]]"#,
            "is between a block of a slide and a slide pattern",
        ),
    ] {
        let files = deck_mapping(&format!(
            r#"[{{ "target": "{target}", "pairs": {pairs} }}]"#
        ));
        let files = replaced(
            files,
            CARD_RECORD,
            "\"description\": \"A note.\" }",
            &format!("\"description\": \"A note.\" }},\n{rows}"),
        );
        let files = replaced(files, SUMMARY, " ring=\"1\"", " rows={[{ lane: \"A\" }]}");
        let refused = swapped(&files, ("Card", "card"), target).expect_err("refused");
        assert!(refused.to_string().contains(why), "{refused}");
        let found = offers(&files, ("Card", "card"));
        assert_eq!(found.component, "Card");
        assert!(found.offers.is_empty(), "{target}: {found:?}");
    }
}

#[test]
fn a_call_is_offered_the_components_that_carry_it_with_what_each_leaves() {
    let design = |id: &str, hidden: &[&str], removed: &[&str]| DesignOffer {
        design: id.to_string(),
        hidden: hidden.iter().map(ToString::to_string).collect(),
        removed: removed.iter().map(ToString::to_string).collect(),
        needs_update: false,
    };
    let pair = |from: &str, to: &str| (from.to_string(), to.to_string());

    // Steps in a ring or as points: the list is carried, the height of a step is left.
    let steps = mapped("ProcessSteps");
    let found = offers(&mapped_deck(steps, None), (steps.component, steps.key));
    assert_eq!(
        (found.component.as_str(), found.design.as_str()),
        ("ProcessSteps", "chevron")
    );
    let named: Vec<&str> = found.offers.iter().map(|o| o.component.as_str()).collect();
    assert_eq!(named, ["Cycle", "BulletList"]);
    for offer in &found.offers {
        assert_eq!(
            offer.warning,
            Some(format!("mapping-{}", offer.component)),
            "{offer:?}"
        );
        assert_eq!(offer.roles, [pair("items", "items")]);
        assert!(offer.dropped.is_empty(), "{offer:?}");
        assert_eq!(offer.designs, [design("basic", &[], &["stepHeight"])]);
    }

    // A chart as another kind: a pie draws the first series alone, and says so before the swap.
    let files = deck_with_components();
    let found = offers(&files, ("BarChart", "revenue"));
    let pie = found.offers.iter().find(|o| o.component == "PieChart");
    let pie = pie.expect("a pie chart");
    assert_eq!(pie.warning.as_deref(), Some("mapping-PieChart"));
    assert_eq!(
        pie.roles,
        [
            pair("title", "title"),
            pair("categories", "categories"),
            pair("series", "series")
        ]
    );
    assert_eq!(pie.designs, [design("basic", &["series[1]"], &[])]);
    let line = found.offers.iter().find(|o| o.component == "LineChart");
    let line = line.expect("a line chart");
    assert_eq!(line.warning, None);
    assert_eq!(line.designs, [design("basic", &[], &[])]);

    // What the author wrote as the call's children is carried as the target's children.
    let remark = mapped("Callout");
    let found = offers(&mapped_deck(remark, None), (remark.component, remark.key));
    assert_eq!(found.offers.len(), 1, "{found:?}");
    assert_eq!(found.offers[0].roles, [pair("body", "body")]);

    // A component that maps to none is offered none.
    let tile = offers(&files, ("KpiTile", "kpi"));
    assert!(tile.offers.is_empty(), "{tile:?}");
}

/// The edits of a swap are those `typeslides edit` lowers over the whole deck, made from the
/// module the call is written in, the config, the variant files whose keys name the call, for a
/// component of the deck its record and the module that exports its tag, and for a call a
/// design of the deck draws that design's module and what it imports.
#[test]
fn a_swap_reads_the_files_of_its_call_and_of_the_component_it_becomes() {
    let registry = Registry::shared();
    let variant = "variants/audience/exec.json";
    let axis = r#"{ "variants": { "audience": [{ "id": "exec", "label": "Executives" }] },"#;
    let varied = |files: Files, key: &str| {
        let mut files = replaced(files, CONFIG, "{", axis);
        let values = format!(
            r#"{{ "values": {{ "slides/summary.tsx#default/Slide[\"summary\"]/{key}": "22cm" }} }}"#
        );
        files.insert(variant.into(), values.into_bytes());
        files
    };
    let steps = mapped("ProcessSteps");
    let library = varied(mapped_deck(steps, None), r#"ProcessSteps[\"steps\"]@width"#);
    let own = varied(deck_with_panel(), r#"Card[\"card\"]@note"#);
    let drawing = "components/Card/designs/basic.tsx";
    let own = replaced(own, drawing, "geometry=\"rect\"", "geometry={SHAPE}");
    let shape = "import { SHAPE } from \"../shape\";\nimport {";
    let mut own = replaced(own, drawing, "import {", shape);
    own.insert(
        "components/Card/shape.ts".into(),
        b"export const SHAPE = \"rect\";\n".to_vec(),
    );
    for (files, call, target, more, key) in [
        (
            library,
            (steps.component, steps.key),
            "Cycle",
            &[][..],
            r#"Cycle[\"steps\"]@width"#,
        ),
        (
            own,
            ("Card", "card"),
            "Panel",
            &[
                drawing,
                "components/Card/shape.ts",
                "components/Panel/component.json",
                "components/Panel/designs/plain.tsx",
                "components/index.ts",
            ][..],
            r#"Panel[\"card\"]@text"#,
        ),
    ] {
        let read: Vec<&str> = [SUMMARY, CONFIG, variant]
            .into_iter()
            .chain(more.iter().copied())
            .collect();
        let components = DeckComponents::of_files(registry, &files);
        let root = tree(&files);
        let element = path_of(&root, call.0, call.1);
        let only = Only {
            files: &files,
            read: &read,
        };
        let made =
            component_swap_sources(registry, &components, &only, &root, &element, target, None)
                .expect("the swap");
        let whole =
            swap_component_edits(registry, &components, &files, &root, &element, target, None)
                .expect("the swap over the whole deck");
        assert_eq!(made.swap, whole);
        let mut lowered =
            lower(&SLIDES_LANG, &files, Some(&root), &whole.edits).expect("the edits lower");
        lowered.extend(whole.rekeys);
        assert_eq!(made.edits, lowered, "{target}");
        let after = applied(&files, &made.edits);
        let values = String::from_utf8_lossy(&after[variant]).into_owned();
        assert!(values.contains(key), "no {key} in {values}");
        build(&after, ENTRY, None).expect("the swapped deck builds");
    }
}

/// Each call of the mapping tests drawn as every component it maps to, where its block stands,
/// is what the deck draws of it after the swap.
#[test]
fn a_preview_of_another_component_draws_what_the_deck_draws_after_the_swap() {
    let registry = Registry::shared();
    let (first, others) = MAPPED.split_first().expect("a call");
    let files = others
        .iter()
        .fold(mapped_deck(first, None), |files, entry| {
            let beside = format!("      {}\n{DATE}", entry.call);
            replaced(files, SUMMARY, DATE, &beside)
        });
    let fonts = app_fonts();
    let root = tree(&files);
    let built = build(&files, ENTRY, Some(&fonts)).expect("the deck builds");
    let slide = summary(&built);
    let components = DeckComponents::of_files(registry, &files);
    let most = MAPPED.iter().map(|m| m.pairs.len()).max().unwrap_or(0);
    for round in 0..most {
        let turns = MAPPED
            .iter()
            .filter_map(|m| Some((m, m.pairs.get(round)?.0)));
        let mut edits = Vec::new();
        let mut shown = Vec::new();
        for (entry, target) in turns {
            let element = path_of(&root, entry.component, entry.key);
            let swap =
                swap_component_edits(registry, &components, &files, &root, &element, target, None)
                    .expect("the swap");
            let path = &node_at(&root, &element).expect("the call").path;
            let frame = call_frame(&built, slide, &root, path);
            let design = (target, element.as_str(), swap.design.as_str());
            let (drawn, stands, _) = drawn_at(&files, &root, design, frame);
            shown.push((entry, target, drawn, stands));
            edits.extend(swap.edits);
        }
        let lowered = lower(&SLIDES_LANG, &files, Some(&root), &edits).expect("the edits lower");
        let after = applied(&files, &lowered);
        let became = tree(&after);
        let after = build(&after, ENTRY, Some(&fonts)).expect("the swapped deck builds");
        let deck = nameless(&slide_xml(&after, slide));
        for (entry, target, drawn, stands) in shown {
            let at = format!("{} as {target}", entry.component);
            assert!(!drawn.is_empty(), "{at} draws nothing");
            for shape in &drawn {
                assert!(
                    deck.contains(shape),
                    "{at} draws {shape}\nwhich the deck does not: {deck:#?}"
                );
            }
            // A call that states its own frame has none of the layout.
            let path = path_of(&became, target, entry.key);
            let path = &node_at(&became, &path).expect("the call").path;
            if let Some(there) = call_frame(&after, slide, &became, path) {
                assert_eq!(stands, Some(there), "{at}");
            }
        }
    }
}
