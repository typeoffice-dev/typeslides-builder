//! Assembling a deck: validating it and naming its parts.

use super::*;

/// Writes a deck as a package, reading the workbooks its charts keep within the default
/// [`ReadLimits`].
pub fn assemble(deck: &Deck) -> Result<Package, AssembleError> {
    assemble_with(deck, &ReadLimits::default())
}

/// As [`assemble`], reading the workbooks the deck's charts keep within `limits`.
pub fn assemble_with(deck: &Deck, limits: &ReadLimits) -> Result<Package, AssembleError> {
    let (layouts, slide_names) = check_deck(deck)?;
    let (names, file_order, file_kinds) = name_files(deck, slide_names)?;
    let mut assembly = Assembly::new(deck, layouts, names, file_order, file_kinds);
    assembly.relate_preserved_parts()?;
    assembly.masters();
    assembly.notes_and_handout_masters();
    assembly.settings();
    assembly.slides();
    assembly.sections()?;
    assembly.custom_shows();
    assembly.authors();
    assembly.write(limits)
}

/// The layouts by key, numbered from 1 across the masters, and the slides' part names by key.
type Checked<'a> = (BTreeMap<&'a str, usize>, BTreeMap<String, String>);

/// Every part's name, the files in the order the parts first refer to them, and the kind each
/// file is related as.
type Named = (Names, Vec<FileEntry>, BTreeMap<String, RelKind>);

/// Checks the deck; it is refused when a key repeats or a slide refers to something the deck
/// lacks.
fn check_deck(deck: &Deck) -> Result<Checked<'_>, AssembleError> {
    if deck.masters.is_empty() {
        return Err(AssembleError::NoMaster);
    }
    let mut layouts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut layout_count = 0;
    for master in &deck.masters {
        for layout in &master.layouts {
            layout_count += 1;
            if layouts.insert(layout.key.as_str(), layout_count).is_some() {
                return Err(AssembleError::DuplicateKey(layout.key.clone()));
            }
        }
    }
    let mut slide_names = BTreeMap::new();
    for (i, slide) in deck.slides.iter().enumerate() {
        if slide_names
            .insert(slide.key.clone(), format!("ppt/slides/slide{}.xml", i + 1))
            .is_some()
        {
            return Err(AssembleError::DuplicateKey(slide.key.clone()));
        }
        if !layouts.contains_key(slide.layout.as_str()) {
            return Err(AssembleError::UnknownLayout {
                slide: slide.key.clone(),
                layout: slide.layout.clone(),
            });
        }
        if slide.notes.is_some() && deck.notes_master.is_none() {
            return Err(AssembleError::NotesWithoutMaster {
                slide: slide.key.clone(),
            });
        }
    }

    Ok((layouts, slide_names))
}

/// Names every part before anything is written.
fn name_files(deck: &Deck, slide_names: BTreeMap<String, String>) -> Result<Named, AssembleError> {
    // File parts, in the order the parts first refer to them.
    let mut files: BTreeMap<String, String> = BTreeMap::new();
    let mut counters: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut file_order: Vec<FileEntry> = Vec::new();
    let mut file_kinds: BTreeMap<String, RelKind> = BTreeMap::new();
    let mut taken: BTreeSet<String> = BTreeSet::new();
    // The sound and video files named so far, by their bytes and the extension of the name
    // they took: a second file of the same bytes
    // takes the first one's part, as PowerPoint 16.114 keeps one file for two narrations of
    // the same recording when it saves (measured).
    let mut media: BTreeMap<(AssetId, String), String> = BTreeMap::new();
    // The charts whose workbook has its place in the order.
    let mut workbooks: BTreeSet<usize> = BTreeSet::new();
    // The names the deck's files keep, so a numbered name never takes one.
    let kept_names: BTreeSet<String> = deck
        .all_rels()
        .into_iter()
        .flatten()
        .filter_map(|r| match &r.target {
            RelTarget::Asset(path) => {
                let (dir, _) = file_place(r.kind);
                let kept = format!("ppt/{path}");
                (kept.starts_with(&format!("{dir}/")) && kept[dir.len() + 1..].find('/').is_none())
                    .then_some(kept)
            }
            _ => None,
        })
        .collect();
    let every = deck.all_rels();
    // The charts' relationships come last, one list per chart.
    let first_chart = every.len() - deck.charts.len();
    for (k, rels) in every.into_iter().enumerate() {
        for r in rels {
            if let (RelTarget::Workbook, Some(i)) = (&r.target, k.checked_sub(first_chart)) {
                if workbooks.insert(i) {
                    file_order.push(FileEntry::Workbook(i));
                }
                continue;
            }
            if let RelTarget::Asset(path) = &r.target {
                if files.contains_key(path) {
                    continue;
                }
                let ext = path
                    .rsplit_once('.')
                    .map_or("", |(_, e)| e)
                    .to_ascii_lowercase();
                if file_content_type(&ext).is_none() {
                    return Err(AssembleError::UnknownFileType(path.clone()));
                }
                let content = match r.kind {
                    RelKind::Audio | RelKind::Video | RelKind::Media => {
                        Some(write_phase::content(deck, path, "the deck")?)
                    }
                    _ => None,
                };
                if let Some(same) = content.and_then(|id| media.get(&(id, ext.clone()))) {
                    files.insert(path.clone(), same.clone());
                    file_kinds.insert(path.clone(), r.kind);
                    continue;
                }
                let (dir, stem) = file_place(r.kind);
                // A file already in the folder its kind takes (a deck read from a
                // package) keeps its name; any other is numbered in that folder.
                let kept = format!("ppt/{path}");
                let name = if kept.starts_with(&format!("{dir}/"))
                    && !taken.contains(&kept)
                    && kept[dir.len() + 1..].find('/').is_none()
                {
                    kept
                } else {
                    loop {
                        let n = counters.entry(stem).or_default();
                        *n += 1;
                        let name = format!("{dir}/{stem}{n}.{ext}");
                        if !taken.contains(&name) && !kept_names.contains(&name) {
                            break name;
                        }
                    }
                };
                taken.insert(name.clone());
                if let (Some(id), Some((_, ext))) = (content, name.rsplit_once('.')) {
                    media.insert((id, ext.to_owned()), name.clone());
                }
                files.insert(path.clone(), name);
                file_kinds.insert(path.clone(), r.kind);
                file_order.push(FileEntry::Asset(path.clone()));
            }
        }
    }
    let names = Names {
        slides: slide_names,
        charts: (1..=deck.charts.len())
            .map(|n| format!("ppt/charts/chart{n}.xml"))
            .collect(),
        extended_charts: extended_chart::names(deck),
        workbooks: deck
            .charts
            .iter()
            .enumerate()
            .map(|(i, c)| {
                c.workbook
                    .as_ref()
                    .map(|_| format!("ppt/embeddings/Microsoft_Excel_Worksheet{}.xlsx", i + 1))
            })
            .collect(),
        diagrams: (1..=deck.diagrams.len())
            .map(|n| {
                [
                    format!("ppt/diagrams/data{n}.xml"),
                    format!("ppt/diagrams/layout{n}.xml"),
                    format!("ppt/diagrams/quickStyle{n}.xml"),
                    format!("ppt/diagrams/colors{n}.xml"),
                ]
            })
            .collect(),
        tags: (1..=deck.tags.len())
            .map(|n| format!("ppt/tags/tag{n}.xml"))
            .collect(),
        files,
    };
    Ok((names, file_order, file_kinds))
}
