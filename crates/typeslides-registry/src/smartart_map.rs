//! Imported SmartArt as library components (`docs/design/component-model.md`, import): the
//! layout map `packages/library/smartart.json` names, for each SmartArt layout id, the
//! component and design a diagram of that layout becomes, and [`Registry::smartart_component`]
//! reads a diagram's data model into that component's content. A layout the map does not name
//! has no component to become.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;

use crate::Registry;
use crate::contract::DESIGN_PROP;
use crate::library::generated;
use typecore_registry::node::{Child, Node, Prop};

/// How a diagram's points become the component's items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum SmartArtItems {
    /// The top points, in order, as `items`, each its text.
    List,
    /// The points as a tree, as `items`, each its text and its children's `items`.
    Tree,
    /// The first top point as `center`, its children as `items`.
    Hub,
}

/// One entry of the layout map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SmartArtLayout {
    /// The layout's `uniqueId`.
    pub layout: &'static str,
    pub component: &'static str,
    pub design: &'static str,
    pub items: SmartArtItems,
}

/// One point of a diagram's data model as content: its text and the points under it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SmartArtPoint {
    /// The point's `modelId`.
    pub model_id: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<SmartArtPoint>,
}

/// What a diagram becomes.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SmartArtSwap {
    /// The component and design its layout maps to, the points it reads, and the call that
    /// writes them, unplaced.
    Component {
        layout: String,
        component: &'static str,
        design: &'static str,
        points: Vec<SmartArtPoint>,
        #[serde(skip)]
        call: Box<Node>,
    },
    /// The layout the map does not name, or none the diagram states.
    NoComponent { layout: Option<String> },
}

/// A diagram's data model and layout definition: its first two children.
fn parts(diagram: &Node) -> (Option<&Node>, Option<&Node>) {
    let mut nodes = diagram.children.iter().filter_map(|c| match c {
        Child::Node(n) => Some(&**n),
        Child::Text(_) => None,
    });
    (nodes.next(), nodes.next())
}

fn list(prop: Option<&Prop>) -> Vec<&Prop> {
    match prop {
        Some(Prop::List(items)) => items.iter().collect(),
        Some(Prop::Null) | None => Vec::new(),
        Some(one) => vec![one],
    }
}

fn string<'p>(object: &'p BTreeMap<String, Prop>, name: &str) -> Option<&'p str> {
    match object.get(name)? {
        Prop::String(s) => Some(s),
        _ => None,
    }
}

fn order(object: &BTreeMap<String, Prop>, name: &str) -> f64 {
    match object.get(name) {
        Some(Prop::Number(n)) => *n,
        _ => 0.0,
    }
}

