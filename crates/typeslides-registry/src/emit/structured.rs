//! `catalog/slide.schema.json`: the JSON schema of an authoring slide for an agent whose
//! output a JSON schema constrains (`docs/design/agent-authoring.md`, structured output).
//!
//! A node is `{ component, key?, props?, children? }` and a text child a string. Where a
//! parent takes children, they are the `anyOf` of the nodes it takes, so no unknown
//! component, prop or child can be written and every enumerated value is exact. A schema
//! cannot recurse, so the tree is unrolled to the authoring depth: `Slide`, `Box` nested
//! twice, the components placed on a slide, `P`, `R`. A value with a unit is
//! `{ value, unit }`, which the printer writes as `"2.5cm"`; a bare number cannot be
//! written where a unit is due. Ranges stay with the registry's checks, and the props a
//! JSON schema cannot state without recursion or the complex types' own props are left
//! out: a component that needs one of them is written as TSX.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};
use typecore_units::authored::EMU_PER_UNIT;

use crate::Registry;
use crate::contract::{ComponentContract, DESIGN_PROP, Level, RoleKind, RoleMeta};
use crate::meta::{
    ALT_TEXT_PROPS, ComponentMeta, LayoutProps, PropGroup, PropMeta, PropSource, Tier, TsType,
};
use typecore_registry::layout::{CONTAINER_PROPS, ITEM_PROPS, ts_type};

/// The tokens of the simple type `st`, as the bindings give them and the declarations
/// write them.
fn tokens(st: &str) -> Vec<&'static str> {
    typeslides_model::schema::token_bindings()
        .iter()
        .find(|t| t.st == st)
        .map(|t| t.tokens.to_vec())
        .unwrap_or_default()
}

fn object(properties: Map<String, Value>, required: Vec<&str>) -> Value {
    let mut out = json!({
        "type": "object",
        "additionalProperties": false,
        "properties": properties,
    });
    if !required.is_empty() {
        out["required"] = json!(required);
    }
    out
}

fn unit_value(units: &[&str]) -> Value {
    object(
        Map::from_iter([
            ("value".to_string(), json!({ "type": "number" })),
            (
                "unit".to_string(),
                json!({ "type": "string", "enum": units }),
            ),
        ]),
        vec!["value", "unit"],
    )
}

/// A reference to the shared definition `name` ([`shared`]).
fn shared_ref(name: &str) -> Value {
    json!({ "$ref": format!("#/$defs/{name}") })
}

fn length() -> Value {
    shared_ref("Length")
}

fn color() -> Value {
    shared_ref("Color")
}

/// The value types many props share, defined once.
fn shared() -> Vec<(&'static str, Value)> {
    let units: Vec<&str> = EMU_PER_UNIT.iter().map(|(u, _)| *u).collect();
    let presets: Vec<&str> = typecore_model::geometry::preset_names().collect();
    let mut frame = Map::new();
    for f in ["x", "y", "width", "height"] {
        frame.insert(f.into(), length());
    }
    frame.insert("rotation".into(), unit_value(&["deg"]));
    frame.insert("flipH".into(), json!({ "type": "boolean" }));
    frame.insert("flipV".into(), json!({ "type": "boolean" }));
    vec![
        ("Length", unit_value(&units)),
        ("FontSize", unit_value(&["pt"])),
        ("Color", color_schema()),
        ("Geometry", json!({ "type": "string", "enum": presets })),
        ("Frame", object(frame, vec!["x", "y", "width"])),
    ]
}

fn color_schema() -> Value {
    let one = |field: &str, value: Value| {
        object(Map::from_iter([(field.to_string(), value)]), vec![field])
    };
    json!({ "anyOf": [
        { "type": "string", "description": "#RRGGBB" },
        one(
            "scheme",
            json!({ "type": "string", "enum": tokens("a:ST_SchemeColorVal") }),
        ),
        one("rgb", json!({ "type": "string", "description": "#RRGGBB" })),
        one("preset", json!({ "type": "string" })),
    ]})
}

