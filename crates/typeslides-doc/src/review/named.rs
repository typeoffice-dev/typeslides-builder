//! The lines a substituted family's row in the extracted table gives a deck's texts: each
//! text of a slide whose measuring asked for the family is measured by the row and by the
//! faces that draw it, both unkerned, and keeps the two line counts where the breaks differ
//! (`font-substituted` reads them).

use std::collections::{BTreeMap, HashMap};

use typecore_doc::Built;
use typecore_font::{FontSubstitution, Kinsoku, ScriptFontContext};
use typecore_text::applied::script_fonts;
use typecore_text::body::MeasureContext;
use typecore_text::{EquationFace, PlacedLine};
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;
use typeslides_text::applied::deck_kinsoku;

use super::cache::{TextCache, TextKey};
use super::inventory::Slide;
use super::parallel::{in_order, workers_for};
use crate::DeckModel;
use crate::layout::text_leaf::{TextLeaf, leaf_of, measure_lines};
use crate::layout::{Faces, equation_face_source, named_measurer};

/// Fills the named lines of `slides`, each with the answers its measuring asked for in
/// `asked`, for every one of `families` (sorted) a slide asked for, and answers how many texts
/// were measured by a row. A text's lines for a family are taken from `texts` where the same
/// text was measured by the row before; the texts missing are measured side by side.
pub(super) fn read(
    built: &Built,
    faces: &Faces,
    slides: &mut [Slide<'_>],
    asked: &[Vec<FontSubstitution>],
    families: &[&str],
    texts: &mut TextCache,
) -> u64 {
    // A family no measuring of a slide asked for is the first family of none of its runs, so
    // its row measures the slide's texts as the faces do.
    let wanted: Vec<Vec<&str>> = asked
        .iter()
        .map(|asked| {
            families
                .iter()
                .copied()
                .filter(|f| asked.iter().any(|r| r.requested.eq_ignore_ascii_case(f)))
                .collect()
        })
        .collect();
    let jobs = gather(built, slides, &wanted, texts);
    let measured = jobs.iter().map(|job| job.families.len() as u64).sum();
    let deck_model = DeckModel::of(built);
    let kinsoku = deck_kinsoku(&deck_model.deck.presentation);
    let workers = vec![(); workers_for(jobs.len(), 4)];
    let found = in_order(workers, &jobs, |(), job| measure_rows(faces, &kinsoku, job));
    for (job, found) in jobs.iter().zip(found) {
        if let Some(kept) = texts.get(&job.key) {
            kept.named.extend(found);
        }
    }
    for (slide, wanted) in slides.iter_mut().zip(&wanted) {
        for text in slide.items.iter_mut().filter_map(|i| i.text.as_mut()) {
            let Some(kept) = texts.get(&text.key) else {
                continue;
            };
            for family in wanted {
                if let Some(Some((own, drawn))) = kept.named.get(*family) {
                    text.named_lines.push((family.to_string(), *own, *drawn));
                }
            }
        }
    }
    measured
}

/// A text some family's row has not measured yet: what its measurement reads and the
/// families to measure it by.
struct RowJob {
    key: TextKey,
    leaf: TextLeaf,
    w: f64,
    h: f64,
    script: ScriptFontContext,
    families: Vec<String>,
}

/// The texts of `slides` whose kept measurement lacks the lines of a family of `wanted` (one
/// list per slide), each once with every family it lacks.
fn gather(
    built: &Built,
    slides: &[Slide<'_>],
    wanted: &[Vec<&str>],
    texts: &mut TextCache,
) -> Vec<RowJob> {
    let deck_model = DeckModel::of(built);
    let deck = &deck_model.deck;
    let mut jobs: Vec<RowJob> = Vec::new();
    let mut at: HashMap<TextKey, usize> = HashMap::new();
    for (slide, wanted) in slides.iter().zip(wanted) {
        if wanted.is_empty() {
            continue;
        }
        let Ok(scope) = Scope::slide(deck, slide.index) else {
            continue;
        };
        let Some(tree) = deck.slides[slide.index]
            .slide
            .c_sld
            .as_deref()
            .and_then(|c| c.sp_tree.as_deref())
        else {
            continue;
        };
        let script = script_fonts(&scope.theme());
        for item in &slide.items {
            let (Some(text), Some(frame)) = (item.text.as_ref(), item.frame) else {
                continue;
            };
            let Some(kept) = texts.get(&text.key) else {
                continue;
            };
            let missing: Vec<String> = wanted
                .iter()
                .filter(|f| !kept.named.contains_key(**f))
                .map(|f| f.to_string())
                .collect();
            if missing.is_empty() {
                continue;
            }
            if let Some(&i) = at.get(&text.key) {
                let job = &mut jobs[i];
                for family in missing {
                    if !job.families.contains(&family) {
                        job.families.push(family);
                    }
                }
                continue;
            }
            let Some(sp) = shape_at(tree, &item.location) else {
                continue;
            };
            let Ok(Some(leaf)) = leaf_of(&scope, sp) else {
                continue;
            };
            at.insert(text.key, jobs.len());
            jobs.push(RowJob {
                key: text.key,
                leaf,
                w: frame.w as f64,
                h: frame.h as f64,
                script: script.clone(),
                families: missing,
            });
        }
    }
    jobs
}

/// For each family of `job`, the lines its row gives the text and the lines the faces give
/// it where the row breaks it elsewhere, both unkerned.
fn measure_rows(
    faces: &Faces,
    kinsoku: &Kinsoku,
    job: &RowJob,
) -> Vec<(String, Option<(usize, usize)>)> {
    let equations = EquationFace::new(|| equation_face_source(faces));
    let (w, h) = (job.w, job.h);
    let lines_in = |rows: &BTreeMap<String, String>| {
        let measurer = named_measurer(faces, &equations, &job.script, Some(rows));
        let mut ctx = MeasureContext::new(measurer, kinsoku.clone());
        let request = job.leaf.drawn(Some(w), Some(h), &mut ctx);
        measure_lines(&mut ctx, &request, Some(w), Some(h)).1
    };
    // The drawing faces themselves, unkerned, for the rows to be set against.
    let no_rows: BTreeMap<String, String> = BTreeMap::new();
    let drawn = lines_in(&no_rows);
    let drawn_breaks = breaks(&drawn);
    job.families
        .iter()
        .map(|family| {
            let row = BTreeMap::from([(family.clone(), family.clone())]);
            let own = lines_in(&row);
            let differs = breaks(&own) != drawn_breaks;
            (family.clone(), differs.then_some((own.len(), drawn.len())))
        })
        .collect()
}

/// Where each line starts and ends: the paragraph and the character range.
fn breaks(lines: &[PlacedLine]) -> Vec<(usize, usize, usize)> {
    lines
        .iter()
        .map(|l| (l.line.paragraph, l.line.start, l.line.end))
        .collect()
}

/// The shape at `location` in a slide's shape tree.
fn shape_at<'d>(tree: &'d p::GroupShape, location: &[usize]) -> Option<&'d p::Shape> {
    let (last, groups) = location.split_last()?;
    let mut group = tree;
    for i in groups {
        match group.choice.get(*i)? {
            p::GroupShapeChoiceChoice::GrpSp(g) => group = g,
            _ => return None,
        }
    }
    match group.choice.get(*last)? {
        p::GroupShapeChoiceChoice::Sp(sp) => Some(sp),
        _ => None,
    }
}
