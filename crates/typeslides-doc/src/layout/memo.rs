//! The layout kept from the build before, for the next build to take again.
//!
//! A slide's layout (the frames and font scales written into it, what it reports, the
//! families its text asked for) and the drawings of the SmartArt it shows depend on the
//! slide's part and plan, the master and slide layout it inherits from (laid out first), the
//! presentation (slide size, line breaking rules, default text styles, embedded fonts and
//! what relates them), the table styles, the app font set and the files that are not modules
//! (pictures, `fonts/`). A slide the registry took from the build before
//! (`SlideMemo::taken`) is the part that build made of it, so its layout is taken again
//! when every other input is unchanged:
//!
//! - an edit to one slide lays out that slide and draws its diagrams again;
//! - an edit to a master (its own part, relationships or theme) lays out every slide that
//!   inherits from it, an edit to a slide layout the slides on that layout;
//! - an edit to the presentation or the table styles, another app font set, or a change to
//!   a file that is not a module lays out every slide (the caller drops the memo for the
//!   last: [`LayoutMemo::clear`]);
//! - a font installed on the machine or removed from it, where the app font set reads the
//!   installed faces, lays out the slides that asked for a family it carries, their own text
//!   or their diagrams' (`typecore_font::InstalledRecord::touches`);
//! - a slide added, removed or moved lays out the slides the registry builds again, which
//!   are those whose node changed: a slide the registry took from another index takes the
//!   layout that slide had there, and one whose positions moved takes it with what it
//!   reported filed under the keys its plan now has.
//!
//! Masters and slide layouts are laid out on every build. Measuring a slide asks nothing of
//! the other slides, so what a slide's layout recorded is its own and is added again, in
//! slide order, where it is taken.
//!
//! Bound: one kept layout per slide of the last build, each with the drawings of its
//! diagrams and the family names it asked of the installed faces, and one copy of the last
//! build's masters, presentation and table styles.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use typecore_font::{AppFonts, FontReport, FontSubstitution, InstalledRecord, WaitingFace};
use typecore_layout::smartart::Note;
use typecore_layout::{Laid, LaidNode, NodeKind};
use typecore_model::relationship::Relationship;
use typecore_model::schema::{a, dgm, dsp};
use typecore_registry::layout::{PartPlan, PlanKey, PlanNode};
use typecore_registry::steps::yield_now;
use typecore_text::EquationFace;
use typeslides_model::deck::{Deck, Master, Slide};
use typeslides_model::schema::p;
use typeslides_registry::layout::PartRef;
use typeslides_text::applied::deck_kinsoku;

use super::write::{Write, apply};
use typecore_doc::{DocumentFaces, FolderFace};

use super::{
    ElementInfo, InstalledUses, LayoutFailure, LayoutInfo, PartInfo, Planned, equation_face_source,
    faces_of, folder_faces_changed, measure_part, slide_size, smartart,
};
use crate::DocumentFiles;
use typecore_doc::FontsSeen;

/// What the last layout kept of each slide, with the inputs every slide shares.
#[derive(Default)]
pub(crate) struct LayoutMemo {
    /// The last layout, shared with the memos forked from this one since.
    last: Option<Arc<Last>>,
    /// Slide parts measured.
    pub(crate) laid_out: u64,
    /// Slide parts taken from the build before.
    pub(crate) reused: u64,
    /// Diagram drawings made.
    pub(crate) drawn: u64,
    /// Diagram drawings taken from the build before.
    pub(crate) drawings_reused: u64,
    /// Slides whose hash was computed; the others' were taken from the build before.
    pub(crate) hashed: u64,
    /// The slides of the last layout that are not the slide the layout before held at their
    /// index (hashed anew, or taken from another index), by index, in order.
    pub(crate) fresh: Vec<usize>,
    /// For each slide of the last layout, the slide of the layout before it whose inputs it
    /// had, all of them: its part, plan, inherited inputs and fonts, so laying it out gave
    /// what that slide was given. Empty after [`LayoutMemo::clear`].
    pub(crate) reused_from: Vec<Option<usize>>,
}

