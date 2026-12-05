//! What the registry generates for `@typeslides/library` from the library's contract and
//! design records (`docs/design/component-model.md`, generated results): the declarations
//! (`src/index.d.ts`), the tag names the JSX runtime exports (`src/index.js`), the tree
//! designs the runtime runs (`src/designs.js`) and their type checks (`src/designs.check.ts`),
//! each contract's JSON schema (`catalog/<component>.schema.json`), and the catalogs of
//! contracts and designs (`catalog/components.json`, `catalog/patterns.json`), which
//! `typeslides-lang` writes with what each design draws.

use std::fmt::Write as _;

use serde_json::{Map, Value, json};

use super::prelude::HEADER_JS;
use super::structured::contract_schema;
use super::ts::{AUTHORED, children_kinds, children_type, component_doc, jsdoc, prop_doc, render};
use crate::Registry;
use crate::contract::{
    ComponentContract, DESIGN_PROP, DesignForm, DesignMeta, Facets, Level, RoleMeta, facets,
};
use crate::meta::{LayoutProps, PropGroup, PropMeta};
use typecore_registry::node::Node;

/// One prop line of an interface, with its JSDoc.
fn prop_line(registry: &Registry, p: &PropMeta, out: &mut String) {
    out.push_str(&jsdoc(&prop_doc(p), "  "));
    let optional = p.group != PropGroup::Required;
    let _ = writeln!(
        out,
        "  {}{}: {};",
        p.name,
        if optional { "?" } else { "" },
        render(registry, &p.ts, AUTHORED)
    );
}

/// The roles written as props.
fn prop_roles(contract: &ComponentContract) -> impl Iterator<Item = &'static RoleMeta> {
    contract.roles.iter().filter(|r| !r.children)
}

/// `<Component>Contract`: the roles written as props and the settings.
fn contract_interface(registry: &Registry, contract: &ComponentContract) -> String {
    let designs: Vec<String> = registry
        .designs(contract.id)
        .iter()
        .map(|d| {
            if d.id == contract.default_design {
                format!("`{}` (default)", d.id)
            } else {
                format!("`{}`", d.id)
            }
        })
        .collect();
    let mut out = jsdoc(
        &[
            format!("The contract of `{}`: its roles and settings.", contract.id),
            String::new(),
            format!("Designs: {}.", designs.join(", ")),
        ],
        "",
    );
    let _ = writeln!(out, "export interface {}Contract {{", contract.id);
    for r in prop_roles(contract) {
        prop_line(registry, &r.prop, &mut out);
    }
    for s in contract.settings {
        prop_line(registry, s, &mut out);
    }
    out.push_str("}\n");
    out
}

/// One design's member of `<Component>Props`: the design named, the default one optional,
/// and its design settings.
fn design_member(
    registry: &Registry,
    contract: &ComponentContract,
    d: &'static DesignMeta,
) -> String {
    let tree = drawing(registry, contract, d);
    let mut body = String::from("{\n");
    let optional = if d.id == contract.default_design {
        "?"
    } else {
        ""
    };
    let _ = writeln!(body, "  {DESIGN_PROP}{optional}: {:?};", d.id);
    for s in tree.settings {
        prop_line(registry, s, &mut body);
    }
    body.push('}');
    format!("({}Contract & {body})", contract.id)
}

/// The design a values design rests on.
fn drawing(
    registry: &Registry,
    contract: &ComponentContract,
    design: &'static DesignMeta,
) -> &'static DesignMeta {
    let mut at = design;
    for _ in 0..=registry.designs(contract.id).len() {
        match at.form {
            DesignForm::Values { base, .. } => match registry.design(contract.id, base) {
                Some(b) => at = b,
                None => return at,
            },
            _ => return at,
        }
    }
    at
}

/// The layout props and children a tag's declaration takes beside its props.
fn tag_extra(registry: &Registry, tag: &str) -> String {
    let layout = match registry.meta(tag).map(|m| m.layout) {
        Some(LayoutProps::Item) => " & S.LayoutItemProps",
        Some(LayoutProps::Container) => " & S.LayoutContainerProps",
        Some(LayoutProps::ContainerItem) => " & S.LayoutContainerProps & S.LayoutItemProps",
        Some(LayoutProps::None) | None => "",
    };
    let (text, elements) = children_kinds(registry, tag);
    format!(
        "{layout} & {{ children?: {} }}",
        children_type(text, elements, &registry.product().element_types, AUTHORED)
    )
}

