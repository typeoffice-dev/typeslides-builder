//! Slide patterns and tree designs on the query path (`docs/design/component-model.md`,
//! 「슬라이드 패턴」, 「전개와 평가」).
//!
//! An agent writes a slide pattern's content under its contract's schema
//! (`catalog/<pattern>.schema.json`), and [`print_pattern_slide`] prints it as a slide module
//! holding one call of the pattern. [`drawn`] answers what a library design draws for a call
//! of its full sample: a native design's expansion, or the roots a tree design's function
//! returns when the JSX runtime runs it, which the registry cannot run. The conformance checks
//! of a tree design ([`check_tree_design`]) and the library's catalogs, with each design's
//! facets ([`library_catalogs`]), are made from it.

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use typecore_doc::Files;
use typecore_registry::{Child, Node, Prop};
use typeslides_doc::evaluate;
use typeslides_registry::contract::{
    ComponentContract, DESIGN_PROP, DesignForm, DesignMeta, Failure, Level, SampleSpec,
};
use typeslides_registry::{Registry, library_catalog};

use crate::structured::prop;
use typecore_lang::QueryError;

fn invalid(message: String) -> QueryError {
    QueryError::Structured { message }
}

/// The slide module of one call of the slide pattern `pattern` with `content`, an object
/// its contract's schema takes: its path in the deck folder (`slides/<key>.tsx`) and its
/// TSX. The slide is keyed `key` and placed on the slide layout named by the type token of
/// the design `content` names (the contract's default without one), which is the slide
/// layout's id in a deck made from the catalog's master; the call states `design`.
pub fn print_pattern_slide(
    registry: &Registry,
    pattern: &str,
    key: &str,
    content: &Value,
) -> Result<(String, String), QueryError> {
    let contract = registry
        .contract(pattern)
        .filter(|c| c.level == Level::Slide)
        .ok_or_else(|| invalid(format!("{pattern} is no slide pattern")))?;
    let fields = content
        .as_object()
        .ok_or_else(|| invalid(format!("the content of {pattern} is an object")))?;
    let design_id = match fields.get(DESIGN_PROP) {
        None => contract.default_design.to_string(),
        Some(Value::String(d)) => d.clone(),
        Some(_) => return Err(invalid(format!("{pattern}'s design is a name"))),
    };
    let design = registry
        .design(contract.id, &design_id)
        .ok_or_else(|| invalid(format!("{pattern} has no design {design_id:?}")))?;
    let mut call = Node::new(contract.id);
    call.props
        .insert(DESIGN_PROP.into(), Prop::String(design_id.clone()));
    for (name, value) in fields {
        if name == DESIGN_PROP {
            continue;
        }
        if name == "children" {
            call.children.push(child(value, pattern)?);
            continue;
        }
        call.props.insert(name.clone(), prop(value, name)?);
    }
    let mut slide = Node::new("Slide");
    slide.key = Some(key.to_string());
    if let Some(layout) = design.layout_type {
        slide
            .props
            .insert("layout".into(), Prop::String(layout.to_string()));
    }
    let deck = Node::new("Presentation").child(slide.child(call));
    let mut files = typeslides_author::print_deck(&deck);
    files.remove("deck.tsx");
    files
        .into_iter()
        .next()
        .ok_or_else(|| invalid(format!("the {pattern} slide printed no module")))
}

/// A pattern call's child: text, or `{ component, props }` for a component role.
fn child(value: &Value, pattern: &str) -> Result<Child, QueryError> {
    match value {
        Value::String(t) => Ok(Child::Text(t.clone())),
        Value::Object(o) => {
            let component = o
                .get("component")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid(format!("{pattern}'s child names its component")))?;
            let mut node = Node::new(component);
            if let Some(Value::Object(props)) = o.get("props") {
                for (name, v) in props {
                    node.props.insert(name.clone(), prop(v, name)?);
                }
            }
            Ok(Child::from(node))
        }
        _ => Err(invalid(format!(
            "{pattern}'s child is text or {{ component, props }}"
        ))),
    }
}

