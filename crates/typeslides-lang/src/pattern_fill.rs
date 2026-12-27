//! Slide patterns placed on a deck (`docs/design/component-model.md`, 「슬라이드 패턴」, and
//! `docs/design/deck-inputs.md`, 「패턴 적용」) through their contracts: a pattern call stands
//! on the slide layout [`pattern_layout`](crate::pattern_layout) places it on,
//! `pattern_fill` writes a slide's content as a call of a pattern, and `swap_pattern_edits`
//! swaps a pattern call to another pattern with the layout the new one needs.
//!
//! A pattern call writes its `design` always, so a contract version whose default design
//! changes never changes how the slide looks.

use std::collections::{BTreeMap, BTreeSet};
use std::{ptr, slice};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use typecore_author::edit::{jsx_attribute, value_code};
use typecore_author::{ElementRanges, element_at};
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_registry::layout::ITEM_PROPS;
use typecore_registry::{Child, Node, Prop};
use typeslides_author::edit::code_without_prop;
use typeslides_author::{print_element_with, print_value};
use typeslides_doc::DeckModel;
use typeslides_registry::Registry;
use typeslides_registry::contract::{DESIGN_PROP, DeckComponents, RoleKind, SampleSpec};
use typeslides_registry::shape_names::{NameTaken, keys_in, without_shapes};

use crate::ast::SLIDES_LANG;
use crate::calls::{entering, new_call};
use crate::component_swap::{ComponentSwap, swap_component_edits};
use crate::frames::FRAME;
use crate::pattern_fit::place;
use crate::pattern_sources::{PatternSources, PatternView, RoleView};
use crate::previews::{SampleDeck, deck_picture};
use typecore_lang::QueryError;
use typecore_lang::ast::ops::param_range;
use typecore_lang::ast::{AstEdit, ParamValue, Target, node_at, text};

/// The edits that take the name `name` of a shape out of the slide, written in `files`.
fn taken(files: &Files, name: NameTaken<'_>) -> Result<Vec<AstEdit>, QueryError> {
    let at = |node: &Node| Target::Path {
        element: node.path.to_string(),
    };
    Ok(match name {
        NameTaken::Element(node) => vec![AstEdit::Remove { target: at(node) }],
        NameTaken::Prop(node, prop) => vec![AstEdit::RemoveProp {
            target: at(node),
            prop: prop.to_string(),
        }],
        NameTaken::Value(node, prop, value) => vec![AstEdit::SetProp {
            target: at(node),
            prop: prop.to_string(),
            value: print_value(&value),
        }],
        NameTaken::Moved(moved) => {
            let code = |effect: &&Node| {
                let written = effect.source.as_ref().and_then(|place| {
                    let source = text(&SLIDES_LANG, files, &place.file).ok()?;
                    let element = element_at(&place.file, source, place).ok()??;
                    code_without_prop(source, &element, moved.prop)
                });
                written.ok_or_else(|| {
                    QueryError::edit(format!("{} is not written where it can move", effect.path))
                })
            };
            let code: Vec<String> = moved.effects.iter().map(code).collect::<Result<_, _>>()?;
            let is_after =
                |child: &Child| matches!(child, Child::Node(n) if ptr::eq(&**n, moved.after));
            let after = moved.parent.children.iter().position(is_after);
            let mut edits = vec![AstEdit::Insert {
                target: at(moved.parent),
                index: after.map(|after| after + 1),
                tsx: code.join("\n"),
            }];
            edits.extend(
                moved
                    .effects
                    .iter()
                    .map(|effect| AstEdit::Remove { target: at(effect) }),
            );
            edits
        }
    })
}

/// What becomes of one content unit of the slide.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "to", rename_all = "kebab-case")]
pub enum UnitTo {
    /// The value of the pattern's role `role`; the units a list role takes are its items in
    /// the order the mapping names them.
    Role { role: String },
    /// A paragraph at the end of the speaker notes.
    Notes,
    /// It stays on the slide where it is, beside the pattern call.
    Free,
    /// It is taken out.
    Drop,
}

