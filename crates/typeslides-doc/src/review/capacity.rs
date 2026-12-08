//! The placeholders of the deck's masters and slide layouts as an author writes into them
//! (`docs/design/agent-authoring.md`, deck context): each one's default text size, its
//! autofit, and its capacity, the lines and the characters a line of a reference text in
//! the deck's scripts takes at that size in its box.

use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_font::AppFonts;
use typecore_model::schema::a;
use typecore_text::EquationFace;
use typecore_text::applied::script_fonts;
use typecore_text::body::MeasureContext;
use typecore_text::text_block::PlacedLine;
use typeslides_model::deck::{Deck, Slide};
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;
use typeslides_registry::layout::PartRef;
use typeslides_text::applied::deck_kinsoku;

use super::geometry::xfrm_rect;
use super::inventory::Measure;
use crate::DeckModel;
use crate::layout::text_leaf::{leaf_of, measure_lines};
use crate::layout::{EMU_PER_PX, equation_face_source, measurer};
use typecore_doc::DocumentFaces;
use typecore_doc::Files;
use typecore_doc::FontsSeen;

/// The reference text of each script capacity is measured in: a pangram, repeated.
pub const REFERENCE_TEXTS: [(&str, &str); 2] = [
    ("latin", "The quick brown fox jumps over the lazy dog. "),
    ("hangul", "다람쥐 헌 쳇바퀴에 타고파. "),
];

/// How a placeholder's text fits its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Autofit {
    /// `a:noAutofit`, or no autofit stated anywhere in its chain.
    None,
    /// `a:normAutofit`: the text shrinks to its box.
    Shrink,
    /// `a:spAutoFit`: the box grows to its text.
    Resize,
}

/// What one script's reference text takes in a placeholder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capacity {
    /// `latin` or `hangul`.
    pub script: &'static str,
    /// The lines that end within the box.
    pub lines: usize,
    /// The characters of the first line, spaces included.
    pub chars_per_line: usize,
}

/// A placeholder of a master or a slide layout, measured.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceholderMeasure {
    pub part: PartRef,
    /// Its index among the children of the part's `p:spTree`.
    pub index: usize,
    /// The size its first-level body text takes, in points.
    pub default_size: f64,
    pub autofit: Autofit,
    /// One per script of the deck: Latin always, Hangul where a slide holds Hangul.
    pub capacity: Vec<Capacity>,
}

/// Whether any slide of the deck holds a Hangul syllable or jamo.
fn holds_hangul(built: &Built) -> bool {
    DeckModel::of(built)
        .deck
        .slides
        .iter()
        .any(|s| SlideWriting::of(s).hangul)
}

/// How many times the slides of `deck` name each scheme colour.
pub fn scheme_uses(deck: &Deck) -> BTreeMap<String, usize> {
    let mut uses = BTreeMap::new();
    for slide in &deck.slides {
        for (color, count) in SlideWriting::of(slide).schemes {
            *uses.entry(color).or_insert(0) += count;
        }
    }
    uses
}

/// What a slide writes that the deck context reads of it: whether it holds a Hangul syllable
/// or jamo anywhere, and how many times it names each scheme colour.
#[derive(Debug, Clone, Default)]
struct SlideWriting {
    hangul: bool,
    schemes: BTreeMap<String, usize>,
}

impl SlideWriting {
    fn of(slide: &Slide) -> Self {
        let xml = typecore_ooxml::write_fragment(&slide.slide, "p:sld");
        let hangul = xml.chars().any(|c| {
            matches!(c, '\u{AC00}'..='\u{D7A3}' | '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}')
        });
        let mut schemes = BTreeMap::new();
        for piece in xml.split("<a:schemeClr val=\"").skip(1) {
            if let Some(end) = piece.find('"') {
                *schemes.entry(piece[..end].to_string()).or_insert(0) += 1;
            }
        }
        SlideWriting { hangul, schemes }
    }
}

/// `shape` holding one paragraph of `text` at its first level and no run properties.
fn with_text(shape: &p::Shape, text: String) -> p::Shape {
    let mut shape = shape.clone();
    let mut body = shape.tx_body.as_deref().cloned().unwrap_or_default();
    body.p = vec![a::TextParagraph {
        choice: vec![a::TextParagraphChoiceChoice::R(Box::new(
            a::RegularTextRun {
                t: Some(text),
                ..a::RegularTextRun::default()
            },
        ))],
        ..a::TextParagraph::default()
    }];
    shape.tx_body = Some(Box::new(body));
    shape
}

/// The lines that end within `inner` px, counted from the first line's top, to a pixel.
fn holds(placed: &[PlacedLine], inner: f64) -> usize {
    let first = placed.first().map_or(0.0, |l| l.top);
    placed
        .iter()
        .filter(|l| l.top - first + l.line.height <= inner + 1.0)
        .count()
}

