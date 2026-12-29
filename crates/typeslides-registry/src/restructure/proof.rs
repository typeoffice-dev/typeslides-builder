//! What P1 compares (`docs/design/import-restructuring.md`, 「증명」): the XML a part's shape
//! tree writes, and a part's own props in the form the deck builder reads them.
//!
//! A shape-tree element is proved inside its part's whole shape tree, never alone: a
//! reference (`stCxn`, `spTgt`) names a shape of the same part by its key, and the writer
//! resolves a key only among the shapes it writes in the same part.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use super::{LIFTED_COMPONENTS, at, remove};
use crate::Registry;
use crate::builds::{Shapes, add_build_list};
use crate::convenience;
use crate::deck::{default_shape_tree, part_defaults};
use crate::narration::StandIns;
use crate::sound::{add_sounds, timing_added};
use typecore_registry::diagnostic::Diagnostic;
use typecore_registry::node::{Child, Node, Prop, Shared, object};
use typecore_registry::write::Writer;
use typeslides_model::schema::p;

/// What a part's shape tree writes, as P1 compares it: the tree's XML, and the canonical
/// form of each entry the deck builder lifts into a part of its own, in document order.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeTreeProof {
    pub xml: String,
    pub lifted: Vec<Arc<Node>>,
}

/// The canonical forms of the lifted entries a shape tree held, by the node that was held. A
/// proof of a candidate set writes the part's whole shape tree again, in which every entry the
/// candidates did not touch is the same shared node as before: its canonical form is taken once
/// for all the proofs of one part, and only a node a candidate changed is canonicalised again.
#[derive(Debug, Default)]
pub struct LiftedForms {
    /// By the address of the held node, with the node itself kept so the address stays its own.
    forms: HashMap<usize, (Shared, Arc<Node>)>,
}