/// One content unit: an element of the slide, the value at `path` in it (its text when
/// `path` is empty), and what becomes of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct UnitChoice {
    pub element: String,
    #[serde(default)]
    pub path: Vec<String>,
    #[serde(flatten)]
    pub to: UnitTo,
}

/// What `pattern_fill` takes: the `Slide` element, the slide pattern and its design (the
/// pattern's default when none), and what becomes of each content unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FillRequest {
    pub slide: String,
    pub pattern: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub design: Option<String>,
    pub units: Vec<UnitChoice>,
}

/// The edits that write a slide as a pattern call.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct PatternFill {
    pub pattern: String,
    pub design: String,
    /// The slide layout the slide follows once filled.
    pub layout: String,
    /// The required roles no unit fills, which hold the pattern's sample for their author to
    /// write over.
    pub sampled: Vec<String>,
    pub edits: Vec<AstEdit>,
}

/// `s` as a JavaScript string literal.
fn print_string(s: &str) -> String {
    Value::String(s.to_string()).to_string()
}

/// The slide pattern `pattern` of the library or of the deck of `files`, its design `design`
/// (the default when none), and the slide layout type that design is placed by.
fn pattern_records(
    sources: &PatternSources<'_>,
    pattern: &str,
    design: Option<&str>,
) -> Result<(PatternView, String, Option<String>), QueryError> {
    let view = sources.view(pattern)?;
    let design = sources.design_of(&view, design)?;
    let layout_type = sources.layout_type(&view, &design)?;
    Ok((view, design, layout_type))
}

/// The text of `node`'s text children, the text of its element children after it.
fn text_of(node: &Node) -> String {
    node.children
        .iter()
        .map(|c| match c {
            Child::Text(t) => t.clone(),
            Child::Node(n) => text_of(n),
        })
        .collect()
}

/// The `Slide` node `node` stands on: itself or its nearest such ancestor in `tree`.
fn slide_of<'t>(tree: &'t Node, path: &str) -> Option<&'t Node> {
    fn walk<'t>(node: &'t Node, path: &str, slide: Option<&'t Node>) -> Option<&'t Node> {
        let slide = if node.component == "Slide" {
            Some(node)
        } else {
            slide
        };
        if node.path.to_string() == path {
            return slide;
        }
        node.children.iter().find_map(|c| match c {
            Child::Node(n) => walk(n, path, slide),
            Child::Text(_) => None,
        })
    }
    walk(tree, path, None)
}

/// The element `ranges` finds in `module` as an item of a design, which lays it out: without what
/// it states of its place on the slide.
fn as_an_item(module: &str, ranges: &ElementRanges) -> String {
    let places = |name: &str| name == FRAME || ITEM_PROPS.contains(&name);
    let mut out = String::new();
    let mut from = ranges.range.start;
    for attribute in ranges.attributes.iter().filter(|a| places(&a.name)) {
        out.push_str(&module[from..attribute.range.start]);
        let after = &module[attribute.range.end..];
        from = attribute.range.end + (after.len() - after.trim_start().len());
    }
    out.push_str(&module[from..ranges.range.end]);
    out
}

/// A design of a pattern with the slide layout type it is placed by.
#[derive(Clone, Copy)]
pub(crate) struct DesignRef<'d> {
    /// The components the slide's calls are of.
    pub sources: &'d PatternSources<'d>,
    pub id: &'d str,
    pub layout_type: Option<&'d str>,
    /// What a required role no unit fills and a required setting no table of the slide states
    /// hold; without it they refuse the fill.
    pub sample: Option<SampleCall<'d>>,
}

/// A call of the pattern holding its sample, made where a required role or setting needs a
/// value of it.
pub(crate) type SampleCall<'c> = &'c dyn Fn() -> Result<Node, QueryError>;

