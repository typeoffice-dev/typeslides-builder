//! The state the assembly phases share, and relating preserved parts.

use super::*;

/// The state `assemble` carries from one phase to the next.
pub(super) struct Assembly<'d> {
    pub(super) deck: &'d Deck,
    pub(super) layouts: BTreeMap<&'d str, usize>,
    pub(super) names: Names,
    pub(super) file_order: Vec<FileEntry>,
    pub(super) file_kinds: BTreeMap<String, RelKind>,
    pub(super) b: Builder,
    pub(super) root_rels: Relationships,
    pub(super) presentation: p::Presentation,
    pub(super) presentation_rels: Relationships,
    pub(super) theme_number: usize,
    pub(super) override_number: usize,
    pub(super) themes: Vec<(usize, a::OfficeStyleSheet, &'d [Relationship])>,
    pub(super) pending: Vec<Pending>,
    pub(super) settings: Vec<(String, &'static str, Root)>,
    pub(super) slide_ids: Vec<p::SlideIdListEntry>,
    pub(super) slide_rels: BTreeMap<&'d str, String>,
    pub(super) slide_parts: Vec<Pending>,
    pub(super) drawing_rels: BTreeMap<usize, String>,
    pub(super) comment_roots: Vec<(String, &'static str, Root)>,
    pub(super) last_idx: BTreeMap<i64, i64>,
    pub(super) own_rels: Vec<Relationship>,
    pub(super) author_roots: Vec<(String, &'static str, Root)>,
}

impl<'d> Assembly<'d> {
    /// The state before any part is written: the package's own relationships, a copy of the
    /// presentation to fill in, and the presentation's relationships.
    pub(super) fn new(
        deck: &'d Deck,
        layouts: BTreeMap<&'d str, usize>,
        names: Names,
        file_order: Vec<FileEntry>,
        file_kinds: BTreeMap<String, RelKind>,
    ) -> Self {
        let mut root_rels = Relationships::default();
        root_rels.add(rel::OFFICE_DOCUMENT, "ppt/presentation.xml".into());
        for (file, path) in &deck.document_files {
            root_rels.add(document_file_types(*file).0, path.clone());
        }
        if deck.theme_variants.is_some() {
            root_rels.add(rel::THEME_VARIANTS, THEME_VARIANT_MANAGER_PART.into());
        }
        Self {
            deck,
            layouts,
            names,
            file_order,
            file_kinds,
            b: Builder::default(),
            root_rels,
            presentation: deck.presentation.clone(),
            presentation_rels: Relationships::avoiding(&deck.presentation_rels),
            theme_number: 0,
            override_number: 0,
            themes: Vec::new(),
            pending: Vec::new(),
            settings: Vec::new(),
            slide_ids: Vec::new(),
            slide_rels: BTreeMap::new(),
            slide_parts: Vec::new(),
            drawing_rels: BTreeMap::new(),
            comment_roots: Vec::new(),
            last_idx: BTreeMap::new(),
            own_rels: Vec::new(),
            author_roots: Vec::new(),
        }
    }

    /// Relates each preserved part from the part that related it, as read.
    pub(super) fn relate_preserved_parts(&mut self) -> Result<(), AssembleError> {
        let deck = self.deck;
        // Preserved parts: each related from the part that related it, as read.
        let mut part_of: BTreeMap<String, String> = BTreeMap::new();
        part_of.insert("package".into(), String::new());
        part_of.insert("presentation".into(), "ppt/presentation.xml".into());
        let mut layout_count = 0;
        for (i, master) in deck.masters.iter().enumerate() {
            part_of.insert(
                format!("master:{}", master.key),
                format!("ppt/slideMasters/slideMaster{}.xml", i + 1),
            );
            for layout in &master.layouts {
                layout_count += 1;
                part_of.insert(
                    format!("layout:{}", layout.key),
                    format!("ppt/slideLayouts/slideLayout{layout_count}.xml"),
                );
            }
        }
        part_of.insert(
            "notesMaster".into(),
            "ppt/notesMasters/notesMaster1.xml".into(),
        );
        part_of.insert(
            "handoutMaster".into(),
            "ppt/handoutMasters/handoutMaster1.xml".into(),
        );
        let mut notes_count = 0;
        for slide in &deck.slides {
            part_of.insert(
                format!("slide:{}", slide.key),
                self.names.slides[&slide.key].clone(),
            );
            if slide.notes.is_some() {
                notes_count += 1;
                part_of.insert(
                    format!("notes:{}", slide.key),
                    format!("ppt/notesSlides/notesSlide{notes_count}.xml"),
                );
            }
        }
        for kept in &deck.preserved_parts {
            let from = part_of
                .get(&kept.from)
                .ok_or_else(|| AssembleError::DanglingTarget {
                    part: kept.name.clone(),
                    target: kept.from.clone(),
                })?;
            self.b
                .preserved_rels
                .entry(from.clone())
                .or_default()
                .push(Rel {
                    id: kept.id.clone(),
                    kind: kept.rel_type.clone(),
                    target: relative(from, &kept.name),
                    external: false,
                });
        }
        Ok(())
    }
}
