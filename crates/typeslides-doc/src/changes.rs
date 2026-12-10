//! The slides two builds differ in, and the slides of a build by key.
//!
//! A slide's drawing depends on its own part, the slide layout and master it inherits from with
//! the theme, the presentation's default text style and table styles, and the parts and files
//! those relate. [`changes_between`] finds the slides whose applied values may differ and
//! [`drawn_changes_between`] adds those whose related parts or files differ. [`Fresh`] finds
//! the same from the slides a build made fresh ([`crate::Memo::fresh_slides`]) instead of from
//! every slide.
//!
//! Bound of [`SlideKeys`]: one key and one layout name per slide of the last build, made again
//! only when the slide count changes or a fresh slide carries another key or layout than the
//! slide that stood at its index; otherwise the index of the build before is shared.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use typecore_doc::Built;
use typecore_model::relationship::{ProductTarget, RelTarget, Relationship};
use typecore_registry::part::PartChanges;
use typeslides_model::deck::{Deck, Layout, Master};
use typeslides_model::schema::p;
use typeslides_registry::kinds::SLIDE;

use crate::DeckModel;

/// The slides whose part, or a part they inherit from, differs between the builds `old`
/// and `new`. A slide is found in `old` by its key and is the same part where the builds
/// share it or its hash is the same ([`Built::parts`]); what it inherits is compared
/// once per layout it names, so a build that changed one slide compares that slide alone.
pub fn changes_between(old: &Built, new: &Built) -> PartChanges {
    changes_between_counting(old, new).0
}

/// [`changes_between`], with the slides whose parts it compared in depth.
pub fn changes_between_counting(old: &Built, new: &Built) -> (PartChanges, usize) {
    let new_model = DeckModel::of(new);
    let old_model = DeckModel::of(old);
    let (old_deck, new_deck) = (&*old_model.deck, &*new_model.deck);
    if redraws_all(old_deck, new_deck) {
        return (PartChanges::everything(), 0);
    }
    let before = Slides::of(old);
    let mut inherits = Inherits::default();
    let mut compared = 0;
    let slides = new_deck
        .slides
        .iter()
        .enumerate()
        .filter(|(index, slide)| {
            let Some(from) = before.index(&slide.key) else {
                return true;
            };
            let same = Arc::ptr_eq(&old_deck.slides[from], slide)
                || match (old.parts.hash_at(from), new.parts.hash_at(*index)) {
                    (Some(a), Some(b)) => a == b,
                    _ => {
                        compared += 1;
                        *old_deck.slides[from] == ***slide
                    }
                };
            !same || inherits.changed(old_deck, new_deck, &slide.layout)
        })
        .map(|(_, s)| s.key.as_str());
    let changes = PartChanges::of(SLIDE, slides);
    (changes, compared)
}

/// Whether every slide's applied values or drawing may differ between the decks: their table
/// styles differ, or their presentations differ in a field a slide reads
/// ([`presentation_redraws`]).
fn redraws_all(old: &Deck, new: &Deck) -> bool {
    old.table_styles != new.table_styles
        || presentation_redraws(&old.presentation, &new.presentation)
}

/// Whether the presentations `old` and `new` differ in a field a slide's applied values or its
/// drawing read, which marks every slide. The fields no slide reads are the save and
/// file settings (`serverZoom`, `removePersonalInfoOnSave`, `saveSubsetFonts`,
/// `autoCompressPictures`, `bookmarkIdSeed`, `conformance`), the custom shows, the photo
/// album's settings, smart tags, customer data and the modify verifier: a difference in
/// those alone marks no slide. Every other field, an extension or an unknown attribute
/// included, is read or may be, and marks every slide.
pub fn presentation_redraws(old: &p::Presentation, new: &p::Presentation) -> bool {
    old != new && read_by_slides(old) != read_by_slides(new)
}

