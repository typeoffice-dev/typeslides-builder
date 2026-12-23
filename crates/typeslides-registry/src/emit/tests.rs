use std::path::Path;

use serde_json::{Map, Value, json};

use super::*;
use crate::RESERVED_NAMES;
use crate::{PRESENTATION_COMPONENTS, PRESENTATION_RECORDS};
use typecore_registry::write::Target;

#[test]
fn the_committed_files_are_current() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/components");
    for (file, content) in generated(&Registry::new(&PRESENTATION_COMPONENTS)) {
        let committed = std::fs::read_to_string(dir.join(&file)).unwrap_or_default();
        assert!(
            committed == content,
            "packages/components/{file} is stale: run `cargo run -p typeslides-registry --example generate`"
        );
    }
}

#[test]
fn the_committed_library_files_are_current() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/library");
    for (file, content) in generated_library(&Registry::new(&PRESENTATION_COMPONENTS)) {
        let committed = std::fs::read_to_string(dir.join(&file)).unwrap_or_default();
        assert!(
            committed == content,
            "packages/library/{file} is stale: run `cargo run -p typeslides-registry --example generate`"
        );
    }
}

#[test]
fn the_committed_model_rules_are_current() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-model");
    for (file, content) in generated_model(&Registry::new(&PRESENTATION_COMPONENTS)) {
        let committed = std::fs::read_to_string(dir.join(&file)).unwrap_or_default();
        assert!(
            committed == content,
            "crates/typeslides-model/{file} is stale: run `cargo run -p typeslides-registry --example generate`"
        );
    }
}

#[test]
fn every_reserved_name_is_declared_in_one_entry() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let mut files = generated(&registry);
    files.extend(
        generated_library(&registry)
            .into_iter()
            .map(|(path, text)| (format!("library/{path}"), text)),
    );
    let structure = PRESENTATION_RECORDS.structure.iter().map(|r| &r.name);
    for name in RESERVED_NAMES.iter().chain(structure) {
        let declaring: Vec<&str> = files
            .iter()
            .filter(|(path, text)| {
                path.ends_with(".d.ts") && text.contains(&format!("export declare const {name}:"))
            })
            .map(|(path, _)| path.as_str())
            .collect();
        assert_eq!(declaring.len(), 1, "{name} is declared in {declaring:?}");
    }
}

fn generated_json(registry: &Registry, path: &str) -> serde_json::Value {
    let files = generated(registry);
    let (_, text) = files.iter().find(|(p, _)| p == path).unwrap();
    serde_json::from_str(text).unwrap()
}

#[test]
fn every_card_fits_in_twenty_one_hundred_characters() {
    let cards = generated_json(
        &Registry::new(&PRESENTATION_COMPONENTS),
        "catalog/cards.json",
    );
    let over: Vec<String> = cards
        .as_array()
        .unwrap()
        .iter()
        .map(|card| {
            (
                card["name"].clone(),
                serde_json::to_string(card).unwrap().chars().count(),
            )
        })
        .filter(|(_, size)| *size > CARD_CHARS)
        .map(|(name, size)| format!("{name} takes {size}"))
        .collect();
    assert!(
        over.is_empty(),
        "{} cards pass 2,100 characters: {over:?}",
        over.len()
    );
}

