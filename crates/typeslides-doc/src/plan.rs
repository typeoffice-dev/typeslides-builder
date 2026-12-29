//! The plan file, `<deck>/.typeslides/plan.json` (`docs/design/agent-authoring.md`, plan
//! file), read from among the deck's files and held against the built deck: `plan-invalid`
//! where it does not read under its schema, and `plan-slide-missing`,
//! `plan-slide-unplanned` and `plan-title-mismatch` where the deck and the plan part.
//!
//! The file travels among the deck's files as the deck config does ([`crate::read_folder`]
//! keeps it), so every query over the files sees the plan they were written against. It
//! never reaches the model: the build reads modules and assets by extension only.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use typecore_author::edit::JsonStep::{Item, Key};
use typecore_author::edit::{EditError, JsonText, Patch};
use typecore_model::schema::a;
use typecore_ooxml::Value;
use typeslides_model::deck::Deck;
use typeslides_model::schema::p;

use typecore_registry::{Code, Diagnostic, ElementRef, Site, Source};
use typeslides_registry::plan::{PlanFile, Rhythm, SlidePlan};

use typecore_doc::Built;
use typecore_doc::Files;
use typecore_registry::part::PartHash;

use crate::DeckModel;
use crate::DocumentFiles;

/// Where the plan file is among a deck's files.
pub const PLAN: &str = ".typeslides/plan.json";

/// The plan file of a deck and what holding it against the built deck found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlanCheck {
    /// The plan, when the deck has one that reads.
    pub plan: Option<PlanFile>,
    /// `plan-invalid` (an error) for a plan that does not read; the comparison's warnings
    /// otherwise.
    pub diagnostics: Vec<Diagnostic>,
}

/// A position in the plan file.
fn at(line: u32, column: u32) -> Source {
    Source {
        file: PLAN.to_string(),
        line,
        column,
        end_line: line,
        end_column: column,
    }
}

/// The plan file among `files`: `None` when the deck has none, and a `plan-invalid`
/// diagnostic at the place it stops reading when it does not read under
/// `catalog/plan.schema.json`.
pub fn read_plan(files: &dyn DocumentFiles) -> Result<Option<PlanFile>, Box<Diagnostic>> {
    let invalid = |message: String, line: u32, column: u32| {
        Box::new(
            Diagnostic::new(Code::PlanInvalid, format!("{PLAN}: {message}"))
                .at(Some(at(line, column))),
        )
    };
    if !files.contains(PLAN) {
        return Ok(None);
    }
    let bytes = files.read(PLAN).map_err(|e| invalid(e.to_string(), 1, 1))?;
    serde_json::from_slice(&bytes).map(Some).map_err(|e| {
        let line = u32::try_from(e.line()).unwrap_or(1).max(1);
        let column = u32::try_from(e.column()).unwrap_or(1).max(1);
        invalid(e.to_string(), line, column)
    })
}

/// The patches that name a slide by its new key in each row of the plan file, which reads `text`,
/// that names it by the key it had (`renamed`: the key it had, its new key). A plan that does not
/// read names no slide.
///
/// # Errors
///
/// A row that could not be written in the file's own form.
pub fn plan_rows_renamed(
    text: &str,
    renamed: &BTreeMap<String, String>,
) -> Result<Vec<Patch>, EditError> {
    let Ok(plan) = serde_json::from_str::<PlanFile>(text) else {
        return Ok(Vec::new());
    };
    let text = JsonText::of(PLAN, text)?;
    let rows = plan.slides.iter().enumerate();
    rows.filter_map(|(at, row)| Some((at, renamed.get(&row.key)?)))
        .map(|(at, key)| text.set(&[Key("slides"), Item(at), Key("key")], key))
        .collect()
}