/// The fields of `presentation` a slide's applied values or drawing read. Every field is named
/// here, so a field the presentation gains is placed on one side before this builds.
fn read_by_slides(presentation: &p::Presentation) -> impl PartialEq + '_ {
    let p::Presentation {
        server_zoom: _,
        first_slide_num,
        show_special_pls_on_title_sld,
        rtl,
        remove_personal_info_on_save: _,
        compat_mode,
        strict_first_and_last_chars,
        embed_true_type_fonts,
        save_subset_fonts: _,
        auto_compress_pictures: _,
        bookmark_id_seed: _,
        conformance: _,
        sld_master_id_lst,
        notes_master_id_lst,
        handout_master_id_lst,
        sld_id_lst,
        sld_sz,
        notes_sz,
        smart_tags: _,
        embedded_font_lst,
        cust_show_lst: _,
        photo_album: _,
        cust_data_lst: _,
        kinsoku,
        default_text_style,
        modify_verifier: _,
        ext_lst,
        unknown,
    } = presentation;
    (
        (
            first_slide_num,
            show_special_pls_on_title_sld,
            rtl,
            compat_mode,
            strict_first_and_last_chars,
            embed_true_type_fonts,
        ),
        (
            sld_master_id_lst,
            notes_master_id_lst,
            handout_master_id_lst,
            sld_id_lst,
        ),
        (
            sld_sz,
            notes_sz,
            embedded_font_lst,
            kinsoku,
            default_text_style,
            ext_lst,
            unknown,
        ),
    )
}

/// The slides whose drawing may differ between `old` and `new`: those `applied` names
/// (what [`changes_between`] reports for the two builds), and those whose slide, layout or
/// master relates a file whose bytes changed under the same path, or a chart, extended
/// chart or diagram part that changed (with the files the chart parts relate). A drawing
/// depends on all of these, applied values on the parts alone. Where a slide's hash is the
/// same, the parts it relates are (the hash covers them by content) and only the files
/// they relate are compared; a layout's and a master's relations are read once per layout.
pub fn drawn_changes_between(old: &Built, new: &Built, applied: &PartChanges) -> PartChanges {
    let mut changes = applied.clone();
    if changes.all {
        return changes;
    }
    let new_model = DeckModel::of(new);
    let old_model = DeckModel::of(old);
    let (old_deck, new_deck) = (&*old_model.deck, &*new_model.deck);
    let before = Slides::of(old);
    let mut layouts: HashMap<&str, bool> = HashMap::new();
    for (index, slide) in new_deck.slides.iter().enumerate() {
        if changes.contains(SLIDE, &slide.key) {
            continue;
        }
        let Some((master, layout)) = inherited(new_deck, &slide.layout) else {
            continue;
        };
        let hashed = before
            .index(&slide.key)
            .and_then(|from| old.parts.hash_at(from))
            .is_some_and(|a| new.parts.hash_at(index) == Some(a));
        let own = slide.rels.iter().any(|rel| {
            if hashed {
                files_differ(old_deck, new_deck, &rel.target)
            } else {
                target_differs(old_deck, new_deck, &rel.target)
            }
        });
        let inherited = *layouts.entry(slide.layout.as_str()).or_insert_with(|| {
            layout
                .rels
                .iter()
                .chain(&master.rels)
                .any(|rel| target_differs(old_deck, new_deck, &rel.target))
        });
        if own || inherited {
            changes.insert(SLIDE, &slide.key);
        }
    }
    changes
}

/// The slides of a build by key.
struct Slides<'d>(HashMap<&'d str, usize>);

impl<'d> Slides<'d> {
    fn of(built: &'d Built) -> Self {
        let mut by_key = HashMap::new();
        let deck_model = DeckModel::of(built);
        for (i, slide) in deck_model.deck.slides.iter().enumerate() {
            by_key.entry(slide.key.as_str()).or_insert(i);
        }
        Slides(by_key)
    }

    /// The index of the slide with `key`; the first such slide where two share it.
    fn index(&self, key: &str) -> Option<usize> {
        self.0.get(key).copied()
    }
}

/// Whether what the slides naming a layout inherit differs between two decks, by layout,
/// as far as asked.
#[derive(Default)]
struct Inherits(HashMap<String, bool>);

impl Inherits {
    fn changed(&mut self, old: &Deck, new: &Deck, layout: &str) -> bool {
        if let Some(changed) = self.0.get(layout) {
            return *changed;
        }
        let changed = match (inherited(old, layout), inherited(new, layout)) {
            (Some((m_old, l_old)), Some((m_new, l_new))) => {
                l_old != l_new || !same_master(m_old, m_new)
            }
            _ => true,
        };
        self.0.insert(layout.to_string(), changed);
        changed
    }
}

