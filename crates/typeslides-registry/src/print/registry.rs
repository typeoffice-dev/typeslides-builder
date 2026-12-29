//! The registry's printing entry points.

use typecore_model::relationship::ProductTarget;

use super::*;

impl Registry {
    /// The component tree `deck` is written from, and what no component could carry. Every
    /// shape of a master, a slide layout, a slide, a notes page and a handout master has a
    /// key.
    pub fn deck_nodes(&self, deck: &Deck) -> DeckNodes {
        self.deck_nodes_with(deck, &KeyRules::default())
    }

    /// As [`Registry::deck_nodes`], with the shape keys given as `rules` decide.
    pub fn deck_nodes_with(&self, deck: &Deck, rules: &KeyRules) -> DeckNodes {
        let mut w = Printer::new(self, deck, rules);
        let mut root = w.node(
            &deck.presentation,
            "p:presentation",
            &deck.presentation_rels,
        );
        root.component = "Presentation".into();
        let xml = typecore_ooxml::write_fragment(&deck.presentation, "p:presentation");
        let named: Vec<Relationship> = deck
            .presentation_rels
            .iter()
            .filter(|r| r.kind != RelKind::PrinterSettings)
            .cloned()
            .collect();
        w.unnamed("the presentation", &xml, &named);
        if let Some(r) = deck
            .presentation_rels
            .iter()
            .find(|r| r.kind == RelKind::PrinterSettings)
            && let RelTarget::Asset(path) = &r.target
        {
            root.props
                .insert("printerSettings".into(), Prop::String(path.clone()));
        }
        let mut package = BTreeMap::new();
        if deck.package_kind != PackageKind::Presentation {
            package.insert(
                "kind".to_string(),
                Prop::String(deck.package_kind.name().into()),
            );
        }
        if deck.strict {
            package.insert("strict".to_string(), Prop::Bool(true));
        }
        if !package.is_empty() {
            root.props.insert("package".into(), Prop::Object(package));
        }
        if !deck.document_files.is_empty() {
            let files: BTreeMap<String, Prop> = deck
                .document_files
                .iter()
                .map(|(file, path)| {
                    let name = match file {
                        DocumentFile::Core => "core",
                        DocumentFile::Extended => "extended",
                        DocumentFile::Custom => "custom",
                        DocumentFile::Thumbnail => "thumbnail",
                    };
                    (name.to_string(), Prop::String(path.clone()))
                })
                .collect();
            root.props
                .insert("documentFiles".into(), Prop::Object(files));
        }
        if !deck.custom_xml.is_empty() {
            let items = deck
                .custom_xml
                .iter()
                .map(|c| {
                    let mut o =
                        BTreeMap::from([("item".to_string(), Prop::String(c.item.clone()))]);
                    if let Some(p) = &c.properties {
                        o.insert("properties".into(), Prop::String(p.clone()));
                    }
                    Prop::Object(o)
                })
                .collect();
            root.props.insert("customXml".into(), Prop::List(items));
        }
        if !deck.preserved_parts.is_empty() {
            let target = |t: &RelTarget| match t {
                RelTarget::Asset(p) | RelTarget::External(p) | RelTarget::Internal(p) => p.clone(),
                RelTarget::Product(ProductTarget::Unit(k)) => format!("slide:{k}"),
                // A preserved part relates files, addresses and slides only.
                other @ (RelTarget::Workbook
                | RelTarget::Chart(_)
                | RelTarget::ExtendedChart(_)
                | RelTarget::Diagram(_)
                | RelTarget::Product(ProductTarget::Part(_))) => format!("{other:?}"),
            };
            let parts = deck
                .preserved_parts
                .iter()
                .map(|kept| {
                    let rels = kept
                        .rels
                        .iter()
                        .map(|r| {
                            Prop::Object(BTreeMap::from([
                                ("id".to_string(), Prop::String(r.id.clone())),
                                ("type".to_string(), Prop::String(r.rel_type.clone())),
                                ("target".to_string(), Prop::String(target(&r.target))),
                            ]))
                        })
                        .collect();
                    Prop::Object(BTreeMap::from([
                        ("from".to_string(), Prop::String(kept.from.clone())),
                        ("id".to_string(), Prop::String(kept.id.clone())),
                        ("type".to_string(), Prop::String(kept.rel_type.clone())),
                        ("name".to_string(), Prop::String(kept.name.clone())),
                        (
                            "contentType".to_string(),
                            Prop::String(kept.content_type.clone()),
                        ),
                        ("rels".to_string(), Prop::List(rels)),
                    ]))
                })
                .collect();
            root.props
                .insert("preservedParts".into(), Prop::List(parts));
        }
        let mut children: Vec<Child> = Vec::new();
        for master in &deck.masters {
            w.part = format!("master:{}", master.key);
            let mut node = w.slide_like("Master", &master.master, "p:sldMaster", &master.rels);
            node.props
                .insert("id".into(), Prop::String(master.key.clone()));
            let mut inner = vec![Child::from(w.theme(&master.theme, &master.theme_rels))];
            for layout in &master.layouts {
                w.part = format!("layout:{}", layout.key);
                let mut l = w.slide_like("Layout", &layout.layout, "p:sldLayout", &layout.rels);
                l.props
                    .insert("id".into(), Prop::String(layout.key.clone()));
                if let Some(o) = &layout.theme_override {
                    l.children.insert(0, Child::from(w.theme_override(o)));
                }
                inner.push(Child::from(l));
            }
            inner.append(&mut node.children);
            node.children = inner.into();
            children.push(Child::from(node));
        }
        if let Some(nm) = &deck.notes_master {
            w.part = "notesMaster".into();
            let mut node = w.slide_like("NotesMaster", &nm.master, "p:notesMaster", &nm.rels);
            node.children
                .insert(0, Child::from(w.theme(&nm.theme, &nm.theme_rels)));
            children.push(Child::from(node));
        }
        if let Some(hm) = &deck.handout_master {
            w.part = "handoutMaster".into();
            let mut node = w.slide_like("HandoutMaster", &hm.master, "p:handoutMaster", &hm.rels);
            node.children
                .insert(0, Child::from(w.theme(&hm.theme, &hm.theme_rels)));
            children.push(Child::from(node));
        }
        if let Some(props) = &deck.presentation_properties {
            w.part = "presentationProperties".into();
            let rels = &deck.presentation_properties_rels;
            children.push(Child::from(w.node(props, "p:presentationPr", rels)));
        }
        if let Some(view) = &deck.view_properties {
            w.part = "viewProperties".into();
            let rels = &deck.view_properties_rels;
            children.push(Child::from(w.node(view, "p:viewPr", rels)));
        }
        if let Some(styles) = &deck.table_styles {
            w.part = "tableStyles".into();
            let rels = &deck.table_styles_rels;
            children.push(Child::from(w.node(styles, "a:tblStyleLst", rels)));
        }
        if let Some(list) = &deck.theme_variants {
            w.part = "themeVariants".into();
            children.push(Child::from(w.node(
                list,
                "thm15:themeVariantLst",
                &deck.theme_variant_rels,
            )));
        }
        if !deck.authors.is_empty() {
            w.part = "authors".into();
            let list = p188::AuthorList {
                author: deck.authors.clone(),
                ..Default::default()
            };
            children.push(Child::from(w.node(&list, "p188:authorLst", &[])));
        }
        if !deck.legacy_authors.is_empty() {
            w.part = "legacyAuthors".into();
            let list = p::CommentAuthorList {
                cm_author: deck.legacy_authors.clone(),
                ..Default::default()
            };
            children.push(Child::from(w.node(&list, "p:cmAuthorLst", &[])));
        }
        let mut slides: BTreeMap<String, Node> = BTreeMap::new();
        for (index, slide) in deck.slides.iter().enumerate() {
            w.part = format!("slide:{}", slide.key);
            let mut node = w.slide_like("Slide", &slide.slide, "p:sld", &slide.rels);
            node.key = Some(slide.key.clone());
            node.props
                .insert("layout".into(), Prop::String(slide.layout.clone()));
            if let Some(o) = &slide.theme_override {
                node.children.insert(0, Child::from(w.theme_override(o)));
            }
            if let Some(notes) = &slide.notes {
                w.part = format!("notes:{}", slide.key);
                let mut n = w.slide_like("Notes", &notes.notes, "p:notes", &notes.rels);
                if let Some(o) = &notes.theme_override {
                    n.children.insert(0, Child::from(w.theme_override(o)));
                }
                node.children.push(Child::from(n));
            }
            let comments = w.slide_comments(index, slide);
            node.children.extend(comments);
            if !slide.legacy_comments.is_empty() {
                let list = p::CommentList {
                    cm: slide.legacy_comments.clone(),
                    ..Default::default()
                };
                node.children
                    .push(Child::from(w.node(&list, "p:cmLst", &[])));
            }
            slides.insert(slide.key.clone(), node);
        }
        if deck.sections.is_empty() {
            for slide in &deck.slides {
                if let Some(n) = slides.remove(&slide.key) {
                    children.push(Child::from(n));
                }
            }
        } else {
            for section in &deck.sections {
                let mut s = Node::new("Section").prop("name", Prop::String(section.name.clone()));
                for key in &section.slides {
                    if let Some(n) = slides.remove(key) {
                        s.children.push(Child::from(n));
                    }
                }
                children.push(Child::from(s));
            }
        }
        root.children = children.into();
        if !w.manifest.is_empty() {
            let entries: Vec<serde_json::Value> = w
                .manifest
                .iter()
                .map(|(path, sha, part, parent)| {
                    serde_json::json!({ "path": path, "sha256": sha, "part": part, "parent": parent })
                })
                .collect();
            let text = serde_json::to_string_pretty(&serde_json::json!({ "files": entries }))
                .unwrap_or_default();
            w.files
                .insert(MANIFEST.into(), format!("{text}\n").into_bytes());
        }
        DeckNodes {
            root,
            problems: w.problems,
            files: w.files,
        }
    }
}
