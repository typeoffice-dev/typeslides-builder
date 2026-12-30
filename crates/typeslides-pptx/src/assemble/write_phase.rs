//! Writing the parts in their fixed order into a package.

use super::*;
use crate::disassemble::deck_links::needs_linked_jumps;
use typecore_package::DrawingRoot;

/// The bytes of the deck's file at `path`, which `part` refers to, read again where the
/// store released them.
pub(super) fn asset(deck: &Deck, path: &str, part: &str) -> Result<Arc<[u8]>, AssembleError> {
    deck.assets.load(path).map_err(|e| match e {
        AssetError::Unknown(_) => AssembleError::DanglingTarget {
            part: part.to_string(),
            target: path.to_string(),
        },
        other => AssembleError::Asset(other),
    })
}

/// The identity of what `path` holds, which the part `part` names.
pub(super) fn content(deck: &Deck, path: &str, part: &str) -> Result<AssetId, AssembleError> {
    deck.assets
        .id(path)
        .ok_or_else(|| AssembleError::DanglingTarget {
            part: part.to_string(),
            target: path.to_string(),
        })
}

impl<'d> Assembly<'d> {
    /// Writes the parts in a fixed order and returns the package.
    pub(super) fn write(self, limits: &ReadLimits) -> Result<Package, AssembleError> {
        let Self {
            deck,
            names,
            file_order,
            file_kinds,
            mut b,
            mut root_rels,
            presentation,
            presentation_rels,
            themes,
            pending,
            settings,
            slide_parts,
            drawing_rels,
            comment_parts,
            own_rels,
            author_roots,
            mut overrides,
            ..
        } = self;
        // Parts in a fixed order: the presentation, masters with their layouts, the notes
        // master, themes, slides with their notes, comments, authors, charts, diagrams,
        // tags, files.
        b.write(
            &names,
            (
                "ppt/presentation.xml".into(),
                deck.package_kind.content_type(),
                Root::Presentation(Box::new(presentation)),
                presentation_rels,
                own_rels,
            ),
        )?;
        for part in pending {
            b.write(&names, part)?;
        }
        for (number, theme, rels) in themes {
            b.write(
                &names,
                (
                    format!("ppt/theme/theme{number}.xml"),
                    content_type::THEME,
                    Root::Drawing(DrawingRoot::Theme(Box::new(theme))),
                    Relationships::default(),
                    rels.to_vec(),
                ),
            )?;
        }
        for part in settings {
            b.write(&names, part)?;
        }
        for part in slide_parts {
            b.write(&names, part)?;
        }
        for part in comment_parts {
            b.write(&names, part)?;
        }
        for (name, ty, root) in author_roots {
            b.typed(name, ty, root);
        }
        chart::write(&mut b, &names, deck, &mut overrides)?;
        extended_chart::write(&mut b, &names, deck, &mut overrides)?;
        for (i, d) in deck.diagrams.iter().enumerate() {
            let held = &names.diagrams[i];
            let data_model = match (drawing_rels.get(&i), &d.drawing) {
                (Some(id), Some(drawing)) => {
                    b.write(
                        &names,
                        (
                            diagram_drawing::part_name(i),
                            diagram_drawing::CONTENT_TYPE,
                            Root::Drawing(DrawingRoot::DiagramPersistLayout(Box::new(
                                drawing.clone(),
                            ))),
                            Relationships::default(),
                            d.drawing_rels.clone(),
                        ),
                    )?;
                    diagram_drawing::with_reference(&d.data, id)
                }
                _ => d.data.clone(),
            };
            b.write(
                &names,
                (
                    held.data.clone(),
                    content_type::DIAGRAM_DATA,
                    Root::Drawing(DrawingRoot::DiagramData(Box::new(data_model))),
                    Relationships::default(),
                    d.data_rels.clone(),
                ),
            )?;
            if let (Some(name), Some(layout)) = (&held.layout, &d.layout) {
                b.typed(
                    name.clone(),
                    content_type::DIAGRAM_LAYOUT,
                    Root::Drawing(DrawingRoot::DiagramLayoutDefinition(Box::new(
                        layout.clone(),
                    ))),
                );
            }
            if let (Some(name), Some(style)) = (&held.style, &d.style) {
                b.typed(
                    name.clone(),
                    content_type::DIAGRAM_STYLE,
                    Root::Drawing(DrawingRoot::DiagramStyle(Box::new(style.clone()))),
                );
            }
            if let (Some(name), Some(colors)) = (&held.colors, &d.colors) {
                b.typed(
                    name.clone(),
                    content_type::DIAGRAM_COLORS,
                    Root::Drawing(DrawingRoot::DiagramColors(Box::new(colors.clone()))),
                );
            }
        }
        for (i, tags) in deck.tags.iter().enumerate() {
            b.typed(
                names.tags[i].clone(),
                content_type::TAGS,
                Root::UserDefinedTags(Box::new(tags.clone())),
            );
        }
        for entry in file_order {
            let path = match entry {
                FileEntry::Asset(path) => path,
                FileEntry::Workbook(i) => {
                    if let (Some(workbook), Some(path)) =
                        (&deck.charts[i].workbook, &names.workbooks[i])
                    {
                        let bytes = match workbook {
                            Workbook::Cells(sheets) => crate::xlsx::write(sheets)
                                .map_err(|e| AssembleError::Workbook(e.to_string()))?,
                            Workbook::Package(bytes) => bytes.clone(),
                        };
                        b.binary(path.clone(), bytes)?;
                    }
                    continue;
                }
            };
            let bytes = asset(deck, &path, "the deck")?;
            let name = names.files[&path].clone();
            match file_kinds.get(&path).copied().and_then(kind_content_type) {
                Some(ty) => b.binary_typed(name, bytes.to_vec(), ty),
                None => b.binary(name, bytes.to_vec())?,
            }
        }
        for item in &deck.custom_xml {
            let file = |path: &String| asset(deck, path, "the presentation").map(|b| b.to_vec());
            b.binary(item.item.clone(), file(&item.item)?)?;
            if let Some(props) = &item.properties {
                b.binary_typed(
                    props.clone(),
                    file(props)?,
                    content_type::CUSTOM_XML_PROPERTIES,
                );
                let mut rels = Relationships::default();
                rels.add(rel::CUSTOM_XML_PROPERTIES, relative(&item.item, props));
                b.rels(&names, &item.item, rels, &[], None)?;
            }
        }
        let mut written: BTreeSet<String> = b.parts.iter().map(|p| p.name.clone()).collect();
        for kept in &deck.preserved_parts {
            let bytes = asset(deck, &kept.name, &kept.from)?;
            b.binary_typed(kept.name.clone(), bytes.to_vec(), &kept.content_type);
            written.insert(kept.name.clone());
            let mut rels = Relationships::default();
            for r in &kept.rels {
                let (target, external) = match &r.target {
                    RelTarget::Asset(path) => match names.files.get(path) {
                        Some(name) => (relative(&kept.name, name), false),
                        None => {
                            // A file only the preserved part refers to keeps its own name.
                            let name = format!("ppt/{path}");
                            if written.insert(name.clone()) {
                                let bytes = asset(deck, path, &kept.name)?;
                                b.binary(name.clone(), bytes.to_vec())?;
                            }
                            (relative(&kept.name, &name), false)
                        }
                    },
                    other => names.resolve(
                        &kept.name,
                        &Relationship {
                            id: r.id.clone(),
                            kind: RelKind::Image,
                            target: other.clone(),
                        },
                        None,
                    )?,
                };
                rels.entries.push(Rel {
                    id: r.id.clone(),
                    kind: r.rel_type.clone(),
                    target,
                    external,
                });
            }
            b.rels(&names, &kept.name, rels, &[], None)?;
        }
        // The document files, at their own paths beside the presentation.
        for (file, path) in &deck.document_files {
            let bytes = asset(deck, path, "the package")?;
            match document_file_types(*file).1 {
                Some(ty) => b.binary_typed(path.clone(), bytes.to_vec(), ty),
                None => b.binary(path.clone(), bytes.to_vec())?,
            }
        }
        // The theme variant manager, at the name PowerPoint's own themes give it.
        if let Some(list) = &deck.theme_variants {
            let manager = ThemeVariantManager {
                theme_variant_lst: Some(Box::new(list.clone())),
                ..Default::default()
            };
            let mut xml = String::from(DECLARATION);
            xml.push_str(&typecore_ooxml::write_fragment(
                &manager,
                "thm15:themeVariantManager",
            ));
            b.xml_typed(
                THEME_VARIANT_MANAGER_PART.into(),
                xml.into_bytes(),
                content_type::THEME_VARIANT_MANAGER,
            );
            b.rels(
                &names,
                THEME_VARIANT_MANAGER_PART,
                Relationships::default(),
                &deck.theme_variant_rels,
                None,
            )?;
        }
        let mut parts = vec![
            b.content_types(),
            Part {
                name: "_rels/.rels".into(),
                content: Content::Xml({
                    root_rels
                        .entries
                        .extend(b.preserved_rels.remove("").unwrap_or_default());
                    root_rels.xml()
                }),
            },
        ];
        parts.extend(b.parts);
        refuse_adjust_lists(&parts)?;
        refuse_unlinked_slide_jumps(&parts)?;
        Ok(Package {
            parts,
            strict: deck.strict,
            findings: chart_ranges::findings(deck, &names.charts, limits),
        })
    }
}

