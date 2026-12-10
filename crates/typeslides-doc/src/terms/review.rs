//! The glossary held against a built deck: `term-variant` where an avoided spelling stands
//! and `term-spelling-split` where one spelling is written two ways.
//!
//! [`TermReview`] keeps what it read of each slide, so a later review of the same deck reads
//! again only the slides that changed. A slide's texts, the avoided spellings found in them
//! and the spellings they write are kept with the slide they were read from; the spellings
//! of the whole deck are kept by their normalized key, so a slide that changes moves only
//! the keys it wrote. A change of the glossary scans the stored texts for the terms that
//! changed and revises the slides that read one of them, and no slide's text is read again.
//! A slide's `term-variant` findings are kept placed, shared with the review's answer, and
//! placed again only when its hits or its sites change.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::terms::{term_needs_dictionary, term_pattern};
use typecore_registry::glossary::{GlossaryFile, Term};
use typecore_registry::steps::{block_on, yield_now};
use typecore_registry::{Code, Diagnostic, Site};
use typecore_text::terms::{
    DictionaryState, TermMatch, TermPattern, dictionary_state, differs_beyond_case, find_term_in,
    spelling_key, spellings,
};
use typeslides_model::deck::Slide;

use super::texts::{Span, spans_of};
use crate::DeckModel;
use crate::review::{PlacedBy, element_site, slide_site};

/// An avoided spelling found in a slide's text.
#[derive(Debug, Clone)]
struct Hit {
    term: Arc<Term>,
    /// The `avoid` spelling it is a hit of, as the glossary writes it.
    spelling: String,
    span: usize,
    range: Range<usize>,
}

/// What a new glossary does to a term of the one before.
enum Change {
    Add(Arc<Term>),
    Remove(Arc<Term>),
    /// The same term with other avoided spellings.
    Spellings {
        old: Arc<Term>,
        new: Arc<Term>,
        dropped: Vec<String>,
        added: Vec<String>,
    },
}

/// Takes the first term of `previous` that `is` holds for.
fn take_where(previous: &mut [Option<Arc<Term>>], is: impl Fn(&Term) -> bool) -> Option<Arc<Term>> {
    previous
        .iter_mut()
        .find(|old| old.as_deref().is_some_and(&is))
        .and_then(Option::take)
}

/// How many spellings have their splits worked out, or how many splits are placed, between
/// two yields of a review run in steps: each is a lookup among one spelling's places.
const A_STEP: usize = 64;

/// A spelling a slide's text writes: the span, the bytes in it, and the normalized key.
type Written = (usize, Range<usize>, String);

/// Everything read of one slide.
struct Record {
    slide: Arc<Slide>,
    /// The slide's place in the deck.
    index: usize,
    spans: Vec<Span>,
    hits: Vec<Hit>,
    written: Vec<Written>,
    /// The `term-variant` findings of `hits` as the last review placed them, with the sites
    /// placing them read; none until a review places them, and none again when the hits
    /// change.
    made: Option<(PlacedBy, Vec<Arc<Diagnostic>>)>,
}

/// Where a spelling was written in the deck.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Occurrence {
    slide: String,
    span: usize,
    start: usize,
    end: usize,
}

/// A spelling that the rest of the deck writes another way.
#[derive(Debug, Clone)]
struct Split {
    at: Occurrence,
    surface: String,
    times: usize,
    majority: String,
    majority_times: usize,
}

/// The review of a deck against its glossary, and what it keeps for the next one.
#[derive(Default)]
pub struct TermReview {
    terms: Vec<Arc<Term>>,
    /// The normalized keys of every spelling the glossary states.
    covered: BTreeSet<String>,
    slides: BTreeMap<String, Record>,
    /// Each normalized key with the surfaces written for it and where each was written.
    written: BTreeMap<String, BTreeMap<String, BTreeSet<Occurrence>>>,
    /// The splits found for each key; a key not in the map has none.
    splits: BTreeMap<String, Vec<Split>>,
    /// The keys whose splits are not worked out for the written spellings.
    dirty: BTreeSet<String>,
    /// Whether the word dictionary was there at the last review; what was read is read again
    /// when it arrives.
    ready: Option<bool>,
    /// Whether the glossary has a term the missing dictionary keeps from being matched.
    pending: bool,
    read: u64,
    reviewed: u64,
    /// Findings placed rather than handed on as the last review placed them.
    placed: u64,
}

