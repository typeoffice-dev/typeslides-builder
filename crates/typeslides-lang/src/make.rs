//! `make_component_edits` (`docs/design/component-model.md`, 「라이브러리 컴포넌트와 문서
//! 컴포넌트」): selected elements made a document component with one design, or a new tree
//! design of a component that already exists. Each checked value becomes a role the call
//! gives (text a `text` role, a number a `number` role, a picture's file a `picture` role);
//! every other value stays fixed in the design. A design adds no role, so a design for an
//! existing component takes every value to one of its roles and draws every role it requires.
//!
//! The deck's folder takes the component as the library package takes one:
//! `components/<component>/component.json`, `designs/<design>.json` and `designs/<design>.tsx`,
//! and the component's tag constant in `components/index.ts`.

use crate::ast::SLIDES_LANG;
use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use typecore_author::edit::{
    Checked, Patch, design_parts, import_name, is_identifier, jsx_attribute, reindent,
    relative_specifier,
};
use typecore_doc::Files;
use typecore_registry::Node;
use typeslides_author::{LIBRARY_SOURCE, RUNTIME_SOURCE, index, package_specifier};
use typeslides_doc::SourceEdit;
use typeslides_registry::Registry;
use typeslides_registry::contract::{DESIGN_PROP, RoleKind};

use typecore_lang::QueryError;
use typecore_lang::ast::ops::{failed, param_range, source_edits, start_of};
use typecore_lang::ast::{ParamValue, Target, node_at, text};

/// The module a deck's component tags are exported from.
pub const COMPONENT_INDEX: &str = "components/index.ts";

/// What the selection becomes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "into", rename_all = "kebab-case")]
pub enum MakeInto {
    /// A new document component, its first tree design the selection.
    New {
        component: String,
        /// The name the deck shows for it.
        label: String,
        design: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        design_label: Option<String>,
    },
    /// A new tree design of a library or document component: each checked value one of its
    /// roles, by the value's name.
    Existing {
        component: String,
        design: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        design_label: Option<String>,
    },
}

/// What `make_component_edits` takes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MakeComponent {
    /// The sibling elements made the design.
    pub targets: Vec<Target>,
    /// The values made roles, each by its role's name.
    pub values: Vec<ParamValue>,
    #[serde(flatten)]
    pub into: MakeInto,
}

/// One role of the made design.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MadeRole {
    pub name: String,
    pub kind: RoleKind,
}

/// What `make_component_edits` writes.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct MadeComponent {
    pub component: String,
    pub design: String,
    pub roles: Vec<MadeRole>,
    /// The component's and design's files, the tag constant, and the call in the selection's
    /// place with its import.
    pub edits: Vec<SourceEdit>,
}

/// A component or design name: an identifier.
fn checked_name(what: &str, name: &str) -> Result<(), QueryError> {
    if is_identifier(name) {
        Ok(())
    } else {
        Err(QueryError::edit(format!("`{name}` is not a {what} name")))
    }
}

/// The function name of the design `design`: its first letter capital.
fn function_name(design: &str) -> String {
    let mut chars = design.chars();
    chars.next().map_or_else(String::new, |c| {
        c.to_uppercase().chain(chars).collect::<String>()
    })
}

/// The kind of the role a checked value becomes: a picture's file, else by what its
/// literal is.
fn kind_of(node: &Node, value: &ParamValue, ty: &str) -> Result<RoleKind, QueryError> {
    if node.component == "Picture" && value.path.first().is_some_and(|p| p == "src") {
        return Ok(RoleKind::Picture);
    }
    match ty {
        "string" => Ok(RoleKind::Text),
        "number" => Ok(RoleKind::Number),
        _ => Err(QueryError::edit(format!(
            "the value `{}` is neither text, a number nor a picture's file, so it makes no role",
            value.name
        ))),
    }
}

/// The TypeScript type a role of `kind` is written as.
fn ts_type(kind: RoleKind) -> &'static str {
    match kind {
        RoleKind::Number => "number",
        _ => "string",
    }
}

/// A component's roles, `(name, kind, required)`.
type Roles = Vec<(String, RoleKind, bool)>;

/// The roles of the existing component `component`: a library contract's, or a document
/// component's from its `component.json`; and whether it is the library's.
fn existing_roles(
    registry: &Registry,
    files: &Files,
    component: &str,
) -> Result<(Roles, bool), QueryError> {
    if let Some(contract) = registry.contract(component) {
        let roles = contract
            .roles
            .iter()
            .map(|r| (r.name.to_string(), r.kind, r.required))
            .collect();
        return Ok((roles, true));
    }
    let path = format!("components/{component}/component.json");
    let record: Value = serde_json::from_str(text(&SLIDES_LANG, files, &path).map_err(|_| {
        QueryError::edit(format!(
            "no library or document component is named {component}"
        ))
    })?)
    .map_err(|e| QueryError::edit(format!("{path}: {e}")))?;
    let roles = record["roles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let kind = RoleKind::parse(r["kind"].as_str()?)?;
            Some((
                r["name"].as_str()?.to_string(),
                kind,
                r["required"].as_bool().unwrap_or(false),
            ))
        })
        .collect();
    Ok((roles, false))
}

