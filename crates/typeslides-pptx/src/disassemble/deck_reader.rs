//! Reading a package into a deck.

use super::deck_links::{Linked, Linking, Named, not_read_back, resolve};
use super::lost_links::{leading_nowhere, linked_ids, to_lost_shows};
use super::lost_parts::without_lost_parts;
use super::numbered_jumps::without_lost_shows;
use super::pointer_links::left_to_a_click;
use super::*;
use crate::sections::arrange;
use typecore_model::relationship::ProductTarget;
use typecore_ooxml::write_fragment;
use typecore_package::DrawingRoot;
use typeslides_model::deck::SLIDE_RELATIONSHIP;
use typeslides_model::references::custom_show_ids;

/// The deck `package` was written from, and what the deck has no place for.
pub fn disassemble(package: &Package) -> Result<Disassembled, DisassembleError> {
    disassemble_from(package, None)
}

/// The deck the package `deferred` read was written from, as [`disassemble`] reads it: each
/// binary part the deck keeps as a file is put in its assets unread, inflated from where the
/// package lives when it is first loaded, and a binary part the deck reads (a theme variant's
/// list) is inflated for the reading and let go.
pub fn disassemble_deferred(deferred: &Deferred) -> Result<Disassembled, DisassembleError> {
    disassemble_from(&deferred.package, Some(&deferred.parts))
}

/// The part that states the content types of the others.
const CONTENT_TYPES: &str = "[Content_Types].xml";

/// The part each relationship of `rels` leads to, by its identifier; the first of two with one
/// identifier.
fn targets_by_id(rels: &[RawRel]) -> HashMap<&str, &str> {
    let mut targets = HashMap::with_capacity(rels.len());
    for r in rels {
        targets.entry(r.id.as_str()).or_insert(r.target.as_str());
    }
    targets
}

