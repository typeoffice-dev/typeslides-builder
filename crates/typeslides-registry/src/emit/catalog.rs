//! The catalog files: the index of the authoring tier, a detail card per component, the
//! child rules, and the plan file's schema.

use std::collections::BTreeMap;
use std::mem;

use serde_json::{Map, Value, json};
use typecore_ooxml::FieldKind;

use super::narrowed;
use super::ts::{Ctx, qualify, render};
use super::{CONVENIENCE, Target, prop_names, simple_binding, ts_value};
use crate::Registry;
use crate::contract::{ComponentContract, DesignForm};
use crate::meta::{Accept, ChildRule, ComponentMeta, PropGroup, PropMeta, PropSource, Tier};
use typecore_registry::queries::Accepted;
use typecore_registry::write::prop_name;

/// Types as a card writes them: authored units, no namespace prefix.
const CARD: Ctx = Ctx {
    prefix: "",
    mode: "",
};

fn pretty(value: &Value) -> String {
    format!("{value:#}\n")
}

/// `catalog/index.json`: every authoring component's category, name and summary, by
/// category.
fn index(metas: &[ComponentMeta]) -> Value {
    let mut entries: Vec<&ComponentMeta> =
        metas.iter().filter(|m| m.tier == Tier::Authoring).collect();
    entries.sort_by(|a, b| (a.category, &a.name).cmp(&(b.category, &b.name)));
    Value::Array(
        entries
            .iter()
            .map(|m| {
                json!({
                    "category": m.category.as_str(),
                    "name": m.name,
                    "summary": m.summary,
                })
            })
            .collect(),
    )
}

/// What a slot accepts: a component by its name, a complex type's fields, or one of the
/// lower-case kinds (`text`, `shapeTree`, `unlaidShapeTree`, `laidOut`, `effects`, `parent`).
fn accept_json(a: &Accept) -> Value {
    match a {
        Accept::Component(c) => json!(c),
        Accept::Fields(ct) => json!({ "fields": ct }),
        Accept::ShapeTree => json!("shapeTree"),
        Accept::UnlaidShapeTree => json!("unlaidShapeTree"),
        Accept::LaidOut => json!("laidOut"),
        Accept::Effects => json!("effects"),
        Accept::Parent => json!("parent"),
        Accept::Text => json!("text"),
    }
}

/// A child rule as `child-rules.json` writes it: the rule and the components and text it
/// resolves to.
fn rule_json(rule: &ChildRule, accepted: &Accepted) -> Value {
    let mut out = rule_shape(rule, accepted);
    if let Value::Object(o) = &mut out {
        o.insert("components".into(), json!(accepted.components));
    }
    out
}

/// A child rule as a card writes it: the rule, `text` when it takes text, and a schema rule's
/// type when it is not the card's; a slot leaves out `min` when it is 0. The components it
/// resolves to, and the parents that take a component, are in `child-rules.json`.
fn card_rule(rule: &ChildRule, accepted: &Accepted, card_ct: Option<&str>) -> Value {
    let mut out = rule_shape(rule, accepted);
    let Some(o) = out.as_object_mut() else {
        return out;
    };
    if !accepted.text {
        o.remove("text");
    }
    if card_ct.is_some() && o.get("schemaType").and_then(Value::as_str) == card_ct {
        o.remove("schemaType");
    }
    for slot in o
        .get_mut("slots")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if let (true, Some(s)) = (slot["min"] == json!(0), slot.as_object_mut()) {
            s.remove("min");
        }
    }
    out
}