struct Last {
    fonts: FontsSeen,
    /// The font files under `fonts/` the layout measured with.
    folder: Vec<FolderFace>,
    presentation: p::Presentation,
    presentation_rels: Vec<Relationship>,
    table_styles: Option<a::TableStyleList>,
    /// The masters as laid out, with their slide layouts.
    masters: Vec<Master>,
    slides: Vec<Kept>,
}

/// One slide's layout as the last build made it.
#[derive(Default)]
pub(super) struct Kept {
    /// The master and slide layout the slide inherits from, by index.
    inherits: Option<(usize, usize)>,
    /// The plan laid out, what laying it out wrote and reported, and the families it asked
    /// for; none for a slide with no plan.
    part: Option<KeptPart>,
    /// The drawings of its diagrams.
    pub(super) drawings: Vec<KeptDrawing>,
    /// The slide as the layout was given it and as the layout left it: a later layout given
    /// the very slide it was given here takes the slide it left, written nothing again.
    given: Option<Arc<Slide>>,
    laid: Option<Arc<Slide>>,
}

/// One slide plan's layout as the last build made it.
pub(super) struct KeptPart {
    plan: Arc<PartPlan>,
    writes: Vec<Write>,
    info: PartInfo,
    rows: Vec<FontSubstitution>,
    /// What its text asked of the installed faces and was measured in.
    installed: InstalledRecord,
    /// The app-set files its measuring asked for that had not arrived, by any lookup.
    asked: Vec<WaitingFace>,
}

/// A diagram's drawing as the last build made it, by the relationship the slide's frame
/// names it with, which renumbering leaves as it is.
pub(super) struct KeptDrawing {
    pub(super) rel: String,
    pub(super) drawing: Option<dsp::Drawing>,
    pub(super) rows: Vec<FontSubstitution>,
    /// What laying it out noted.
    pub(super) notes: Vec<Note>,
    /// What its text asked of the installed faces and was measured in.
    pub(super) installed: InstalledRecord,
    /// The app-set files its text asked for that had not arrived, by any lookup.
    pub(super) asked: Vec<WaitingFace>,
    /// What the drawing was made from: the diagram's parts and its frame's size.
    pub(super) inputs: Arc<DrawingInputs>,
}

/// The inputs of a diagram's drawing besides the slide's context: equal inputs on a slide
/// whose master, slide layout, presentation and fonts are unchanged make the same drawing.
#[derive(PartialEq)]
pub(super) struct DrawingInputs {
    pub(super) data: dgm::DataModelRoot,
    pub(super) layout: dgm::DiagramDefinition,
    pub(super) style: dgm::StyleDefinition,
    pub(super) colors: dgm::ColorTransform,
    pub(super) held: Option<dsp::Drawing>,
    pub(super) size: (u64, u64),
}

impl Kept {
    /// Whether the slide's text or its diagrams' asked for one of `families` of the installed
    /// faces.
    fn touches(&self, families: &BTreeSet<String>) -> bool {
        self.part
            .as_ref()
            .is_some_and(|p| p.installed.touches(families))
            || self.drawings.iter().any(|d| d.installed.touches(families))
    }

    /// Whether the slide's text or its diagrams' named one of `families`, whichever face
    /// answered: a font under `fonts/` that arrived or left carries one of them.
    fn names_any(&self, families: &BTreeSet<String>) -> bool {
        self.part
            .as_ref()
            .is_some_and(|p| p.installed.names_any(families))
            || self
                .drawings
                .iter()
                .any(|d| d.installed.names_any(families))
    }

    /// Whether laying the slide out again may measure it otherwise: its text asked for an
    /// app-set file that had not arrived, and one of them has arrived since. Every lookup
    /// counts, a fallback list gathered ahead of need included: with a face before it in the
    /// list missing as well, the arrived one may draw a character.
    fn waited_for(&self, fonts: &AppFonts) -> bool {
        self.part
            .iter()
            .flat_map(|p| &p.asked)
            .chain(self.drawings.iter().flat_map(|d| &d.asked))
            .any(|w| fonts.has_arrived_face(w))
    }
}