/// The string literals of a TypeScript union of literals (`"a" | "b"`).
fn literals(ts: &str) -> Option<Vec<String>> {
    ts.split(" | ")
        .map(|part| {
            part.strip_prefix('"')
                .and_then(|p| p.strip_suffix('"'))
                .map(str::to_string)
        })
        .collect()
}

/// The schema of a declared prop type; `None` for one a structured slide does not write.
fn ts_schema(ts: &TsType) -> Option<Value> {
    Some(match ts {
        TsType::Name("string") => json!({ "type": "string" }),
        TsType::Name("number") => json!({ "type": "number" }),
        TsType::Name("boolean") => json!({ "type": "boolean" }),
        TsType::Name("false") => json!({ "const": false }),
        TsType::Name("Length") => length(),
        TsType::Name("FontSize") => shared_ref("FontSize"),
        TsType::Name("LayoutId") => json!({ "type": "string" }),
        TsType::Name("Color") => color(),
        TsType::Name("Frame") => shared_ref("Frame"),
        TsType::Name("Fill") => json!({ "anyOf": [
            { "type": "string", "enum": ["none", "group"] },
            color(),
            object(Map::from_iter([("solid".to_string(), color())]), vec!["solid"]),
        ]}),
        TsType::Name("Line") => json!({ "anyOf": [
            { "const": "none" },
            object(
                Map::from_iter([
                    ("width".to_string(), length()),
                    ("color".to_string(), color()),
                    (
                        "dash".to_string(),
                        json!({ "type": "string", "enum": tokens("a:ST_PresetLineDashVal") }),
                    ),
                ]),
                Vec::new(),
            ),
        ]}),
        TsType::Name("Geometry") => shared_ref("Geometry"),
        TsType::Name("PlaceholderType") => {
            json!({ "type": "string", "enum": tokens("p:ST_PlaceholderType") })
        }
        TsType::Name("ListItem") => {
            let leaf = json!({ "type": ["string", "number"] });
            let nested = object(
                Map::from_iter([
                    ("text".to_string(), json!({ "type": "string" })),
                    (
                        "items".to_string(),
                        json!({ "type": "array", "items": leaf }),
                    ),
                ]),
                vec!["text"],
            );
            json!({ "anyOf": [leaf, nested] })
        }
        TsType::Name("Bullet") => json!({ "anyOf": [
            { "type": "string" },
            object(
                Map::from_iter([
                    ("char".to_string(), json!({ "type": "string" })),
                    ("autoNumber".to_string(), json!({ "type": "string" })),
                    ("startAt".to_string(), json!({ "type": "number" })),
                ]),
                Vec::new(),
            ),
        ]}),
        TsType::Name(_) => return None,
        TsType::Literals(values) => json!({ "type": "string", "enum": values }),
        TsType::Array(item) => json!({ "type": "array", "items": ts_schema(item)? }),
        TsType::Object(fields) => {
            let mut properties = Map::new();
            let mut required = Vec::new();
            for f in *fields {
                match ts_schema(&f.ty) {
                    Some(s) => {
                        properties.insert(f.name.to_string(), s);
                        if !f.optional {
                            required.push(f.name);
                        }
                    }
                    None if f.optional => {}
                    None => return None,
                }
            }
            object(properties, required)
        }
        TsType::Union(members) => {
            let any: Vec<Value> = members.iter().filter_map(ts_schema).collect();
            if any.is_empty() {
                return None;
            }
            json!({ "anyOf": any })
        }
        TsType::Props(_) | TsType::PropsOmit(..) | TsType::PropOf(..) | TsType::Residue(_) => {
            return None;
        }
    })
}

/// The schema of a layout prop, from the type the declarations give it.
fn layout_schema(name: &str) -> Value {
    let ts = ts_type(name);
    if let Some(values) = literals(ts) {
        return json!({ "type": "string", "enum": values });
    }
    match ts {
        "number" => json!({ "type": "number" }),
        "string" => json!({ "type": "string" }),
        "LayoutLength | \"auto\"" => json!({ "anyOf": [
            length(),
            unit_value(&["%"]),
            { "const": "auto" },
        ]}),
        // A shorthand, a track list, a placement or an area is a CSS string.
        _ => json!({ "type": "string" }),
    }
}