/// The master and layout a slide naming `layout` inherits from.
fn inherited<'d>(deck: &'d Deck, layout: &str) -> Option<(&'d Master, &'d Layout)> {
    deck.masters
        .iter()
        .find_map(|m| m.layouts.iter().find(|l| l.key == layout).map(|l| (m, l)))
}

/// Whether what `target` names differs between `old` and `new`, where both decks state the
/// relationship alike (the part holding it is equal in both).
fn target_differs(old: &Deck, new: &Deck, target: &RelTarget) -> bool {
    match target {
        RelTarget::Asset(path) => old.assets.id(path) != new.assets.id(path),
        RelTarget::Chart(i) => match (old.charts.get(*i), new.charts.get(*i)) {
            (Some(a), Some(b)) => a != b || rels_differ(old, new, &b.rels),
            (a, b) => a.is_some() != b.is_some(),
        },
        RelTarget::ExtendedChart(i) => {
            match (old.extended_charts.get(*i), new.extended_charts.get(*i)) {
                (Some(a), Some(b)) => a != b || rels_differ(old, new, &b.rels),
                (a, b) => a.is_some() != b.is_some(),
            }
        }
        RelTarget::Diagram(i) => old.diagrams.get(*i) != new.diagrams.get(*i),
        RelTarget::External(_)
        | RelTarget::Product(ProductTarget::Unit(_))
        | RelTarget::Workbook
        | RelTarget::Product(ProductTarget::Part(_))
        | RelTarget::Internal(_) => false,
    }
}

/// Whether a file `target` names, or one the chart part it names relates, has other bytes in
/// `new` than in `old`, the parts themselves known to be alike.
fn files_differ(old: &Deck, new: &Deck, target: &RelTarget) -> bool {
    match target {
        RelTarget::Asset(path) => old.assets.id(path) != new.assets.id(path),
        RelTarget::Chart(i) => new
            .charts
            .get(*i)
            .is_some_and(|c| rels_differ(old, new, &c.rels)),
        RelTarget::ExtendedChart(i) => new
            .extended_charts
            .get(*i)
            .is_some_and(|c| rels_differ(old, new, &c.rels)),
        _ => false,
    }
}

/// Whether a file a chart part relates has other bytes in `new` than in `old`.
fn rels_differ(old: &Deck, new: &Deck, rels: &[Relationship]) -> bool {
    rels.iter().any(|rel| match &rel.target {
        RelTarget::Asset(path) => old.assets.id(path) != new.assets.id(path),
        _ => false,
    })
}

/// Whether two masters give their slides the same values: the master part and its theme.
/// Its other layouts are not inherited by a slide.
fn same_master(a: &Master, b: &Master) -> bool {
    a.key == b.key && a.master == b.master && a.rels == b.rels && a.theme == b.theme
}

/// The slides of one build by key and by the slide layout they name.
#[derive(Debug, Default)]
pub struct SlideKeys {
    /// The key and the slide layout of each slide, by index.
    slides: Vec<(String, String)>,
    /// The index of the first slide with each key.
    by_key: HashMap<String, usize>,
    /// The slides naming each slide layout, by index in order.
    by_layout: HashMap<String, Vec<usize>>,
    /// Whether a key names more than one slide.
    shared: bool,
}

impl SlideKeys {
    /// The index of the slides of `deck`.
    pub fn of(deck: &Deck) -> SlideKeys {
        let mut keys = SlideKeys::default();
        for (index, slide) in deck.slides.iter().enumerate() {
            keys.slides.push((slide.key.clone(), slide.layout.clone()));
            if keys.by_key.contains_key(&slide.key) {
                keys.shared = true;
            } else {
                keys.by_key.insert(slide.key.clone(), index);
            }
            keys.by_layout
                .entry(slide.layout.clone())
                .or_default()
                .push(index);
        }
        keys
    }

    /// The index of the first slide with `key`.
    pub fn index(&self, key: &str) -> Option<usize> {
        self.by_key.get(key).copied()
    }

    /// The number of slides.
    pub fn len(&self) -> usize {
        self.slides.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slides.is_empty()
    }

    /// The slides naming the slide layout `layout`, by index in order.
    pub fn naming_layout(&self, layout: &str) -> &[usize] {
        self.by_layout.get(layout).map_or(&[], Vec::as_slice)
    }

    /// Whether a key names more than one slide.
    pub fn has_shared_keys(&self) -> bool {
        self.shared
    }