impl LayoutMemo {
    /// A memo of its own that starts from this one's last layout, shared, with no work done.
    pub(crate) fn fork(&self) -> Self {
        LayoutMemo {
            last: self.last.clone(),
            fresh: self.fresh.clone(),
            reused_from: self.reused_from.clone(),
            ..LayoutMemo::default()
        }
    }

    /// Forgets the last layout: the next lays out every slide.
    pub(crate) fn clear(&mut self) {
        self.last = None;
        self.reused_from.clear();
        self.fresh.clear();
    }

    /// The slides held for the next build.
    pub(crate) fn held(&self) -> usize {
        self.last.as_ref().map_or(0, |l| l.slides.len())
    }

    /// The drawings held for the next build.
    pub(crate) fn held_drawings(&self) -> usize {
        self.last
            .as_ref()
            .map_or(0, |l| l.slides.iter().map(|s| s.drawings.len()).sum())
    }
}

/// [`lay_out`](super::lay_out) taking from `memo` the layout of each slide the registry
/// took (`taken`: the index in the last build each slide was taken from) whose plan and
/// inherited inputs are unchanged, and keeping this layout
/// in it for the next. A layout that fails keeps nothing.
pub(crate) async fn lay_out_reusing(
    deck: &mut Deck,
    plan: Planned<'_>,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
    folder: &mut DocumentFaces,
    memo: &mut LayoutMemo,
    taken: &[Option<usize>],
) -> Result<LayoutInfo, LayoutFailure> {
    let held = memo.last.take();
    let last = held.as_deref();
    // Read before measuring: a face arriving meanwhile makes the next layout measure again.
    let measured_with = FontsSeen::of(fonts);
    let report = Arc::new(FontReport::default());
    let (faces, unread_faces) = faces_of(deck, files, fonts, folder, &report)?;
    let kinsoku = deck_kinsoku(&deck.presentation);
    let size = slide_size(&deck.presentation);
    let mut info = LayoutInfo {
        estimated: matches!(faces, super::Faces::Estimate),
        parts: Vec::new(),
        unread_faces,
        substitutions: Vec::new(),
        installed: Vec::new(),
        diagram_notes: Vec::new(),
        folder_faces: folder.folder_faces(),
    };
    // The families a font file that arrived under `fonts/` since the last layout, or left it,
    // carries: the slides whose text named one are laid out again.
    let folder_changed = last
        .map(|l| folder_faces_changed(&l.folder, &info.folder_faces))
        .unwrap_or_default();
    let mut rows = substitutions(&report);
    // Nothing is measured yet; what building the chain asked belongs to no part.
    report.take_installed();
    report.take_asked();
    let mut installed = InstalledUses::default();
    let mut kept: Vec<Kept> = deck
        .slides
        .iter()
        .enumerate()
        .map(|(s, _)| Kept {
            inherits: inherits(deck, s),
            ..Kept::default()
        })
        .collect();
    let given: Vec<Arc<Slide>> = deck.slides.clone();
    let mut reuse: Option<Vec<Option<usize>>> = None;
    for (part_ref, part) in plan.parts() {
        yield_now().await;
        let slide = match part_ref {
            PartRef::Slide(s) => Some(s),
            PartRef::Master(_)
            | PartRef::Layout { .. }
            | PartRef::NotesMaster
            | PartRef::HandoutMaster => None,
        };
        if let Some(s) = slide {
            // Masters and layouts come first in the plan, so they are laid out by now.
            let reuse = reuse
                .get_or_insert_with(|| reusable(deck, fonts, last, taken, false, &folder_changed));
            let previous = last
                .zip(reuse.get(s).copied().flatten())
                .and_then(|(l, from)| l.slides.get(from))
                .and_then(|k| k.part.as_ref())
                .and_then(|k| {
                    // The plan the build took from the build before is the one laid out then.
                    // A slide that moved keeps its plan and reports its new place.
                    let info = if Arc::ptr_eq(&k.plan, part) {
                        PartInfo {
                            part: part_ref,
                            ..k.info.clone()
                        }
                    } else {
                        keyed_anew(&k.plan, part, &k.info, part_ref)?
                    };
                    Some((k, info))
                });
            if let Some((previous, part_info)) = previous {
                // The slide the last layout was given, unchanged, is the slide it left: taken
                // as it is, nothing written on a copy of it.
                let laid = last
                    .zip(reuse.get(s).copied().flatten())
                    .and_then(|(l, from)| l.slides.get(from))
                    .and_then(|k| Some((k.given.as_ref()?, k.laid.as_ref()?)))
                    .filter(|(was, _)| deck.slides.get(s).is_some_and(|now| Arc::ptr_eq(was, now)))
                    .map(|(_, laid)| Arc::clone(laid));
                match (laid, deck.slides.get_mut(s)) {
                    (Some(laid), Some(slide)) => *slide = laid,
                    _ => apply(deck, part_ref, previous.writes.clone())?,
                }
                info.parts.push(part_info.clone());
                rows.extend(previous.rows.iter().cloned());
                installed.add(s, &previous.installed);
                if let Some(k) = kept.get_mut(s) {
                    k.part = Some(KeptPart {
                        plan: part.clone(),
                        writes: previous.writes.clone(),
                        info: part_info,
                        rows: previous.rows.clone(),
                        installed: previous.installed.clone(),
                        asked: previous.asked.clone(),
                    });
                }
                memo.reused += 1;
                continue;
            }
        }
        // Each part sets its equations in a face of its own, so the families finding it
        // asks for are among the part's.
        let equations = EquationFace::new(|| equation_face_source(&faces));
        let (writes, part_info) =
            measure_part(deck, part_ref, part, &faces, &equations, &kinsoku, size)?;
        let part_rows = substitutions(&report);
        let record = report.take_installed();
        let asked = report.take_asked();
        rows.extend(part_rows.iter().cloned());
        if let Some(s) = slide {
            installed.add(s, &record);
            if let Some(k) = kept.get_mut(s) {
                k.part = Some(KeptPart {
                    plan: part.clone(),
                    writes: writes.clone(),
                    info: part_info.clone(),
                    rows: part_rows,
                    installed: record,
                    asked,
                });
            }
            memo.laid_out += 1;
        }
        apply(deck, part_ref, writes)?;
        info.parts.push(part_info);
    }
    let reuse = reuse.unwrap_or_else(|| reusable(deck, fonts, last, taken, false, &folder_changed));
    // A slide built again keeps the context of the slide it replaced at its index: its
    // diagrams whose inputs are unchanged take their drawings again.
    let context = reusable(deck, fonts, last, taken, true, &folder_changed);
    memo.reused_from.clone_from(&reuse);
    let previous: &[Kept] = last.map_or(&[], |l| &l.slides);
    let mut drawn = smartart::Drawn::default();
    smartart::draw_reusing(
        deck,
        &faces,
        &kinsoku,
        &report,
        &reuse,
        &context,
        previous,
        &mut kept,
        &mut rows,
        &mut installed,
        &mut info.diagram_notes,
        &mut drawn,
    )
    .await?;
    memo.drawn += drawn.drawn;
    memo.drawings_reused += drawn.reused;
    let mut seen = Vec::new();
    for row in rows {
        if !seen.contains(&row) {
            seen.push(row);
        }
    }
    info.substitutions = seen;
    info.installed = installed.into_list();
    for ((k, was), now) in kept.iter_mut().zip(given).zip(&deck.slides) {
        k.given = Some(was);
        k.laid = Some(Arc::clone(now));
    }
    memo.last = Some(Arc::new(Last {
        fonts: measured_with,
        folder: info.folder_faces.clone(),
        presentation: deck.presentation.clone(),
        presentation_rels: deck.presentation_rels.clone(),
        table_styles: deck.table_styles.clone(),
        masters: deck.masters.clone(),
        slides: kept,
    }));
    Ok(info)
}