/// A child rule's kind, its schema type or slots, and whether it takes text.
fn rule_shape(rule: &ChildRule, accepted: &Accepted) -> Value {
    let mut out = Map::new();
    let kind = match rule {
        ChildRule::Schema(ct) => {
            out.insert("schemaType".into(), json!(ct));
            "schema"
        }
        ChildRule::Slots(slots) => {
            out.insert(
                "slots".into(),
                Value::Array(
                    slots
                        .iter()
                        .map(|s| {
                            let mut slot = json!({
                                "name": s.name,
                                "accept": s.accept.iter().map(accept_json).collect::<Vec<_>>(),
                                "min": s.min,
                            });
                            // A slot the accepted component's card describes has no description.
                            if !s.description.is_empty() {
                                slot["description"] = json!(s.description);
                            }
                            // A slot without `max` takes any number.
                            if let Some(max) = s.max {
                                slot["max"] = json!(max);
                            }
                            slot
                        })
                        .collect(),
                ),
            );
            "slots"
        }
        ChildRule::Text => "text",
        ChildRule::None => "none",
    };
    out.insert("rule".into(), json!(kind));
    out.insert("text".into(), json!(accepted.text));
    Value::Object(out)
}

fn declared_json(registry: &Registry, p: &PropMeta) -> Value {
    let mut out = Map::new();
    out.insert("name".into(), json!(p.name));
    out.insert("type".into(), json!(render(registry, &p.ts, CARD)));
    // A prop is common unless its card says otherwise.
    if p.group != PropGroup::Common {
        out.insert("group".into(), json!(p.group.as_str()));
    }
    if let Some(u) = p.unit {
        out.insert("unit".into(), json!(u.as_str()));
    }
    if let Some(r) = p.range {
        out.insert("range".into(), json!({ "min": r.min, "max": r.max }));
    }
    if let Some(d) = p.default {
        let value: Value = serde_json::from_str(d).unwrap_or_else(|_| json!(d));
        out.insert("default".into(), value);
    }
    if let Some(v) = p.deck_values {
        out.insert("deckValues".into(), json!(v.as_str()));
    }
    out.insert("description".into(), json!(p.description));
    Value::Object(out)
}

/// What a card folds: an enum prop whose simple type lists more than `tokens` tokens is
/// written by the simple type's name and its token count, and the variants of a choice with
/// more than `variants` variants by the choice's name and its variant count.
#[derive(Clone, Copy)]
struct Fold {
    tokens: usize,
    variants: usize,
}

const FOLD: Fold = Fold {
    tokens: 11,
    variants: 40,
};

/// A component's schema props as its card lists them, by name; the choices it folds, by name
/// with their variant counts; and the full entries of the props it folds, by name, for
/// `catalog/card-details.json`.
#[derive(Default)]
struct SchemaProps {
    card: Map<String, Value>,
    choices: Map<String, Value>,
    folded: Map<String, Value>,
}