/// [`pattern_fill`] for the records themselves.
pub(crate) fn fill_with(
    files: &Files,
    built: &Built,
    tree: &Node,
    slide: &str,
    contract: &PatternView,
    design: DesignRef<'_>,
    units: &[UnitChoice],
) -> Result<PatternFill, QueryError> {
    let slide_node = node_at(tree, slide).ok_or_else(|| QueryError::NoElement {
        element: slide.to_string(),
    })?;
    if slide_node.component != "Slide" {
        return Err(QueryError::edit(format!("{slide} is no <Slide>")));
    }
    let layout = place(built, contract, design.layout_type).required(contract, design.id)?;
    let at = |element: &str| Target::Path {
        element: element.to_string(),
    };
    // Each role's values in the order the units name them.
    let mut values: Vec<(&str, Vec<String>)> = Vec::new();
    // The settings of the tables the units are, by name.
    let mut stated: BTreeMap<&str, String> = BTreeMap::new();
    let mut children = Vec::new();
    let mut notes = Vec::new();
    let mut removed: Vec<&str> = Vec::new();
    // The keys of the elements that stand in the pattern's call as they are.
    let mut carried: BTreeSet<&str> = BTreeSet::new();
    for unit in units {
        let node = node_at(tree, &unit.element).ok_or_else(|| QueryError::NoElement {
            element: unit.element.clone(),
        })?;
        if slide_of(tree, &unit.element).is_none_or(|s| !ptr::eq(s, slide_node))
            || node.path.to_string() == slide
        {
            return Err(QueryError::edit(format!(
                "{} is no element of the slide {slide}",
                unit.element
            )));
        }
        let written = |path: &[String]| -> Result<String, QueryError> {
            let (file, checked) = param_range(
                &SLIDES_LANG,
                files,
                Some(tree),
                &ParamValue {
                    target: at(&unit.element),
                    path: path.to_vec(),
                    name: "unit".into(),
                    label: None,
                },
            )?;
            let source = text(&SLIDES_LANG, files, &file)?;
            Ok(source[checked.range].trim().to_string())
        };
        let value = || -> Result<String, QueryError> {
            if unit.path.is_empty() {
                return Ok(print_string(text_of(node).trim()));
            }
            let code = written(&unit.path)?;
            Ok(if unit.path.first().is_some_and(|p| p == "children") {
                print_string(&code)
            } else {
                code
            })
        };
        match &unit.to {
            UnitTo::Role { role } => {
                let meta = contract.role(role).ok_or_else(|| {
                    QueryError::edit(format!("{} has no role {role}", contract.id))
                })?;
                if meta.kind == RoleKind::Component {
                    let source = node.source.as_ref().ok_or_else(|| {
                        QueryError::edit(format!("{} was written in no source", unit.element))
                    })?;
                    let module = text(&SLIDES_LANG, files, &source.file)?;
                    let ranges = element_at(&source.file, module, source)
                        .map_err(|ds| {
                            QueryError::edit(
                                ds.first().map(ToString::to_string).unwrap_or_default(),
                            )
                        })?
                        .ok_or_else(|| {
                            QueryError::edit(format!("no element starts at {}", unit.element))
                        })?;
                    children.push(as_an_item(module, &ranges));
                    carried.extend(keys_in(node));
                } else {
                    let whole_table = meta.kind == RoleKind::Table && unit.path.is_empty();
                    let v = if whole_table {
                        let rows = design.sources.table_role(&node.component);
                        let rows = rows.ok_or_else(|| {
                            QueryError::edit(format!("{} is no table", unit.element))
                        })?;
                        if values.iter().any(|(name, _)| *name == meta.name) {
                            return Err(QueryError::edit(format!(
                                "{} takes one table as its {}",
                                contract.id, meta.name
                            )));
                        }
                        for name in &contract.required {
                            if node.props.contains_key(name) {
                                stated.insert(name, written(slice::from_ref(name))?);
                            }
                        }
                        written(&[rows])?
                    } else {
                        value()?
                    };
                    match values.iter_mut().find(|(r, _)| *r == meta.name) {
                        Some((_, vs)) => vs.push(v),
                        None => values.push((meta.name.as_str(), vec![v])),
                    }
                }
                removed.push(&unit.element);
            }
            UnitTo::Notes => {
                notes.push(format!("<P>{{{}}}</P>", value()?));
                removed.push(&unit.element);
            }
            UnitTo::Drop => removed.push(&unit.element),
            UnitTo::Free => {}
        }
    }
    let missing: Vec<&RoleView> = contract
        .roles
        .iter()
        .filter(|r| {
            r.required
                && !values.iter().any(|(name, _)| *name == r.name)
                && !(r.kind == RoleKind::Component && !children.is_empty())
        })
        .collect();
    let unstated: Vec<&str> = contract
        .required
        .iter()
        .map(String::as_str)
        .filter(|name| !stated.contains_key(name))
        .collect();
    let lacking = || match missing.first() {
        Some(role) => unfilled(contract, role),
        None => QueryError::edit(format!(
            "{} requires the setting {}, which no table of the slide states",
            contract.id,
            unstated.join(", ")
        )),
    };
    let sample = match missing.is_empty() && unstated.is_empty() {
        true => None,
        false => Some(design.sample.ok_or_else(lacking)?()?),
    };
    let sampled = match &sample {
        Some(call) => sample_values(files, contract, &missing, call)?,
        None => Vec::new(),
    };
    let mut attributes = format!(" {}", jsx_attribute(DESIGN_PROP, &print_string(design.id)));
    let mut text_children = Vec::new();
    let mut written_roles: Vec<(&RoleView, String)> = Vec::new();
    for (name, vs) in &values {
        let meta = contract.role(name).expect("a role the loop above found");
        let written = if meta.kind == RoleKind::List {
            format!("[{}]", vs.join(", "))
        } else {
            vs.join(" + \" \" + ")
        };
        written_roles.push((meta, written));
    }
    for (meta, held) in missing.iter().copied().zip(sampled) {
        match held {
            Held::Value(code) => written_roles.push((meta, code)),
            Held::Elements(code) => children.push(code),
        }
    }
    for (meta, written) in written_roles {
        if meta.children {
            text_children.push(format!("{{{written}}}"));
        } else {
            attributes.push(' ');
            attributes.push_str(&jsx_attribute(&meta.name, &written));
        }
    }
    for name in &contract.required {
        let sampled = || sample.as_ref().and_then(|call| call.props.get(name));
        let code = stated
            .remove(name.as_str())
            .or_else(|| sampled().map(|value| value_code(value, &|_| None)))
            .ok_or_else(lacking)?;
        attributes.push(' ');
        attributes.push_str(&jsx_attribute(name, &code));
    }
    children.extend(text_children);
    let call = if children.is_empty() {
        format!("<{}{attributes} />", contract.id)
    } else {
        format!(
            "<{}{attributes}>{}</{}>",
            contract.id,
            children.concat(),
            contract.id
        )
    };
    let mut edits = Vec::new();
    if DeckModel::of(built)
        .deck
        .slides
        .iter()
        .zip(&built.sites.units)
        .any(|(s, site)| {
            site.element
                .as_ref()
                .is_some_and(|e| e.path.to_string() == slide)
                && s.layout != layout
        })
    {
        edits.push(AstEdit::SetProp {
            target: at(slide),
            prop: "layout".into(),
            value: print_string(&layout),
        });
    }
    edits.push(AstEdit::Insert {
        target: at(slide),
        index: Some(0),
        tsx: call,
    });
    removed.sort_unstable();
    removed.dedup();
    // An element inside another one taken out goes with it.
    let inside = |e: &str| {
        removed.iter().any(|outer| {
            e.len() > outer.len() && e.starts_with(outer) && e[outer.len()..].starts_with('/')
        })
    };
    let outermost: Vec<&str> = removed.iter().copied().filter(|e| !inside(e)).collect();
    let taken_out = |node: &Node| outermost.contains(&node.path.to_string().as_str());
    let mut gone: BTreeSet<&str> = outermost
        .iter()
        .filter_map(|element| node_at(tree, element))
        .flat_map(keys_in)
        .collect();
    gone.retain(|key| !carried.contains(key));
    let names = without_shapes(slide_node, &gone, &taken_out).map_err(QueryError::edit)?;
    for name in names {
        edits.extend(taken(files, name)?);
    }
    for element in &outermost {
        edits.push(AstEdit::Remove {
            target: at(element),
        });
    }
    if !notes.is_empty() {
        let existing = slide_node.children.iter().find_map(|c| match c {
            Child::Node(n) if n.component == "Notes" => Some(n),
            _ => None,
        });
        edits.push(match existing {
            Some(n) => AstEdit::Append {
                target: at(&n.path.to_string()),
                tsx: notes.concat(),
            },
            None => AstEdit::Append {
                target: at(slide),
                tsx: format!("<Notes>{}</Notes>", notes.concat()),
            },
        });
    }
    Ok(PatternFill {
        pattern: contract.id.clone(),
        design: design.id.to_string(),
        layout,
        sampled: missing.iter().map(|r| r.name.to_string()).collect(),
        edits,
    })
}