impl TermReview {
    /// The diagnostics of `built` against `glossary`: `term-variant` for each avoided spelling
    /// found, then `term-spelling-split` for each spelling the deck writes less often than
    /// another way. A deck without a glossary has the second only.
    ///
    /// A term in Han or kana needs the word dictionary; where the process has none the term's
    /// findings are not given (they would differ from a build that has it) and
    /// [`pending`](Self::pending) says so. The dictionary arriving makes the next review read
    /// the deck again.
    pub fn review(&mut self, built: &Built, glossary: Option<&GlossaryFile>) -> Vec<Diagnostic> {
        self.review_shared(built, glossary)
            .iter()
            .map(|d| Diagnostic::clone(d))
            .collect()
    }

    /// [`review`](Self::review), each diagnostic shared with what the review keeps: a slide
    /// whose hits and sites are the ones the last review placed hands on the findings it made
    /// then.
    pub fn review_shared(
        &mut self,
        built: &Built,
        glossary: Option<&GlossaryFile>,
    ) -> Vec<Arc<Diagnostic>> {
        block_on(self.review_stepping(built, glossary))
    }

    /// [`review_shared`](Self::review_shared) run in steps: yields after each slide read,
    /// after each run of spellings whose splits are worked out again and after each slide
    /// whose findings are placed. A glossary that changed is taken in the first step.
    ///
    /// A caller may let the review go at any yield: the slides read until then are kept, and
    /// the spellings not worked out yet wait for the next review.
    pub async fn review_stepping(
        &mut self,
        built: &Built,
        glossary: Option<&GlossaryFile>,
    ) -> Vec<Arc<Diagnostic>> {
        self.review_with_stepping(
            built,
            glossary,
            dictionary_state() != DictionaryState::Missing,
        )
        .await
    }

    /// [`review`](Self::review) where the word dictionary is `ready` (there or not), for a
    /// caller that knows better than the process state, such as a test of the pending path.
    pub fn review_with(
        &mut self,
        built: &Built,
        glossary: Option<&GlossaryFile>,
        ready: bool,
    ) -> Vec<Arc<Diagnostic>> {
        block_on(self.review_with_stepping(built, glossary, ready))
    }

    async fn review_with_stepping(
        &mut self,
        built: &Built,
        glossary: Option<&GlossaryFile>,
        ready: bool,
    ) -> Vec<Arc<Diagnostic>> {
        if self.ready.is_some_and(|before| before != ready) {
            let (read, reviewed, placed) = (self.read, self.reviewed, self.placed);
            *self = TermReview::default();
            (self.read, self.reviewed, self.placed) = (read, reviewed, placed);
        }
        self.ready = Some(ready);
        self.pending =
            !ready && glossary.is_some_and(|g| g.terms.iter().any(term_needs_dictionary));
        self.set_glossary(glossary);
        self.sync_slides(built).await;
        // Each spelling leaves the set as its splits are kept, so the ones left when a review
        // is let go are worked out by the next.
        let mut done = 0;
        while let Some(key) = self.dirty.pop_first() {
            let splits = self.splits_of(&key);
            if splits.is_empty() {
                self.splits.remove(&key);
            } else {
                self.splits.insert(key, splits);
            }
            done += 1;
            if done % A_STEP == 0 {
                yield_now().await;
            }
        }
        self.diagnostics(built).await
    }

    /// Whether a term of the last glossary waits for the word dictionary: its findings are not
    /// in the diagnostics yet.
    pub fn pending(&self) -> bool {
        self.pending
    }

    /// How many slides' texts were read (taken from the model, divided into paragraphs and
    /// into spellings) rather than taken from the last review.
    pub fn slides_read(&self) -> u64 {
        self.read
    }

    /// How many times a slide's avoided spellings were found again: for a slide read, and for
    /// a slide that has a term the glossary changed.
    pub fn slides_reviewed(&self) -> u64 {
        self.reviewed
    }

    /// How many findings were placed rather than handed on as the last review placed them:
    /// the avoided spellings of the slides whose hits or sites changed, and every split.
    pub fn findings_placed(&self) -> u64 {
        self.placed
    }

    /// Forgets what was read.
    pub fn clear(&mut self) {
        *self = TermReview::default();
    }

