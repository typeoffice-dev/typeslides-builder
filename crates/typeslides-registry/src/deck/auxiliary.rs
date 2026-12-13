//! Notes, the handout master, settings and preserved parts.

use super::*;
use crate::kinds::{HANDOUT_MASTER, HANDOUT_MASTER_KEY, NOTES_MASTER, NOTES_MASTER_KEY};
use crate::library::drawn::filled_placeholder;

impl Builder<'_> {
    /// Notes: paragraphs go into the notes page's body placeholder, shapes onto the page.
    /// An authored page also has the slide image and slide number placeholders PowerPoint
    /// writes on every notes page, which take their boxes from the notes master; a page
    /// without them shows no slide image and no number (PowerPoint 16.114에서 측정).
    pub(super) fn notes(&mut self, node: &Node, slide: &str) -> Notes {
        let mut paragraphs: Vec<Child> = Vec::new();
        let mut shapes: Vec<Child> = Vec::new();
        for (slot, child) in self.slotted("Notes", node) {
            match slot {
                "paragraphs" => paragraphs.push(child.clone()),
                _ => shapes.push(child.clone()),
            }
        }
        if !paragraphs.is_empty() {
            let mut body = Node::new(self.registry.component_name("a:CT_TextBody"));
            body.props.insert("bodyPr".into(), Prop::Bool(true));
            body.children = paragraphs.into();
            let mut shape = Node::new("Shape").keyed("notes-body").prop(
                "nvSpPr",
                object([(
                    "nvPr",
                    object([(
                        "ph",
                        object([("type", "body".into()), ("idx", Prop::Number(1.0))]),
                    )]),
                )]),
            );
            shape.source = node.source.clone();
            shape.children.push(Child::from(body));
            shapes.insert(0, Child::from(shape));
        }
        // An imported notes page keeps the placeholders it was read with.
        let authored = self
            .writer
            .profiles
            .as_ref()
            .is_none_or(|p| p.at(node.source.as_ref()) != Some(Profile::Imported));
        if authored && !shapes.iter().any(|c| names_placeholder(c, "sldImg")) {
            let mut image = page_placeholder("notes-image", "sldImg", None);
            image.source = node.source.clone();
            shapes.insert(0, Child::from(image));
        }
        if authored && !shapes.iter().any(|c| names_placeholder(c, "sldNum")) {
            let mut number = page_placeholder("notes-number", "sldNum", Some(5.0));
            number.source = node.source.clone();
            let mut body = Node::new(self.registry.component_name("a:CT_TextBody"));
            body.props.insert("bodyPr".into(), Prop::Bool(true));
            body.children.push(Child::from(
                Node::new("P").child(
                    Node::new("Field")
                        .prop("type", Prop::from("slidenum"))
                        .child(Child::Text("‹#›".into())),
                ),
            ));
            number.children.push(Child::from(body));
            shapes.push(Child::from(number));
        }
        let tree = self.with_shape_tree("p:CT_NotesSlide", node, node.props.clone(), shapes);
        let (notes, rels) = self.part(
            "p:CT_NotesSlide",
            "p:notes",
            &tree,
            &format!("notes:{slide}"),
        );
        Notes { notes, rels }
    }

    pub(super) fn notes_master(&mut self, node: &Node) -> NotesMaster {
        let mut props = node.props.clone();
        props
            .entry("clrMap".into())
            .or_insert_with(default_color_map);
        let mut theme = None;
        let mut shapes = Vec::new();
        for (slot, child) in self.slotted("NotesMaster", node) {
            match (slot, child) {
                ("theme", Child::Node(n)) => theme = Some(self.theme(n, "theme:notes")),
                (_, other) => shapes.push(other.clone()),
            }
        }
        self.record_page_master_sites(
            "p:CT_NotesMaster",
            &PartId::new(NOTES_MASTER, NOTES_MASTER_KEY),
            &shapes,
        );
        let tree = self.with_shape_tree("p:CT_NotesMaster", node, props, shapes);
        let (master, rels) = self.part("p:CT_NotesMaster", "p:notesMaster", &tree, "notesMaster");
        let (theme, theme_rels) = theme.unwrap_or_default();
        NotesMaster {
            master,
            rels,
            theme,
            theme_rels,
        }
    }
}