#[test]
fn every_schema_prop_is_on_its_card_or_folded_into_the_details() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let cards = generated_json(&registry, "catalog/cards.json");
    let details = generated_json(&registry, "catalog/card-details.json");
    let mut wrong = Vec::new();
    for card in cards.as_array().unwrap() {
        let name = card["name"].as_str().unwrap();
        let props = &card["props"];
        if props["source"] != "schema" {
            continue;
        }
        // The props' schema type is written beside them when it is not the card's own.
        let ct = props["schemaType"]
            .as_str()
            .or(card["schemaType"].as_str())
            .unwrap();
        let t = registry.type_of(ct).unwrap();
        let folded = details.get(name);
        for (prop, target) in typecore_registry::write::prop_names(&t).iter().cloned() {
            let on_card = props["props"].get(&prop);
            let in_details = folded.and_then(|f| f.get(&prop));
            let choice = match target {
                Target::Variant(i, _) => {
                    props["choices"].get(typecore_registry::write::prop_name(t.fields[i].field))
                }
                Target::Field(_) => None,
            };
            // A prop is on its card, folded with its full entry in the details (an enum by
            // its simple type and `values`, a choice variant under `choices`), never both
            // missing and never a variant listed beside its folded choice.
            let ok = match (on_card, in_details, choice) {
                (Some(_), None, None) => true,
                (Some(entry), Some(full), None) => {
                    entry.get("values").is_some() && full["type"] != entry["type"]
                }
                (None, Some(_), Some(_)) => true,
                _ => false,
            };
            if !ok {
                wrong.push(format!("{name}.{prop}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn every_narrowed_attribute_is_a_string_attribute_of_its_type() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    for n in narrowed::NARROWED {
        let t = registry
            .type_of(n.ct)
            .unwrap_or_else(|| panic!("{} is no complex type", n.ct));
        let field = t
            .fields
            .iter()
            .find(|f| f.kind == FieldKind::Attribute && f.xml == n.attribute)
            .unwrap_or_else(|| panic!("{} has no attribute {}", n.ct, n.attribute));
        assert_eq!(
            field.value, "String",
            "{}@{} is not a string, so a list of strings does not narrow it",
            n.ct, n.attribute
        );
        let distinct: BTreeSet<&&str> = n.values.iter().collect();
        assert!(
            !n.values.is_empty() && distinct.len() == n.values.len(),
            "{}@{} lists no value, or one twice",
            n.ct,
            n.attribute
        );
    }
}

#[test]
fn the_preset_transition_takes_the_presets_the_writer_keeps() {
    let presets = crate::transition::PRESETS
        .iter()
        .map(|p| format!("{p:?}"))
        .collect::<Vec<_>>()
        .join(" | ");
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    // The declaration generic over the unit mode takes any string in file units, as the
    // primitive entries hold what is read from a file, and only the presets in authored units.
    assert!(registry.schema_typescript().contains(&format!(
        "  prst?: U extends \"file\" ? string : {presets};\n"
    )));
    let cards = generated_json(&registry, "catalog/cards.json");
    let card = cards
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "PresetTransition")
        .unwrap();
    assert_eq!(card["props"]["props"]["prst"]["type"], presets);
}

#[test]
fn fields_at_follows_the_props_that_write_elements_to_the_props_interface_of_their_type() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let line = registry.fields_of("a:CT_LineProperties").unwrap();
    assert_eq!(
        registry.fields_at("a:CT_ShapeProperties", &["ln"]).as_ref(),
        Some(&line)
    );
    // A component's prop: Picture takes `spPr` over its schema type.
    assert_eq!(
        registry.prop_fields("Picture", &["spPr", "ln"]).as_ref(),
        Some(&line)
    );
    let w = line.iter().find(|f| f.name == "w").unwrap();
    assert_eq!(w.ts, "Length");
    assert!(w.optional);
    assert_eq!(w.doc, "`a:CT_LineProperties@w`");
    // Every field is a member of the props interface, written as the interface writes it.
    let schema = registry.schema_typescript();
    let interface = schema
        .split("export interface ")
        .find(|i| i.starts_with("LinePropertiesProps<"))
        .unwrap();
    for f in &line {
        assert!(
            interface.contains(&format!(
                "  /** {} */\n  {}{}:",
                f.doc,
                f.name,
                if f.optional { "?" } else { "" }
            )),
            "{f:?}"
        );
    }
    // A key that writes no element leads nowhere.
    assert_eq!(registry.fields_at("a:CT_LineProperties", &["w"]), None);
}

#[test]
fn a_patterns_schema_carries_its_capacity_and_states_no_reference() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let kpi = registry.contract("KpiRow").expect("the figure row");
    let schema: serde_json::Value =
        serde_json::from_str(&structured::contract_schema(&registry, kpi)).expect("JSON");
    // A text's most characters, on the schema or on its text form.
    let most = |v: &serde_json::Value| {
        v["maxLength"].as_u64().or_else(|| {
            v["anyOf"]
                .as_array()
                .and_then(|forms| forms.iter().find_map(|f| f["maxLength"].as_u64()))
        })
    };
    let metrics = &schema["properties"]["metrics"];
    assert_eq!(
        (metrics["minItems"].as_u64(), metrics["maxItems"].as_u64()),
        (Some(1), Some(4))
    );
    assert_eq!(most(&schema["properties"]["title"]), Some(60));
    assert_eq!(most(&metrics["items"]["properties"]["value"]), Some(12));
    assert!(!schema.to_string().contains("$ref"), "{schema:#}");
    // A component role as children: one of the accepted components with its roles.
    let evidence = registry
        .contract("EvidenceSummary")
        .expect("evidence and summary");
    let schema: serde_json::Value =
        serde_json::from_str(&structured::contract_schema(&registry, evidence)).expect("JSON");
    let forms = schema["properties"]["children"]["anyOf"]
        .as_array()
        .expect("the accepted components");
    assert!(forms.iter().any(|f| {
        f["properties"]["component"]["const"] == "BarChart"
            && f["properties"]["props"]["properties"]
                .get("series")
                .is_some()
            && f["properties"]["props"]["properties"]
                .get("grouping")
                .is_none()
    }));
}