/// A prop value as a JavaScript expression.
pub(crate) fn js(p: &Prop) -> String {
    serde_json::to_string(&json(p)).unwrap_or_else(|_| "null".into())
}

fn json(p: &Prop) -> Value {
    match p {
        Prop::Null => Value::Null,
        Prop::Bool(b) => Value::Bool(*b),
        Prop::Number(n) => serde_json::Number::from_f64(*n).map_or(Value::Null, Value::Number),
        Prop::String(s) => Value::String(s.clone()),
        Prop::List(items) => Value::Array(items.iter().map(json).collect()),
        Prop::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(k, v)| (k.clone(), json(v)))
                .collect::<Map<String, Value>>(),
        ),
    }
}

/// A child as JSX.
pub(crate) fn jsx(c: &Child) -> String {
    match c {
        Child::Text(t) => format!("{{{}}}", serde_json::to_string(t).unwrap_or_default()),
        Child::Node(n) => {
            let props: BTreeMap<String, Value> =
                n.props.iter().map(|(k, v)| (k.clone(), json(v))).collect();
            let inner: String = n.children.iter().map(jsx).collect();
            format!(
                "<{} {{...{}}}>{inner}</{}>",
                n.component,
                serde_json::to_string(&props).unwrap_or_default(),
                n.component
            )
        }
    }
}

/// What the tree design `design` of `contract` draws for a call with `props` and
/// `children`, as the JSX runtime runs it: its roots under one node.
fn run_tree(
    contract: &ComponentContract,
    design: &DesignMeta,
    props: &BTreeMap<String, Prop>,
    children: &[Child],
) -> Result<Node, String> {
    let mut stated: BTreeMap<String, Prop> = props.clone();
    stated.insert(DESIGN_PROP.into(), Prop::String(design.id.to_string()));
    let spread = js(&Prop::Object(stated));
    let inner: String = children.iter().map(jsx).collect();
    let imports: Vec<&str> = children
        .iter()
        .filter_map(|c| match c {
            Child::Node(n) => Some(n.component.as_str()),
            Child::Text(_) => None,
        })
        .collect();
    let source = format!(
        "import {{ Presentation, Slide }} from \"@typeslides/components\";\n\
         import {{ {tags} }} from \"@typeslides/library\";\n\n\
         export default (\n  <Presentation>\n    <Slide key=\"sample\">\n      <{tag} {{...{spread}}}>{inner}</{tag}>\n    </Slide>\n  </Presentation>\n);\n",
        tags = std::iter::once(contract.id)
            .chain(imports)
            .collect::<Vec<_>>()
            .join(", "),
        tag = contract.id,
    );
    let files = Files::from([("deck.tsx".to_string(), source.into_bytes())]);
    let evaluated = evaluate(&files, "deck.tsx").map_err(|e| e.to_string())?;
    if let Some(d) = evaluated.diagnostics.first() {
        return Err(d.to_string());
    }
    let call = find(&evaluated.root, contract.id)
        .ok_or_else(|| format!("the sample has no {} call", contract.id))?;
    let mut out = Node::new("Drawn");
    out.children = call.children.clone();
    Ok(out)
}

fn find<'n>(node: &'n Node, component: &str) -> Option<&'n Node> {
    if node.component == component {
        return Some(node);
    }
    node.children.iter().find_map(|c| match c {
        Child::Node(n) => find(n, component),
        Child::Text(_) => None,
    })
}

/// What `design` of `contract` draws for a call of its full sample
/// ([`Registry::sample_call`]): a native design's expansion; a tree design's roots, which the
/// JSX runtime draws, under one node.
pub fn drawn(
    registry: &Registry,
    contract: &ComponentContract,
    design: &DesignMeta,
) -> Result<Node, String> {
    drawn_for(registry, contract, design, &SampleSpec::default()).map(|(_, drawn)| drawn)
}

/// The sample call `spec` describes of `design` of `contract`, and what the design draws for
/// it (see [`drawn`]).
pub(crate) fn drawn_for(
    registry: &Registry,
    contract: &ComponentContract,
    design: &DesignMeta,
    spec: &SampleSpec,
) -> Result<(Node, Node), String> {
    let call = registry.sample_call(contract, design, spec)?;
    let drawn = draw_call(registry, contract, design, &call)?;
    Ok((call, drawn))
}