impl Registry {
    /// The indexes of `part`'s children that are entries of its shape tree, in order.
    pub fn shape_tree_entries(&self, part: &Node) -> Vec<usize> {
        let ct = self.props_ct(&part.component);
        part.children
            .iter()
            .enumerate()
            .filter(|(_, c)| matches!(c, Child::Node(_)))
            .filter(|(_, c)| {
                self.slot_for(&part.component, c)
                    .is_some_and(|s| s.name == "shapes")
            })
            // Alternate content holding the part's transition fills the part itself.
            .filter(|(_, c)| match (c, ct) {
                (Child::Node(n), Some(ct)) => !self.part_own(ct, n),
                _ => true,
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// What `entries` write as one part's shape tree, library calls expanded: what P1
    /// compares an element's candidate by. `preserved` holds the deck's preserved files by
    /// deck path, which a `Preserved` entry is written from.
    ///
    /// An entry the deck builder lifts into a part of its own (a chart, a diagram) stands in
    /// the tree as an empty graphic frame of its key, so references to it resolve and an effect
    /// on it is built as one; its own content is compared in its canonical form
    /// ([`ShapeTreeProof::lifted`]).
    pub fn shape_tree_xml(
        &self,
        entries: &[Child],
        preserved: &BTreeMap<String, String>,
    ) -> Result<ShapeTreeProof, Vec<Diagnostic>> {
        self.shape_tree_xml_with(entries, preserved, &mut LiftedForms::default())
    }

    /// [`Registry::shape_tree_xml`], taking the canonical form of each lifted entry from
    /// `forms` when the entry is a node it already holds, and keeping the ones it takes.
    pub fn shape_tree_xml_with(
        &self,
        entries: &[Child],
        preserved: &BTreeMap<String, String>,
        forms: &mut LiftedForms,
    ) -> Result<ShapeTreeProof, Vec<Diagnostic>> {
        let mut lifted = Vec::new();
        let entries: Vec<Child> = entries
            .iter()
            .map(|c| self.stub_lifted(c, Some((&mut lifted, &mut *forms))))
            .collect();
        let mut tree = Node::new(self.component_name("p:CT_GroupShape"));
        tree.props = default_shape_tree();
        tree.children = entries.into();
        let (tree, findings) = self.expand_tree(&tree);
        if !findings.is_empty() {
            return Err(findings);
        }
        let mut writer = Writer::new(self, self);
        writer.preserved = Arc::new(preserved.clone());
        match writer.part("p:CT_GroupShape", "p:spTree", &tree, "node") {
            Some(xml) if writer.findings.is_empty() => Ok(ShapeTreeProof { xml, lifted }),
            _ => Err(writer.findings),
        }
    }

    /// What a slide whose shape-tree entries are `entries` writes with `timing_call` (a
    /// slide's `timing` prop as its node, or an `Animate` call): the slide's XML, the
    /// timing's references to shapes resolved among the entries. R9 keeps a call where this
    /// equals what the slide writes with the timing it replaces. The call's timing takes the
    /// build list the deck builder gives it, which an imported timing that states none never
    /// matches. A `Sound` call among the entries, keyed and framed, stands as the picture it lowers
    /// to and plays in the timing as the deck builder adds it. `language` is the deck's own
    /// ([`text_language`](crate::text_language)).
    pub fn slide_timing_xml(
        &self,
        entries: &[Child],
        timing_call: &Child,
        preserved: &BTreeMap<String, String>,
        language: Option<&str>,
    ) -> Result<String, Vec<Diagnostic>> {
        // The lifted entries stand in the slide as empty frames of their key; their forms are
        // not compared here.
        let mut slide = Node::new("Slide");
        let Some((entries, sounds)) = self.lowered_sounds(entries) else {
            return Err(Vec::new());
        };
        slide.children = entries.iter().map(|c| self.stub_lifted(c, None)).collect();
        let timing_component = self.component_name("p:CT_SlideTiming");
        slide.children.push(match timing_call {
            Child::Node(call) => Child::Node(call.clone()),
            Child::Text(_) => return Err(Vec::new()),
        });
        let (mut slide, findings) = self.expand_tree(&slide);
        if !findings.is_empty() {
            return Err(findings);
        }
        let Some(Child::Node(mut timing)) = slide.children.pop() else {
            return Err(Vec::new());
        };
        // The deck builder gives a call's timing the build list of the shapes it targets.
        let animated = matches!(timing_call, Child::Node(n) if n.component == "Animate");
        if animated {
            let shapes = Shapes::of(self, &slide.children, language);
            let problems = add_build_list(&mut timing, &shapes);
            if !problems.is_empty() {
                let at = Node::clone(&timing);
                return Err(problems.into_iter().map(|p| p.at(&at)).collect());
            }
        }
        if !sounds.is_empty() {
            let (numbered, stand_ins) = StandIns::numbering(&timing);
            let Some((model, _)) = self.model_of(&numbered, "p:CT_SlideTiming", "p:timing") else {
                return Err(Vec::new());
            };
            let add = |timing: &mut p::SlideTiming, shapes: &mut StandIns| {
                let keyed = sounds.iter().map(|(key, sound)| (key.as_str(), sound));
                match add_sounds(keyed, timing, shapes)?.pop() {
                    Some((_, unmet)) => Err(unmet.to_string()),
                    None => Ok(()),
                }
            };
            timing = timing_added(self, model, stand_ins, !animated, add)
                .map_err(|_| Vec::new())?
                .into();
        }
        timing.component = timing_component;
        let mut tree = Node::new(self.component_name("p:CT_GroupShape"));
        tree.props = default_shape_tree();
        tree.children = slide.children;
        let mut csld = Node::new(self.component_name("p:CT_CommonSlideData"));
        csld.children.push(Child::from(tree));
        let mut part = Node::new(self.component_name("p:CT_Slide"));
        part.children = vec![Child::from(csld), Child::Node(timing)].into();
        let mut writer = Writer::new(self, self);
        writer.preserved = Arc::new(preserved.clone());
        match writer.part("p:CT_Slide", "p:sld", &part, "node") {
            Some(xml) if writer.findings.is_empty() => Ok(xml),
            _ => Err(writer.findings),
        }
    }

    /// A slide's `timing` prop as the node that writes it.
    pub fn timing_node(&self, timing: &Prop) -> Option<Child> {
        let Prop::Object(props) = timing else {
            return None;
        };
        let mut node = Node::new(self.component_name("p:CT_SlideTiming"));
        node.props = props.clone();
        Some(Child::from(node))
    }

    /// `child` with every lifted entry in it replaced by an empty frame of its key, the entry's
    /// canonical form added to `lifted` in document order when `forms` is given.
    pub(crate) fn stub_lifted(
        &self,
        child: &Child,
        mut forms: Option<(&mut Vec<Arc<Node>>, &mut LiftedForms)>,
    ) -> Child {
        let Child::Node(shared) = child else {
            return child.clone();
        };
        let node: &Node = shared;
        let lifted_call = self
            .meta(&node.component)
            .and_then(|m| m.expands_to)
            .is_some_and(|e| LIFTED_COMPONENTS.contains(&e));
        if LIFTED_COMPONENTS.contains(&node.component.as_str()) || lifted_call {
            if let Some((lifted, forms)) = forms {
                let form = &forms
                    .forms
                    .entry(shared.as_ptr() as usize)
                    .or_insert_with(|| (shared.clone(), Arc::new(self.canonical_node(node))))
                    .1;
                lifted.push(form.clone());
            }
            let mut stub = Node::new(self.component_name("p:CT_GraphicalObjectFrame"));
            stub.key = node.key.clone();
            // What it shows is a part of its own, so its graphic names no kind of content; a part
            // whose graphic states none does not write.
            let unnamed = object([("uri", Prop::String(String::new()))]);
            let graphic = object([("graphicData", unnamed)]);
            stub.props.insert("graphic".to_owned(), graphic);
            return Child::from(stub);
        }
        // A group, and alternate content with its branches, hold shape-tree elements.
        if !matches!(
            node.component.as_str(),
            "Group" | "AlternateContent" | "Choice" | "Fallback"
        ) {
            return child.clone();
        }
        let mut out = node.clone();
        out.children = node
            .children
            .iter()
            .map(|c| self.stub_lifted(c, forms.as_mut().map(|(l, f)| (&mut **l, &mut **f))))
            .collect();
        Child::Node(out.into())
    }

    /// A node and what it holds in the form two candidates of one rewrite are compared in:
    /// `null`s out, the empty required elements the writer writes anyway out, every unit
    /// field in its unit string (R3 is exact), where it was written left out.
    fn canonical_node(&self, node: &Node) -> Node {
        self.canonical_of(node, false)
    }

    /// [`Registry::canonical_node`] of `node`, which is already in normal form when
    /// `normalized` says so. Normal form is taken per node, so a normalised node's children
    /// are normalised too: each subtree is normalised once, at the node it is first met,
    /// never again at every level below it.
    fn canonical_of(&self, node: &Node, normalized: bool) -> Node {
        // A library call (R8's chart) is what it expands to, in the canonical form; a call
        // that does not expand stays as it is, and its children are normalised one by one.
        let owned;
        let (node, normalized) = if self.is_library(&node.component) {
            match self.expand(node) {
                Ok(e) => {
                    owned = self.normalized(&e);
                    (&owned, true)
                }
                Err(_) => (node, false),
            }
        } else if normalized {
            (node, true)
        } else {
            owned = self.normalized(node);
            (&owned, true)
        };
        let mut out = Node::new(node.component.clone());
        out.key = node.key.clone();
        out.props = crate::library::strip_nulls(node.props.clone());
        self.units_in_declared(&mut out);
        if let Some(ct) = self.props_ct(&node.component) {
            self.omit_required_empties(ct, &mut out.props);
            self.print_unit_fields(ct, &mut out.props);
        }
        out.children = node
            .children
            .iter()
            .map(|c| match c {
                Child::Node(n) => Child::from(self.canonical_of(n, normalized)),
                text => text.clone(),
            })
            .collect();
        out
    }

    /// A part's own props (`Slide`, `Layout`, `Master`) as the deck builder reads them: its
    /// conveniences resolved, the empty required elements the writer writes anyway left
    /// out, and the props it gives when absent left out where they hold that value. Two
    /// forms of a part's props that give the same canonical form write the same part.
    pub fn part_props_canonical(&self, part: &Node) -> BTreeMap<String, Prop> {
        let ct = self.props_ct(&part.component);
        let mut props = crate::library::strip_nulls(part.props.clone());
        if let Some(ct) = ct {
            props = convenience::expand(ct, &props).unwrap_or(props);
            self.omit_required_empties(ct, &mut props);
        }
        for (path, default) in part_defaults(&part.component) {
            if at(&props, path) == Some(&default) {
                remove(&mut props, path);
            }
        }
        self.omit_default_tree(&mut props);
        if part.component == "Slide" {
            super::omit_creation_id(part.key.as_deref(), &mut props);
        }
        // R3 is exact, so the two forms compare in one unit form, once the defaults (stated
        // in the file's own numbers) are out.
        if let Some(ct) = ct {
            self.print_unit_fields(ct, &mut props);
        }
        props
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PRESENTATION_COMPONENTS;
    use crate::library::NODES_NORMALISED;

    /// `depth` groups, each holding the next and a shape, and a shape at the bottom.
    fn nested(depth: usize) -> (Node, usize) {
        let mut node = Node::new("Shape");
        let mut count = 1;
        for _ in 0..depth {
            let mut group = Node::new("Group");
            group.children.push(Child::from(Node::new("Shape")));
            group.children.push(Child::from(node));
            node = group;
            count += 2;
        }
        (node, count)
    }

    fn visits(registry: &Registry, node: &Node) -> usize {
        NODES_NORMALISED.with(|n| n.set(0));
        registry.canonical_node(node);
        NODES_NORMALISED.with(|n| n.get())
    }

    #[test]
    fn the_canonical_form_of_a_deep_tree_normalises_each_node_once() {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        for depth in [10, 50, 200] {
            let (node, count) = nested(depth);
            let visited = visits(&registry, &node);
            assert!(
                visited <= count,
                "depth {depth}: {visited} nodes normalised for a tree of {count}"
            );
        }
    }

    #[test]
    fn the_canonical_form_is_the_same_whether_or_not_the_tree_was_normalised() {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        let (node, _) = nested(20);
        let once = registry.canonical_node(&node);
        let again = registry.canonical_node(&registry.normalized(&node));
        assert_eq!(format!("{once:?}"), format!("{again:?}"));
    }

    /// The nodes normalised by writing `entries` again with `forms`.
    fn written(registry: &Registry, entries: &[Child], forms: &mut LiftedForms) -> usize {
        NODES_NORMALISED.with(|n| n.set(0));
        let _ = registry.shape_tree_xml_with(entries, &BTreeMap::new(), forms);
        NODES_NORMALISED.with(|n| n.get())
    }

    #[test]
    fn a_lifted_entry_no_candidate_touched_is_canonicalised_once_for_all_the_proofs() {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        let lifted = LIFTED_COMPONENTS[0];
        let entries = vec![
            Child::from(Node::new("Shape")),
            Child::from(Node::new(lifted)),
        ];
        let mut forms = LiftedForms::default();
        let first = written(&registry, &entries, &mut forms);
        assert!(first > 0, "the lifted entry was not canonicalised");
        // A trial copies the entries and changes one shape: the lifted node stays the same one.
        let mut trial = entries.clone();
        if let Child::Node(shape) = &mut trial[0] {
            shape.key = Some("changed".into());
        }
        for _ in 0..5 {
            assert_eq!(written(&registry, &trial, &mut forms), 0);
        }
        // A candidate that replaced the lifted node is canonicalised, once.
        let mut replaced = entries.clone();
        replaced[1] = Child::from(Node::new(lifted));
        assert_eq!(written(&registry, &replaced, &mut forms), first);
        assert_eq!(written(&registry, &replaced, &mut forms), 0);
    }
}