fn declarations(registry: &Registry) -> String {
    let mut out = String::from(HEADER_JS);
    out.push_str("import type * as S from \"@typeslides/components\";\n");
    for contract in registry.contracts() {
        out.push('\n');
        out.push_str(&contract_interface(registry, contract));
        let mut members: Vec<String> = registry
            .designs(contract.id)
            .iter()
            .map(|d| design_member(registry, contract, d))
            .collect();
        // A deck's designs of the component, which its `.typeslides/deck.d.ts` declares.
        let _ = writeln!(
            out,
            "/** The designs a deck makes of `{}`, by id; `typeslides types` writes them into the deck's `.typeslides/deck.d.ts`. */\nexport interface {}DeckDesigns {{}}",
            contract.id, contract.id
        );
        members.push(format!(
            "{}DeckDesigns[keyof {}DeckDesigns]",
            contract.id, contract.id
        ));
        let _ = writeln!(
            out,
            "/** The props of `{}`, by the design they name. */\nexport type {}Props =\n  | {};",
            contract.id,
            contract.id,
            members.join("\n  | ")
        );
        if let Some(meta) = registry.meta(contract.id) {
            let _ = writeln!(
                out,
                "{}export declare const {}: S.Component<{}Props{}>;",
                jsdoc(&component_doc(&meta), ""),
                contract.id,
                contract.id,
                tag_extra(registry, contract.id)
            );
        }
    }
    for alias in registry.aliases() {
        let (Some(contract), Some(design)) = (
            registry.contract(alias.component),
            registry.design(alias.component, alias.design),
        ) else {
            continue;
        };
        let tree = drawing(registry, contract, design);
        let mut settings = String::from("{\n");
        for s in tree.settings {
            prop_line(registry, s, &mut settings);
        }
        settings.push('}');
        let _ = writeln!(
            out,
            "\n{}export declare const {}: S.Component<{}Contract & {settings}{}>;",
            jsdoc(
                &[
                    format!(
                        "`{}` drawn as its `{}` design, under the tag it had before.",
                        alias.component, alias.design
                    ),
                    String::new(),
                    format!(
                        "Write `<{} design=\"{}\">` instead.",
                        alias.component, alias.design
                    ),
                ],
                ""
            ),
            alias.tag,
            contract.id,
            tag_extra(registry, alias.tag)
        );
    }
    out
}

fn tags(registry: &Registry) -> String {
    let mut out = String::from(HEADER_JS);
    let mut names: Vec<&str> = registry
        .contracts()
        .map(|c| c.id)
        .chain(registry.aliases().iter().map(|a| a.tag))
        .collect();
    names.sort_unstable();
    for name in names {
        let _ = writeln!(out, "export const {name} = {name:?};");
    }
    out
}

fn role_json(r: &RoleMeta) -> Value {
    let mut out = json!({
        "name": r.name,
        "kind": r.kind.as_str(),
        "required": r.required,
    });
    if r.children {
        out["children"] = json!(true);
    }
    if !r.items.is_empty() {
        out["items"] = Value::Array(r.items.iter().map(role_json).collect());
    }
    for (key, v) in [
        ("min", r.min),
        ("max", r.max),
        ("levels", r.levels),
        ("chars", r.chars),
    ] {
        if let Some(v) = v {
            out[key] = json!(v);
        }
    }
    if !r.accepts.is_empty() {
        out["accepts"] = json!(r.accepts);
    }
    if !r.prop.description.is_empty() {
        out["description"] = json!(r.prop.description);
    }
    out
}

fn setting_json(p: &PropMeta) -> Value {
    let mut out = json!({ "name": p.name, "description": p.description });
    if let Some(d) = p
        .default
        .and_then(|d| serde_json::from_str::<Value>(d).ok())
    {
        out["default"] = d;
    }
    out
}

fn design_json(d: &DesignMeta, facets: &Facets) -> Value {
    let form = match d.form {
        DesignForm::Tree { module } => json!({ "tree": module }),
        DesignForm::Native { expansion } => json!({ "native": expansion }),
        DesignForm::Values { base, values } => json!({
            "values": {
                "base": base,
                "values": values
                    .iter()
                    .map(|(k, v)| (k.to_string(), serde_json::from_str::<Value>(v).unwrap_or(Value::Null)))
                    .collect::<Map<String, Value>>(),
            }
        }),
    };
    let mut out = json!({
        "id": d.id,
        "version": d.version,
        "form": form,
        "requiresContract": d.requires_contract,
        "settings": d.settings.iter().map(setting_json).collect::<Vec<_>>(),
        "facets": facets,
    });
    if let Some(t) = d.layout_type {
        out["layoutType"] = json!(t);
    }
    out
}