    /// The index of `deck`, a build whose fresh slides are `fresh`, made from the build `this`
    /// indexes: `this` itself where the slide count holds and every fresh slide carries the key
    /// and layout of the slide that stood at its index (every other slide is that very slide).
    pub fn after(this: &Arc<SlideKeys>, deck: &Deck, fresh: &[usize]) -> Arc<SlideKeys> {
        let holds =
            deck.slides.len() == this.slides.len()
                && fresh.iter().all(|&i| {
                    deck.slides.get(i).zip(this.slides.get(i)).is_some_and(
                        |(slide, (key, layout))| slide.key == *key && slide.layout == *layout,
                    )
                });
        match holds {
            true => Arc::clone(this),
            false => Arc::new(SlideKeys::of(deck)),
        }
    }
}

/// What reading the changes of a build cost, counted over the session's life.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChangeWork {
    /// Slides whose change a build's comparison read, one by one.
    pub slides_read: u64,
    /// Slides compared part against part, their hashes missing.
    pub slides_compared: u64,
    /// Builds compared slide by slide over the whole deck: the first build after a preview,
    /// a build of every file, and a deck where one key names two slides.
    pub whole_walks: u64,
}

/// The fresh slides of `new` against `old`, with both indexes: what the comparison reads.
pub struct Fresh<'b> {
    pub old: &'b Built,
    pub new: &'b Built,
    pub fresh: &'b [usize],
    pub old_keys: &'b SlideKeys,
    pub new_keys: &'b SlideKeys,
}

impl Fresh<'_> {
    /// [`changes_between`] the two builds, reading the fresh slides and the slides of
    /// the slide layouts whose inherited parts changed.
    pub fn between(&self, work: &mut ChangeWork) -> PartChanges {
        let new_model = DeckModel::of(self.new);
        let old_model = DeckModel::of(self.old);
        let (old_deck, new_deck) = (&*old_model.deck, &*new_model.deck);
        if redraws_all(old_deck, new_deck) {
            return PartChanges::everything();
        }
        let mut changes = PartChanges::default();
        let mut layouts = inherited_changed(old_deck, new_deck);
        // A slide naming a slide layout neither deck has inherits nothing it can be said to
        // keep.
        layouts.extend(
            self.new_keys
                .by_layout
                .keys()
                .filter(|layout| inherited(new_deck, layout).is_none())
                .cloned(),
        );
        for layout in layouts {
            for &index in self.new_keys.naming_layout(&layout) {
                work.slides_read += 1;
                changes.insert(SLIDE, &new_deck.slides[index].key);
            }
        }
        for &index in self.fresh {
            let Some(slide) = new_deck.slides.get(index) else {
                continue;
            };
            work.slides_read += 1;
            let Some(from) = self.old_keys.index(&slide.key) else {
                changes.insert(SLIDE, &slide.key);
                continue;
            };
            let same = Arc::ptr_eq(&old_deck.slides[from], slide)
                || match (self.old.parts.hash_at(from), self.new.parts.hash_at(index)) {
                    (Some(a), Some(b)) => a == b,
                    _ => {
                        work.slides_compared += 1;
                        *old_deck.slides[from] == **slide
                    }
                };
            if !same {
                changes.insert(SLIDE, &slide.key);
            }
        }
        changes
    }

    /// [`drawn_changes_between`] the two builds, `applied` being what
    /// [`Fresh::between`] found: the fresh slides whose related files or parts changed, and
    /// the slides of the slide layouts whose own or master's related files or parts changed.
    pub fn drawn_between(&self, applied: &PartChanges, work: &mut ChangeWork) -> PartChanges {
        let mut changes = applied.clone();
        if changes.all {
            return changes;
        }
        let new_model = DeckModel::of(self.new);
        let old_model = DeckModel::of(self.old);
        let (old_deck, new_deck) = (&*old_model.deck, &*new_model.deck);
        for &index in self.fresh {
            let Some(slide) = new_deck.slides.get(index) else {
                continue;
            };
            if changes.contains(SLIDE, &slide.key) {
                continue;
            }
            let hashed = self
                .old_keys
                .index(&slide.key)
                .and_then(|from| self.old.parts.hash_at(from))
                .is_some_and(|a| self.new.parts.hash_at(index) == Some(a));
            let own = slide.rels.iter().any(|rel| match hashed {
                true => files_differ(old_deck, new_deck, &rel.target),
                false => target_differs(old_deck, new_deck, &rel.target),
            });
            if own {
                changes.insert(SLIDE, &slide.key);
            }
        }
        for master in &new_deck.masters {
            let master_differs = master
                .rels
                .iter()
                .any(|rel| target_differs(old_deck, new_deck, &rel.target));
            for layout in &master.layouts {
                let differs = master_differs
                    || layout
                        .rels
                        .iter()
                        .any(|rel| target_differs(old_deck, new_deck, &rel.target));
                if !differs {
                    continue;
                }
                for &index in self.new_keys.naming_layout(&layout.key) {
                    work.slides_read += 1;
                    changes.insert(SLIDE, &new_deck.slides[index].key);
                }
            }
        }
        changes
    }
}