/// What laying out `old` reported, `info`, as laying out `new` reports it: `new` is `old`
/// with its nodes filed under keys whose sources moved (where the elements stand now), the
/// same styles, leaves, anchors and groups otherwise, so it lays out to the same writes.
/// `None` when the plans differ in more than that. `part` is where the part stands now.
fn keyed_anew(old: &PartPlan, new: &PartPlan, info: &PartInfo, part: PartRef) -> Option<PartInfo> {
    let mut keys = BTreeMap::new();
    if !same_tree(&old.root, &new.root, &mut keys) || old.groups.len() != new.groups.len() {
        return None;
    }
    let mut key = |a: &PlanKey, b: &PlanKey| {
        a.key == b.key
            && a.path == b.path
            && *keys.entry(a.clone()).or_insert_with(|| b.clone()) == *b
    };
    if !old
        .groups
        .iter()
        .zip(&new.groups)
        .all(|((ka, va), (kb, vb))| va == vb && key(ka, kb))
    {
        return None;
    }
    if old.areas.len() != new.areas.len()
        || !old
            .areas
            .iter()
            .zip(&new.areas)
            .all(|((ka, va), (kb, vb))| va == vb && key(ka, kb))
    {
        return None;
    }
    let moved = |k: &PlanKey| keys.get(k).cloned();
    Some(PartInfo {
        part,
        elements: info
            .elements
            .iter()
            .map(|e| {
                Some(ElementInfo {
                    key: moved(&e.key)?,
                    ..e.clone()
                })
            })
            .collect::<Option<_>>()?,
        overlaps: info
            .overlaps
            .iter()
            .map(|(a, b)| Some((moved(a)?, moved(b)?)))
            .collect::<Option<_>>()?,
        grids: info
            .grids
            .iter()
            .map(|(k, g)| Some((moved(k)?, g.clone())))
            .collect::<Option<_>>()?,
        laid: laid_anew(&info.laid, &moved)?,
    })
}