/// The props a component's structured node takes, and the names of the required ones;
/// `None` when a required prop is one a structured slide does not write.
fn props(meta: &ComponentMeta) -> Option<(Map<String, Value>, Vec<&'static str>)> {
    let declared: &[PropMeta] = match meta.props {
        PropSource::Declared(list) => list,
        PropSource::DeclaredOver { declared, .. } => declared,
        PropSource::Schema(_) => &[],
    };
    let mut properties = Map::new();
    let mut required = Vec::new();
    for p in declared {
        match ts_schema(&p.ts) {
            Some(mut s) => {
                if !p.description.is_empty() {
                    s["description"] = json!(p.description);
                }
                properties.insert(p.name.to_string(), s);
                if p.group == PropGroup::Required {
                    required.push(p.name);
                }
            }
            None if p.group == PropGroup::Required => return None,
            None => {}
        }
    }
    let (container, item) = match meta.layout {
        LayoutProps::None => (false, false),
        LayoutProps::Item => (false, true),
        LayoutProps::Container => (true, false),
        LayoutProps::ContainerItem => (true, true),
    };
    let names = CONTAINER_PROPS
        .iter()
        .filter(|_| container)
        .chain(ITEM_PROPS.iter().filter(|_| item));
    for name in names {
        properties
            .entry(name.to_string())
            .or_insert_with(|| layout_schema(name));
    }
    Some((properties, required))
}

/// A node of `component` whose children are any of `children` (definition names), with
/// text where `text` is set.
fn node(meta: &ComponentMeta, children: &[String], text: bool) -> Option<Value> {
    let (props, required) = props(meta)?;
    let mut properties = Map::new();
    properties.insert("component".into(), json!({ "const": meta.name }));
    properties.insert("key".into(), json!({ "type": "string" }));
    let mut node_required = vec!["component"];
    if !props.is_empty() {
        if !required.is_empty() {
            node_required.push("props");
        }
        properties.insert("props".into(), object(props, required));
    }
    let mut any: Vec<Value> = children
        .iter()
        .map(|c| json!({ "$ref": format!("#/$defs/{c}") }))
        .collect();
    if text {
        any.push(json!({ "type": "string" }));
    }
    if !any.is_empty() {
        properties.insert(
            "children".into(),
            json!({ "type": "array", "items": { "anyOf": any } }),
        );
    }
    Some(object(properties, node_required))
}