fn disassemble_from(
    package: &Package,
    deferred: Option<&Arc<DeferredParts>>,
) -> Result<Disassembled, DisassembleError> {
    let deferred_part = |name: &str| deferred.is_some_and(|d| d.get(name).is_some());
    let listed = package.parts.iter().find(|p| p.name == CONTENT_TYPES);
    let types = types::PartTypes::of_part(listed.map(|p| &p.content));
    let lost = without_lost_parts(package, &types, &deferred_part)?;
    let parts: BTreeMap<&str, &Content> = package
        .parts
        .iter()
        .map(|p| {
            let content = lost.parts.get(&p.name).unwrap_or(&p.content);
            (p.name.as_str(), content)
        })
        .collect();
    let mut reading = Reading {
        deferred,
        types,
        parts,
        deck: Deck::default(),
        dropped: dropped::Dropped::default(),
        gone: lost.gone,
        files: HashSet::new(),
        copied: HashSet::new(),
        related: HashSet::new(),
        led: HashSet::new(),
        again: lost.again,
        preserved: HashMap::new(),
        slides: BTreeMap::new(),
        charts: BTreeMap::new(),
        extended_charts: BTreeMap::new(),
        diagrams: BTreeMap::new(),
        tags: BTreeMap::new(),
        keys: BTreeMap::new(),
    };
    let root_rels = reading.rels("")?;
    let presentation_name = root_rels
        .iter()
        .find(|r| r.kind == rel::OFFICE_DOCUMENT)
        .map(|r| r.target.clone())
        .ok_or(DisassembleError::NoPresentation)?;
    // A relationship of another type is kept as a preserved part, under its own type.
    reading.keys.insert(String::new(), "package".into());
    let mut warnings = Vec::new();
    for r in &root_rels {
        let file = match r.kind.as_str() {
            k if k == rel::OFFICE_DOCUMENT => continue,
            // A signature signs the package as read; the written package would invalidate it,
            // so neither the origin part nor the signatures it names are kept.
            k if k == rel::DIGITAL_SIGNATURE_ORIGIN => {
                let signatures: Vec<String> = reading
                    .rels(&r.target)?
                    .into_iter()
                    .map(|s| s.target)
                    .collect();
                warnings.push(format!(
                    "the package: its digital signature ({}, signed by {}) is not written, \
                     since writing the package again invalidates it",
                    r.target,
                    if signatures.is_empty() {
                        "no signature part".to_string()
                    } else {
                        signatures.join(", ")
                    }
                ));
                continue;
            }
            k if k == rel::THEME_VARIANTS
                && !r.external
                && reading.theme_variants(&r.target)? =>
            {
                continue;
            }
            k if k == rel::CORE_PROPERTIES => Some(DocumentFile::Core),
            k if k == rel::EXTENDED_PROPERTIES => Some(DocumentFile::Extended),
            k if k == rel::CUSTOM_PROPERTIES => Some(DocumentFile::Custom),
            k if k == rel::THUMBNAIL => Some(DocumentFile::Thumbnail),
            _ => None,
        };
        match file {
            Some(file) if !r.external && reading.put_file(r.target.clone(), &r.target) => {
                reading.deck.document_files.insert(file, r.target.clone());
            }
            _ if !r.external && reading.preserve("", r) => {}
            _ => reading.dropped.push(format!(
                "the package: a relationship of type {} to {}",
                r.kind, r.target
            )),
        }
    }
    reading
        .keys
        .insert(presentation_name.clone(), "presentation".into());
    let Some(Root::Presentation(presentation)) = reading.root(&presentation_name) else {
        return Err(match reading.unread(&presentation_name) {
            Some(error) => DisassembleError::UnreadPart {
                part: presentation_name,
                error,
            },
            None => DisassembleError::NoPresentation,
        });
    };
    let mut presentation = (**presentation).clone();
    if let Some(kind) = reading
        .types
        .of(&presentation_name)
        .and_then(PackageKind::of_content_type)
    {
        reading.deck.package_kind = kind;
    }
    reading.deck.strict = package.strict;
    let presentation_rels = reading.rels(&presentation_name)?;
    let targets = targets_by_id(&presentation_rels);
    let target_of = |id: &Option<String>| {
        let target = targets.get(id.as_deref()?)?;
        Some((*target).to_string())
    };

    // Slides first, so links to them resolve wherever they are.
    let listed = sections::take(&mut presentation);
    let slide_entries = presentation
        .sld_id_lst
        .take()
        .map(|l| l.sld_id)
        .unwrap_or_default();
    let mut slide_ids: BTreeMap<i64, String> = BTreeMap::new();
    let mut slide_parts = Vec::with_capacity(slide_entries.len());
    let mut slide_keys = keys::Keys::default();
    for entry in &slide_entries {
        let Some(name) = target_of(&entry.r_id) else {
            return Err(DisassembleError::MissingPart(format!(
                "slide {:?}",
                entry.r_id
            )));
        };
        let key = slide_keys.free(stem(&name));
        reading
            .slides
            .entry(name.clone())
            .or_insert_with(|| key.clone());
        if let Some(id) = entry.id {
            slide_ids.entry(id).or_insert_with(|| key.clone());
        }
        slide_parts.push((name, key));
    }
    let ids: Vec<Option<i64>> = slide_entries.iter().map(|entry| entry.id).collect();
    let in_order: Vec<&str> = slide_parts.iter().map(|(_, key)| key.as_str()).collect();
    let arranged = arrange(&ids, &listed.entries);
    reading.deck.sections = sections::named(&listed.names, &arranged.runs, &in_order);
    let findings: Vec<String> = sections::corrections(&arranged, &in_order)
        .into_iter()
        .map(|line| format!("{presentation_name}: {line}"))
        .collect();

    // Masters, their layouts and themes.
    let mut layouts_by_part: BTreeMap<String, String> = BTreeMap::new();
    let master_entries = presentation
        .sld_master_id_lst
        .take()
        .map(|l| l.sld_master_id)
        .unwrap_or_default();
    for entry in &master_entries {
        let Some(name) = target_of(&entry.r_id) else {
            return Err(DisassembleError::MissingPart(format!(
                "master {:?}",
                entry.r_id
            )));
        };
        let Some(Root::SlideMaster(master)) = reading.copied(&name)? else {
            return Err(reading.refused(&name));
        };
        let mut master = (**master).clone();
        let rels = reading.rels(&name)?;
        let layout_entries = master
            .sld_layout_id_lst
            .take()
            .map(|l| l.sld_layout_id)
            .unwrap_or_default();
        let mut layouts = Vec::new();
        let targets = targets_by_id(&rels);
        for le in &layout_entries {
            let Some(layout_name) = le
                .r_id
                .as_deref()
                .and_then(|id| targets.get(id))
                .map(|target| (*target).to_string())
            else {
                return Err(DisassembleError::MissingPart(format!(
                    "layout {:?}",
                    le.r_id
                )));
            };
            let Some(Root::SlideLayout(layout)) = reading.copied(&layout_name)? else {
                return Err(reading.refused(&layout_name));
            };
            let layout = (**layout).clone();
            let layout_rels = reading.rels(&layout_name)?;
            reading.keys.insert(
                layout_name.clone(),
                format!("layout:{}", stem(&layout_name)),
            );
            let own = reading.own_rels(
                &layout_name,
                &layout_rels,
                &[rel::SLIDE_MASTER, rel::THEME_OVERRIDE],
            );
            let theme_override = reading.theme_override(&layout_rels);
            let key = stem(&layout_name);
            layouts_by_part.insert(layout_name, key.clone());
            layouts.push(Layout {
                key,
                layout,
                rels: own,
                theme_override,
            });
        }
        let (theme, theme_rels) = reading.theme(&name, &rels);
        reading
            .keys
            .insert(name.clone(), format!("master:{}", stem(&name)));
        let own = reading.own_rels(&name, &rels, &[rel::SLIDE_LAYOUT, rel::THEME]);
        reading.deck.masters.push(Master {
            key: stem(&name),
            master,
            rels: own,
            theme,
            theme_rels,
            layouts,
        });
    }

    // The notes master.
    if let Some(entry) = presentation
        .notes_master_id_lst
        .take()
        .and_then(|l| l.notes_master_id)
    {
        let Some(name) = target_of(&entry.r_id) else {
            return Err(DisassembleError::MissingPart("the notes master".into()));
        };
        let Some(Root::NotesMaster(master)) = reading.root(&name) else {
            return Err(reading.refused(&name));
        };
        let master = (**master).clone();
        let rels = reading.rels(&name)?;
        let (theme, theme_rels) = reading.theme(&name, &rels);
        reading.keys.insert(name.clone(), "notesMaster".into());
        let own = reading.own_rels(&name, &rels, &[rel::THEME]);
        reading.deck.notes_master = Some(NotesMaster {
            master,
            rels: own,
            theme,
            theme_rels,
        });
    }
    if let Some(entry) = presentation
        .handout_master_id_lst
        .take()
        .and_then(|l| l.handout_master_id)
    {
        let Some(name) = target_of(&entry.r_id) else {
            return Err(DisassembleError::MissingPart("the handout master".into()));
        };
        let Some(Root::HandoutMaster(master)) = reading.root(&name) else {
            return Err(reading.refused(&name));
        };
        let master = (**master).clone();
        let rels = reading.rels(&name)?;
        let (theme, theme_rels) = reading.theme(&name, &rels);
        reading.keys.insert(name.clone(), "handoutMaster".into());
        let own = reading.own_rels(&name, &rels, &[rel::THEME]);
        reading.deck.handout_master = Some(HandoutMaster {
            master,
            rels: own,
            theme,
            theme_rels,
        });
    }

    // Slides with their layouts, notes and comments.
    let shows = custom_show_ids(&presentation);
    for (name, key) in slide_parts {
        let Some(Root::Slide(slide)) = reading.copied(&name)? else {
            return Err(reading.refused(&name));
        };
        let mut slide = (**slide).clone();
        creation_id::move_creation_id(&mut slide);
        let mut names_comments = false;
        if let Some(list) = slide.ext_lst.as_mut() {
            let held = list.ext.len();
            list.ext
                .retain(|e| e.uri.as_deref() != Some(COMMENT_REL_URI));
            names_comments = list.ext.len() < held;
            if list.ext.is_empty() {
                slide.ext_lst = None;
            }
        }
        let rels = reading.rels(&name)?;
        if names_comments && !rels.iter().any(|r| r.kind == rel::COMMENTS) {
            reading.dropped.push(format!(
                "{name}: its comments, to which no relationship leads"
            ));
        }
        let layout = rels
            .iter()
            .find(|r| r.kind == rel::SLIDE_LAYOUT)
            .and_then(|r| layouts_by_part.get(&r.target).cloned())
            .ok_or_else(|| DisassembleError::MissingPart(format!("the layout of {name}")))?;
        let mut notes = None;
        let mut comments = Vec::new();
        let mut comment_rels = Vec::new();
        let mut legacy_comments = Vec::new();
        for r in &rels {
            match r.kind.as_str() {
                k if k == rel::NOTES_SLIDE => {
                    if let Some(Root::NotesSlide(n)) = reading.related(&name, r)? {
                        let mut n = (**n).clone();
                        let notes_rels = reading.rels(&r.target)?;
                        reading
                            .keys
                            .insert(r.target.clone(), format!("notes:{key}"));
                        // The page relates the slide it is of, and each slide a link of it goes
                        // to: the first is written with the page.
                        let xml = write_fragment(&n, "p:notes");
                        let linked = linked_ids(&xml);
                        let links: Vec<RawRel> = notes_rels
                            .iter()
                            .filter(|r| r.kind != rel::SLIDE || linked.contains(&r.id))
                            .cloned()
                            .collect();
                        let own = reading.own_rels(
                            &r.target,
                            &links,
                            &[rel::NOTES_MASTER, rel::THEME_OVERRIDE],
                        );
                        let of = format!("the notes of {key}");
                        warnings.extend(leading_nowhere(&of, &xml, &own));
                        warnings.extend(to_lost_shows(&of, &xml, &shows));
                        match without_lost_shows(&xml, &shows) {
                            Ok(Some(page)) => n = page,
                            Ok(None) => {}
                            Err(error) => warnings.push(not_read_back(&of, &error)),
                        }
                        notes = Some(Notes {
                            notes: n,
                            rels: own,
                            theme_override: reading.theme_override(&notes_rels),
                        });
                    }
                }
                k if k == rel::COMMENTS => {
                    if let Some(root @ Root::PowerPointComment(list)) = reading.related(&name, r)? {
                        comments = list.cm.clone();
                        let rels = reading.rels(&r.target)?;
                        comment_rels = reading.own_rels(&r.target, &rels, &[]);
                        let of = format!("the comments of {key}");
                        warnings.extend(leading_nowhere(&of, &root.write(), &comment_rels));
                    }
                }
                k if k == rel::LEGACY_COMMENTS => {
                    if let Some(Root::SlideComments(list)) = reading.related_alone(&name, r)? {
                        legacy_comments = list.cm.clone();
                    }
                }
                _ => {}
            }
        }
        reading.keys.insert(name.clone(), format!("slide:{key}"));
        let own = reading.own_rels(
            &name,
            &rels,
            &[
                rel::SLIDE_LAYOUT,
                rel::NOTES_SLIDE,
                rel::COMMENTS,
                rel::LEGACY_COMMENTS,
                rel::THEME_OVERRIDE,
            ],
        );
        let theme_override = reading.theme_override(&rels);
        reading.deck.slides.push(Slide::shared(Slide {
            key,
            layout,
            slide,
            rels: own,
            theme_override,
            notes,
            comments,
            comment_rels,
            legacy_comments,
        }));
    }

    // The links that name a slide by its number or what the file does not hold, read now every
    // slide's id is known.
    let named = Named {
        slides: &slide_ids,
        shows: &shows,
        diagrams: &reading.diagrams,
    };
    let unread = resolve(&mut reading.deck, &named, |Linking { part, xml, rels }| {
        if let Linked::Slide(key) = part {
            warnings.extend(left_to_a_click(key, xml, rels));
        }
        warnings.extend(leading_nowhere(part, xml, rels));
        warnings.extend(to_lost_shows(part, xml, &shows));
    });
    warnings.extend(unread);

    // The presentation's own relationships, and the comment authors.
    let mut own = Vec::new();
    // The slides custom shows name, by the relationship they name each through, and the
    // identifier each relationship takes.
    let shown: HashSet<String> = presentation
        .cust_show_lst
        .iter()
        .flat_map(|l| l.cust_show.iter())
        .flat_map(|show| show.sld_lst.iter().flat_map(|l| l.sld.iter()))
        .filter_map(|entry| entry.r_id.clone())
        .collect();
    let mut show_ids: HashMap<&str, String> = HashMap::new();
    for r in &presentation_rels {
        match r.kind.as_str() {
            // The first master's theme, related again by the package writer.
            k if [
                rel::SLIDE_MASTER,
                rel::NOTES_MASTER,
                rel::HANDOUT_MASTER,
                rel::THEME,
            ]
            .contains(&k) => {}
            k if k == rel::CUSTOM_XML && !r.external => {
                match reading.put_file(r.target.clone(), &r.target) {
                    true => {
                        let mut properties = None;
                        for p in reading.rels(&r.target)? {
                            match p.kind == rel::CUSTOM_XML_PROPERTIES
                                && reading.put_file(p.target.clone(), &p.target)
                            {
                                true => properties = Some(p.target.clone()),
                                false => reading.leave_out(&r.target, &p),
                            }
                        }
                        reading.deck.custom_xml.push(CustomXmlItem {
                            item: r.target.clone(),
                            properties,
                        });
                    }
                    false => reading.dropped.push(format!(
                        "the presentation: custom XML {}, which the package lacks",
                        r.target
                    )),
                }
            }
            k if k == rel::PRESENTATION_PROPERTIES => {
                let root = reading.related(&presentation_name, r)?;
                if let Some(Root::PresentationProperties(properties)) = root {
                    let properties = (**properties).clone();
                    let rels = reading.rels(&r.target)?;
                    reading.deck.presentation_properties = Some(properties);
                    reading.deck.presentation_properties_rels =
                        reading.own_rels(&r.target, &rels, &[]);
                }
            }
            k if k == rel::VIEW_PROPERTIES => {
                let root = reading.related(&presentation_name, r)?;
                if let Some(Root::ViewProperties(view)) = root {
                    let view = (**view).clone();
                    let rels = reading.rels(&r.target)?;
                    reading.deck.view_properties = Some(view);
                    reading.deck.view_properties_rels = reading.own_rels(&r.target, &rels, &[]);
                }
            }
            k if k == rel::TABLE_STYLES => {
                let root = reading.related(&presentation_name, r)?;
                if let Some(Root::Drawing(DrawingRoot::TableStyles(styles))) = root {
                    let styles = (**styles).clone();
                    let rels = reading.rels(&r.target)?;
                    reading.deck.table_styles = Some(styles);
                    reading.deck.table_styles_rels = reading.own_rels(&r.target, &rels, &[]);
                }
            }
            // A custom show names its slides through the presentation's own relationships,
            // which take a series of their own so the package writer's numbering of the
            // slide list stays as it was.
            k if k == rel::SLIDE => {
                let Some(key) = reading.slides.get(&r.target).cloned() else {
                    continue;
                };
                if shown.contains(&r.id) && !show_ids.contains_key(r.id.as_str()) {
                    let id = format!("rIdC{}", own.len() + 1);
                    show_ids.insert(&r.id, id.clone());
                    own.push(Relationship {
                        id,
                        kind: SLIDE_RELATIONSHIP,
                        target: RelTarget::Product(ProductTarget::Unit(key)),
                    });
                }
            }
            // An authors part is written from the authors the deck holds, so one that lists
            // none is not written again.
            k if k == rel::AUTHORS => match reading.copied_alone(&r.target)? {
                Some(Root::PowerPointAuthors(list)) if !list.author.is_empty() => {
                    reading.deck.authors = list.author.clone();
                }
                Some(Root::PowerPointAuthors(_)) => reading
                    .dropped
                    .push(format!("{}: an author list naming no author", r.target)),
                _ => reading
                    .dropped
                    .push(format!("{}: no typed author list", r.target)),
            },
            k if k == rel::LEGACY_AUTHORS => match reading.copied_alone(&r.target)? {
                Some(Root::CommentAuthors(list)) if !list.cm_author.is_empty() => {
                    reading.deck.legacy_authors = list.cm_author.clone();
                }
                Some(Root::CommentAuthors(_)) => reading.dropped.push(format!(
                    "{}: a comment author list naming no author",
                    r.target
                )),
                _ => reading
                    .dropped
                    .push(format!("{}: no typed comment author list", r.target)),
            },
            _ => {
                if let Some(r) = reading.own(&presentation_name, r) {
                    own.push(r);
                }
            }
        }
    }
    for show in presentation
        .cust_show_lst
        .iter_mut()
        .flat_map(|l| l.cust_show.iter_mut())
    {
        for entry in show.sld_lst.iter_mut().flat_map(|l| l.sld.iter_mut()) {
            if let Some(id) = entry.r_id.as_deref().and_then(|id| show_ids.get(id)) {
                entry.r_id = Some(id.clone());
            }
        }
    }
    reading.within(&presentation_name)?;
    reading.list_unled();
    own.sort_by(|a, b| a.id.cmp(&b.id));
    reading.deck.presentation = presentation;
    reading.deck.presentation_rels = own;
    let slide_ids = slide_ids
        .into_iter()
        .filter_map(|(id, key)| Some((key, u32::try_from(id).ok()?)))
        .collect();
    Ok(Disassembled {
        deck: reading.deck,
        dropped: reading.dropped.into_lines(),
        warnings,
        findings,
        slide_ids,
    })
}
