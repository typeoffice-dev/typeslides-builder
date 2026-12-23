//! What one reading of a deck's slides keeps for the next: each slide's measured texts and
//! the font answers its measuring asked for, taken again where the slide and every input the
//! measuring reads deck-wide are the ones measured last, and each text's measurement with
//! the lines the substituted families' rows give it, taken again wherever the same text is
//! measured in the same box.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use typecore_doc::Built;
use typecore_font::{AppFonts, FontSubstitution, InstalledRecord};
use typecore_model::relationship::Relationship;
use typeslides_model::deck::{Master, Slide};
use typeslides_model::schema::p;

use super::access::Checked;
use super::calls::CallIndex;
use super::inventory::Text;
use super::stored;
use crate::{DeckModel, DocumentFiles};
use typecore_doc::FontsSeen;

/// The texts of a deck's slides as the last [`Inventory::read_with`](super::Inventory::read_with)
/// measured them. A slide's texts are measured again only when the slide differs from the
/// one measured, or when an input every slide's measuring reads differs: the masters with
/// their layouts and themes, the presentation (its slide size, line-break rules and default
/// text style), the presentation's relationships (its embedded fonts) and the app font set.
/// A change of the faces installed on the machine measures again the slides whose texts
/// asked for a family it touched. The files beside the modules (fonts under `fonts/`) are not compared: a caller
/// [`clear`](InventoryCache::clear)s the cache when one changes.
///
/// Measuring every text is the costliest step of reading a deck, and an edit to one slide
/// changes the texts of that slide only. An edit to a component every slide holds changes
/// every slide and few of their texts: a slide measured again takes each text whose
/// measurement reads what it read before from [`TextCache`], so the edit measures the texts
/// it changed.
#[derive(Default)]
pub struct InventoryCache {
    deck: Option<DeckInputs>,
    slides: BTreeMap<String, SlideTexts>,
    pub(super) texts: TextCache,
    /// The deck's library calls by source, taken forward reading by reading.
    pub(super) calls: CallIndex,
    /// What names the measuring program, set when measurements are kept between runs
    /// ([`Self::read_stored`]).
    identity: Option<String>,
    /// The measurements read from a file, taken into [`Self::texts`] by the first reading
    /// measuring under the digest they were measured under.
    stored: Option<Vec<u8>>,
    /// The digest the last reading measured under ([`stored::environment`]), where an
    /// identity is set.
    environment: Option<[u8; 32]>,
    /// What every text's measurement read beside its key when [`Self::texts`] was measured.
    text_inputs: Option<TextInputs>,
    measured: u64,
    row_measured: u64,
    checked: u64,
}

/// What a text's measurement reads, hashed: the text body as a request with every value it
/// inherits applied, whether it shrinks or resizes to fit, its geometry, the box it is
/// measured in and the theme's script faces. The faces, the line-break rules and the
/// equation face are the deck's and are compared by [`InventoryCache`] for the whole deck.
pub(super) type TextKey = [u8; 32];

/// Each text's measurement by [`TextKey`], kept while a reading of every slide still asks
/// for it.
#[derive(Default)]
pub(super) struct TextCache {
    entries: HashMap<TextKey, MeasuredText>,
    /// The reading under way; an entry no reading of every slide asked for since the last is
    /// let go.
    reading: u64,
    measured: u64,
}

/// One text's measurement.
#[derive(Clone)]
pub(super) struct MeasuredText {
    /// The text as measured, its rectangle relative to its frame's origin, its runs and its
    /// anchor left out: they are read from the shape where the text is placed.
    pub text: Text,
    /// What its measuring asked for and was answered, in the order it arrived.
    pub rows: Vec<FontSubstitution>,
    /// What its measuring asked of the installed faces and was answered.
    pub installed: InstalledRecord,
    /// For each substituted family measured by its row so far, the lines the row gives and
    /// the lines the faces give where the row breaks the text elsewhere.
    pub named: BTreeMap<String, Option<(usize, usize)>>,
    used: u64,
}

impl MeasuredText {
    /// A measurement read back from a file.
    pub(super) fn stored(
        text: Text,
        rows: Vec<FontSubstitution>,
        installed: InstalledRecord,
        named: BTreeMap<String, Option<(usize, usize)>>,
    ) -> Self {
        Self {
            text,
            rows,
            installed,
            named,
            used: 0,
        }
    }
}

impl TextCache {
    /// The measurement kept for `key`, marked as asked for by the reading under way.
    pub(super) fn get(&mut self, key: &TextKey) -> Option<&mut MeasuredText> {
        let entry = self.entries.get_mut(key)?;
        entry.used = self.reading;
        Some(entry)
    }

