//! The blocks of a slide (`docs/design/agent-authoring.md`, 「원문 편집 질의」): the nodes one
//! run of a function component call built, and each library component's node, with the box
//! their laid-out elements cover.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_author::element_at;
use typecore_registry::{Child, Node, Source};
use typeslides_registry::Registry;
use typeslides_registry::contract::DeckComponents;

use crate::SlideReport;
use typecore_lang::QueryError;
use typecore_lang::ast::node_at;
use typecore_lang::{AuthoringUnit, EmuRect, Rect};

/// What a block is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum BlockKind {
    /// One run of a call of a function component of the deck.
    Call,
    /// A library component's node, whose expansion is not selected apart.
    Library,
}

/// One block of a slide.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Block {
    pub kind: BlockKind,
    /// The component the call or the node names.
    pub component: String,
    /// A library contract's call, or a call of a deck component or a deck design: the
    /// component and the design it draws through (`docs/design/component-model.md`,
    /// expansion and evaluation).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub design: Option<BlockDesign>,
    /// Where the call's element, or the library node's element, is written.
    pub source: Source,
    /// The item indexes of the `map` callbacks around the call, innermost first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<usize>,
    /// The element paths of the nodes the block holds that no block inside it holds.
    pub nodes: Vec<String>,
    /// The blocks inside it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<Block>,
    /// The box its laid-out elements cover, when the slide's layout report was given and
    /// any of them has a frame.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<Rect>,
}

/// The contract and design of a library block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BlockDesign {
    pub contract: String,
    pub design: String,
}

/// A slide's blocks and the nodes written on it outside every block.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct SlideBlocks {
    /// The slide's element path.
    pub slide: String,
    pub nodes: Vec<String>,
    pub blocks: Vec<Block>,
}

/// One step of the calls a node was built through below the slide: the call and the items of
/// the `map` callbacks around it.
type Step = (Source, Vec<usize>);

fn same(a: &Source, b: &Source) -> bool {
    a.file == b.file && a.line == b.line && a.column == b.column
}

/// The calls `node` was built through that `slide` was not, outermost first.
fn steps(node: &Node, slide: &Node) -> Vec<Step> {
    let own = node.call_stack.len();
    let outer = slide.call_stack.len().min(own);
    // The calls the slide was built through are the outermost ones of its nodes.
    let below = own - outer;
    (0..below)
        .rev()
        .map(|i| {
            let items = node.map_items.get(i + 1).cloned().unwrap_or_default();
            (node.call_stack[i].clone(), items)
        })
        .collect()
}

/// A block's tree while it is gathered.
struct Gather {
    nodes: Vec<String>,
    blocks: Vec<(BlockKind, String, Step, Gather)>,
    design: Option<BlockDesign>,
}

impl Gather {
    fn new() -> Self {
        Gather {
            nodes: Vec::new(),
            blocks: Vec::new(),
            design: None,
        }
    }

    /// The block of `step` among this block's, made when it is new.
    fn child(&mut self, kind: BlockKind, component: &str, step: &Step) -> &mut Gather {
        let at = self
            .blocks
            .iter()
            .position(|(k, _, s, _)| *k == kind && same(&s.0, &step.0) && s.1 == step.1);
        let at = match at {
            Some(at) => at,
            None => {
                self.blocks
                    .push((kind, component.to_string(), step.clone(), Gather::new()));
                self.blocks.len() - 1
            }
        };
        &mut self.blocks[at].3
    }
}

/// The component each call names, as its source writes it, read once per call.
struct Names<'f> {
    files: &'f dyn Fn(&str) -> Option<String>,
    known: BTreeMap<(String, u32, u32), String>,
}

impl Names<'_> {
    fn of(&mut self, call: &Source) -> String {
        let key = (call.file.clone(), call.line, call.column);
        if let Some(name) = self.known.get(&key) {
            return name.clone();
        }
        let name = (self.files)(&call.file)
            .and_then(|text| {
                element_at(&call.file, &text, call)
                    .ok()
                    .flatten()
                    .map(|r| r.name)
            })
            .unwrap_or_default();
        self.known.insert(key, name.clone());
        name
    }
}

/// What tells the blocks apart: the registry, and the deck's own components.
struct Found<'a> {
    registry: &'a Registry,
    deck: Option<&'a DeckComponents>,
}