/// What a role takes of the pattern's sample.
enum Held {
    /// The value of its prop, as code.
    Value(String),
    /// The elements that stand in the call for a component role, as code.
    Elements(String),
}

/// The refusal of a fill that leaves `role` of `contract` without a value.
fn unfilled(contract: &PatternView, role: &RoleView) -> QueryError {
    QueryError::edit(format!(
        "{} requires the role {}, which no unit fills",
        contract.id, role.name
    ))
}

/// What each of the roles `missing` of `contract` takes of `call`, the pattern holding its
/// sample, in their order.
///
/// # Errors
///
/// `edit` for a role with no sample: a picture role in a deck that holds no picture.
fn sample_values(
    files: &Files,
    contract: &PatternView,
    missing: &[&RoleView],
    call: &Node,
) -> Result<Vec<Held>, QueryError> {
    let held = missing.iter().map(|role| {
        let elements = || {
            let nodes = call.children.iter().filter_map(|child| match child {
                Child::Node(node) => Some(print_element_with(node, &|_| None).0),
                Child::Text(_) => None,
            });
            Some(nodes.collect::<String>()).filter(|code| !code.is_empty())
        };
        let text = || {
            let text = text_of(call);
            (!text.is_empty()).then(|| print_string(&text))
        };
        match role.kind {
            RoleKind::Component => elements().map(Held::Elements),
            RoleKind::Picture if deck_picture(files).is_none() => None,
            _ => {
                let prop = call.props.get(role.name.as_str());
                let code = prop.map(|value| value_code(value, &|_| None));
                code.or_else(|| role.children.then(text).flatten())
                    .map(Held::Value)
            }
        }
        .ok_or_else(|| unfilled(contract, role))
    });
    held.collect()
}