/// What a design drew for a call of its full sample ([`Registry::sample_call`]): a native design's
/// expansion, a tree design's roots under one node.
pub type DrawnDesign<'a> = dyn Fn(&ComponentContract, &DesignMeta) -> Result<Node, String> + 'a;

/// `catalog/components.json` (the block contracts, with the aliases) or
/// `catalog/patterns.json` (the slide patterns): each contract with its roles and their
/// capacity, its settings, its structured-output schema, its example and its designs with
/// their facets, computed from what `drawn` says each design draws.
pub fn library_catalog(
    registry: &Registry,
    level: Level,
    drawn: &DrawnDesign<'_>,
) -> Result<String, String> {
    let mut contracts = Vec::new();
    for c in registry.contracts().filter(|c| c.level == level) {
        let mut designs = Vec::new();
        for d in registry.designs(c.id) {
            let tree = drawing(registry, c, d);
            let drew = drawn(c, d).map_err(|e| format!("design {} of {}: {e}", d.id, c.id))?;
            designs.push(design_json(d, &facets(c, tree, &drew)));
        }
        let mut entry = json!({
            "id": c.id,
            "level": c.level.as_str(),
            "version": c.version,
            "summary": c.summary,
            "gallery": c.gallery.as_str(),
            "also": c.also.map(|g| g.as_str()),
            "relations": c.relations,
            "keywords": c.keywords,
            "roles": c.roles.iter().map(role_json).collect::<Vec<_>>(),
            "settings": c.settings.iter().map(setting_json).collect::<Vec<_>>(),
            "defaultDesign": c.default_design,
            "designs": designs,
            "mappings": c
                .mappings
                .iter()
                .map(|m| {
                    let mut mapping =
                        json!({ "target": m.target, "pairs": m.pairs, "warns": m.warns });
                    if !m.settings.is_empty() {
                        mapping["settings"] = json!(m.settings);
                    }
                    mapping
                })
                .collect::<Vec<_>>(),
            "schema": format!("catalog/{}.schema.json", c.id),
            "example": format!("catalog/examples/{}.tsx", c.id),
        });
        if level == Level::Slide {
            entry["intents"] = json!(c.intents);
            if let Some(p) = c.placeholders {
                let mut placeholders = json!({ "fills": p.fills });
                if let Some((t, i)) = p.area {
                    placeholders["area"] = json!({ "type": t, "idx": i });
                }
                entry["placeholders"] = placeholders;
            }
        }
        contracts.push(entry);
    }
    let out = match level {
        Level::Block => {
            let aliases: Vec<Value> = registry
                .aliases()
                .iter()
                .map(|a| json!({ "tag": a.tag, "component": a.component, "design": a.design }))
                .collect();
            json!({ "components": contracts, "aliases": aliases })
        }
        Level::Slide => json!({ "patterns": contracts }),
    };
    Ok(format!("{out:#}\n"))
}

/// A JavaScript identifier for the default export of `component`'s design `design`.
fn draw_name(component: &str, design: &str) -> String {
    let id: String = design
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("{component}_{id}")
}

