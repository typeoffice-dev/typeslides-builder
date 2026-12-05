//! The shape references of a printed part, written as the keys of the shapes they name.
//!
//! A part names a shape by its number (`p:spTgt@spid`, `a:stCxn@id`, ...); a deck names it
//! by its key, which survives a shape being added or removed. The fields that name a shape
//! are the registry's ([`Registry::shape_references`]), found by their type so a reference is rewritten
//! wherever it sits among the part's props and child nodes.

use std::collections::BTreeMap;

use typecore_ooxml::{FieldKind, TypeBinding};

use crate::Registry;
use typecore_registry::node::{Child, Node, Prop};
use typecore_registry::units::number;
use typecore_registry::write::{ALTERNATE_CONTENT, PRESERVED, Target, prop_names};

/// Rewrites the references among `props` (the props of a part of type `part`) and among
/// `shapes` (the children of a shape tree of type `tree`) whose number is in `keys`. A
/// reference to a number no shape states is left as written.
pub(super) fn rewrite(
    registry: &Registry,
    keys: &BTreeMap<String, String>,
    part: &TypeBinding,
    props: &mut BTreeMap<String, Prop>,
    tree: &TypeBinding,
    shapes: &mut [Child],
) {
    let walk = Walk { registry, keys };
    walk.props(part, props);
    walk.children(tree, shapes);
}

struct Walk<'r> {
    registry: &'r Registry,
    keys: &'r BTreeMap<String, String>,
}