/// The edits that write the request's slide as a call of its slide pattern, the content
/// units placed as the request says, on the layout that holds every placeholder its design
/// fills. The slide's key and its speaker notes stay; an element no unit names stays where it
/// is. A required role no unit fills holds the pattern's sample, whose words are those of
/// `example`, and is named in [`PatternFill::sampled`]; an optional one stays empty. The
/// versions a new call of the pattern pins ([`new_call`]) are pinned with it.
///
/// # Errors
///
/// A pattern, a design, a role or an element there is none of, a deck none of whose slide
/// layouts holds the design's placeholders, one that builds a component the design needs at an
/// older contract version (`design-needs-contract`), and a required picture role no unit fills
/// in a deck that holds no picture.
pub fn pattern_fill(
    registry: &Registry,
    files: &Files,
    built: &Built,
    tree: &Node,
    request: &FillRequest,
    example: &SampleSpec,
) -> Result<PatternFill, QueryError> {
    let sources = PatternSources::of_deck(registry, files);
    let (contract, design, layout_type) =
        pattern_records(&sources, &request.pattern, request.design.as_deref())?;
    let deck = SampleDeck {
        files,
        tree,
        fonts: None,
    };
    let id = contract.id.as_str();
    let sample =
        || new_call(registry, &deck, id, &design, example, &BTreeMap::new()).map(|made| made.call);
    let components = DeckComponents::of_files(registry, files);
    let pins = entering(registry, &components, &deck, id, &design)?.pins;
    let mut fill = fill_with(
        files,
        built,
        tree,
        &request.slide,
        &contract,
        DesignRef {
            sources: &sources,
            id: &design,
            layout_type: layout_type.as_deref(),
            sample: Some(&sample),
        },
        &request.units,
    )?;
    if !pins.is_empty() {
        fill.edits.push(AstEdit::SetLibraryPins { pins });
    }
    Ok(fill)
}