/// The schema props of a complex type's component as a card lists them, by name: type,
/// `required` when it is, and the XML it writes within the card's schema type (`@marL` for
/// an attribute, `a:lnSpc` for an element) unless the name gives it; then the convenience
/// props with what they write. An enum prop past the [`Fold`] is written by its simple type
/// and `values`, and the variants of a choice past it are left to `choices`; the full entries
/// of both are in `folded`.
fn schema_props(registry: &Registry, ct: &str, fold: Fold) -> SchemaProps {
    let Some(t) = registry.type_of(ct) else {
        return SchemaProps::default();
    };
    let token_bindings = typeslides_model::schema::token_bindings();
    let mut tokens = BTreeMap::new();
    for b in &token_bindings {
        tokens.entry(b.rust).or_insert_with(Vec::new).push(b);
    }
    let module = ct.split(':').next().unwrap_or_default();
    let names = prop_names(&t);
    let variants = |i: usize| {
        names
            .iter()
            .filter(|(_, target)| matches!(target, Target::Variant(f, _) if *f == i))
            .count()
    };
    let mut out = SchemaProps::default();
    for (name, target) in names.iter() {
        let (value, element, xml, attribute, required) = match *target {
            Target::Field(i) => {
                let f = &t.fields[i];
                if f.kind == FieldKind::Choice {
                    out.card.insert(name.clone(), json!({ "type": "variants" }));
                    continue;
                }
                let attribute = f.kind == FieldKind::Attribute;
                (
                    f.value,
                    f.element,
                    f.xml,
                    attribute,
                    f.required && attribute,
                )
            }
            Target::Variant(i, j) => {
                let f = &t.fields[i];
                let Some(choice) = f.choice else {
                    continue;
                };
                let v = choice().variants[j];
                (v.value, v.element(crate::EXTENSIONS), v.xml, false, false)
            }
        };
        let (ty, simple) = match element {
            Some(e) => (format!("{}Props", registry.component_name(e().ct)), None),
            None => (
                match narrowed::find(ct, xml).filter(|_| attribute) {
                    Some(n) => n.union(),
                    None => qualify(&ts_value(value, module, &tokens), CARD),
                },
                simple_binding(value, module, &tokens),
            ),
        };
        let full_xml = if attribute {
            format!("@{xml}")
        } else {
            xml.to_string()
        };
        let mut full = json!({ "type": ty, "xml": full_xml });
        if required {
            full["required"] = json!(true);
        }
        if let Target::Variant(i, _) = *target {
            let count = variants(i);
            if count > fold.variants {
                out.choices
                    .insert(prop_name(t.fields[i].field), json!(count));
                out.folded.insert(name.clone(), full);
                continue;
            }
        }
        let mut prop = full.clone();
        // An attribute named as its prop, and an element of the card's namespace named as its
        // prop and holding a component's props, need no `xml`.
        let named = if attribute {
            xml == name
        } else {
            element.is_some() && xml.split_once(':') == Some((module, name.as_str()))
        };
        if let (true, Some(o)) = (named, prop.as_object_mut()) {
            o.remove("xml");
        }
        if let Some(simple) = simple.filter(|s| s.token_count() > fold.tokens) {
            prop["type"] = json!(simple.st());
            prop["values"] = json!(simple.token_count());
            out.folded.insert(name.clone(), full);
        }
        out.card.insert(name.clone(), prop);
    }
    for (_, prop, ts, writes) in CONVENIENCE.iter().filter(|(c, ..)| *c == ct) {
        out.card.insert(
            prop.to_string(),
            json!({ "type": qualify(ts, CARD), "writes": writes }),
        );
    }
    out
}

/// A card's props, and the full entries of the schema props it folds.
fn props_json(
    registry: &Registry,
    source: &PropSource,
    card_ct: Option<&str>,
    fold: Fold,
) -> (Value, Map<String, Value>) {
    // The schema type is written once, at the card's top level, when it is the card's.
    let schema_type = |out: &mut Value, ct: &str| {
        if card_ct != Some(ct) {
            out["schemaType"] = json!(ct);
        }
    };
    match source {
        PropSource::Schema(ct) => {
            let props = schema_props(registry, ct, fold);
            let mut out = json!({ "source": "schema", "props": props.card });
            if !props.choices.is_empty() {
                out["choices"] = Value::Object(props.choices);
            }
            schema_type(&mut out, ct);
            (out, props.folded)
        }
        PropSource::Declared(list) => (
            json!({
                "source": "declared",
                "props": list.iter().map(|p| declared_json(registry, p)).collect::<Vec<_>>(),
            }),
            Map::new(),
        ),
        PropSource::DeclaredOver {
            over,
            omit,
            declared,
        } => {
            let mut out = json!({
                "source": "declaredOver",
                "omit": omit,
                "props": declared.iter().map(|p| declared_json(registry, p)).collect::<Vec<_>>(),
            });
            schema_type(&mut out, over);
            (out, Map::new())
        }
    }
}