/// The edits that make the selected elements a document component, or a design of an
/// existing component, and put its call in their place.
pub fn make_component_edits(
    registry: &Registry,
    files: &Files,
    tree: &Node,
    request: &MakeComponent,
) -> Result<MadeComponent, QueryError> {
    let (component, design, design_label) = match &request.into {
        MakeInto::New {
            component,
            design,
            design_label,
            ..
        }
        | MakeInto::Existing {
            component,
            design,
            design_label,
        } => (component, design, design_label),
    };
    checked_name("component", component)?;
    checked_name("design", design)?;
    // The selection and its values.
    let mut module = None;
    let mut starts = Vec::new();
    for t in &request.targets {
        let (file, start) = start_of(&SLIDES_LANG, files, Some(tree), t)?;
        if module.as_ref().is_some_and(|m| *m != file) {
            return Err(QueryError::edit(
                "the selected elements are in different modules".into(),
            ));
        }
        module = Some(file);
        starts.push(start);
    }
    let module = module.ok_or_else(|| QueryError::edit("no element is selected".into()))?;
    let source = text(&SLIDES_LANG, files, &module)?;
    let mut checked: Vec<Checked> = Vec::new();
    for v in &request.values {
        let (file, c) = param_range(&SLIDES_LANG, files, Some(tree), v)?;
        if file != module {
            return Err(QueryError::edit(format!(
                "the value `{}` is not in the selected elements' module",
                v.name
            )));
        }
        checked.push(c);
    }
    let parts = design_parts(&module, source, &starts, &checked).map_err(failed)?;
    let mut roles = Vec::new();
    for v in &request.values {
        let node = match &v.target {
            Target::Path { element } => node_at(tree, element),
            Target::At { .. } => None,
        };
        let ty = parts
            .params
            .iter()
            .find(|p| p.name == v.name)
            .map_or("any", |p| p.ty);
        let kind = match node {
            Some(n) => kind_of(n, v, ty)?,
            None if ty == "number" => RoleKind::Number,
            None => RoleKind::Text,
        };
        roles.push(MadeRole {
            name: v.name.clone(),
            kind,
        });
    }
    // The imports the design module needs: every module binding the selection reads comes
    // from a TypeSlides package.
    let own = index(&module, source)
        .map_err(|ds| QueryError::edit(ds.first().map(ToString::to_string).unwrap_or_default()))?;
    let mut imports: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for name in &parts.reads {
        let import = own.imports.iter().find(|i| i.local == *name).filter(|i| {
            matches!(
                package_specifier(&i.specifier).as_ref(),
                RUNTIME_SOURCE | LIBRARY_SOURCE
            ) && i.imported.as_deref() == Some(name.as_str())
        });
        match import {
            Some(i) => imports.entry(i.specifier.as_str()).or_default().push(name),
            None => {
                return Err(QueryError::edit(format!(
                    "the selection reads `{name}`, which its module binds: check it as a value"
                )));
            }
        }
    }
    let folder = format!("components/{component}");
    let mut patches = Vec::new();
    let (deck_component, renders) = match &request.into {
        MakeInto::New { label, .. } => {
            if registry.meta(component).is_some() || registry.contract_of_tag(component).is_some() {
                return Err(QueryError::edit(format!(
                    "{component} is a library component's name already"
                )));
            }
            if files.contains_key(&format!("{folder}/component.json")) {
                return Err(QueryError::edit(format!(
                    "the deck has a component {component} already"
                )));
            }
            let gallery = if roles.iter().any(|r| r.kind == RoleKind::Picture) {
                "picture"
            } else {
                "text"
            };
            let record = json!({
                "id": component,
                "version": 1,
                "level": "block",
                "label": label,
                "summary": label,
                "gallery": gallery,
                "keywords": [],
                "roles": roles.iter().map(|r| json!({
                    "name": r.name,
                    "kind": r.kind.as_str(),
                    "required": true,
                    "type": ts_type(r.kind),
                })).collect::<Vec<_>>(),
                "defaultDesign": design,
            });
            patches.push(Patch::create(
                &format!("{folder}/component.json"),
                format!("{:#}\n", record),
            ));
            (true, Vec::new())
        }
        MakeInto::Existing { .. } => {
            let (theirs, library) = existing_roles(registry, files, component)?;
            for r in &roles {
                match theirs.iter().find(|(name, ..)| *name == r.name) {
                    Some((_, kind, _)) if *kind == r.kind => {}
                    Some((_, kind, _)) => {
                        return Err(QueryError::edit(format!(
                            "{component}'s role {} takes {}, not {}",
                            r.name,
                            kind.as_str(),
                            r.kind.as_str()
                        )));
                    }
                    None => {
                        return Err(QueryError::edit(format!(
                            "{component} has no role {}: a design adds no role, so the value cannot go into it",
                            r.name
                        )));
                    }
                }
            }
            if let Some((name, ..)) = theirs
                .iter()
                .find(|(name, _, required)| *required && !roles.iter().any(|r| r.name == *name))
            {
                return Err(QueryError::edit(format!(
                    "{component} requires the role {name}, which no checked value gives"
                )));
            }
            if library && registry.design(component, design).is_some() {
                return Err(QueryError::edit(format!(
                    "{component} has a library design {design}: a deck design takes another id"
                )));
            }
            let renders: Vec<String> = theirs
                .iter()
                .filter(|(name, _, required)| !required && roles.iter().any(|r| r.name == *name))
                .map(|(name, ..)| name.clone())
                .collect();
            (!library, renders)
        }
    };
    let design_json = format!("{folder}/designs/{design}.json");
    if files.contains_key(&design_json) {
        return Err(QueryError::edit(format!(
            "{component} has a deck design {design} already"
        )));
    }
    let mut record = json!({
        "component": component,
        "id": design,
        "version": 1,
        "form": { "tree": format!("{design}.tsx") },
        "requiresContract": 1,
        "renders": renders,
    });
    if let Some(l) = design_label {
        record["label"] = json!(l);
    }
    patches.push(Patch::create(&design_json, format!("{:#}\n", record)));
    // The design module: the selection's JSX drawn from the roles.
    let mut tsx = String::new();
    for (specifier, names) in &imports {
        tsx.push_str(&format!(
            "import {{ {} }} from \"{specifier}\";\n",
            names.join(", ")
        ));
    }
    let pattern: Vec<&str> = roles.iter().map(|r| r.name.as_str()).collect();
    let types: Vec<String> = roles
        .iter()
        .map(|r| format!("{}: {}", r.name, ts_type(r.kind)))
        .collect();
    let signature = if roles.is_empty() {
        String::new()
    } else {
        format!("{{ {} }}: {{ {} }}", pattern.join(", "), types.join("; "))
    };
    let body = reindent(&parts.jsx, "    ");
    tsx.push_str(&format!(
        "\nexport default function {}({signature}) {{\n  return (\n    {body}\n  );\n}}\n",
        function_name(design)
    ));
    patches.push(Patch::create(
        &format!("{folder}/designs/{design}.tsx"),
        tsx,
    ));
    // The tag constant of a new document component, and the call in the selection's place.
    let specifier = if deck_component {
        let constant = format!("export const {component} = \"{component}\";\n");
        match files.get(COMPONENT_INDEX) {
            None => patches.push(Patch::create(COMPONENT_INDEX, constant)),
            Some(_) => {
                let index_text = text(&SLIDES_LANG, files, COMPONENT_INDEX)?;
                if !index_text.contains(&constant) {
                    let end = index_text.len();
                    let lead = if index_text.ends_with('\n') || index_text.is_empty() {
                        ""
                    } else {
                        "\n"
                    };
                    patches.push(Patch::insert(
                        COMPONENT_INDEX,
                        end,
                        format!("{lead}{constant}"),
                    ));
                }
            }
        }
        relative_specifier(&module, "components/index")
    } else {
        LIBRARY_SOURCE.to_string()
    };
    let attributes: String = request
        .values
        .iter()
        .filter_map(|v| {
            let p = parts.params.iter().find(|p| p.name == v.name)?;
            Some(format!(" {}", jsx_attribute(&v.name, &p.value)))
        })
        .collect();
    patches.push(Patch::new(
        &module,
        parts.selection.clone(),
        format!("<{component} {DESIGN_PROP}=\"{design}\"{attributes} />"),
    ));
    let names_source = |s: &str| {
        s == specifier
            || (deck_component && s.trim_end_matches(".ts") == specifier)
            || (!deck_component
                && matches!(
                    package_specifier(s).as_ref(),
                    RUNTIME_SOURCE | LIBRARY_SOURCE
                ))
    };
    if let Some(p) =
        import_name(&module, source, component, &specifier, &names_source).map_err(failed)?
    {
        patches.push(p);
    }
    Ok(MadeComponent {
        component: component.clone(),
        design: design.clone(),
        roles,
        edits: source_edits(&SLIDES_LANG, files, patches)?,
    })
}