#[test]
fn a_card_past_its_size_gives_its_design_list_away_before_its_contract() {
    let designs = |n: usize| -> Value {
        (0..n)
            .map(|i| json!({ "id": format!("design{i:02}"), "renders": ["title", "description"] }))
            .collect()
    };
    let card = |roles: usize, designs: Value| {
        json!({
            "name": "Big",
            "contract": {
                "gallery": "text",
                "roles": (0..roles).map(|i| (format!("role{i}"), json!("text"))).collect::<Map<_, _>>(),
                "designs": designs,
            }
        })
    };
    let fold = |card: Value| {
        let Value::Object(mut card) = card else {
            unreachable!()
        };
        let mut folded = Map::new();
        catalog::fold_to_size(&mut card, &mut folded);
        (card, folded)
    };
    // A card that fits keeps everything.
    let (kept, folded) = fold(card(3, designs(2)));
    assert!(folded.is_empty());
    assert!(kept["contract"]["designs"].is_array());
    // A long design list moves out and the roles stay.
    let (kept, folded) = fold(card(3, designs(40)));
    assert_eq!(folded["designs"].as_array().map(Vec::len), Some(40));
    assert!(kept["contract"].get("designs").is_none());
    assert!(kept["contract"]["roles"].is_object());
    assert!(!folded.contains_key("contract"));
    // A contract that is long without its designs moves out too.
    let (kept, folded) = fold(card(200, designs(40)));
    assert!(folded.contains_key("designs") && folded.contains_key("contract"));
    assert!(kept.get("contract").is_none());
}

#[test]
fn a_card_past_its_size_keeps_its_advanced_props_by_name_and_type() {
    let card = |props: usize| {
        let entry = |i: usize, group: Option<&str>| {
            let mut entry = json!({
                "name": format!("prop{i:02}"),
                "type": "Percent",
                "description": "What the prop says, in a sentence as long as one of them is.",
            });
            if let Some(group) = group {
                entry["group"] = json!(group);
            }
            entry
        };
        let mut all = vec![entry(0, Some("required")), entry(1, None)];
        all.extend((2..props).map(|i| entry(i, Some("advanced"))));
        json!({ "name": "Big", "props": { "source": "declared", "props": all } })
    };
    let fold = |card: Value| {
        let Value::Object(mut card) = card else {
            unreachable!()
        };
        let mut folded = Map::new();
        catalog::fold_to_size(&mut card, &mut folded);
        (card, folded)
    };
    let (kept, folded) = fold(card(4));
    assert!(folded.is_empty());
    assert!(kept["props"]["props"][3]["description"].is_string());
    let (kept, folded) = fold(card(20));
    let props = kept["props"]["props"].as_array().expect("the props");
    assert_eq!(props.len(), 20);
    assert!(props[..2].iter().all(|p| p["description"].is_string()));
    assert_eq!(
        props[2],
        json!({ "name": "prop02", "type": "Percent", "group": "advanced" })
    );
    assert_eq!(folded.len(), 18);
    assert!(folded["prop02"]["description"].is_string());
}

#[test]
fn every_library_card_lists_its_designs_on_the_card_or_in_the_details() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let cards = generated_json(&registry, "catalog/cards.json");
    let details = generated_json(&registry, "catalog/card-details.json");
    let mut wrong = Vec::new();
    for contract in registry.contracts() {
        let card = cards
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == contract.id)
            .unwrap();
        let want: Vec<&str> = registry.designs(contract.id).iter().map(|d| d.id).collect();
        let listed = |v: &Value| -> Vec<String> {
            v.as_array()
                .map(|a| a.iter().map(|d| d["id"].as_str().unwrap().into()).collect())
                .unwrap_or_default()
        };
        let on_card = card["contract"]["designs"].clone();
        let folded = details[contract.id]["designs"].clone();
        let in_details = details[contract.id]["contract"]["designs"].clone();
        let got = [on_card, folded, in_details]
            .iter()
            .map(listed)
            .find(|l| !l.is_empty())
            .unwrap_or_default();
        if got != want {
            wrong.push(format!(
                "{}: card lists {got:?}, registry has {want:?}",
                contract.id
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
