//! The slides with their notes and comments.

use super::*;

impl<'d> Assembly<'d> {
    /// The slides, each followed by its notes and comments.
    pub(super) fn slides(&mut self) {
        let deck = self.deck;
        let language = deck_language(deck);
        // Slides, each followed by its notes.
        let mut slide_ids = Vec::new();
        let mut slide_rels: BTreeMap<&str, String> = BTreeMap::new();
        let mut notes_number = 0;
        let mut slide_parts: Vec<Pending> = Vec::new();
        // The slide relationship each diagram's drawing is related by.
        let mut drawing_rels: BTreeMap<usize, String> = BTreeMap::new();
        let mut comment_roots: Vec<(String, &'static str, Root)> = Vec::new();
        let mut legacy_number = 0;
        let mut last_idx: BTreeMap<i64, i64> = BTreeMap::new();
        for (i, slide) in deck.slides.iter().enumerate() {
            let number = i + 1;
            let r_id = self
                .presentation_rels
                .add(rel::SLIDE, format!("slides/slide{number}.xml"));
            slide_rels.insert(slide.key.as_str(), r_id.clone());
            slide_ids.push(p::SlideIdListEntry {
                id: Some(FIRST_SLIDE_ID + i as i64),
                r_id: Some(r_id),
                ..Default::default()
            });
            let mut rels = Relationships::avoiding(&slide.rels);
            let layout = self.layouts[slide.layout.as_str()];
            rels.add(
                rel::SLIDE_LAYOUT,
                format!("../slideLayouts/slideLayout{layout}.xml"),
            );
            // The first slide showing a diagram that has a drawing relates it.
            for r in &slide.rels {
                if let (RelKind::DiagramData, RelTarget::Diagram(i)) = (r.kind, &r.target)
                    && deck.diagrams.get(*i).is_some_and(|d| d.drawing.is_some())
                    && !drawing_rels.contains_key(i)
                {
                    let target = relative(
                        &format!("ppt/slides/slide{number}.xml"),
                        &diagram_drawing::part_name(*i),
                    );
                    drawing_rels.insert(*i, rels.add(diagram_drawing::REL, target));
                }
            }
            if let Some(o) = &slide.theme_override {
                self.override_number += 1;
                let override_number = self.override_number;
                rels.add(
                    rel::THEME_OVERRIDE,
                    format!("../theme/themeOverride{override_number}.xml"),
                );
                slide_parts.push(theme_override_part(override_number, o));
            }
            let notes_part = slide.notes.as_ref().map(|notes| {
                notes_number += 1;
                rels.add(
                    rel::NOTES_SLIDE,
                    format!("../notesSlides/notesSlide{notes_number}.xml"),
                );
                let mut notes_rels = Relationships::avoiding(&notes.rels);
                notes_rels.add(rel::NOTES_MASTER, "../notesMasters/notesMaster1.xml".into());
                notes_rels.add(rel::SLIDE, format!("../slides/slide{number}.xml"));
                let mut part = notes.notes.clone();
                name_elements(&mut part.c_sld, language);
                (
                    format!("ppt/notesSlides/notesSlide{notes_number}.xml"),
                    content_type::NOTES_SLIDE,
                    Root::NotesSlide(Box::new(part)),
                    notes_rels,
                    notes.rels.clone(),
                )
            });
            let slide_id = FIRST_SLIDE_ID + i as i64;
            let mut part = slide.slide.clone();
            name_elements(&mut part.c_sld, language);
            let c_id = creation_id(&mut part, &slide.key);
            let mut comment_parts = Vec::new();
            if !slide.comments.is_empty() {
                let file = format!("modernComment_{slide_id}_{c_id:X}.xml");
                let r_id = rels.add(rel::COMMENTS, format!("../comments/{file}"));
                part.ext_lst
                    .get_or_insert_with(Default::default)
                    .ext
                    .push(p::SlideExtension {
                        uri: Some(COMMENT_REL_URI.into()),
                        comment_rel: Some(Box::new(p188::CommentRelationship {
                            r_id: Some(r_id),
                            ..Default::default()
                        })),
                        ..Default::default()
                    });
                let comments = slide
                    .comments
                    .iter()
                    .map(|c| {
                        let mut c = c.clone();
                        c.choice.get_or_insert_with(|| {
                            p188::CommentChoiceChoice::SldMkLst(Box::new(pc::SlideMonikerList {
                                doc_mk: Some(Box::default()),
                                sld_mk: Some(Box::new(pc::SlideMoniker {
                                    c_id: Some(c_id),
                                    sld_id: Some(slide_id),
                                    ..Default::default()
                                })),
                                ..Default::default()
                            }))
                        });
                        c
                    })
                    .collect();
                comment_parts.push((
                    format!("ppt/comments/{file}"),
                    content_type::COMMENTS,
                    Root::PowerPointComment(Box::new(p188::CommentList {
                        cm: comments,
                        ..Default::default()
                    })),
                ));
            }
            if !slide.legacy_comments.is_empty() {
                legacy_number += 1;
                rels.add(
                    rel::LEGACY_COMMENTS,
                    format!("../comments/comment{legacy_number}.xml"),
                );
                for c in &slide.legacy_comments {
                    if let (Some(author), Some(idx)) = (c.author_id, c.idx) {
                        let last = last_idx.entry(author).or_insert(idx);
                        *last = (*last).max(idx);
                    }
                }
                comment_parts.push((
                    format!("ppt/comments/comment{legacy_number}.xml"),
                    content_type::LEGACY_COMMENTS,
                    Root::SlideComments(Box::new(p::CommentList {
                        cm: slide.legacy_comments.clone(),
                        ..Default::default()
                    })),
                ));
            }
            slide_parts.push((
                format!("ppt/slides/slide{number}.xml"),
                content_type::SLIDE,
                Root::Slide(Box::new(part)),
                rels,
                slide.rels.clone(),
            ));
            slide_parts.extend(notes_part);
            comment_roots.extend(comment_parts);
        }
        self.slide_ids = slide_ids;
        self.slide_rels = slide_rels;
        self.slide_parts.extend(slide_parts);
        self.drawing_rels = drawing_rels;
        self.comment_roots = comment_roots;
        self.last_idx = last_idx;
    }
}
