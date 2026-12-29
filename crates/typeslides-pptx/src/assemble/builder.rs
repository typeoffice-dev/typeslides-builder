//! The parts written so far and their content types.

use super::*;

/// The parts written so far, with their content types.
#[derive(Default)]
pub(super) struct Builder {
    pub(super) parts: Vec<Part>,
    overrides: Vec<(String, String)>,
    defaults: BTreeSet<(String, &'static str)>,
    /// Relationships to preserved parts, by the part that relates them.
    pub(super) preserved_rels: BTreeMap<String, Vec<Rel>>,
}

impl Builder {
    pub(super) fn typed(&mut self, name: String, content_type: &'static str, root: Root) {
        self.overrides
            .push((name.clone(), content_type.to_string()));
        self.parts.push(Part {
            name,
            content: Content::Typed {
                prolog: DECLARATION.to_string(),
                root,
            },
        });
    }

    pub(super) fn binary(&mut self, name: String, bytes: Vec<u8>) -> Result<(), AssembleError> {
        let ext = name
            .rsplit_once('.')
            .map_or("", |(_, e)| e)
            .to_ascii_lowercase();
        let ty =
            file_content_type(&ext).ok_or_else(|| AssembleError::UnknownFileType(name.clone()))?;
        self.defaults.insert((ext, ty));
        self.parts.push(Part {
            name,
            content: Content::Binary(bytes),
        });
        Ok(())
    }

    /// A file part whose content type its extension does not say.
    pub(super) fn binary_typed(&mut self, name: String, bytes: Vec<u8>, content_type: &str) {
        self.overrides
            .push((name.clone(), content_type.to_string()));
        self.parts.push(Part {
            name,
            content: Content::Binary(bytes),
        });
    }

    /// An XML part the model types without a root of [`Root`], written as given.
    pub(super) fn xml_typed(&mut self, name: String, xml: Vec<u8>, content_type: &str) {
        self.overrides
            .push((name.clone(), content_type.to_string()));
        self.parts.push(Part {
            name,
            content: Content::Xml(xml),
        });
    }

    /// Writes a part's relationships: the structural ones, then the deck's own.
    pub(super) fn rels(
        &mut self,
        names: &Names,
        part: &str,
        mut structural: Relationships,
        own: &[Relationship],
        chart: Option<usize>,
    ) -> Result<(), AssembleError> {
        for r in own.iter().filter(|r| !names.is_of_no_part(r)) {
            let (target, external) = names.resolve(part, r, chart)?;
            structural.entries.push(Rel {
                id: r.id.clone(),
                kind: rel_type(r.kind).to_string(),
                target,
                external,
            });
        }
        // Relationships to preserved parts, kept as read.
        structural
            .entries
            .extend(self.preserved_rels.remove(part).unwrap_or_default());
        if !structural.entries.is_empty() {
            self.parts.push(Part {
                name: rels_name(part),
                content: Content::Xml(structural.xml()),
            });
        }
        Ok(())
    }

    pub(super) fn write(&mut self, names: &Names, pending: Pending) -> Result<(), AssembleError> {
        let (name, ty, root, rels, own) = pending;
        self.typed(name.clone(), ty, root);
        self.rels(names, &name, rels, &own, None)
    }

    pub(super) fn content_types(&self) -> Part {
        let mut out = String::from(DECLARATION);
        out.push_str(
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
        );
        out.push_str(&format!(
            r#"<Default Extension="rels" ContentType="{}"/>"#,
            content_type::RELATIONSHIPS
        ));
        out.push_str(&format!(
            r#"<Default Extension="xml" ContentType="{}"/>"#,
            content_type::XML
        ));
        // `rels` and `xml` are declared above.
        for (ext, ty) in self
            .defaults
            .iter()
            .filter(|(ext, _)| ext != "rels" && ext != "xml")
        {
            out.push_str(&format!(
                r#"<Default Extension="{ext}" ContentType="{ty}"/>"#
            ));
        }
        for (name, kind) in &self.overrides {
            out.push_str(&format!(
                r#"<Override PartName="/{name}" ContentType="{kind}"/>"#
            ));
        }
        out.push_str("</Types>");
        Part {
            name: "[Content_Types].xml".into(),
            content: Content::Xml(out.into_bytes()),
        }
    }
}