/// The slide layouts, by key, whose part or master differs between `old` and `new`, with the
/// layouts `old` has and `new` does not; read once per slide layout of the two decks.
fn inherited_changed(old: &Deck, new: &Deck) -> BTreeSet<String> {
    let mut changed = BTreeSet::new();
    for master in &new.masters {
        for layout in &master.layouts {
            let same = inherited(old, &layout.key)
                .is_some_and(|(m, l)| l == layout && same_master(m, master));
            if !same {
                changed.insert(layout.key.clone());
            }
        }
    }
    for master in &old.masters {
        for layout in &master.layouts {
            if inherited(new, &layout.key).is_none() {
                changed.insert(layout.key.clone());
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use crate::{ENTRY, Memo, read_folder};
    use typecore_doc::Changed;
    use typecore_doc::Files;

    use super::*;

    /// The test deck's master with `count` slides, each in its own module.
    fn deck(count: usize) -> Files {
        let base = read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/changes_deck"))
            .expect("the test deck reads");
        let mut files: Files = base
            .into_iter()
            .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
            .collect();
        let (mut imports, mut calls) = (String::new(), String::new());
        for i in 0..count {
            imports.push_str(&format!("import S{i} from \"./slides/s{i}\";\n"));
            calls.push_str(&format!("    <S{i} />\n"));
            files.insert(format!("slides/s{i}.tsx"), slide(i, "text").into_bytes());
        }
        files.insert(
            ENTRY.into(),
            format!(
                "import {{ Presentation }} from \"@typeslides/components\";\n\
                 import {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\n\
                 export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n{calls}  </Presentation>\n);\n"
            )
            .into_bytes(),
        );
        files
    }

    fn slide(i: usize, word: &str) -> String {
        format!(
            "import {{ P, Slide, TextBox, Title }} from \"@typeslides/components\";\n\n\
             export default function S{i}() {{\n  return (\n    <Slide layout=\"title-content\" key=\"s{i}\">\n      <Title>Slide {i}</Title>\n      <TextBox key=\"box\" frame={{{{ x: \"3cm\", y: \"6cm\", width: \"12cm\", height: \"6cm\" }}}}>\n        <P>{word}</P>\n      </TextBox>\n    </Slide>\n  );\n}}\n"
        )
    }

    /// The changes one slide's edit makes in a deck of `count` slides, with the slides
    /// compared in depth.
    fn one_edit(count: usize) -> (PartChanges, PartChanges, usize) {
        let mut files = deck(count);
        let mut memo = Memo::default();
        let old = memo
            .build(&files, ENTRY, None, &Changed::All)
            .expect("the deck builds");
        let path = format!("slides/s{}.tsx", count / 2);
        files.insert(path.clone(), slide(count / 2, "edited").into_bytes());
        let new = memo
            .build(&files, ENTRY, None, &Changed::Files(BTreeSet::from([path])))
            .expect("the edit builds");
        let (applied, compared) = changes_between_counting(&old, &new);
        let drawn = drawn_changes_between(&old, &new, &applied);
        (applied, drawn, compared)
    }

    #[test]
    fn one_edit_compares_no_slide_in_depth_in_a_deck_ten_times_larger() {
        for count in [10, 100] {
            let (applied, drawn, compared) = one_edit(count);
            let edited = format!("s{}", count / 2);
            assert_eq!(applied.keys(SLIDE).collect::<Vec<_>>(), [edited.as_str()]);
            assert_eq!(applied.parts.len(), 1);
            assert!(!applied.all);
            assert_eq!(drawn, applied);
            assert_eq!(compared, 0, "{count} slides");
        }
    }
}