    /// Takes the glossary `glossary`, revising the slides that read a term it changes. A term
    /// kept as it was is kept with its hits; a term that gained or lost avoided spellings
    /// (the same term otherwise) is searched for the gained ones and loses the hits of the
    /// others; any other change makes the old term removed and the new one added.
    fn set_glossary(&mut self, glossary: Option<&GlossaryFile>) {
        let mut previous: Vec<Option<Arc<Term>>> = std::mem::take(&mut self.terms)
            .into_iter()
            .map(Some)
            .collect();
        let mut changes: Vec<Change> = Vec::new();
        for term in glossary.map_or(&[][..], |g| g.terms.as_slice()) {
            if let Some(old) = take_where(&mut previous, |old| old == term) {
                self.terms.push(old);
                continue;
            }
            let new = Arc::new(term.clone());
            self.terms.push(new.clone());
            let edited = take_where(&mut previous, |old| {
                old.use_ == term.use_
                    && Term {
                        avoid: Vec::new(),
                        ..old.clone()
                    } == Term {
                        avoid: Vec::new(),
                        ..term.clone()
                    }
            });
            changes.push(match edited {
                Some(old) => Change::Spellings {
                    dropped: old
                        .avoid
                        .iter()
                        .filter(|a| !term.avoid.contains(a))
                        .cloned()
                        .collect(),
                    added: term
                        .avoid
                        .iter()
                        .filter(|a| !old.avoid.contains(a))
                        .cloned()
                        .collect(),
                    old,
                    new,
                },
                None => Change::Add(new),
            });
        }
        changes.extend(previous.into_iter().flatten().map(Change::Remove));
        if changes.is_empty() {
            return;
        }
        self.covered = self
            .terms
            .iter()
            .flat_map(|t| std::iter::once(&t.use_).chain(&t.avoid))
            .map(|s| spelling_key(s))
            .collect();
        for change in &changes {
            let spellings: Vec<&String> = match change {
                Change::Add(t) | Change::Remove(t) => {
                    std::iter::once(&t.use_).chain(&t.avoid).collect()
                }
                Change::Spellings { dropped, added, .. } => dropped.iter().chain(added).collect(),
            };
            self.dirty
                .extend(spellings.into_iter().map(|s| spelling_key(s)));
        }
        let mut reviewed = 0;
        // A term that needs the word dictionary is searched for once it is there.
        let ready = self.ready == Some(true);
        let searchable = |term: &Term| ready || !term_needs_dictionary(term);
        for record in self.slides.values_mut() {
            let mut touched = false;
            for change in &changes {
                match change {
                    Change::Remove(term) => {
                        let before = record.hits.len();
                        record.hits.retain(|h| !Arc::ptr_eq(&h.term, term));
                        touched |= record.hits.len() != before;
                    }
                    Change::Add(term) => {
                        let found = if searchable(term) {
                            hits_of(&record.spans, term, &term.avoid, ready)
                        } else {
                            Vec::new()
                        };
                        touched |= !found.is_empty();
                        record.hits.extend(found);
                    }
                    Change::Spellings {
                        old,
                        new,
                        dropped,
                        added,
                    } => {
                        let before = record.hits.len();
                        record.hits.retain(|h| {
                            !(Arc::ptr_eq(&h.term, old) && dropped.contains(&h.spelling))
                        });
                        touched |= record.hits.len() != before;
                        for hit in record.hits.iter_mut().filter(|h| Arc::ptr_eq(&h.term, old)) {
                            hit.term = new.clone();
                        }
                        let found = if searchable(new) {
                            hits_of(&record.spans, new, added, ready)
                        } else {
                            Vec::new()
                        };
                        touched |= !found.is_empty();
                        record.hits.extend(found);
                    }
                }
            }
            if touched {
                record.hits.sort_by_key(|h| (h.span, h.range.start));
                record.made = None;
                reviewed += 1;
            }
        }
        self.reviewed += reviewed;
    }