/// A text body's text: its paragraphs' runs and fields, paragraphs joined by line feeds.
pub fn body_text(body: &a::TextBody) -> String {
    body.p
        .iter()
        .map(|para| {
            para.choice
                .iter()
                .filter_map(|c| match c {
                    a::TextParagraphChoiceChoice::R(r) => r.t.clone(),
                    a::TextParagraphChoiceChoice::Fld(f) => f.t.clone(),
                    a::TextParagraphChoiceChoice::Br(_) => Some("\n".to_string()),
                    _ => None,
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The shape of a slide's title placeholder (`title` or `ctrTitle`), the first one its shape
/// tree holds at its top, with its place there.
pub fn title_shape(slide: &p::Slide) -> Option<(usize, &p::Shape)> {
    let tree = slide.c_sld.as_deref()?.sp_tree.as_deref()?;
    tree.choice.iter().enumerate().find_map(|(at, c)| {
        let p::GroupShapeChoiceChoice::Sp(shape) = c else {
            return None;
        };
        let ph = shape.nv_sp_pr.as_deref()?.nv_pr.as_deref()?.ph.as_deref()?;
        let is_title = ph
            .type_
            .as_ref()
            .is_some_and(|t| matches!(t.format().as_str(), "title" | "ctrTitle"));
        is_title.then_some((at, &**shape))
    })
}

/// The text of a slide's title placeholder ([`title_shape`]).
pub fn slide_title(slide: &p::Slide) -> Option<String> {
    title_shape(slide)?.1.tx_body.as_deref().map(body_text)
}

/// The plan's entry of a slide as the deck has it: its key and its title, the rest unsaid.
pub fn planned_as(key: &str, slide: &p::Slide) -> SlidePlan {
    SlidePlan {
        key: key.to_string(),
        title: normalised(&slide_title(slide).unwrap_or_default()),
        core_message: String::new(),
        audience_move: None,
        relationships: None,
        rhythm: Rhythm::default(),
        intent: None,
        pattern: None,
    }
}

/// A title as the comparison reads it: every run of white space, line breaks included, one
/// space, none at either end.
fn normalised(title: &str) -> String {
    title.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Where the plan file states a slide's key: the line and column of the key's value.
fn key_position(text: &str, key: &str) -> Option<(u32, u32)> {
    let quoted = serde_json::to_string(key).ok()?;
    let mut from = 0;
    while let Some(found) = text[from..].find("\"key\"") {
        let after = from + found + "\"key\"".len();
        let rest = text[after..].trim_start();
        if let Some(value) = rest.strip_prefix(':') {
            let value = value.trim_start();
            if value.starts_with(&quoted) {
                let offset = text.len() - value.len();
                let before = &text[..offset];
                let line = before.matches('\n').count() + 1;
                let line_start = before.rfind('\n').map_or(0, |i| i + 1);
                let column = before[line_start..].chars().count() + 1;
                return Some((u32::try_from(line).ok()?, u32::try_from(column).ok()?));
            }
        }
        from = after;
    }
    None
}

/// Holds `plan` against `deck`: a planned key no slide has or whose slide stands out of the
/// plan's order (`plan-slide-missing`, at the plan's entry), a slide the plan does not list
/// (`plan-slide-unplanned`, at the slide),
/// and a slide whose title text differs from the planned title once white space is
/// normalised (`plan-title-mismatch`, at the slide). Warnings: a deck written slide by slide
/// lacks the slides not yet written.
pub fn compare_plan(
    plan: &PlanFile,
    text: &str,
    deck: &Deck,
    slide_sites: &[Arc<Site>],
) -> Vec<Diagnostic> {
    let first = first_planned(plan);
    let mut out: Vec<Diagnostic> = not_as_listed(plan, &first, text, deck, slide_sites)
        .into_iter()
        .map(|(_, finding)| finding)
        .collect();
    by_slide(
        plan,
        &first,
        deck,
        slide_sites,
        &mut |i| slide_title(&deck.slides[i].slide).unwrap_or_default(),
        &mut out,
    );
    out
}

/// The index of the first planned slide of each key, which a slide of that key is held to.
fn first_planned(plan: &PlanFile) -> BTreeMap<String, usize> {
    let mut first = BTreeMap::new();
    for (i, planned) in plan.slides.iter().enumerate() {
        first.entry(planned.key.clone()).or_insert(i);
    }
    first
}

/// The element of the slide at `place`, as the build wrote its site.
fn element_at(slide_sites: &[Arc<Site>], place: Option<usize>) -> Option<ElementRef> {
    slide_sites.get(place?)?.element.clone()
}

/// Which of `places` are left when as few as can be are taken out for the rest to rise.
fn rising(places: &[usize]) -> Vec<bool> {
    // For each length of a rising row, where the one with the lowest end ends.
    let mut ends: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = Vec::with_capacity(places.len());
    for (at, place) in places.iter().enumerate() {
        let length = ends.partition_point(|end| places[*end] < *place);
        before.push(length.checked_sub(1).map(|shorter| ends[shorter]));
        match ends.get_mut(length) {
            Some(end) => *end = at,
            None => ends.push(at),
        }
    }
    let mut left = vec![false; places.len()];
    let mut next = ends.last().copied();
    while let Some(at) = next {
        left[at] = true;
        next = before[at];
    }
    left
}

/// A planned slide the deck has out of the plan's order.
struct OutOfOrder<'p> {
    /// Its place in the deck.
    place: usize,
    /// The key of the nearest planned slide in order that it stands on the wrong side of.
    beside: &'p str,
    /// Whether the plan lists it after that slide.
    after: bool,
}

/// The fewest slides whose moves would give the deck the plan's order, by their rows of the plan;
/// `places` holds the place in the deck of each planned slide it has, by its row.
fn out_of_order<'p>(
    plan: &'p PlanFile,
    places: &[(usize, usize)],
) -> BTreeMap<usize, OutOfOrder<'p>> {
    let stood: Vec<usize> = places.iter().map(|(_, place)| *place).collect();
    let in_order = rising(&stood);
    let kept = |at: &usize| in_order[*at];
    let key = |at: usize| plan.slides[places[at].0].key.as_str();
    let mut out = BTreeMap::new();
    for (at, (row, place)) in places.iter().enumerate().filter(|(at, _)| !in_order[*at]) {
        // A slide on the right side of both its neighbours in order would be in order itself.
        let before = (0..at).rev().find(kept).filter(|k| stood[*k] > *place);
        let beside = before.or_else(|| (at + 1..places.len()).find(kept));
        if let Some(beside) = beside {
            let found = OutOfOrder {
                place: *place,
                beside: key(beside),
                after: before.is_some(),
            };
            out.insert(*row, found);
        }
    }
    out
}

/// `plan-slide-missing` for each planned key no slide of `deck` has, and for each planned slide
/// that stands out of the plan's order ([`out_of_order`]), both in the plan's order. The finding of
/// a key without a slide expects the deck's keys. The one of a slide out of order names the slide's
/// element beside its row of the plan, expects the key of the slide it stands on the wrong side
/// of, and is answered with the slide's place in the deck.
fn not_as_listed(
    plan: &PlanFile,
    first: &BTreeMap<String, usize>,
    text: &str,
    deck: &Deck,
    slide_sites: &[Arc<Site>],
) -> Vec<(Option<usize>, Diagnostic)> {
    let stands: BTreeMap<&str, usize> = deck
        .slides
        .iter()
        .enumerate()
        .map(|(place, slide)| (slide.key.as_str(), place))
        .collect();
    // A key planned twice is planned by its first row.
    let places: Vec<(usize, usize)> = plan
        .slides
        .iter()
        .enumerate()
        .filter(|(row, planned)| first.get(&planned.key) == Some(row))
        .filter_map(|(row, planned)| Some((row, *stands.get(planned.key.as_str())?)))
        .collect();
    let apart = out_of_order(plan, &places);
    let mut out = Vec::new();
    for (row, SlidePlan { key, title, .. }) in plan.slides.iter().enumerate() {
        let (place, message, expected) = match apart.get(&row) {
            Some(slide) => {
                let side = if slide.after { "after" } else { "before" };
                let message = format!(
                    "the plan lists slide {key:?} ({title:?}) {side} {:?}, and the deck does not",
                    slide.beside
                );
                (Some(slide.place), message, vec![slide.beside.to_owned()])
            }
            None if stands.contains_key(key.as_str()) => continue,
            None => {
                let message = format!(
                    "the plan lists slide {key:?} ({title:?}), which the deck does not have"
                );
                let keys = deck.slides.iter().map(|s| s.key.clone()).collect();
                (None, message, keys)
            }
        };
        let (line, column) = key_position(text, key).unwrap_or((1, 1));
        let slide = Site {
            element: element_at(slide_sites, place),
            ..Site::default()
        };
        let found = Diagnostic::new(Code::PlanSlideMissing, message)
            .actual(key.as_str())
            .expected(expected)
            .at(Some(at(line, column)))
            .at(slide);
        out.push((place, found));
    }
    out
}

/// `plan-slide-unplanned` and `plan-title-mismatch` of each slide of `deck` in slide order,
/// added to `out`; `title` gives the title of the slide at an index.
fn by_slide(
    plan: &PlanFile,
    first: &BTreeMap<String, usize>,
    deck: &Deck,
    slide_sites: &[Arc<Site>],
    title: &mut dyn FnMut(usize) -> String,
    out: &mut Vec<Diagnostic>,
) {
    for index in 0..deck.slides.len() {
        out.extend(slide_findings(plan, first, deck, slide_sites, index, title));
    }
}

/// `plan-slide-unplanned` and `plan-title-mismatch` of the slide at `index` of `deck`;
/// `title` gives the title of the slide at an index.
fn slide_findings(
    plan: &PlanFile,
    first: &BTreeMap<String, usize>,
    deck: &Deck,
    slide_sites: &[Arc<Site>],
    index: usize,
    title: &mut dyn FnMut(usize) -> String,
) -> Vec<Diagnostic> {
    let slide = &deck.slides[index];
    let site = slide_sites
        .get(index)
        .map(|s| Site::clone(s))
        .unwrap_or_default();
    let Some(planned) = first.get(&slide.key).map(|&i| &plan.slides[i]) else {
        return vec![
            Diagnostic::new(
                Code::PlanSlideUnplanned,
                format!("slide {:?} is not in the plan", slide.key),
            )
            .actual(slide.key.as_str())
            .at(site),
        ];
    };
    let title = title(index);
    if normalised(&title) == normalised(&planned.title) {
        return Vec::new();
    }
    vec![
        Diagnostic::new(
            Code::PlanTitleMismatch,
            format!(
                "slide {:?} is titled {:?} where the plan titles it {:?}",
                slide.key, title, planned.title
            ),
        )
        .actual(title)
        .expected([planned.title.clone()])
        .at(site),
    ]
}

/// The plan file among `files` held against `built`.
pub fn check_plan(files: &Files, built: &Built) -> PlanCheck {
    let deck_model = DeckModel::of(built);
    match read_plan(files) {
        Ok(None) => PlanCheck::default(),
        Ok(Some(plan)) => {
            let text = files
                .get(PLAN)
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .unwrap_or_default();
            let diagnostics = compare_plan(&plan, &text, &deck_model.deck, &built.sites.units);
            PlanCheck {
                plan: Some(plan),
                diagnostics,
            }
        }
        Err(d) => PlanCheck {
            plan: None,
            diagnostics: vec![*d],
        },
    }
}

/// The plan file as one reading of its bytes gave it.
struct KeptPlan {
    bytes: Vec<u8>,
    text: String,
    read: Result<PlanFile, Box<Diagnostic>>,
    first: BTreeMap<String, usize>,
}

/// The plan check kept between checks of one deck ([`check_plan`]'s diagnostics): the plan
/// file read once for its bytes, the `plan-slide-missing` findings kept for the deck's keys,
/// and each slide's title kept by its key and hash ([`Built::parts`]), so a check after
/// an edit reads the title of the slides the edit wrote again only.
///
/// A slide's findings are kept with its title and the site they were placed at, shared with
/// the check's answer, so a check after an edit makes the findings of the slides it wrote again
/// alone.
///
/// Bound: one copy of the plan file and its reading, the missing findings, one title per slide
/// of the last build with its findings; a slide the build no longer holds is forgotten.
#[derive(Default)]
pub struct PlanMemo {
    plan: Option<KeptPlan>,
    /// The deck's slide keys in order and the missing findings found for them.
    missing: Option<(Vec<String>, Vec<Missing>)>,
    titles: BTreeMap<String, KeptTitle>,
    titled: u64,
    /// Findings made rather than handed on from the last check.
    made: u64,
}

/// A finding of the plan against the whole deck, one of a slide out of order with the slide's
/// place.
type Missing = (Option<usize>, Arc<Diagnostic>);

/// One slide's title as a check read it, and its findings as the check made them.
struct KeptTitle {
    hash: PartHash,
    title: String,
    found: Option<SlideFound>,
}

/// One slide's plan findings with the site of the slide they were placed at.
struct SlideFound {
    site: Option<Arc<Site>>,
    findings: Vec<Arc<Diagnostic>>,
}

impl PlanMemo {
    /// [`check_plan`]'s diagnostics of `built`, the deck built from `files`.
    pub fn check(&mut self, files: &Files, built: &Built) -> Vec<Diagnostic> {
        self.check_shared(files, built)
            .iter()
            .map(|d| Diagnostic::clone(d))
            .collect()
    }

    /// [`check`](Self::check), each diagnostic shared with what the memo keeps: a slide whose
    /// hash and site are the ones the last check read hands on the findings it made then.
    pub fn check_shared(&mut self, files: &Files, built: &Built) -> Vec<Arc<Diagnostic>> {
        let Some(bytes) = files.get(PLAN) else {
            self.clear();
            return Vec::new();
        };
        if self.plan.as_ref().is_none_or(|kept| kept.bytes != *bytes) {
            let read = match read_plan(files) {
                Ok(Some(plan)) => Ok(plan),
                Err(d) => Err(d),
                Ok(None) => {
                    self.clear();
                    return Vec::new();
                }
            };
            let first = read.as_ref().map(first_planned).unwrap_or_default();
            self.plan = Some(KeptPlan {
                bytes: bytes.clone(),
                text: String::from_utf8_lossy(bytes).into_owned(),
                read,
                first,
            });
            self.missing = None;
            // A slide's findings read the plan's entry for it.
            for kept in self.titles.values_mut() {
                kept.found = None;
            }
        }
        let Some(kept) = &self.plan else {
            return Vec::new();
        };
        let plan = match &kept.read {
            Ok(plan) => plan,
            Err(d) => return vec![Arc::new(Diagnostic::clone(d))],
        };
        let deck_model = DeckModel::of(built);
        let deck = &deck_model.deck;
        let sites = &built.sites.units;
        let stands = self.missing.as_ref().is_some_and(|(keys, found)| {
            keys.len() == deck.slides.len()
                && keys.iter().zip(&deck.slides).all(|(k, s)| *k == s.key)
                && found
                    .iter()
                    .all(|(place, d)| place.is_none() || d.element == element_at(sites, *place))
        });
        if !stands {
            let keys = deck.slides.iter().map(|s| s.key.clone()).collect();
            let found = not_as_listed(plan, &kept.first, &kept.text, deck, sites);
            self.made += found.len() as u64;
            let shared = found.into_iter().map(|(place, d)| (place, Arc::new(d)));
            self.missing = Some((keys, shared.collect()));
        }
        let mut out: Vec<Arc<Diagnostic>> = self
            .missing
            .iter()
            .flat_map(|(_, found)| found.iter().map(|(_, d)| Arc::clone(d)))
            .collect();
        let present: BTreeSet<&str> = deck.slides.iter().map(|s| s.key.as_str()).collect();
        self.titles.retain(|key, _| present.contains(key.as_str()));
        for (index, slide) in deck.slides.iter().enumerate() {
            let hash = built.parts.hash_at(index);
            let site = sites.get(index);
            let kept_title = self.titles.get(&slide.key).filter(|k| Some(k.hash) == hash);
            let kept_found =
                kept_title
                    .and_then(|k| k.found.as_ref())
                    .filter(|f| match (&f.site, site) {
                        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                        (None, None) => true,
                        _ => false,
                    });
            if let Some(found) = kept_found {
                out.extend(found.findings.iter().cloned());
                continue;
            }
            let read_title = kept_title.map(|k| k.title.clone());
            let titled = &mut self.titled;
            let mut title_of = |i: usize| {
                read_title.clone().unwrap_or_else(|| {
                    *titled += 1;
                    slide_title(&deck.slides[i].slide).unwrap_or_default()
                })
            };
            let title = title_of(index);
            let found: Vec<Arc<Diagnostic>> =
                slide_findings(plan, &kept.first, deck, sites, index, &mut |_| {
                    title.clone()
                })
                .into_iter()
                .map(Arc::new)
                .collect();
            self.made += found.len() as u64;
            out.extend(found.iter().cloned());
            if let Some(hash) = hash {
                self.titles.insert(
                    slide.key.clone(),
                    KeptTitle {
                        hash,
                        title,
                        found: Some(SlideFound {
                            site: site.cloned(),
                            findings: found,
                        }),
                    },
                );
            }
        }
        out
    }

    /// How many findings were made rather than handed on from the last check.
    pub fn findings_made(&self) -> u64 {
        self.made
    }

    /// How many slides' titles were read rather than taken from the last check.
    pub fn titled(&self) -> u64 {
        self.titled
    }

    /// The slides whose title is kept.
    pub fn held(&self) -> usize {
        self.titles.len()
    }

    /// Forgets what was read: the next check reads the plan and every title.
    pub fn clear(&mut self) {
        let (titled, made) = (self.titled, self.made);
        *self = PlanMemo::default();
        (self.titled, self.made) = (titled, made);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_that_does_not_read_is_an_error_at_where_it_stops() {
        let files = Files::from([(
            PLAN.to_string(),
            b"{\n  \"audience\": \"board\",\n  \"tone\": 1\n}".to_vec(),
        )]);
        let d = read_plan(&files).expect_err("an unknown field does not read");
        assert_eq!(d.code, Code::PlanInvalid);
        assert!(d.is_error());
        assert_eq!(
            d.source.as_ref().map(|s| (s.file.as_str(), s.line)),
            Some((PLAN, 3))
        );
        assert_eq!(read_plan(&Files::new()), Ok(None));
    }

    #[test]
    fn a_key_is_found_at_its_value() {
        let text = "{\n  \"slides\": [\n    { \"key\": \"cover\" },\n    {\"key\":\"end\"}\n  ]\n}";
        assert_eq!(key_position(text, "cover"), Some((3, 14)));
        assert_eq!(key_position(text, "end"), Some((4, 12)));
        assert_eq!(key_position(text, "none"), None);
    }

    #[test]
    fn as_few_places_as_can_be_are_out_of_order() {
        let apart = |places: &[usize]| -> Vec<usize> {
            let left = rising(places);
            (0..places.len()).filter(|at| !left[*at]).collect()
        };
        assert!(apart(&[]).is_empty());
        assert!(apart(&[0, 2, 5]).is_empty());
        // One slide moved is the one out of order, whichever way it went.
        assert_eq!(apart(&[0, 3, 1, 2]), [1]);
        assert_eq!(apart(&[1, 2, 3, 0]), [3]);
        // Two blocks that changed places: the shorter one.
        assert_eq!(apart(&[3, 4, 0, 1, 2]), [0, 1]);
        // The other way round, all but one are.
        assert_eq!(apart(&[2, 1, 0]).len(), 2);
    }

    #[test]
    fn titles_compare_with_white_space_normalised() {
        assert_eq!(normalised("  Next\nquarter  plan "), "Next quarter plan");
    }
}