/// The placeholder measures of the deck measured last, kept while what they read is the
/// same: the masters with their layouts and themes, the presentation (its slide size and
/// line-break rules), whether a slide holds Hangul (which adds the Hangul reference text)
/// and the app font set. The files beside the modules (fonts under `fonts/`) are not
/// compared: a caller [`clear`](MeasureCache::clear)s the cache when one changes.
///
/// Measuring the reference texts is the costliest step of the deck context and none of its
/// inputs change with an edit to a slide.
#[derive(Default)]
pub struct MeasureCache {
    kept: Option<Kept>,
    measured: u64,
    /// What each slide of the deck read last writes, in slide order, with the slide itself: a
    /// slide the build shares with the one before is not written again.
    written: Vec<(Arc<Slide>, SlideWriting)>,
    /// How many times those slides name each scheme colour, all of them together.
    schemes: BTreeMap<String, usize>,
    /// Slides written to read what they write, so far.
    slides_read: u64,
}

struct Kept {
    masters: Vec<typeslides_model::deck::Master>,
    presentation: p::Presentation,
    hangul: bool,
    fonts: FontsSeen,
    measures: Vec<PlaceholderMeasure>,
}

impl MeasureCache {
    /// [`placeholder_measures_with`] of `built`, from the cache where its inputs are the ones
    /// measured last.
    pub fn measures(
        &mut self,
        built: &Built,
        files: &Files,
        fonts: Option<&Arc<AppFonts>>,
        folder: &mut DocumentFaces,
    ) -> Vec<PlaceholderMeasure> {
        let hangul = self.holds_hangul(built);
        let deck_model = DeckModel::of(built);
        if let Some(k) = &self.kept
            && k.hangul == hangul
            && k.fonts.is(fonts)
            && k.presentation == deck_model.deck.presentation
            && k.masters == deck_model.deck.masters
        {
            return k.measures.clone();
        }
        self.measured += 1;
        let measured_with = FontsSeen::of(fonts);
        let measures = measures_in_scripts(built, files, fonts, folder, hangul);
        self.kept = Some(Kept {
            masters: deck_model.deck.masters.clone(),
            presentation: deck_model.deck.presentation.clone(),
            hangul,
            fonts: measured_with,
            measures: measures.clone(),
        });
        measures
    }

    /// Whether any slide of `built` holds Hangul, each slide the build shares with the deck
    /// read last taken as it was then; what the slides write is kept for
    /// [`scheme_uses`](Self::scheme_uses).
    fn holds_hangul(&mut self, built: &Built) -> bool {
        let slides = &DeckModel::of(built).deck.slides;
        let mut before = std::mem::take(&mut self.written).into_iter();
        let mut now = Vec::with_capacity(slides.len());
        for slide in slides {
            let writing = match before.next() {
                Some((kept, writing)) if Arc::ptr_eq(&kept, slide) => writing,
                gone => {
                    if let Some((_, writing)) = gone {
                        self.forget(&writing);
                    }
                    self.slides_read += 1;
                    let writing = SlideWriting::of(slide);
                    for (color, count) in &writing.schemes {
                        *self.schemes.entry(color.clone()).or_insert(0) += count;
                    }
                    writing
                }
            };
            now.push((Arc::clone(slide), writing));
        }
        for (_, writing) in before {
            self.forget(&writing);
        }
        self.written = now;
        self.written.iter().any(|(_, w)| w.hangul)
    }

    /// Takes what `writing` named out of the colours' counts.
    fn forget(&mut self, writing: &SlideWriting) {
        for (color, count) in &writing.schemes {
            if let Some(total) = self.schemes.get_mut(color) {
                *total -= count;
                if *total == 0 {
                    self.schemes.remove(color);
                }
            }
        }
    }

    /// How many times the slides of the deck measured last name each scheme colour
    /// ([`scheme_uses`]).
    pub fn scheme_uses(&self) -> &BTreeMap<String, usize> {
        &self.schemes
    }

    /// Forgets what was measured.
    pub fn clear(&mut self) {
        self.kept = None;
        self.written.clear();
        self.schemes.clear();
    }

    /// Slides written to read what they write, so far: those the build did not share with the
    /// deck read before.
    pub fn slides_read(&self) -> u64 {
        self.slides_read
    }

    /// How many times the placeholders were measured rather than taken from the cache.
    pub fn measured(&self) -> u64 {
        self.measured
    }
}