fn card(
    registry: &Registry,
    m: &ComponentMeta,
    accepted: &Accepted,
    authoring_forms: &[&str],
    fold: Fold,
) -> (Value, Map<String, Value>) {
    let mut out = Map::new();
    out.insert("name".into(), json!(m.name));
    out.insert("tier".into(), json!(m.tier.as_str()));
    out.insert("category".into(), json!(m.category.as_str()));
    out.insert("entry".into(), json!(registry.entry_point(&m.name, false)));
    if let Some(area) = m.area {
        out.insert("area".into(), json!(area.as_str()));
    }
    out.insert("summary".into(), json!(m.summary));
    if let Some(g) = m.guidance {
        let mut guidance = json!({ "use": g.use_when });
        if !g.instead.is_empty() {
            guidance["instead"] = g
                .instead
                .iter()
                .map(|(when, c)| json!({ "when": when, "component": c }))
                .collect();
        }
        out.insert("guidance".into(), guidance);
    }
    if m.tier == Tier::Primitive && !authoring_forms.is_empty() {
        out.insert("authoringForm".into(), json!(authoring_forms));
    }
    out.insert("children".into(), card_rule(&m.children, accepted, m.ct));
    let (props, folded) = props_json(registry, &m.props, m.ct, fold);
    out.insert("props".into(), props);
    if let Some(e) = m.expands_to {
        out.insert("expandsTo".into(), json!(e));
    }
    if !m.fixes.is_empty() {
        out.insert(
            "fixes".into(),
            Value::Array(
                m.fixes
                    .iter()
                    .map(|(path, value)| {
                        let value: Value =
                            serde_json::from_str(value).unwrap_or_else(|_| json!(value));
                        json!({ "path": path, "value": value })
                    })
                    .collect(),
            ),
        );
    }
    if !m.examples.is_empty() {
        out.insert("examples".into(), json!(m.examples));
    }
    if !m.related.is_empty() {
        out.insert("related".into(), json!(m.related));
    }
    if let Some(ct) = m.ct {
        out.insert("schemaType".into(), json!(ct));
    }
    if let Some(contract) = m.contract.and_then(|c| registry.contract(c)) {
        let roles: Map<String, Value> = contract
            .roles
            .iter()
            .map(|r| (r.name.to_string(), json!(r.kind.as_str())))
            .collect();
        let designs = design_entries(registry, contract);
        let mut block = json!({
            "gallery": contract.gallery.as_str(),
            "roles": roles,
            "designCount": designs.len(),
            "designs": designs,
        });
        if !contract.relations.is_empty() {
            block["relations"] = json!(contract.relations);
        }
        out.insert("contract".into(), block);
    }
    if let Some((component, design)) = m.alias_of {
        out.insert(
            "aliasOf".into(),
            json!({ "component": component, "design": design }),
        );
    }
    let mut folded = folded;
    fold_to_size(&mut out, &mut folded);
    (Value::Object(out), folded)
}

/// The most characters a card, or a page of its folded entries, takes as compact JSON
/// (`docs/design/agent-authoring.md`, authoring guide: a detail card of 2,100 characters).
pub const CARD_CHARS: usize = 2100;

/// A card past [`CARD_CHARS`] gives its design list to the pages that follow it, and, while it
/// is still past, its contract, then the entries of its advanced props, which it goes on
/// listing by name and type.
pub(super) fn fold_to_size(card: &mut Map<String, Value>, folded: &mut Map<String, Value>) {
    let size = |card: &Map<String, Value>| Value::Object(card.clone()).to_string().chars().count();
    if size(card) > CARD_CHARS
        && let Some(Value::Object(block)) = card.get_mut("contract")
        && let Some(designs) = block.remove("designs")
    {
        folded.insert("designs".into(), designs);
    }
    if size(card) > CARD_CHARS
        && let Some(contract) = card.remove("contract")
    {
        folded.insert("contract".into(), contract);
    }
    if size(card) > CARD_CHARS
        && let Some(Value::Array(props)) = card.get_mut("props").and_then(|p| p.get_mut("props"))
    {
        let advanced = json!(PropGroup::Advanced.as_str());
        for entry in props.iter_mut().filter(|p| p["group"] == advanced) {
            let short = json!({
                "name": entry["name"],
                "type": entry["type"],
                "group": entry["group"],
            });
            let full = mem::replace(entry, short);
            if let Some(name) = full["name"].as_str() {
                folded.insert(name.to_string(), full.clone());
            }
        }
    }
}