    /// Reads the slides of `built` that differ from the ones read, and forgets the others;
    /// yields after each slide read.
    async fn sync_slides(&mut self, built: &Built) {
        let deck_model = DeckModel::of(built);
        let deck = &deck_model.deck;
        let present: BTreeSet<&str> = deck.slides.iter().map(|s| s.key.as_str()).collect();
        let gone: Vec<String> = self
            .slides
            .keys()
            .filter(|k| !present.contains(k.as_str()))
            .cloned()
            .collect();
        for key in gone {
            if let Some(record) = self.slides.remove(&key) {
                self.forget(&key, &record.spans, &record.written);
            }
        }
        for (index, slide) in deck.slides.iter().enumerate() {
            // Compared by pointer first: a build keeps the slides an edit did not write.
            if let Some(record) = self.slides.get_mut(&slide.key)
                && (Arc::ptr_eq(&record.slide, slide) || record.slide == *slide)
            {
                if record.index != index {
                    record.index = index;
                    self.dirty
                        .extend(record.written.iter().map(|(_, _, key)| key.clone()));
                }
                continue;
            }
            if let Some(old) = self.slides.remove(&slide.key) {
                self.forget(&slide.key, &old.spans, &old.written);
            }
            let spans = spans_of(slide);
            let ready = self.ready == Some(true);
            let mut hits: Vec<Hit> = self
                .terms
                .iter()
                .filter(|term| ready || !term_needs_dictionary(term))
                .flat_map(|term| hits_of(&spans, term, &term.avoid, ready))
                .collect();
            hits.sort_by_key(|h| (h.span, h.range.start));
            let written = written_in(&spans);
            for (span, range, key) in &written {
                let surface = spans[*span].text[range.clone()].to_string();
                self.written
                    .entry(key.clone())
                    .or_default()
                    .entry(surface)
                    .or_default()
                    .insert(Occurrence {
                        slide: slide.key.clone(),
                        span: *span,
                        start: range.start,
                        end: range.end,
                    });
                self.dirty.insert(key.clone());
            }
            self.read += 1;
            self.reviewed += 1;
            self.slides.insert(
                slide.key.clone(),
                Record {
                    slide: slide.clone(),
                    index,
                    spans,
                    hits,
                    written,
                    made: None,
                },
            );
            yield_now().await;
        }
    }

    /// Takes the spellings a slide wrote out of the deck's.
    fn forget(&mut self, slide: &str, spans: &[Span], written: &[Written]) {
        for (span, range, key) in written {
            let surface = &spans[*span].text[range.clone()];
            if let Some(surfaces) = self.written.get_mut(key) {
                if let Some(places) = surfaces.get_mut(surface) {
                    // The places are ordered by slide first, so the slide's own are one range.
                    let from = Occurrence {
                        slide: slide.to_string(),
                        span: 0,
                        start: 0,
                        end: 0,
                    };
                    let own: Vec<Occurrence> = places
                        .range(from..)
                        .take_while(|o| o.slide == slide)
                        .cloned()
                        .collect();
                    for o in &own {
                        places.remove(o);
                    }
                    if places.is_empty() {
                        surfaces.remove(surface);
                    }
                }
                if surfaces.is_empty() {
                    self.written.remove(key);
                }
            }
            self.dirty.insert(key.clone());
        }
    }

    /// The splits of the spellings written for `key`: the surfaces the deck writes less often
    /// than the one it writes most, which no glossary term states. Two surfaces written as
    /// often have no majority, so none is reported.
    fn splits_of(&self, key: &str) -> Vec<Split> {
        if self.covered.contains(key) {
            return Vec::new();
        }
        let Some(surfaces) = self.written.get(key) else {
            return Vec::new();
        };
        if surfaces.len() < 2 {
            return Vec::new();
        }
        // Spellings that differ in case only are one family when they are in plain case.
        let lower = |s: &str| -> String { s.chars().flat_map(char::to_lowercase).collect() };
        let mut families: BTreeMap<String, usize> = BTreeMap::new();
        for (surface, places) in surfaces {
            *families.entry(lower(surface)).or_default() += places.len();
        }
        let most = families.values().copied().max().unwrap_or(0);
        let leaders: Vec<&String> = families
            .iter()
            .filter(|(_, n)| **n == most)
            .map(|(f, _)| f)
            .collect();
        let [leader] = leaders.as_slice() else {
            return Vec::new();
        };
        // Within the leading family, the surface written most often, the first in order on a
        // tie.
        let Some((majority, majority_places)) = surfaces
            .iter()
            .filter(|(s, _)| lower(s) == **leader)
            .max_by(|a, b| a.1.len().cmp(&b.1.len()).then_with(|| b.0.cmp(a.0)))
        else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (surface, places) in surfaces {
            let minority = if lower(surface) == **leader {
                differs_beyond_case(surface, majority)
            } else {
                true
            };
            if !minority {
                continue;
            }
            let first = places.iter().min_by_key(|o| {
                let index = self.slides.get(&o.slide).map_or(usize::MAX, |r| r.index);
                (index, o.span, o.start)
            });
            if let Some(at) = first {
                out.push(Split {
                    at: at.clone(),
                    surface: surface.clone(),
                    times: places.len(),
                    majority: majority.clone(),
                    majority_times: majority_places.len(),
                });
            }
        }
        out
    }