/// What `design` of `contract` draws for `call`, a call of it: a native design's expansion, or
/// a tree design's roots under one node (see [`drawn`]).
pub(crate) fn draw_call(
    registry: &Registry,
    contract: &ComponentContract,
    design: &DesignMeta,
    call: &Node,
) -> Result<Node, String> {
    let drawing = registry
        .design_drawing(contract.id, design.id)
        .ok_or_else(|| format!("design {} has no drawing design", design.id))?;
    match drawing.form {
        DesignForm::Tree { .. } => {
            let mut props = call.props.clone();
            props.remove(DESIGN_PROP);
            run_tree(contract, design, &props, &call.children)
        }
        DesignForm::Native { .. } | DesignForm::Values { .. } => {
            registry.expand(call).map_err(|d| d.to_string())
        }
    }
}

/// The children an author wrote in `call`: a call of a tree design holds what the JSX runtime
/// drew for it, among which the authored children stand at their own source, outside every
/// design module; any other call's children are its own.
fn authored_children(registry: &Registry, call: &Node) -> Vec<Child> {
    fn written(registry: &Registry, node: &Node, out: &mut Vec<Child>) {
        let in_design = node
            .source
            .as_ref()
            .is_some_and(|s| registry.design_module(&s.file).is_some());
        if !in_design {
            out.push(Child::from(node.clone()));
            return;
        }
        for c in &node.children {
            if let Child::Node(n) = c {
                written(registry, n, out);
            }
        }
    }
    if !registry.is_drawn(call) {
        return call.children.to_vec();
    }
    let mut out = Vec::new();
    for c in &call.children {
        if let Child::Node(n) = c {
            written(registry, n, &mut out);
        }
    }
    out
}

/// `call` of `design` of `contract` as the build takes it from the JSX runtime: a call of a
/// tree design with what its function draws for the call's props and authored children as its
/// children, any other call with its authored children. A sample or a preview built as a node
/// tree, which runs no JSX, is drawn here first.
pub(crate) fn as_drawn(
    registry: &Registry,
    contract: &ComponentContract,
    design: &DesignMeta,
    mut call: Node,
) -> Result<Node, QueryError> {
    let authored = authored_children(registry, &call);
    let tree = matches!(
        registry
            .design_drawing(contract.id, design.id)
            .map(|d| d.form),
        Some(DesignForm::Tree { .. })
    );
    call.children = if tree {
        let mut props = call.props.clone();
        props.remove(DESIGN_PROP);
        run_tree(contract, design, &props, &authored)
            .map_err(|e| invalid(format!("{} {}: {e}", contract.id, design.id)))?
            .children
    } else {
        authored.into()
    };
    Ok(call)
}

/// The conformance checks a tree design fails (`docs/design/component-model.md`, conformance
/// checks), each sample drawn as the JSX runtime draws it. A prop the design reads beyond its
/// contract is `tsc`'s to refuse (`packages/library/src/designs.check.ts`).
pub fn check_tree_design(
    registry: &Registry,
    contract: &ComponentContract,
    design: &DesignMeta,
) -> Vec<Failure> {
    let draw = |props: BTreeMap<String, Prop>, children: Vec<Child>| {
        run_tree(contract, design, &props, &children).map(|n| (n, Vec::new()))
    };
    registry.check_design_with(contract, design, &draw)
}

/// `catalog/components.json` and `catalog/patterns.json` of `@typeslides/library`, by their
/// path in the package: the contracts and their designs with the facets each design's
/// drawing gives ([`drawn`]).
pub fn library_catalogs(registry: &Registry) -> Result<Vec<(String, String)>, QueryError> {
    let drew = |c: &ComponentContract, d: &DesignMeta| drawn(registry, c, d);
    Ok(vec![
        (
            "catalog/components.json".to_string(),
            library_catalog(registry, Level::Block, &drew).map_err(invalid)?,
        ),
        (
            "catalog/patterns.json".to_string(),
            library_catalog(registry, Level::Slide, &drew).map_err(invalid)?,
        ),
    ])
}