/// `laid` with every key it holds, the tree's links included, filed under the key `moved`
/// gives it. `None` when a key has no new one.
fn laid_anew(
    laid: &Laid<PlanKey>,
    moved: &impl Fn(&PlanKey) -> Option<PlanKey>,
) -> Option<Laid<PlanKey>> {
    let opt = |k: &Option<PlanKey>| match k {
        Some(k) => moved(k).map(Some),
        None => Some(None),
    };
    Some(Laid {
        frames: laid
            .frames
            .iter()
            .map(|(k, f)| Some((moved(k)?, *f)))
            .collect::<Option<_>>()?,
        grids: laid
            .grids
            .iter()
            .map(|(k, g)| Some((moved(k)?, g.clone())))
            .collect::<Option<_>>()?,
        nodes: laid
            .nodes
            .iter()
            .map(|(k, n)| {
                Some((
                    moved(k)?,
                    LaidNode {
                        parent: opt(&n.parent)?,
                        children: n.children.iter().map(moved).collect::<Option<_>>()?,
                        positioned_ancestor: opt(&n.positioned_ancestor)?,
                        anchor: opt(&n.anchor)?,
                        ..n.clone()
                    },
                ))
            })
            .collect::<Option<_>>()?,
        root: moved(&laid.root)?,
    })
}

/// Whether two layout trees are the same apart from the sources their keys name, recording
/// each key of `a` with the key of `b` it stands for.
fn same_tree(a: &PlanNode, b: &PlanNode, keys: &mut BTreeMap<PlanKey, PlanKey>) -> bool {
    let mut key = |x: &PlanKey, y: &PlanKey| {
        x.key == y.key
            && x.path == y.path
            && x.source.as_ref().map(|s| &s.file) == y.source.as_ref().map(|s| &s.file)
            && *keys.entry(x.clone()).or_insert_with(|| y.clone()) == *y
    };
    if a.style != b.style || !key(&a.key, &b.key) {
        return false;
    }
    match (&a.anchor, &b.anchor) {
        (None, None) => {}
        (Some(x), Some(y)) if key(x, y) => {}
        _ => return false,
    }
    match (&a.kind, &b.kind) {
        (NodeKind::Leaf(x), NodeKind::Leaf(y)) => x == y,
        (NodeKind::Container(x), NodeKind::Container(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same_tree(x, y, keys))
        }
        _ => false,
    }
}