/// The schema of an authoring slide.
pub(super) fn slide_schema(registry: &Registry) -> String {
    let metas: BTreeMap<String, ComponentMeta> = registry
        .metas()
        .into_iter()
        .map(|m| (m.name.to_string(), m))
        .collect();
    let accepted = |name: &str| registry.accepted(name).unwrap_or_default();
    let mut defs = Map::new();
    for (name, schema) in shared() {
        defs.insert(name.into(), schema);
    }
    // A run holds text; a paragraph holds runs and text.
    let run = node(&metas["R"], &[], true);
    let run_ok = run.is_some();
    if let Some(r) = run {
        defs.insert("R".into(), r);
    }
    let paragraph_children: Vec<String> = if run_ok && accepted("P").components.contains("R") {
        vec!["R".into()]
    } else {
        Vec::new()
    };
    if let Some(p) = node(&metas["P"], &paragraph_children, accepted("P").text) {
        defs.insert("P".into(), p);
    }
    // The components placed on a slide: the authoring ones it takes, but `Box`, each with
    // its paragraphs and text.
    let mut placed = Vec::new();
    for name in accepted("Slide").components {
        let Some(meta) = metas.get(&name) else {
            continue;
        };
        // An alias tag is the form a deck wrote before its component took designs: a
        // structured slide writes the component and its design. A `Variant`'s children are its
        // parent's: a slide differing by variant is written as TSX.
        if meta.tier != Tier::Authoring
            || name == "Box"
            || meta.alias_of.is_some()
            || name == typecore_registry::variants::VARIANT
        {
            continue;
        }
        let own = accepted(&name);
        let children: Vec<String> = ["P"]
            .into_iter()
            .filter(|c| own.components.contains(*c) && defs.contains_key(*c))
            .map(str::to_string)
            .collect();
        if let Some(n) = node(meta, &children, own.text) {
            defs.insert(name.clone(), n);
            placed.push(name);
        }
    }
    // `Box` nested twice at most: the inner one holds placed components only.
    let inner = node(&metas["Box"], &placed, false);
    let mut outer_children = placed.clone();
    if let Some(inner) = inner {
        defs.insert("Box2".into(), inner);
        outer_children.push("Box2".into());
    }
    let mut slide_children = placed;
    if let Some(outer) = node(&metas["Box"], &outer_children, false) {
        defs.insert("Box1".into(), outer);
        slide_children.push("Box1".into());
    }
    let mut slide = node(&metas["Slide"], &slide_children, false).unwrap_or_else(|| json!({}));
    slide["required"] = json!(["component", "key", "props"]);
    let mut schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "Slide",
        "description": "An authoring slide as a node tree: each node { component, key, props, children }, a text child a string, a value with a unit { value, unit }.",
    });
    if let (Value::Object(out), Value::Object(slide)) = (&mut schema, slide) {
        out.extend(slide);
        out.insert("$defs".into(), Value::Object(defs));
    }
    format!("{schema:#}\n")
}

/// `catalog/<component>.schema.json`: the JSON schema of a library contract's props, for an
/// agent whose output a schema constrains (`docs/design/component-model.md`, generated
/// results): every role with its capacity and every setting, `design` among the contract's
/// designs, the role written as children as `children` (a component role as one of the
/// accepted components with its content). A value a JSON schema cannot state is any value,
/// its description kept. A slide pattern's schema states its shared definitions in place,
/// as an agent's output schema takes no reference.
pub(super) fn contract_schema(registry: &Registry, contract: &ComponentContract) -> String {
    let (properties, required) = contract_props(registry, contract, true);
    let mut schema = object(properties, required);
    schema["$schema"] = json!("https://json-schema.org/draft/2020-12/schema");
    schema["title"] = json!(contract.id);
    schema["description"] = json!(contract.summary);
    match contract.level {
        // A slide pattern's schema constrains an agent's output, which takes no reference.
        Level::Slide => {
            let defs: BTreeMap<&str, Value> = shared().into_iter().collect();
            inline(&mut schema, &defs);
        }
        Level::Block => {
            schema["$defs"] = Value::Object(
                shared()
                    .into_iter()
                    .map(|(name, s)| (name.to_string(), s))
                    .collect(),
            );
        }
    }
    format!("{schema:#}\n")
}

/// The properties of a call of `contract`, and the required ones: its roles with their
/// capacity (a list's least and most count, a text's most characters), a component role as
/// the accepted components' content, and, with `look`, its settings and `design`.
fn contract_props(
    registry: &Registry,
    contract: &ComponentContract,
    look: bool,
) -> (Map<String, Value>, Vec<&'static str>) {
    let mut properties = Map::new();
    let mut required = Vec::new();
    let add =
        |p: &PropMeta, properties: &mut Map<String, Value>, required: &mut Vec<&'static str>| {
            let mut s = ts_schema(&p.ts).unwrap_or_else(|| json!({}));
            if !p.description.is_empty() {
                s["description"] = json!(p.description);
            }
            properties.insert(p.name.to_string(), s);
            if p.group == PropGroup::Required {
                required.push(p.name);
            }
        };
    for r in contract.roles {
        if r.children {
            let mut s = match r.kind {
                RoleKind::Component => component_child(registry, r),
                _ => json!({ "type": "string" }),
            };
            s["description"] = json!(r.prop.description);
            capacity(&mut s, r);
            properties.insert("children".into(), s);
            if r.required {
                required.push("children");
            }
            continue;
        }
        add(&r.prop, &mut properties, &mut required);
        if let Some(s) = properties.get_mut(r.name) {
            capacity(s, r);
        }
    }
    if look {
        for s in contract.settings {
            add(s, &mut properties, &mut required);
        }
        let designs: Vec<&str> = registry.designs(contract.id).iter().map(|d| d.id).collect();
        properties.insert(
            DESIGN_PROP.into(),
            json!({ "type": "string", "enum": designs }),
        );
    }
    (properties, required)
}