impl Walk<'_> {
    /// The props of an element of type `ty`.
    fn props(&self, ty: &TypeBinding, props: &mut BTreeMap<String, Prop>) {
        let names = prop_names(ty);
        for (name, value) in props.iter_mut() {
            if let Some((_, target)) = names.iter().find(|(n, _)| n == name) {
                self.target(ty, target, value);
            }
        }
    }

    /// The value of the prop that fills `target` of `ty`.
    fn target(&self, ty: &TypeBinding, target: &Target, value: &mut Prop) {
        match *target {
            Target::Variant(i, j) => self.variant(ty, i, j, value),
            Target::Field(i) => {
                let f = &ty.fields[i];
                match f.kind {
                    FieldKind::Attribute if self.registry.is_shape_reference(ty.ct, f.xml) => {
                        self.reference(value);
                    }
                    FieldKind::Child => {
                        if let Some(element) = f.element {
                            self.element(&element(), value);
                        }
                    }
                    // A repeated choice with mixed variants: a list of `{ variant: value }`.
                    FieldKind::Choice if f.many => {
                        let Prop::List(items) = value else { return };
                        let names = prop_names(ty);
                        for item in items {
                            let Prop::Object(entry) = item else { continue };
                            for (name, v) in entry.iter_mut() {
                                if let Some((_, Target::Variant(fi, j))) =
                                    names.iter().find(|(n, _)| n == name)
                                    && *fi == i
                                {
                                    self.variant(ty, i, *j, v);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// The value of the prop that fills variant `j` of choice field `i` of `ty`.
    fn variant(&self, ty: &TypeBinding, i: usize, j: usize, value: &mut Prop) {
        let element = ty.fields[i]
            .choice
            .and_then(|choice| choice().variants[j].element(crate::EXTENSIONS));
        if let Some(element) = element {
            self.element(&element(), value);
        }
    }

    /// An object prop, or a list of them, that writes elements of type `ty`.
    fn element(&self, ty: &TypeBinding, value: &mut Prop) {
        match value {
            Prop::Object(props) => self.props(ty, props),
            Prop::List(items) => items.iter_mut().for_each(|item| self.element(ty, item)),
            _ => {}
        }
    }

    /// The child nodes of an element of type `parent`. A component names one type, whichever
    /// field of the parent it fills.
    fn children(&self, parent: &TypeBinding, children: &mut [Child]) {
        for child in children {
            let Child::Node(node) = child else { continue };
            match node.component.as_str() {
                PRESERVED => {}
                // Each branch holds props and children of the element's own fields.
                ALTERNATE_CONTENT => {
                    for branch in &mut node.children {
                        if let Child::Node(b) = branch {
                            self.props(parent, &mut b.props);
                            self.children(parent, &mut b.children);
                        }
                    }
                }
                component => {
                    let ty = self
                        .registry
                        .ct_of(component)
                        .and_then(|ct| self.registry.type_of(ct));
                    if let Some(ty) = ty {
                        self.node(&ty, node);
                    }
                }
            }
        }
    }

    /// A child node of type `ty`.
    fn node(&self, ty: &TypeBinding, node: &mut Node) {
        self.props(ty, &mut node.props);
        self.children(ty, &mut node.children);
    }

    /// A reference by number becomes the key of the shape that has the number.
    fn reference(&self, value: &mut Prop) {
        let number = match value {
            Prop::Number(n) => number(*n),
            Prop::String(s) => s.clone(),
            _ => return,
        };
        if let Some(key) = self.keys.get(&number) {
            *value = Prop::String(key.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::PRESENTATION_COMPONENTS;

    const SLIDE: &str = r#"<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="2" name="a"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp><p:cxnSp><p:nvCxnSpPr><p:cNvPr id="4" name="c"/><p:cNvCxnSpPr><a:stCxn id="2" idx="1"/><a:endCxn id="3" idx="0"/></p:cNvCxnSpPr><p:nvPr/></p:nvCxnSpPr><p:spPr/></p:cxnSp><p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="5" name="o"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="0" y="0"/><a:ext cx="1" cy="1"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/presentationml/2006/ole"><p:oleObj spid="3" name="Object" r:id="rId2" progId="x"/></a:graphicData></a:graphic></p:graphicFrame></p:spTree></p:cSld><p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:set><p:cBhvr><p:cTn id="2" dur="1"/><p:tgtEl><p:spTgt spid="3"><p:subSp spid="2"/></p:spTgt></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set><p:set><p:cBhvr><p:cTn id="3" dur="1"/><p:tgtEl><p:inkTgt spid="3"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set></p:childTnLst></p:cTn></p:par></p:tnLst><p:bldLst><p:bldP spid="3" grpId="0"/><p:bldGraphic spid="5" grpId="0"><p:bldAsOne/></p:bldGraphic></p:bldLst></p:timing></p:sld>"#;

    /// Every `{ element: { id | spid } }` among `value`, as `(element, written value)`.
    fn collect(value: &Prop, names: &BTreeSet<String>, out: &mut Vec<(String, String)>) {
        match value {
            Prop::Object(o) => {
                for (name, v) in o {
                    let inner: Vec<&Prop> = match v {
                        Prop::List(items) => items.iter().collect(),
                        other => vec![other],
                    };
                    for inner in inner {
                        let Prop::Object(fields) = inner else {
                            continue;
                        };
                        let reference = fields.get("spid").or_else(|| fields.get("id"));
                        let text = match reference {
                            Some(Prop::String(s)) => Some(s.clone()),
                            Some(Prop::Number(n)) => Some(number(*n)),
                            _ => None,
                        };
                        if let Some(text) = text
                            && names.contains(name)
                        {
                            out.push((name.clone(), text));
                        }
                    }
                    collect(v, names, out);
                }
            }
            Prop::List(items) => items.iter().for_each(|i| collect(i, names, out)),
            _ => {}
        }
    }

    fn references(slide: &str, keys: &[(&str, &str)]) -> Vec<(String, String)> {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        // What the reader could not place as props (a relationship the fixture lacks) does
        // not matter to where the references are.
        let (mut node, _) = registry
            .node_from_xml("p:CT_Slide", slide, &BTreeMap::new())
            .unwrap();
        let keys = keys
            .iter()
            .map(|(id, key)| (id.to_string(), key.to_string()))
            .collect();
        Walk {
            registry: &registry,
            keys: &keys,
        }
        .node(&registry.type_of("p:CT_Slide").unwrap(), &mut node);
        // The local names of the elements that name a shape.
        let names: BTreeSet<String> = registry
            .shape_references()
            .flat_map(|(ct, _)| registry.elements_of(ct))
            .filter_map(|e| e.split_once(':').map(|(_, local)| local.to_string()))
            .collect();
        let mut out = Vec::new();
        collect_node(&node, &names, &mut out);
        out.sort();
        out
    }

    fn collect_node(node: &Node, names: &BTreeSet<String>, out: &mut Vec<(String, String)>) {
        collect(&Prop::Object(node.props.clone()), names, out);
        for child in &node.children {
            if let Child::Node(n) = child {
                collect_node(n, names, out);
            }
        }
    }

    #[test]
    fn a_reference_by_number_becomes_the_key_wherever_the_part_names_a_shape() {
        let got = references(SLIDE, &[("2", "title"), ("3", "box"), ("5", "chart")]);
        let want: Vec<(String, String)> = [
            ("bldGraphic", "chart"),
            ("bldP", "box"),
            ("endCxn", "box"),
            ("inkTgt", "box"),
            ("oleObj", "box"),
            ("spTgt", "box"),
            ("stCxn", "title"),
            ("subSp", "title"),
        ]
        .into_iter()
        .map(|(e, v)| (e.to_string(), v.to_string()))
        .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn a_number_no_shape_states_and_a_vml_id_stay_as_written() {
        let slide = SLIDE.replace(r#"<p:oleObj spid="3""#, r#"<p:oleObj spid="_x0000_s1026""#);
        let got = references(&slide, &[("2", "title")]);
        assert!(
            got.contains(&("oleObj".into(), "_x0000_s1026".into())),
            "{got:?}"
        );
        // Shape 3 states no key here, so what names it keeps its number.
        assert!(got.contains(&("endCxn".into(), "3".into())), "{got:?}");
        assert!(got.contains(&("stCxn".into(), "title".into())), "{got:?}");
    }
}