fn gather(node: &Node, slide: &Node, found: &Found<'_>, names: &mut Names<'_>, root: &mut Gather) {
    let registry = found.registry;
    let mut at = &mut *root;
    for step in steps(node, slide) {
        let name = names.of(&step.0);
        at = at.child(BlockKind::Call, &name, &step);
    }
    let path = node.path.to_string();
    // A deck design runs in a frame at its call, so what it drew holds the call's position
    // and the call's items as its innermost step: the call's run is that block.
    if let (Some((tag, design)), Some(source)) = (
        found.deck.and_then(|d| d.call_of(registry, node)),
        node.source.clone(),
    ) {
        let step = (source, node.map_items.first().cloned().unwrap_or_default());
        let block = at.child(BlockKind::Call, tag, &step);
        block.nodes.push(path);
        block.design = Some(BlockDesign {
            contract: tag.to_string(),
            design,
        });
        for c in &node.children {
            if let Child::Node(n) = c {
                gather(n, slide, found, names, root);
            }
        }
        return;
    }
    if registry.is_library(&node.component) {
        let source = node.source.clone().unwrap_or_else(|| Source {
            file: String::new(),
            line: 0,
            column: 0,
            end_line: 0,
            end_column: 0,
        });
        let block = at.child(BlockKind::Library, &node.component, &(source, Vec::new()));
        block.nodes.push(path);
        block.design = registry
            .call_design(node)
            .map(|(contract, design)| BlockDesign {
                contract: contract.id.to_string(),
                design: design.id.to_string(),
            });
        // A library component's expansion is not selected apart.
        return;
    }
    at.nodes.push(path);
    for c in &node.children {
        if let Child::Node(n) = c {
            gather(n, slide, found, names, root);
        }
    }
}

/// The union of the frames of the report's elements written as one of `paths` or inside one.
fn frame_of(paths: &[String], report: Option<&SlideReport>) -> Option<Rect> {
    let report = report?;
    let mut out: Option<(EmuRect, AuthoringUnit)> = None;
    for e in &report.elements {
        let (Some(path), Some(frame)) = (&e.path, &e.frame) else {
            continue;
        };
        if !paths
            .iter()
            .any(|p| path == p || path.starts_with(&format!("{p}/")))
        {
            continue;
        }
        let r = frame.emu;
        out = Some(match out {
            None => (r, frame.unit),
            Some((u, unit)) => {
                let x = u.x.min(r.x);
                let y = u.y.min(r.y);
                let right = (u.x + u.cx).max(r.x + r.cx);
                let bottom = (u.y + u.cy).max(r.y + r.cy);
                (
                    EmuRect {
                        x,
                        y,
                        cx: right - x,
                        cy: bottom - y,
                    },
                    unit,
                )
            }
        });
    }
    out.map(|(r, unit)| Rect::new(r, unit))
}

/// Every node path a gathered block holds, its inner blocks' included.
fn all_paths(g: &Gather, out: &mut Vec<String>) {
    out.extend(g.nodes.iter().cloned());
    for (_, _, _, inner) in &g.blocks {
        all_paths(inner, out);
    }
}

fn finish(g: Gather, report: Option<&SlideReport>) -> Vec<Block> {
    g.blocks
        .into_iter()
        .map(|(kind, component, (source, items), inner)| {
            let mut paths = Vec::new();
            all_paths(&inner, &mut paths);
            let frame = frame_of(&paths, report);
            Block {
                kind,
                component,
                design: inner.design.clone(),
                source,
                items,
                nodes: inner.nodes.clone(),
                frame,
                blocks: finish(inner, report),
            }
        })
        .collect()
}

/// The blocks of the slide at element path `slide` of the evaluated `tree`: nodes built in
/// one run of a function component call (the same call and `map` items) are one block, a
/// call inside a call is a block inside a block, and a library component's node is a block
/// of its own. `files` reads a deck file's text, for the name a call's tag writes. With the
/// slide's layout report each block carries the box its elements cover.
pub fn blocks(
    tree: &Node,
    slide: &str,
    registry: &Registry,
    files: &dyn Fn(&str) -> Option<String>,
    report: Option<&SlideReport>,
) -> Result<SlideBlocks, QueryError> {
    blocks_in(tree, slide, registry, None, files, report)
}

/// [`blocks`] of a deck whose own components are `deck`: a call of one, or of a deck design of
/// a library component, is the block of the call's run, holding the call's node and what its
/// design drew, with its component and design.
pub fn blocks_in(
    tree: &Node,
    slide: &str,
    registry: &Registry,
    deck: Option<&DeckComponents>,
    files: &dyn Fn(&str) -> Option<String>,
    report: Option<&SlideReport>,
) -> Result<SlideBlocks, QueryError> {
    let node = node_at(tree, slide).ok_or_else(|| QueryError::NoElement {
        element: slide.to_string(),
    })?;
    let mut root = Gather::new();
    let mut names = Names {
        files,
        known: BTreeMap::new(),
    };
    let found = Found { registry, deck };
    for c in &node.children {
        if let Child::Node(n) = c {
            gather(n, node, &found, &mut names, &mut root);
        }
    }
    let nodes = root.nodes.clone();
    Ok(SlideBlocks {
        slide: slide.to_string(),
        nodes,
        blocks: finish(root, report),
    })
}