    /// Keeps a text just measured.
    pub(super) fn insert(
        &mut self,
        key: TextKey,
        text: Text,
        rows: Vec<FontSubstitution>,
        installed: InstalledRecord,
    ) {
        self.measured += 1;
        self.entries.insert(
            key,
            MeasuredText {
                text,
                rows,
                installed,
                named: BTreeMap::new(),
                used: self.reading,
            },
        );
    }

    /// Starts a reading.
    pub(super) fn begin(&mut self) {
        self.reading += 1;
    }

    /// Ends a reading, letting go of the texts it did not ask for and no slide in `held`
    /// holds. After a reading of some slides, the texts read from a file and not asked for
    /// yet stay too: they may be the other slides'.
    pub(super) fn sweep<'k>(&mut self, held: impl Iterator<Item = &'k TextKey>, partial: bool) {
        let held: HashSet<&TextKey> = held.collect();
        let reading = self.reading;
        self.entries.retain(|key, entry| {
            entry.used == reading || held.contains(key) || (partial && entry.used == 0)
        });
    }

    fn clear(&mut self) {
        self.entries.clear();
    }
}

/// What every text's measurement reads beside its key: the deck's line-break rules and
/// embedded faces ([`stored::text_inputs`]) and the fonts.
struct TextInputs {
    deck: String,
    fonts: FontsSeen,
}

/// What every slide's measuring reads beside the slide.
struct DeckInputs {
    masters: Vec<Master>,
    presentation: p::Presentation,
    presentation_rels: Vec<Relationship>,
    fonts: FontsSeen,
}

/// One slide's measured texts.
pub(super) struct SlideTexts {
    slide: Slide,
    /// Each text by its element's location, without its named lines.
    pub texts: BTreeMap<Vec<usize>, Text>,
    /// The answers its measuring asked for, in the order they arrived.
    pub rows: Vec<FontSubstitution>,
    /// What its measuring asked of the installed faces and was answered.
    pub installed: InstalledRecord,
    /// The accessibility and composition checks of the slide, with the inputs they read
    /// beside the slide.
    pub checked: Option<Checked>,
}

impl InventoryCache {
    /// Forgets every slide when an input every slide reads differs from the one measured,
    /// and the slides `built` no longer holds.
    pub(super) fn prepare(
        &mut self,
        built: &Built,
        files: &dyn DocumentFiles,
        fonts: Option<&Arc<AppFonts>>,
    ) {
        let deck_model = DeckModel::of(built);
        let deck = &deck_model.deck;
        let same = self.deck.as_mut().is_some_and(|k| {
            let inputs = k.fonts.is_set(fonts)
                && k.presentation == deck.presentation
                && k.presentation_rels == deck.presentation_rels
                && k.masters == deck.masters;
            if !inputs {
                return false;
            }
            if k.fonts.is(fonts) {
                return true;
            }
            // The installed faces changed: the slides that asked for none of the families
            // the change touched measure as they did.
            let Some(changed) = k.fonts.installed_changes(fonts) else {
                return false;
            };
            self.slides
                .retain(|_, texts| !texts.installed.touches(&changed));
            k.fonts = FontsSeen::of(fonts);
            true
        });
        if !same {
            self.slides.clear();
            self.deck = Some(DeckInputs {
                masters: deck.masters.clone(),
                presentation: deck.presentation.clone(),
                presentation_rels: deck.presentation_rels.clone(),
                fonts: FontsSeen::of(fonts),
            });
        }
        let keys: BTreeSet<&str> = deck.slides.iter().map(|s| s.key.as_str()).collect();
        self.slides.retain(|key, _| keys.contains(key.as_str()));
        // The texts read the deck only through its line-break rules, its embedded faces and
        // the fonts, so a slide added, removed or moved keeps every text measured.
        let reads = stored::text_inputs(built);
        match self.text_inputs.as_mut() {
            Some(held) if held.deck == reads && held.fonts.is(fonts) => {}
            Some(held) if held.deck == reads && held.fonts.is_set(fonts) => {
                // The installed faces changed: the texts that asked for none of the
                // families the change touched measure as they did.
                match held.fonts.installed_changes(fonts) {
                    Some(changed) => self
                        .texts
                        .entries
                        .retain(|_, text| !text.installed.touches(&changed)),
                    None => self.texts.clear(),
                }
                held.fonts = FontsSeen::of(fonts);
            }
            _ => {
                self.texts.clear();
                self.text_inputs = Some(TextInputs {
                    deck: reads,
                    fonts: FontsSeen::of(fonts),
                });
            }
        }
        if let Some(identity) = &self.identity {
            let environment = stored::environment(identity, built, files, fonts);
            self.environment = Some(environment);
            // Texts a file holds that a reading in this process has not measured yet.
            if let Some(bytes) = self.stored.take()
                && let Some(texts) = stored::read(&bytes, &environment)
            {
                for (key, text) in texts {
                    self.texts.entries.entry(key).or_insert(text);
                }
            }
        }
    }