/// A role's capacity on its schema: a list's least and most count and its items' most
/// characters, a text's most characters.
fn capacity(schema: &mut Value, role: &RoleMeta) {
    if let Some(c) = role.chars {
        set_length(schema, c);
    }
    if role.kind != RoleKind::List {
        return;
    }
    if let Value::Object(o) = schema {
        if let Some(min) = role.min {
            o.insert("minItems".into(), json!(min));
        }
        if let Some(max) = role.max {
            o.insert("maxItems".into(), json!(max));
        }
    }
    let Some(items) = schema.get_mut("items") else {
        return;
    };
    match role.items {
        [plain] if plain.name.is_empty() => {
            if let Some(c) = plain.chars {
                set_length(items, c);
            }
        }
        named => {
            for item in named {
                if let (Some(c), Some(field)) = (
                    item.chars,
                    items
                        .get_mut("properties")
                        .and_then(|p| p.get_mut(item.name)),
                ) {
                    set_length(field, c);
                }
            }
        }
    }
}

/// `maxLength` on a text schema, or on the text forms of a union.
fn set_length(schema: &mut Value, chars: u32) {
    let is_text = |s: &Value| match s.get("type") {
        Some(Value::String(t)) => t == "string",
        Some(Value::Array(ts)) => ts.iter().any(|t| t == "string"),
        _ => false,
    };
    if is_text(schema) {
        schema["maxLength"] = json!(chars);
    }
    for key in ["anyOf"] {
        if let Some(Value::Array(forms)) = schema.get_mut(key) {
            for f in forms {
                set_length(f, chars);
            }
        }
    }
}

/// A component role written as the call's child: one of the accepted components with its
/// content, `{ component, props }`: its roles, and its alt text, which is content too.
fn component_child(registry: &Registry, role: &RoleMeta) -> Value {
    let forms: Vec<Value> = role
        .accepts
        .iter()
        .filter_map(|name| registry.contract(name))
        .map(|c| {
            let (mut properties, required) = contract_props(registry, c, false);
            for s in c
                .settings
                .iter()
                .filter(|s| ALT_TEXT_PROPS.contains(&s.name))
            {
                let mut schema = ts_schema(&s.ts).unwrap_or_else(|| json!({}));
                schema["description"] = json!(s.description);
                properties.insert(s.name.to_string(), schema);
            }
            object(
                Map::from_iter([
                    ("component".to_string(), json!({ "const": c.id })),
                    ("props".to_string(), object(properties, required)),
                ]),
                vec!["component", "props"],
            )
        })
        .collect();
    json!({ "anyOf": forms })
}

/// `schema` with every reference to a shared definition replaced by the definition.
fn inline(schema: &mut Value, defs: &BTreeMap<&str, Value>) {
    match schema {
        Value::Object(o) => {
            if let Some(Value::String(r)) = o.get("$ref")
                && let Some(def) = defs.get(r.trim_start_matches("#/$defs/"))
            {
                let mut def = def.clone();
                inline(&mut def, defs);
                o.remove("$ref");
                if let Value::Object(d) = def {
                    for (k, v) in d {
                        o.entry(k).or_insert(v);
                    }
                }
            }
            for v in o.values_mut() {
                inline(v, defs);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| inline(v, defs)),
        _ => {}
    }
}