    /// The findings of the slides read, in slide order, then the splits; yields after each
    /// slide whose findings are placed and after each run of splits.
    async fn diagnostics(&mut self, built: &Built) -> Vec<Arc<Diagnostic>> {
        // A finding is placed at its element's site, read among its own slide's sites only.
        let place = |index: usize, location: &Option<Vec<usize>>| -> Site {
            match location {
                Some(location) => element_site(built, index, location),
                None => slide_site(built, index),
            }
        };
        let mut out = Vec::new();
        let mut by_slide: Vec<&mut Record> = self.slides.values_mut().collect();
        by_slide.sort_by_key(|r| r.index);
        for record in by_slide {
            let index = record.index;
            if record
                .made
                .as_ref()
                .is_none_or(|(by, _)| !by.holds_at(built, index))
            {
                self.placed += record.hits.len() as u64;
                let made = record
                    .hits
                    .iter()
                    .map(|hit| {
                        let span = &record.spans[hit.span];
                        Arc::new(
                            Diagnostic::new(
                                Code::TermVariant,
                                format!(
                                    "{:?} is an avoided spelling; the glossary uses {:?}",
                                    &span.text[hit.range.clone()],
                                    hit.term.use_
                                ),
                            )
                            .actual(&span.text[hit.range.clone()])
                            .expected([hit.term.use_.clone()])
                            .at(place(index, &span.location)),
                        )
                    })
                    .collect();
                record.made = Some((PlacedBy::of(built, index), made));
                yield_now().await;
            }
            if let Some((_, made)) = &record.made {
                out.extend(made.iter().cloned());
            }
        }
        let mut splits: Vec<&Split> = self.splits.values().flatten().collect();
        splits.sort_by_key(|s| {
            let index = self.slides.get(&s.at.slide).map_or(usize::MAX, |r| r.index);
            (index, s.at.span, s.at.start)
        });
        for (done, split) in splits.into_iter().enumerate() {
            if done > 0 && done % A_STEP == 0 {
                yield_now().await;
            }
            let Some(record) = self.slides.get(&split.at.slide) else {
                continue;
            };
            let span = &record.spans[split.at.span];
            self.placed += 1;
            out.push(Arc::new(
                Diagnostic::new(
                    Code::TermSpellingSplit,
                    format!(
                        "{:?} is written {} times where {:?} is written {} times: the same \
                         spelling written two ways",
                        split.surface, split.times, split.majority, split.majority_times
                    ),
                )
                .actual(&span.text[split.at.start..split.at.end])
                .expected([split.majority.clone()])
                .at(place(record.index, &span.location)),
            ));
        }
        out
    }
}

/// The spellings `spellings` of `term`'s avoided ones in `spans`, outside the places the term's
/// own spelling stands (a spelling that is part of `use` is not an avoided one).
fn hits_of(spans: &[Span], term: &Arc<Term>, spellings: &[String], ready: bool) -> Vec<Hit> {
    let mut out = Vec::new();
    for (span_index, span) in spans.iter().enumerate() {
        // Where the term itself stands is a substring match: it reads no dictionary.
        let used = find_term_in(
            &span.text,
            &TermPattern {
                mode: TermMatch::Substring,
                ..term_pattern(term, &term.use_)
            },
            ready,
        )
        .unwrap_or_default();
        for spelling in spellings {
            // The callers search the terms that need the word dictionary only where it is
            // there.
            for range in
                find_term_in(&span.text, &term_pattern(term, spelling), ready).unwrap_or_default()
            {
                if used
                    .iter()
                    .any(|u| u.start <= range.start && range.end <= u.end)
                {
                    continue;
                }
                out.push(Hit {
                    term: term.clone(),
                    spelling: spelling.clone(),
                    span: span_index,
                    range,
                });
            }
        }
    }
    out
}

/// The spellings the texts of `spans` write, with their keys.
fn written_in(spans: &[Span]) -> Vec<Written> {
    spans
        .iter()
        .enumerate()
        .flat_map(|(i, span)| {
            spellings(&span.text)
                .into_iter()
                .map(move |s| (i, s.range, s.key))
        })
        .collect()
}
