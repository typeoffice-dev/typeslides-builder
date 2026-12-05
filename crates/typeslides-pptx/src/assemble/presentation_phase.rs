//! Sections, the slide list, custom shows and comment authors.

use typecore_model::relationship::ProductTarget;

use super::*;

impl<'d> Assembly<'d> {
    /// The presentation's sections, its slide list and its notes size.
    pub(super) fn sections(&mut self) -> Result<(), AssembleError> {
        let deck = self.deck;
        if !deck.sections.is_empty() {
            let mut membership: BTreeMap<&str, usize> = BTreeMap::new();
            for section in &deck.sections {
                for key in &section.slides {
                    *membership.entry(key.as_str()).or_default() += 1;
                }
            }
            if let Some(slide) = deck
                .slides
                .iter()
                .find(|s| membership.get(s.key.as_str()) != Some(&1))
            {
                return Err(AssembleError::SectionMembership {
                    slide: slide.key.clone(),
                });
            }
            let id_of: BTreeMap<&str, i64> = deck
                .slides
                .iter()
                .enumerate()
                .map(|(i, s)| (s.key.as_str(), FIRST_SLIDE_ID + i as i64))
                .collect();
            let sections = deck
                .sections
                .iter()
                .enumerate()
                .map(|(i, section)| p14::Section {
                    name: Some(section.name.clone()),
                    id: Some(guid(&format!("{i}:{}", section.name))),
                    sld_id_lst: Some(Box::new(p14::SectionSlideIdList {
                        sld_id: section
                            .slides
                            .iter()
                            .filter_map(|key| id_of.get(key.as_str()))
                            .map(|id| p14::SectionSlideIdListEntry {
                                id: Some(*id),
                                ..Default::default()
                            })
                            .collect(),
                        ..Default::default()
                    })),
                    ..Default::default()
                })
                .collect();
            let ext = p::PresentationExtension {
                uri: Some(SECTION_LIST_URI.into()),
                section_lst: Some(Box::new(p14::SectionList {
                    section: sections,
                    ..Default::default()
                })),
                ..Default::default()
            };
            self.presentation
                .ext_lst
                .get_or_insert_with(Default::default)
                .ext
                .push(ext);
        }
        let slide_ids = std::mem::take(&mut self.slide_ids);
        self.presentation.sld_id_lst = (!slide_ids.is_empty()).then(|| {
            Box::new(p::SlideIdList {
                sld_id: slide_ids,
                ..Default::default()
            })
        });
        if self.presentation.notes_sz.is_none() {
            self.presentation.notes_sz = Some(Box::new(a::PositiveSize2D {
                cx: Some(Emu(NOTES_SIZE.0)),
                cy: Some(Emu(NOTES_SIZE.1)),
                ..Default::default()
            }));
        }
        Ok(())
    }

    /// A custom show names its slides by the presentation's own relationship to each.
    pub(super) fn custom_shows(&mut self) {
        let deck = self.deck;
        // A custom show names its slides by the presentation's own relationship to each;
        // PowerPoint repairs a deck whose show refers to a second relationship to a slide.
        let mut own_rels = deck.presentation_rels.clone();
        let shared: BTreeMap<String, String> = own_rels
            .iter()
            .filter_map(|r| match &r.target {
                RelTarget::Product(ProductTarget::Unit(key)) => self
                    .slide_rels
                    .get(key.as_str())
                    .map(|id| (r.id.clone(), id.clone())),
                _ => None,
            })
            .collect();
        own_rels.retain(|r| !shared.contains_key(&r.id));
        if let Some(shows) = self.presentation.cust_show_lst.as_mut() {
            for show in &mut shows.cust_show {
                for entry in show.sld_lst.iter_mut().flat_map(|l| l.sld.iter_mut()) {
                    if let Some(id) = entry.r_id.as_ref().and_then(|id| shared.get(id)) {
                        entry.r_id = Some(id.clone());
                    }
                }
            }
        }
        self.own_rels = own_rels;
    }

    /// The comment authors, modern and legacy.
    pub(super) fn authors(&mut self) {
        let deck = self.deck;
        // The comment authors, modern and legacy.
        let mut author_roots: Vec<(String, &'static str, Root)> = Vec::new();
        if !deck.authors.is_empty() {
            self.presentation_rels
                .add(rel::AUTHORS, "authors.xml".into());
            author_roots.push((
                "ppt/authors.xml".into(),
                content_type::AUTHORS,
                Root::PowerPointAuthors(Box::new(p188::AuthorList {
                    author: deck.authors.clone(),
                    ..Default::default()
                })),
            ));
        }
        if !deck.legacy_authors.is_empty() {
            self.presentation_rels
                .add(rel::LEGACY_AUTHORS, "commentAuthors.xml".into());
            let authors = deck
                .legacy_authors
                .iter()
                .map(|a| {
                    let mut a = a.clone();
                    a.last_idx = Some(
                        a.id.and_then(|id| self.last_idx.get(&id).copied())
                            .unwrap_or(0),
                    );
                    a
                })
                .collect();
            author_roots.push((
                "ppt/commentAuthors.xml".into(),
                content_type::LEGACY_AUTHORS,
                Root::CommentAuthors(Box::new(p::CommentAuthorList {
                    cm_author: authors,
                    ..Default::default()
                })),
            ));
        }
        self.author_roots = author_roots;
    }
}