    /// Takes the measurements `bytes` holds, a file [`Self::stored_bytes`] wrote, into the
    /// cache, for the next reading to use where it measures under the digest they were
    /// measured under: by the program `identity` names, with the same faces and the same
    /// presentation. A file of another layout, measured otherwise, cut short or changed is
    /// left unread, and every text is measured. From now on each reading keeps its digest
    /// for [`Self::stored_bytes`].
    pub fn read_stored(&mut self, identity: &str, bytes: Vec<u8>) {
        self.identity = Some(identity.to_string());
        self.stored = Some(bytes);
    }

    /// The file holding the texts the last reading of every slide asked for, measured under
    /// its digest, for [`Self::read_stored`] in a later run; `None` before a reading with an
    /// identity, and where the file would exceed [`crate::MEASURES_MAX_BYTES`].
    pub fn stored_bytes(&self) -> Option<Vec<u8>> {
        let environment = self.environment.as_ref()?;
        // In key order, so the same texts write the same file.
        let mut texts: Vec<_> = self.texts.entries.iter().collect();
        texts.sort_unstable_by_key(|(key, _)| *key);
        stored::write(texts.into_iter(), environment)
    }

    /// The texts measured for a slide equal to `slide`.
    pub(super) fn get(&self, slide: &Slide) -> Option<&SlideTexts> {
        self.slides.get(&slide.key).filter(|t| t.slide == *slide)
    }

    /// Keeps the texts just measured for `slide`.
    pub(super) fn insert(
        &mut self,
        slide: &Slide,
        texts: BTreeMap<Vec<usize>, Text>,
        rows: Vec<FontSubstitution>,
        installed: InstalledRecord,
    ) {
        self.measured += 1;
        self.slides.insert(
            slide.key.clone(),
            SlideTexts {
                slide: slide.clone(),
                texts,
                rows,
                installed,
                checked: None,
            },
        );
    }

    /// Keeps the checks just made of the slide with this key.
    pub(super) fn keep_checked(&mut self, key: &str, checked: Checked) {
        self.checked += 1;
        if let Some(slide) = self.slides.get_mut(key) {
            slide.checked = Some(checked);
        }
    }

    /// Counts texts measured by a substituted family's row.
    pub(super) fn count_rows(&mut self, texts: u64) {
        self.row_measured += texts;
    }

    /// Forgets what was measured.
    pub fn clear(&mut self) {
        self.deck = None;
        self.slides.clear();
        self.texts.clear();
    }

    /// How many slides were measured rather than taken from the cache.
    pub fn measured(&self) -> u64 {
        self.measured
    }

    /// Takes back the texts held apart for a reading ([`TextCache::begin`]) and lets go of
    /// the ones it did not ask for and no slide kept holds: an edit read slide by slide
    /// keeps only the texts of the deck as it stands.
    pub(super) fn keep_texts(&mut self, mut texts: TextCache, partial: bool) {
        texts.sweep(
            self.slides
                .values()
                .flat_map(|s| s.texts.values().map(|t| &t.key)),
            partial,
        );
        self.texts = texts;
    }

    /// How many texts' measurements the cache holds.
    pub fn texts_held(&self) -> usize {
        self.texts.entries.len()
    }

    /// How many texts were measured rather than taken from the cache.
    pub fn texts_measured(&self) -> u64 {
        self.texts.measured
    }

    /// How many library calls the readings indexed or let go: an edit of one slide indexes
    /// that slide's calls, whatever the deck's size.
    pub fn calls_indexed(&self) -> u64 {
        self.calls.indexed()
    }

    /// How many slides had their accessibility and composition checks made rather than
    /// taken from the cache.
    pub fn checked(&self) -> u64 {
        self.checked
    }

    /// How many times a text was measured by a substituted family's row in the extracted
    /// table rather than taken from the cache.
    pub fn row_measured(&self) -> u64 {
        self.row_measured
    }
}