/// The text a point's text body holds: its paragraphs' runs, the paragraphs joined by a space.
fn text_of(point: &BTreeMap<String, Prop>) -> String {
    let Some(Prop::Object(body)) = point.get("t") else {
        return String::new();
    };
    list(body.get("p"))
        .into_iter()
        .filter_map(|p| match p {
            Prop::Object(p) => Some(
                list(p.get("r"))
                    .into_iter()
                    .filter_map(|r| match r {
                        Prop::Object(r) => string(r, "t").map(str::to_string),
                        _ => None,
                    })
                    .collect::<String>(),
            ),
            _ => None,
        })
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The layout id a diagram states: its layout definition's `uniqueId`, else its document
/// point's `loTypeId`.
fn layout_of(model: Option<&Node>, layout: Option<&Node>) -> Option<String> {
    if let Some(Prop::String(id)) = layout.and_then(|l| l.props.get("uniqueId")) {
        return Some(id.clone());
    }
    let points = list(model?.props.get("ptLst").and_then(|p| match p {
        Prop::Object(o) => o.get("pt"),
        _ => None,
    }));
    points.into_iter().find_map(|p| match p {
        Prop::Object(p) if string(p, "type") == Some("doc") => match p.get("prSet") {
            Some(Prop::Object(set)) => string(set, "loTypeId").map(str::to_string),
            _ => None,
        },
        _ => None,
    })
}

/// The content points of a data model as a tree under its document point: a point of type
/// `node` (the default), linked to its parent by a `parOf` connection (the default), in
/// `srcOrd` order.
fn tree(model: &Node) -> Vec<SmartArtPoint> {
    let object = |name: &str| match model.props.get(name) {
        Some(Prop::Object(o)) => Some(o),
        _ => None,
    };
    let points = list(object("ptLst").and_then(|o| o.get("pt")));
    let mut texts = BTreeMap::new();
    let mut doc = None;
    for p in points {
        let Prop::Object(p) = p else { continue };
        let Some(id) = string(p, "modelId") else {
            continue;
        };
        match string(p, "type").unwrap_or("node") {
            "doc" => doc = Some(id.to_string()),
            "node" => {
                texts.insert(id.to_string(), text_of(p));
            }
            _ => {}
        }
    }
    let mut children: BTreeMap<String, Vec<(f64, String)>> = BTreeMap::new();
    for c in list(object("cxnLst").and_then(|o| o.get("cxn"))) {
        let Prop::Object(c) = c else { continue };
        if string(c, "type").unwrap_or("parOf") != "parOf" {
            continue;
        }
        let (Some(src), Some(dest)) = (string(c, "srcId"), string(c, "destId")) else {
            continue;
        };
        children
            .entry(src.to_string())
            .or_default()
            .push((order(c, "srcOrd"), dest.to_string()));
    }
    fn under(
        id: &str,
        children: &BTreeMap<String, Vec<(f64, String)>>,
        texts: &BTreeMap<String, String>,
        depth: usize,
    ) -> Vec<SmartArtPoint> {
        let mut kids = children.get(id).cloned().unwrap_or_default();
        kids.sort_by(|a, b| a.0.total_cmp(&b.0));
        kids.into_iter()
            .filter_map(|(_, child)| {
                let text = texts.get(&child)?.clone();
                // A data model that loops ends where it comes back.
                let below = if depth < texts.len() {
                    under(&child, children, texts, depth + 1)
                } else {
                    Vec::new()
                };
                Some(SmartArtPoint {
                    model_id: child,
                    text,
                    children: below,
                })
            })
            .collect()
    }
    match doc {
        Some(doc) => under(&doc, &children, &texts, 0),
        None => Vec::new(),
    }
}

fn texts(points: &[SmartArtPoint]) -> Prop {
    Prop::List(
        points
            .iter()
            .map(|p| Prop::String(p.text.clone()))
            .collect(),
    )
}

fn tree_items(points: &[SmartArtPoint]) -> Prop {
    Prop::List(
        points
            .iter()
            .map(|p| {
                if p.children.is_empty() {
                    Prop::String(p.text.clone())
                } else {
                    Prop::Object(BTreeMap::from([
                        ("text".to_string(), Prop::String(p.text.clone())),
                        ("items".to_string(), tree_items(&p.children)),
                    ]))
                }
            })
            .collect(),
    )
}

impl Registry {
    /// Every entry of the SmartArt layout map.
    pub fn smartart_layouts(&self) -> &'static [SmartArtLayout] {
        generated::SMARTART
    }

    /// What the imported `diagram` (a `Diagram` node, its data model and layout definition its
    /// first children) becomes: the component and design the map names for its layout, with
    /// its points as that component's items and the call that writes its design and those
    /// items under the diagram's key, which its caller places; or no component, for a layout
    /// the map does not name.
    pub fn smartart_component(&self, diagram: &Node) -> SmartArtSwap {
        let (model, layout) = parts(diagram);
        let id = layout_of(model, layout);
        let Some(entry) = id
            .as_deref()
            .and_then(|id| self.smartart_layouts().iter().find(|e| e.layout == id))
        else {
            return SmartArtSwap::NoComponent { layout: id };
        };
        let points = model.map(tree).unwrap_or_default();
        let mut call = Node::new(entry.component);
        call.key = diagram.key.clone();
        call.source = diagram.source.clone();
        call.path = diagram.path.clone();
        call.props.insert(
            DESIGN_PROP.to_string(),
            Prop::String(entry.design.to_string()),
        );
        match entry.items {
            SmartArtItems::List => {
                call.props.insert("items".into(), texts(&points));
            }
            SmartArtItems::Tree => {
                call.props.insert("items".into(), tree_items(&points));
            }
            SmartArtItems::Hub => {
                if let Some(center) = points.first() {
                    call.props
                        .insert("center".into(), Prop::String(center.text.clone()));
                    call.props.insert("items".into(), texts(&center.children));
                }
            }
        }
        SmartArtSwap::Component {
            layout: entry.layout.to_string(),
            component: entry.component,
            design: entry.design,
            points,
            call: Box::new(call),
        }
    }
}