impl Builder<'_> {
    pub(super) fn handout_master(&mut self, node: &Node) -> HandoutMaster {
        let mut props = node.props.clone();
        props
            .entry("clrMap".into())
            .or_insert_with(default_color_map);
        let mut theme = None;
        let mut shapes = Vec::new();
        for (slot, child) in self.slotted("HandoutMaster", node) {
            match (slot, child) {
                ("theme", Child::Node(n)) => theme = Some(self.theme(n, "theme:handout")),
                (_, other) => shapes.push(other.clone()),
            }
        }
        self.record_page_master_sites(
            "p:CT_HandoutMaster",
            &PartId::new(HANDOUT_MASTER, HANDOUT_MASTER_KEY),
            &shapes,
        );
        let tree = self.with_shape_tree("p:CT_HandoutMaster", node, props, shapes);
        let (master, rels) = self.part(
            "p:CT_HandoutMaster",
            "p:handoutMaster",
            &tree,
            "handoutMaster",
        );
        let (theme, theme_rels) = theme.unwrap_or_default();
        HandoutMaster {
            master,
            rels,
            theme,
            theme_rels,
        }
    }

    /// Records where each shape of a notes master or a handout master (`ct`), the part `id`,
    /// was written: the children among `shapes` that are not a field of the part itself, in the
    /// order the shape tree holds them.
    fn record_page_master_sites(&mut self, ct: &str, id: &PartId, shapes: &[Child]) {
        let shapes: Vec<Child> = shapes
            .iter()
            .filter(|c| !matches!(c, Child::Node(n) if self.part_own(ct, n)))
            .cloned()
            .collect();
        self.record_sites(id, &[], &shapes);
    }

    /// A part the deck holds without relationships of its own: the presentation and view
    /// properties, the table styles.
    pub(super) fn settings<T: Element + Default>(
        &mut self,
        node: &Node,
        ct: &str,
        qname: &str,
    ) -> T {
        let (value, rels) = self.part(ct, qname, node, qname);
        if !rels.is_empty() {
            self.finding(
                Code::ValueInvalid,
                node,
                format!("{qname}: the deck keeps no relationships for this part"),
            );
        }
        value
    }

    /// The `preservedParts` prop: parts the model does not know, each `{ from, id, type,
    /// name, contentType, rels }` with `rels` a list of `{ id, type, target }`.
    pub(super) fn preserved_parts(
        &mut self,
        value: &Prop,
        source: Option<&Source>,
    ) -> Vec<PreservedPart> {
        let Prop::List(items) = value else {
            self.finding(
                Code::ValueInvalid,
                source,
                "preservedParts is a list".into(),
            );
            return Vec::new();
        };
        let text = |o: &BTreeMap<String, Prop>, k: &str| match o.get(k) {
            Some(Prop::String(s)) => Some(s.clone()),
            _ => None,
        };
        let mut out = Vec::new();
        for item in items {
            let Prop::Object(o) = item else {
                self.finding(
                    Code::ValueInvalid,
                    source,
                    "a preserved part is an object".into(),
                );
                continue;
            };
            let (Some(from), Some(id), Some(rel_type), Some(name), Some(content_type)) = (
                text(o, "from"),
                text(o, "id"),
                text(o, "type"),
                text(o, "name"),
                text(o, "contentType"),
            ) else {
                self.finding(
                    Code::RequiredMissing,
                    source,
                    "a preserved part has from, id, type, name and contentType".into(),
                );
                continue;
            };
            let mut rels = Vec::new();
            if let Some(Prop::List(list)) = o.get("rels") {
                for r in list {
                    let Prop::Object(r) = r else { continue };
                    let (Some(rid), Some(rtype), Some(target)) =
                        (text(r, "id"), text(r, "type"), text(r, "target"))
                    else {
                        self.finding(
                            Code::RequiredMissing,
                            source,
                            "a preserved relationship has id, type and target".into(),
                        );
                        continue;
                    };
                    match rels::target(
                        &target,
                        None,
                        self.registry.product().units.map(|u| u.prefix),
                    ) {
                        Ok(target) => rels.push(PreservedRel {
                            id: rid,
                            rel_type: rtype,
                            target,
                        }),
                        Err(e) => self.finding(Code::AssetMissing, source, format!("{name}: {e}")),
                    }
                }
            }
            out.push(PreservedPart {
                from,
                id,
                rel_type,
                name,
                content_type,
                rels,
            });
        }
        out
    }

    /// The `documentFiles` prop: each document file of the package by deck path.
    /// The package kind and Strict form a `package` prop states; what it does not state keeps
    /// the default (a presentation, transitional).
    pub(super) fn package(&mut self, value: &Prop, source: Option<&Source>) -> (PackageKind, bool) {
        let mut out = (PackageKind::default(), false);
        let Prop::Object(fields) = value else {
            self.finding(
                Code::ValueInvalid,
                source,
                "package is { kind, strict }".into(),
            );
            return out;
        };
        for (name, v) in fields {
            match (name.as_str(), v) {
                ("kind", Prop::String(kind)) if PackageKind::named(kind).is_some() => {
                    out.0 = PackageKind::named(kind).unwrap_or_default();
                }
                ("kind", _) => self.finding(
                    Code::ValueInvalid,
                    source,
                    "package.kind is presentation, show, template, macroPresentation, macroShow \
                     or macroTemplate"
                        .into(),
                ),
                ("strict", Prop::Bool(strict)) => out.1 = *strict,
                ("strict", _) => self.finding(
                    Code::ValueInvalid,
                    source,
                    "package.strict is true or false".into(),
                ),
                (other, _) => {
                    self.finding(Code::PropUnknown, source, format!("package has no {other}"))
                }
            }
        }
        out
    }

    pub(super) fn document_files(
        &mut self,
        value: &Prop,
        source: Option<&Source>,
    ) -> BTreeMap<DocumentFile, String> {
        let mut out = BTreeMap::new();
        let Prop::Object(files) = value else {
            self.finding(
                Code::ValueInvalid,
                source,
                "documentFiles is { core, extended, custom, thumbnail }".into(),
            );
            return out;
        };
        for (name, path) in files {
            let file = match name.as_str() {
                "core" => DocumentFile::Core,
                "extended" => DocumentFile::Extended,
                "custom" => DocumentFile::Custom,
                "thumbnail" => DocumentFile::Thumbnail,
                other => {
                    self.finding(
                        Code::PropUnknown,
                        source,
                        format!("documentFiles has no {other}"),
                    );
                    continue;
                }
            };
            match path {
                Prop::String(p) => {
                    out.insert(file, p.clone());
                }
                _ => self.finding(
                    Code::ValueInvalid,
                    source,
                    format!("documentFiles.{name} is a path"),
                ),
            }
        }
        out
    }
}

/// A notes page placeholder of `kind`, keyed `key`, with no box of its own.
fn page_placeholder(key: &str, kind: &str, idx: Option<f64>) -> Node {
    let ph = match idx {
        Some(idx) => object([("type", Prop::from(kind)), ("idx", Prop::Number(idx))]),
        None => object([("type", Prop::from(kind))]),
    };
    Node::new("Shape")
        .keyed(key)
        .prop("nvSpPr", object([("nvPr", object([("ph", ph)]))]))
}

/// Whether `child` is a shape that is a placeholder of `kind`, written either way a
/// shape can name its placeholder.
fn names_placeholder(child: &Child, kind: &str) -> bool {
    let Child::Node(n) = child else {
        return false;
    };
    let ph_type = |p: Option<&Prop>| match p {
        Some(Prop::Object(o)) => matches!(o.get("type"), Some(Prop::String(t)) if t == kind),
        _ => false,
    };
    let nested = match n.props.get("nvSpPr") {
        Some(Prop::Object(nv)) => match nv.get("nvPr") {
            Some(Prop::Object(pr)) => ph_type(pr.get("ph")),
            _ => false,
        },
        _ => false,
    };
    nested || filled_placeholder(n).is_some_and(|(t, _)| t.as_str() == kind)
}