/// Refuses the package when a part PowerPoint asks to repair one in ([`needs_linked_jumps`]) holds a
/// slide jump no relationship names the slide of. Like [`refuse_adjust_lists`], it reads what each
/// part writes, whichever path built the deck.
fn refuse_unlinked_slide_jumps(parts: &[Part]) -> Result<(), AssembleError> {
    for part in parts {
        let Content::Typed { root, .. } = &part.content else {
            continue;
        };
        if !needs_linked_jumps(root) {
            continue;
        }
        if let Some(jump) = unlinked_slide_jumps(&root.write()).into_iter().next() {
            return Err(AssembleError::UnlinkedSlideJump {
                part: part.name.clone(),
                element: jump.element,
                action: jump.action,
            });
        }
    }
    Ok(())
}

/// Refuses the package when a typed part holds a preset adjust list PowerPoint asks to
/// repair. The check reads what each part writes, so it holds whichever path built the
/// deck: components, an imported package or an editor's commands.
fn refuse_adjust_lists(parts: &[Part]) -> Result<(), AssembleError> {
    for part in parts {
        let Content::Typed { root, .. } = &part.content else {
            continue;
        };
        if let Some(refused) = refused_adjust_lists(&root.write()).into_iter().next() {
            return Err(AssembleError::RefusedAdjusts {
                part: part.name.clone(),
                preset: refused.preset,
                stated: refused.stated,
                takes: refused.takes,
            });
        }
    }
    Ok(())
}