/// Every placeholder shape of the deck's masters and slide layouts, measured in `fonts`.
pub fn placeholder_measures(
    built: &Built,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
) -> Vec<PlaceholderMeasure> {
    placeholder_measures_with(built, files, fonts, &mut DocumentFaces::default())
}

/// [`placeholder_measures`] taking the deck's own faces (the fonts under `fonts/` and the
/// embedded ones) from `folder` where their content is unchanged: a caller that built `built`
/// through a [`Memo`](crate::Memo) hands it the faces that build parsed
/// ([`Memo::deck_faces`](crate::Memo::deck_faces)).
pub fn placeholder_measures_with(
    built: &Built,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
    folder: &mut DocumentFaces,
) -> Vec<PlaceholderMeasure> {
    measures_in_scripts(built, files, fonts, folder, holds_hangul(built))
}

/// [`placeholder_measures_with`] in the Latin reference text, and the Hangul one where
/// `hangul`.
fn measures_in_scripts(
    built: &Built,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
    folder: &mut DocumentFaces,
    hangul: bool,
) -> Vec<PlaceholderMeasure> {
    let deck_model = DeckModel::of(built);
    let deck = &deck_model.deck;
    let measure = Measure::new(built, files, fonts, folder);
    let equations = EquationFace::new(|| equation_face_source(&measure.faces));
    let kinsoku = deck_kinsoku(&deck.presentation);
    let scripts: Vec<(&'static str, &str)> = REFERENCE_TEXTS
        .into_iter()
        .filter(|(script, _)| *script == "latin" || hangul)
        .collect();
    let mut parts: Vec<(PartRef, Scope<'_>, Option<&p::GroupShape>)> = Vec::new();
    for (mi, m) in deck.masters.iter().enumerate() {
        if let Ok(scope) = Scope::master(deck, mi) {
            let tree = m.master.c_sld.as_deref().and_then(|c| c.sp_tree.as_deref());
            parts.push((PartRef::Master(mi), scope, tree));
        }
        for (li, l) in m.layouts.iter().enumerate() {
            if let Ok(scope) = Scope::layout(deck, mi, li) {
                let tree = l.layout.c_sld.as_deref().and_then(|c| c.sp_tree.as_deref());
                parts.push((
                    PartRef::Layout {
                        master: mi,
                        layout: li,
                    },
                    scope,
                    tree,
                ));
            }
        }
    }
    let mut out = Vec::new();
    for (part, scope, tree) in &parts {
        let Some(tree) = tree else { continue };
        let script = script_fonts(&scope.theme());
        let mut ctx = MeasureContext::new(
            measurer(&measure.faces, &equations, &script),
            kinsoku.clone(),
        );
        for (index, entry) in tree.choice.iter().enumerate() {
            let p::GroupShapeChoiceChoice::Sp(sp) = entry else {
                continue;
            };
            let node = Placed::Shape(sp);
            if node.placeholder().is_none() {
                continue;
            }
            let Some((_, _, w, h)) = scope.transform(node).and_then(|x| xfrm_rect(x.value)) else {
                continue;
            };
            let (w, h) = (w as f64, h as f64);
            let Ok(Some(probe)) = leaf_of(scope, &with_text(sp, "x".to_string())) else {
                continue;
            };
            let first_run = probe
                .frame
                .request
                .paragraphs
                .first()
                .and_then(|p| p.runs.first())
                .and_then(|r| r.properties.font_size);
            let default_size = first_run.map_or(probe.frame.request.default_font_size.0, |s| s.0);
            let autofit = if probe.shrink {
                Autofit::Shrink
            } else if probe.fit_shape {
                Autofit::Resize
            } else {
                Autofit::None
            };
            let mut capacity = Vec::new();
            for (name, unit) in &scripts {
                let mut repeat = 64;
                let (lines, first) = loop {
                    let Ok(Some(leaf)) = leaf_of(scope, &with_text(sp, unit.repeat(repeat))) else {
                        break (0, 0);
                    };
                    let request = leaf.drawn(Some(w), Some(h), &mut ctx);
                    let inner = h / EMU_PER_PX - request.insets.top - request.insets.bottom;
                    let (_, placed) = measure_lines(&mut ctx, &request, Some(w), Some(h));
                    let held = holds(&placed, inner);
                    let first = placed.first().map_or(0, |l| l.line.end - l.line.start);
                    // A box the text does not yet fill is measured again with more of it.
                    if held < placed.len() || repeat >= 1024 {
                        break (held, first);
                    }
                    repeat *= 4;
                };
                capacity.push(Capacity {
                    script: name,
                    lines,
                    chars_per_line: first,
                });
            }
            out.push(PlaceholderMeasure {
                part: *part,
                index,
                default_size,
                autofit,
                capacity,
            });
        }
    }
    out
}