/// `src/designs.js`: what the JSX runtime needs to run a tree design in the call's place.
/// For each contract with a design drawn by a tree, its default design and, per design drawn
/// by a tree, the function, the props the call hands it (the roles it draws written as props,
/// `children` for a drawn role written as children, the settings and its design settings),
/// the most items each list role hands and the values its values designs lay under; a
/// design the registry expands is `null`. The aliases of those contracts, by tag.
fn runtime_designs(registry: &Registry) -> String {
    let mut imports = String::new();
    let mut entries = String::new();
    let mut drawn_contracts = Vec::new();
    for contract in registry.contracts() {
        let designs = registry.designs(contract.id);
        let drawn: Vec<_> = designs
            .iter()
            .map(|d| (d, drawing(registry, contract, d)))
            .collect();
        if !drawn
            .iter()
            .any(|(_, t)| matches!(t.form, DesignForm::Tree { .. }))
        {
            continue;
        }
        drawn_contracts.push(contract.id);
        let _ = writeln!(entries, "  {}: {{", contract.id);
        let _ = writeln!(entries, "    default: {:?},", contract.default_design);
        entries.push_str(
            "    designs: {
",
        );
        for (d, tree) in drawn {
            let DesignForm::Tree { module } = tree.form else {
                let _ = writeln!(entries, "      {:?}: null,", d.id);
                continue;
            };
            let name = draw_name(contract.id, tree.id);
            let line = format!("import {name} from {module:?};\n");
            if !imports.contains(&line) {
                imports.push_str(&line);
            }
            let mut takes: Vec<&str> = contract
                .roles
                .iter()
                .filter(|r| r.required || tree.renders.contains(&r.name))
                .map(|r| if r.children { "children" } else { r.name })
                .collect();
            takes.extend(contract.settings.iter().map(|s| s.name));
            takes.extend(tree.settings.iter().map(|s| s.name));
            let limits: Map<String, Value> = tree
                .limits
                .iter()
                .map(|(p, n)| (p.to_string(), json!(n)))
                .collect();
            let mut values = Map::new();
            let mut at = *d;
            while let DesignForm::Values { base, values: v } = at.form {
                for (k, json) in v {
                    values
                        .entry(k.to_string())
                        .or_insert_with(|| serde_json::from_str(json).unwrap_or(Value::Null));
                }
                match registry.design(contract.id, base) {
                    Some(b) => at = b,
                    None => break,
                }
            }
            let _ = writeln!(
                entries,
                "      {:?}: {{ draw: {name}, takes: {}, limits: {}, values: {} }},",
                d.id,
                json!(takes),
                Value::Object(limits),
                Value::Object(values)
            );
        }
        entries.push_str(
            "    },
  },
",
        );
    }
    let mut out = String::from(HEADER_JS);
    out.push_str(&imports);
    if !imports.is_empty() {
        out.push('\n');
    }
    out.push_str("export const DESIGNS = {\n");
    out.push_str(&entries);
    out.push_str("};\n\nexport const ALIASES = {\n");
    for alias in registry.aliases() {
        if drawn_contracts.contains(&alias.component) {
            let _ = writeln!(
                out,
                "  {}: [{:?}, {:?}],",
                alias.tag, alias.component, alias.design
            );
        }
    }
    out.push_str("};\n");
    out
}

/// `src/designs.check.ts`: each tree design's default export assigned to a function of the
/// props its call hands it, its contract and its design settings (and the children of a role
/// written as children), so `tsc -p packages/library` refuses a design whose parameter does
/// not take its contract or asks for a prop the contract does not give.
fn design_checks(registry: &Registry) -> String {
    let mut imports = String::new();
    let mut checks = String::new();
    for contract in registry.contracts() {
        for d in registry.designs(contract.id) {
            let DesignForm::Tree { module } = d.form else {
                continue;
            };
            let name = draw_name(contract.id, d.id);
            let path = module.trim_start_matches("@typeslides/library/");
            let _ = writeln!(
                imports,
                "import {name} from {:?};",
                format!("../{}", path.trim_end_matches(".tsx"))
            );
            let mut settings = String::from("{\n");
            for s in d.settings {
                prop_line(registry, s, &mut settings);
            }
            if contract.roles.iter().any(|r| r.children) {
                let (text, elements) = children_kinds(registry, contract.id);
                let _ = writeln!(
                    settings,
                    "  children?: {};",
                    children_type(text, elements, &registry.product().element_types, AUTHORED)
                );
            }
            settings.push('}');
            let _ = writeln!(
                checks,
                "\nexport const {name}Takes: (props: L.{}Contract & {settings}) => unknown = {name};",
                contract.id
            );
        }
    }
    let mut out = String::from(HEADER_JS);
    out.push_str("import type * as S from \"@typeslides/components\";\n");
    out.push_str("import type * as L from \"@typeslides/library\";\n");
    out.push_str(&imports);
    out.push_str(&checks);
    out
}

/// The files of `@typeslides/library` the registry writes, by their path in the package.
pub fn generated_library(registry: &Registry) -> Vec<(String, String)> {
    let mut out = vec![
        ("src/index.d.ts".to_string(), declarations(registry)),
        ("src/index.js".to_string(), tags(registry)),
        ("src/designs.js".to_string(), runtime_designs(registry)),
        ("src/designs.check.ts".to_string(), design_checks(registry)),
    ];
    for contract in registry.contracts() {
        out.push((
            format!("catalog/{}.schema.json", contract.id),
            contract_schema(registry, contract),
        ));
    }
    out
}