/// One design of a contract as its card lists it: the id, whether it is the default, the
/// design it rests on, the optional roles it draws, its lowered most counts and the names of
/// its design settings.
fn design_entries(registry: &Registry, contract: &ComponentContract) -> Vec<Value> {
    registry
        .designs(contract.id)
        .into_iter()
        .map(|d| {
            let mut e = Map::new();
            e.insert("id".into(), json!(d.id));
            if d.id == contract.default_design {
                e.insert("default".into(), json!(true));
            }
            if let DesignForm::Values { base, .. } = d.form {
                e.insert("base".into(), json!(base));
            }
            if !d.renders.is_empty() {
                e.insert("renders".into(), json!(d.renders));
            }
            if !d.limits.is_empty() {
                let limits: Map<String, Value> = d
                    .limits
                    .iter()
                    .map(|(role, n)| (role.to_string(), json!(n)))
                    .collect();
                e.insert("limits".into(), Value::Object(limits));
            }
            if !d.settings.is_empty() {
                let names: Vec<&str> = d.settings.iter().map(|s| s.name).collect();
                e.insert("settings".into(), json!(names));
            }
            Value::Object(e)
        })
        .collect()
}

/// Every component's card, and the full entries each card folds by component name.
fn cards(registry: &Registry, fold: Fold) -> (Vec<Value>, Map<String, Value>) {
    let metas = registry.metas();
    // A primitive's card names the authoring components that expand to it.
    let mut forms: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for m in metas.iter().filter(|m| m.tier == Tier::Authoring) {
        if let Some(target) = m.expands_to {
            forms.entry(target).or_default().push(m.name.as_ref());
        }
    }
    let mut details = Map::new();
    let cards = metas
        .iter()
        .map(|m| {
            let (card, folded) = card(
                registry,
                m,
                &registry.accepted(&m.name).unwrap_or_default(),
                forms
                    .get(m.name.as_ref())
                    .map(Vec::as_slice)
                    .unwrap_or_default(),
                fold,
            );
            if !folded.is_empty() {
                details.insert(m.name.to_string(), Value::Object(folded));
            }
            card
        })
        .collect();
    (cards, details)
}

/// The detail card of the component `name`, as `catalog/cards.json` holds it.
pub(crate) fn card_of(registry: &Registry, name: &str) -> Option<Value> {
    let metas = registry.metas();
    let meta = metas.iter().find(|m| m.name == name)?;
    // A primitive's card names the authoring components that expand to it.
    let forms: Vec<&str> = metas
        .iter()
        .filter(|m| m.tier == Tier::Authoring && m.expands_to == Some(name))
        .map(|m| m.name.as_ref())
        .collect();
    let (card, _) = card(
        registry,
        meta,
        &registry.accepted(&meta.name).unwrap_or_default(),
        &forms,
        FOLD,
    );
    Some(card)
}

/// The catalog files, by their path in the package.
pub(super) fn files(registry: &Registry) -> Vec<(String, String)> {
    let metas = registry.metas();
    let (cards, details) = cards(registry, FOLD);
    let rules: Map<String, Value> = metas
        .iter()
        .map(|m| {
            (
                m.name.to_string(),
                rule_json(&m.children, &registry.accepted(&m.name).unwrap_or_default()),
            )
        })
        .collect();
    vec![
        ("catalog/index.json".to_string(), pretty(&index(&metas))),
        (
            "catalog/cards.json".to_string(),
            pretty(&Value::Array(cards)),
        ),
        (
            "catalog/card-details.json".to_string(),
            pretty(&Value::Object(details)),
        ),
        (
            "catalog/plan.schema.json".to_string(),
            crate::plan::plan_schema(),
        ),
        (
            "catalog/variant.schema.json".to_string(),
            typecore_registry::variants::variant_schema(),
        ),
        (
            "catalog/batch.schema.json".to_string(),
            crate::batch::batch_schema(),
        ),
        (
            "catalog/glossary.schema.json".to_string(),
            typecore_registry::glossary::glossary_schema(),
        ),
        (
            "child-rules.json".to_string(),
            pretty(&Value::Object(rules)),
        ),
    ]
}