/// A swap of the slide-pattern call at `element` to the pattern `target`, as
/// [`swap_component_edits`] makes it, with the slide's `layout` written for the layout the
/// target's design needs; `pattern-layout-missing` where the deck has none.
pub fn swap_pattern_edits(
    registry: &Registry,
    files: &Files,
    built: &Built,
    tree: &Node,
    element: &str,
    target: &str,
    design: Option<&str>,
) -> Result<ComponentSwap, QueryError> {
    let sources = PatternSources::of_deck(registry, files);
    let (contract, next, layout_type) = pattern_records(&sources, target, design)?;
    let layout = place(built, &contract, layout_type.as_deref()).required(&contract, &next)?;
    let mut swap = swap_component_edits(
        registry,
        &DeckComponents::of_files(registry, files),
        files,
        tree,
        element,
        target,
        Some(&next),
    )?;
    let slide = slide_of(tree, element)
        .ok_or_else(|| QueryError::edit(format!("{element} stands on no slide")))?;
    let follows = match slide.props.get("layout") {
        Some(Prop::String(l)) => l == &layout,
        _ => false,
    };
    if !follows {
        swap.edits.push(AstEdit::SetProp {
            target: Target::Path {
                element: slide.path.to_string(),
            },
            prop: "layout".into(),
            value: print_string(&layout),
        });
    }
    Ok(swap)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::str;

    use typeslides_doc::{ENTRY, build, evaluate, read_folder};
    use typeslides_registry::contract::{DesignForm, Gallery, InsertMeta, Placeholders, RoleMeta};
    use typeslides_registry::meta::{PropGroup, PropMeta, TsType};

    use super::*;
    use crate::SlidesQueryError;
    use crate::ast::SLIDES_LANG;
    use typecore_lang::ast::lower;
    use typecore_lang::ast::support::apply;
    use typeslides_registry::contract::{ComponentContract, DesignMeta, Level};

    const fn role(name: &'static str, kind: RoleKind, required: bool) -> RoleMeta {
        RoleMeta {
            name,
            kind,
            required,
            children: false,
            items: &[],
            min: None,
            max: None,
            levels: None,
            accepts: &[],
            chars: None,
            prop: PropMeta::new(name, TsType::Name("string"), PropGroup::Required, ""),
        }
    }

    /// A slide pattern of a title and a list of points, its design on the title and the body.
    const PATTERN: ComponentContract = ComponentContract {
        id: "PointsSlide",
        level: Level::Slide,
        version: 1,
        label: None,
        summary: "A title over a list of points.",
        gallery: Gallery::Text,
        also: None,
        relations: &[],
        intents: &[],
        keywords: &[],
        roles: &[
            role("title", RoleKind::Text, true),
            role("points", RoleKind::List, true),
        ],
        settings: &[],
        insert: InsertMeta::NONE,
        placeholders: Some(Placeholders {
            fills: &["title"],
            area: Some(("body", 1)),
        }),
        default_design: "basic",
        mappings: &[],
        changes: None,
    };

    const fn design(layout_type: Option<&'static str>) -> DesignMeta {
        DesignMeta {
            component: "PointsSlide",
            id: "basic",
            version: 1,
            label: None,
            form: DesignForm::Tree {
                module: "@typeslides/library/patterns/PointsSlide/designs/basic.tsx",
            },
            requires_contract: 1,
            renders: &[],
            limits: &[],
            settings: &[],
            layout_type,
            changes: None,
        }
    }

    /// The example master's deck with a two-content slide.
    fn deck() -> Files {
        let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/components");
        let mut files: Files = read_folder(&package.join("catalog/examples/_shared"))
            .expect("the master")
            .into_iter()
            .map(|(path, bytes)| (format!("_shared/{path}"), bytes))
            .collect();
        files.insert(
            ENTRY.into(),
            b"import { P, Placeholder, Presentation, Slide, Title } from \"@typeslides/components\";\nimport { ExampleMaster } from \"./_shared/master\";\n\nexport default (\n  <Presentation slideSize={{ width: \"33.867cm\", height: \"19.05cm\" }}>\n    <ExampleMaster />\n    <Slide layout=\"twoObj\" key=\"two\">\n      <Title>Results</Title>\n      <Placeholder key=\"left\" type=\"body\" idx={1}><P>Revenue grew</P><P>Costs fell</P></Placeholder>\n      <Placeholder key=\"right\" type=\"body\" idx={2}><P>Say the margin last</P></Placeholder>\n    </Slide>\n  </Presentation>\n);\n".to_vec(),
        );
        files
    }

    #[test]
    fn the_layout_holds_every_placeholder_the_design_fills_its_type_breaking_the_tie() {
        let built = build(&deck(), ENTRY, None).expect("the deck builds");
        let layout_for = |contract: &ComponentContract, design: &DesignMeta| {
            let view = PatternView::of_contract(contract);
            place(&built, &view, design.layout_type).required(&view, design.id)
        };
        assert_eq!(layout_for(&PATTERN, &design(None)).unwrap(), "obj");
        assert_eq!(
            layout_for(&PATTERN, &design(Some("secHead"))).unwrap(),
            "secHead"
        );
        const PICTURES: ComponentContract = ComponentContract {
            placeholders: Some(Placeholders {
                fills: &["pic", "chart"],
                area: None,
            }),
            ..PATTERN
        };
        let err = layout_for(&PICTURES, &design(None)).expect_err("none holds both");
        assert!(
            matches!(err.product_error(), Some(SlidesQueryError::PatternLayoutMissing { nearest, needs, .. })
                if nearest.as_deref() == Some("picTx") && needs == &["pic", "chart"]),
            "{err:?}"
        );
        assert_eq!(
            serde_json::to_value(&err).unwrap()["kind"],
            "pattern-layout-missing"
        );
    }

    #[test]
    fn a_slide_filled_into_a_pattern_writes_its_call_its_design_and_its_layout() {
        let files = deck();
        let built = build(&files, ENTRY, None).expect("the deck builds");
        let tree = evaluate(&files, ENTRY).expect("the deck evaluates").root;
        let slide = "Presentation[0]/Slide[\"two\"]";
        let unit = |element: &str, to: UnitTo| UnitChoice {
            element: format!("{slide}/{element}"),
            path: Vec::new(),
            to,
        };
        let role = |r: &str| UnitTo::Role { role: r.into() };
        let units = [
            unit("Title[0]", role("title")),
            unit("Placeholder[\"left\"]/P[0]", role("points")),
            unit("Placeholder[\"left\"]/P[1]", role("points")),
            unit("Placeholder[\"left\"]", UnitTo::Drop),
            unit("Placeholder[\"right\"]", UnitTo::Notes),
        ];
        let fill = fill_with(
            &files,
            &built,
            &tree,
            slide,
            &PatternView::of_contract(&PATTERN),
            DesignRef {
                sources: &PatternSources::library(),
                id: "basic",
                layout_type: Some("obj"),
                sample: None,
            },
            &units,
        )
        .expect("the fill");
        assert_eq!(fill.layout, "obj");
        let edits = lower(&SLIDES_LANG, &files, Some(&tree), &fill.edits).expect("the edits lower");
        let text = apply(str::from_utf8(&files[ENTRY]).unwrap(), &edits);
        assert!(
            text.contains("<Slide layout=\"obj\" key=\"two\">\n      <PointsSlide design=\"basic\" title=\"Results\" points={[\"Revenue grew\", \"Costs fell\"]} />"),
            "{text}"
        );
        assert!(
            !text.contains("<Title>") && !text.contains("Placeholder key"),
            "{text}"
        );
        assert!(
            text.contains("<Notes><P>{\"Say the margin last\"}</P></Notes></Slide>"),
            "{text}"
        );
        assert!(text.contains(", Notes }"), "{text}");
        // A required role no unit fills is refused.
        let err = fill_with(
            &files,
            &built,
            &tree,
            slide,
            &PatternView::of_contract(&PATTERN),
            DesignRef {
                sources: &PatternSources::library(),
                id: "basic",
                layout_type: None,
                sample: None,
            },
            &units[..1],
        )
        .expect_err("refused");
        assert!(
            err.to_string().contains("requires the role points"),
            "{err}"
        );
    }
}