/// The substitutions `report` recorded since it was last read, emptying it.
pub(super) fn substitutions(report: &FontReport) -> Vec<FontSubstitution> {
    report
        .take_rows()
        .into_iter()
        .filter(|row| row.step.is_substitution())
        .collect()
}

/// The master and slide layout slide `s` inherits from, found as
/// `typeslides_model::resolve::Scope::slide` finds them.
fn inherits(deck: &Deck, s: usize) -> Option<(usize, usize)> {
    let layout = &deck.slides.get(s)?.layout;
    deck.masters.iter().enumerate().find_map(|(m, master)| {
        master
            .layouts
            .iter()
            .position(|l| l.key == *layout)
            .map(|l| (m, l))
    })
}

/// For each slide, the slide of `last` its layout may be taken from: the one the registry
/// took it from, when the app font set, the presentation, the table styles, the slide's
/// master and its slide layout are those of the last build, and no family its text or its
/// diagrams' asked of the installed faces is one an installed font change touched since, and no
/// family its text or its diagrams' named is one a font file under `fonts/` that arrived or
/// left since carries (`folder_changed`).
fn reusable(
    deck: &Deck,
    fonts: Option<&Arc<AppFonts>>,
    last: Option<&Last>,
    taken: &[Option<usize>],
    in_place: bool,
    folder_changed: &BTreeSet<String>,
) -> Vec<Option<usize>> {
    let none = vec![None; deck.slides.len()];
    let Some(last) = last else { return none };
    // Files that arrived in the same set change only what measured text waiting for them.
    let arrived = last.fonts.same_set(fonts) && !last.fonts.is_set(fonts);
    // The families an installed font change touched, read only when the installed faces
    // changed since the last build: a build after an edit compares one pointer.
    let changed = if last.fonts.is(fonts) {
        BTreeSet::new()
    } else {
        match last.fonts.installed_changes(fonts) {
            Some(changed) => changed,
            None => return none,
        }
    };
    if !last.fonts.same_set(fonts)
        || last.presentation != deck.presentation
        || last.presentation_rels != deck.presentation_rels
        || last.table_styles != deck.table_styles
    {
        return none;
    }
    let masters: Vec<bool> = deck
        .masters
        .iter()
        .enumerate()
        .map(|(i, m)| {
            last.masters.get(i).is_some_and(|l| {
                l.key == m.key && l.master == m.master && l.rels == m.rels && l.theme == m.theme
            })
        })
        .collect();
    // Each slide layout compared once, however many slides are on it.
    let mut layouts: Vec<Vec<Option<bool>>> = deck
        .masters
        .iter()
        .map(|m| vec![None; m.layouts.len()])
        .collect();
    (0..deck.slides.len())
        .map(|s| {
            let (m, l) = inherits(deck, s)?;
            let from = match taken.get(s).copied().flatten() {
                Some(from) => from,
                None if in_place => s,
                None => return None,
            };
            let before = last.slides.get(from)?;
            if !masters.get(m).copied().unwrap_or(false)
                || before.inherits != Some((m, l))
                || (!changed.is_empty() && before.touches(&changed))
                || (!folder_changed.is_empty() && before.names_any(folder_changed))
            {
                return None;
            }
            if arrived && fonts.is_some_and(|f| before.waited_for(f)) {
                return None;
            }
            let same = *layouts[m][l].get_or_insert_with(|| {
                last.masters
                    .get(m)
                    .and_then(|lm| lm.layouts.get(l))
                    .is_some_and(|ll| *ll == deck.masters[m].layouts[l])
            });
            same.then_some(from)
        })
        .collect()
}
