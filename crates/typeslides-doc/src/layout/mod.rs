//! Laying a built deck out: every part's layout plan computed with the deck's fonts and
//! written into the deck as authored frames (`docs/design/components.md`, layout and
//! absolute frames).
//!
//! Parts go masters first, then layouts, then slides, each written before the next is
//! measured, so a slide placeholder that inherits a master's laid-out frame or text
//! styles measures against them. A leaf is measured by what it is: a text body through
//! the resolver's effective values and `typeslides-text`, a picture by its file's pixel
//! size (and kept in its proportions), anything else by the frame it already states.
//! Once a part's frames are known, each text element is measured again at its frame for
//! its lines, its overflow and, under `normAutofit`, the font scale it records.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use typecore_font::{
    AppFonts, CjkPlatform, DECK_GLYPH_LOOKUP, FontMapping, FontReport, FontResolver,
    FontSubstitution, HeuristicTextMeasurer, InstalledRecord, KernThreshold, Kinsoku,
    MissingGlyphAdvance, PairedTextMeasurer, ScriptFontContext, TextMeasurer, deck_resolver_parsed,
    shared_font_mapping,
};
use typecore_layout::smartart::Note as DiagramLayoutNote;
use typecore_layout::taffy::{Dimension, LengthPercentageAuto, Position, Rect as TaffyRect, Size};
use typecore_layout::{
    Frame, GridTracks, Laid, LayoutError, LayoutNode, LeafSize, MeasureConstraint, NodeKind,
    layout as compute,
};
use typecore_math::typeset::MathFontSource;
use typecore_model::resolve::Source;
use typecore_registry::layout::{Element, LayoutPlan, PartPlan, PlanArea, PlanKey};
use typecore_text::applied::{TextError, script_fonts};
use typecore_text::autofit::{ShapeFrame, request_with};
use typecore_text::body::MeasureContext;
use typecore_text::math_measurer::equation_source;
use typecore_text::{EquationFace, MathMeasurer};
use typeslides_model::deck::Deck;
use typeslides_model::resolve::{ResolveError, Scope};
use typeslides_model::schema::p;
use typeslides_registry::layout::{Area, PartRef};
use typeslides_text::applied::deck_kinsoku;

use crate::DocumentFiles;
use typecore_doc::pixel_size;
use typecore_doc::{
    ChainError, DocumentFaces, Embedded, EmbeddedSource, FolderFace, UnreadFace, own_faces,
    require_readable, text_resolver as text_resolver_of,
};

mod connectors;
mod deck_faces;
mod free;
mod memo;
pub(crate) mod sketch;
mod smartart;
mod table;
pub(crate) mod text_leaf;
pub(crate) mod tree;
mod trial;
mod write;

pub(crate) use deck_faces::embedded_faces;
pub(crate) use memo::{LayoutMemo, lay_out_reusing};
pub(crate) use table::table_of;
pub use trial::SlideTrial;

use table::collect_tables;
use text_leaf::{TextLeaf, collect_requests, measure_box};
use tree::{entry_at, kind_of, own_extent, tree_of};
use typecore_model::relationship::RelTarget;
use typeslides_text::table::TableGrid;
use write::{Write, apply, table_rows, whole_emu};

/// EMU in a CSS pixel.
pub(crate) const EMU_PER_PX: f64 = 9525.0;

/// What a laid-out deck tells an agent about each part: every laid-out element's frame,
/// lines and overflow, and the pairs of elements whose frames overlap.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayoutInfo {
    /// Whether text was measured by estimate, with no font files, rather than in the
    /// faces it is drawn in.
    pub estimated: bool,
    /// What laying each planned part out found, in plan order, shared by the builds that keep
    /// the part's layout.
    pub parts: Vec<Arc<PartInfo>>,
    /// The deck's fonts, embedded or in its `fonts/` folder, that could not be read, so
    /// text in their typefaces was measured in the app font set's face for it.
    pub unread_faces: Vec<UnreadFace>,
    /// The families the deck's text asked for that something other than the family's own
    /// face answered, each with the step that answered and the face the text was measured
    /// in. Empty for an estimated layout, which asks for no family.
    pub substitutions: Vec<FontSubstitution>,
    /// The families the deck's slides were laid out in with faces installed on the machine,
    /// where the app font set reads them ([`AppFonts::installed_seen`]): what another machine
    /// may lay out otherwise. Ordered by family, face and file; empty with installed faces
    /// off.
    pub installed: Vec<InstalledUse>,
    /// What laying out a slide's SmartArt noted, in slide order: a diagram whose rules
    /// spent their work budget is drawn with the sizes it held when they stopped.
    pub diagram_notes: Vec<DiagramNote>,
    /// The font files of the deck folder's `fonts/` the layout measured with, by content: a
    /// host that holds drawings compares two builds' lists
    /// ([`folder_faces_changed`]) to draw again the slides whose text named a family a file
    /// that arrived or left carries.
    pub folder_faces: Vec<FolderFace>,
}

/// The family names a font file that is in one of `before` and `now` and not in the other
/// answers to: the families whose measuring and drawing may differ between the two builds,
/// spelled as [`typecore_font::InstalledRecord::named`] spells them.
#[must_use]
pub fn folder_faces_changed(before: &[FolderFace], now: &[FolderFace]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (from, to) in [(before, now), (now, before)] {
        for face in from {
            if !to.iter().any(|f| f.file == face.file) {
                out.extend(face.names.iter().cloned());
                // Text that looked for a glyph in the deck's faces reads every one of them.
                out.insert(DECK_GLYPH_LOOKUP.to_owned());
            }
        }
    }
    out
}

/// A note the layout of one diagram made ([`LayoutInfo::diagram_notes`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramNote {
    /// The slide, by index in the deck.
    pub slide: usize,
    /// The relationship id its graphic frame names the diagram's data model by.
    pub rel: String,
    pub note: DiagramLayoutNote,
}

/// A family the deck names that a slide's text was laid out in with a face installed on the
/// machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledUse {
    /// The family the deck named.
    pub family: String,
    /// The family of the installed face it was measured in.
    pub face: String,
    /// The SHA-256 of the file the face was read from.
    pub file: [u8; 32],
    /// The slides, by index in the deck, whose text (their own or their diagrams') was
    /// measured in it, ascending.
    pub slides: Vec<usize>,
}

/// The installed faces slides were measured or drawn in, gathered slide by slide from what
/// each one's [`InstalledRecord`] holds: how the layout fills [`LayoutInfo::installed`], and
/// how a host that draws slides through [`text_resolver_reporting`] gathers the slides each
/// installed family drew.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct InstalledUses(BTreeMap<(String, String, [u8; 32]), BTreeSet<usize>>);

impl InstalledUses {
    /// Adds what slide `slide` (its index in the deck) recorded.
    pub fn add(&mut self, slide: usize, record: &InstalledRecord) {
        for row in &record.used {
            let (Some(used), Some(file)) = (row.used.as_ref(), row.file) else {
                continue;
            };
            self.0
                .entry((row.requested.clone(), used.clone(), file))
                .or_default()
                .insert(slide);
        }
    }

    /// One entry per family, face and file, ordered by them, each with its slides ascending.
    #[must_use]
    pub fn into_list(self) -> Vec<InstalledUse> {
        self.0
            .into_iter()
            .map(|((family, face, file), slides)| InstalledUse {
                family,
                face,
                file,
                slides: slides.into_iter().collect(),
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartInfo {
    pub part: PartRef,
    pub elements: Vec<ElementInfo>,
    pub overlaps: Vec<(PlanKey, PlanKey)>,
    /// The tracks of every grid container that was laid out, the slide root and the `Box`es
    /// inside it, in whole EMU from the part's origin and keyed like the plan's nodes.
    pub grids: BTreeMap<PlanKey, GridTracks>,
    /// The laid-out tree: every node's frame as the layout placed it, the `Box`es included,
    /// and its place in the tree, which an editor asks while dragging ([`Laid::insertion`],
    /// [`Laid::container_at`], [`Laid::shrunk`]).
    pub laid: Laid<PlanKey>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElementInfo {
    pub key: PlanKey,
    pub frame: Frame,
    /// The lines its text takes at its frame; zero for an element with no text.
    pub lines: usize,
    /// How far its text runs past the bottom of its frame, in EMU.
    pub overflow: i64,
}

/// Why a deck could not be laid out.
#[derive(Debug, Clone, PartialEq)]
pub enum LayoutFailure {
    Resolve(ResolveError),
    /// The plan points at an element the part does not hold, or holds as another kind.
    Missing {
        part: PartRef,
        location: Vec<usize>,
    },
    Text {
        key: PlanKey,
        error: TextError,
    },
    Layout(String),
}

impl fmt::Display for LayoutFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LayoutFailure::Resolve(e) => write!(f, "{e}"),
            LayoutFailure::Missing { part, location } => {
                write!(f, "{part:?} has no laid-out element at {location:?}")
            }
            LayoutFailure::Text { key, error } => write!(f, "{}: {error}", describe(key)),
            LayoutFailure::Layout(e) => write!(f, "{e}"),
        }
    }
}

fn describe(key: &PlanKey) -> String {
    match (&key.source, &key.key) {
        (Some(s), Some(k)) => format!("{s} ({k})"),
        (Some(s), None) => s.to_string(),
        (None, Some(k)) => k.clone(),
        (None, None) => format!("{:?}", key.path),
    }
}

/// The faces text is measured in.
pub(crate) enum Faces {
    /// The app font set and the deck's own faces, through the renderer's resolver chain.
    App {
        resolver: Box<dyn FontResolver + Send + Sync>,
        mapping: &'static FontMapping,
    },
    /// No font files: the character-class estimate.
    Estimate,
}

/// The faces `deck` embeds, as the presentation lists and reads them
/// ([`embedded_faces`]): the product's answer to the resolver chain of the deck's own faces.
pub struct DeckEmbedded<'a>(pub &'a Deck);

impl EmbeddedSource for DeckEmbedded<'_> {
    fn embedded(&self, faces: &mut DocumentFaces) -> Embedded {
        embedded_faces(faces, self.0)
    }
}

impl From<ChainError> for LayoutFailure {
    fn from(e: ChainError) -> Self {
        match e {
            ChainError::Faces(message) => {
                LayoutFailure::Layout(format!("the deck's faces: {message}"))
            }
            ChainError::App(e) => LayoutFailure::Layout(e.to_string()),
        }
    }
}

/// The resolver chain `deck`'s text is drawn through: the chain its layout measured it with
/// (the deck's embedded faces, the fonts under `files`' `fonts/`, then `app`), so a renderer
/// handed it draws every run in the face the layout measured. The resolver may be shared
/// with threads that draw the deck's slides.
///
/// # Errors
///
/// [`LayoutFailure::Layout`] when one of the deck's faces does not parse or `app` reads no
/// face.
pub fn text_resolver(
    deck: &Deck,
    files: &dyn DocumentFiles,
    app: &Arc<AppFonts>,
) -> Result<Box<dyn FontResolver + Send + Sync>, LayoutFailure> {
    text_resolver_with(deck, files, app, &mut DocumentFaces::default())
}

/// [`text_resolver`] taking the deck's own faces from `faces` where their content is
/// unchanged, and keeping what it parses there: a caller that draws a deck again and again
/// (the language server per render request, the CLI after its build) hands the faces its
/// build parsed, so each face is read once.
///
/// # Errors
///
/// As [`text_resolver`].
pub fn text_resolver_with(
    deck: &Deck,
    files: &dyn DocumentFiles,
    app: &Arc<AppFonts>,
    faces: &mut DocumentFaces,
) -> Result<Box<dyn FontResolver + Send + Sync>, LayoutFailure> {
    reporting_resolver(deck, files, app, &Arc::new(FontReport::default()), faces)
}

/// [`text_resolver_with`] recording into `report` which step answered each family it is
/// asked for, and what the faces installed on the machine were asked and answered
/// ([`FontReport::take_installed`]). A canvas that draws a slide through it and takes the
/// record after learns which installed families the slide's picture reads: the slides it
/// draws again when an installed font change touches one of them
/// ([`typecore_font::InstalledSeen::changed_families`]), a slide laid out by its own
/// frames included.
///
/// # Errors
///
/// As [`text_resolver`].
pub fn text_resolver_reporting(
    deck: &Deck,
    files: &dyn DocumentFiles,
    app: &Arc<AppFonts>,
    faces: &mut DocumentFaces,
    report: &Arc<FontReport>,
) -> Result<Box<dyn FontResolver + Send + Sync>, LayoutFailure> {
    reporting_resolver(deck, files, app, report, faces)
}

/// [`text_resolver`] recording into `report` which step answered each family it is asked
/// for, the deck's own faces taken from `folder` where their content is unchanged.
pub(crate) fn reporting_resolver(
    deck: &Deck,
    files: &dyn DocumentFiles,
    app: &Arc<AppFonts>,
    report: &Arc<FontReport>,
    folder: &mut DocumentFaces,
) -> Result<Box<dyn FontResolver + Send + Sync>, LayoutFailure> {
    Ok(text_resolver_of(
        &DeckEmbedded(deck),
        files,
        app,
        folder,
        report,
    )?)
}

/// Lays `deck` out by `plan`, writing every frame into it. `files` are the deck folder's
/// files: the fonts under `fonts/` measure the text set in their typefaces, after the
/// deck's embedded faces and before the app font set. Both are taken from `folder` where
/// their content is unchanged.
pub(crate) fn lay_out(
    deck: &mut Deck,
    plan: Planned<'_>,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
    folder: &mut DocumentFaces,
) -> Result<LayoutInfo, LayoutFailure> {
    let report = Arc::new(FontReport::default());
    let (faces, unread_faces) = faces_of(deck, files, fonts, folder, &report)?;
    let kinsoku = deck_kinsoku(&deck.presentation);
    let slide_size = slide_size(&deck.presentation);
    let mut info = LayoutInfo {
        estimated: matches!(faces, Faces::Estimate),
        parts: Vec::new(),
        unread_faces,
        substitutions: Vec::new(),
        installed: Vec::new(),
        diagram_notes: Vec::new(),
        folder_faces: folder.folder_faces(),
    };
    let mut installed = InstalledUses::default();
    for (part, plan) in plan.parts() {
        // Each part sets its equations in a face of its own, as the memoized layout does, so
        // what finding it asks for is the part's.
        let equations = EquationFace::new(|| equation_face_source(&faces));
        let (writes, part_info) = measure_part(
            deck,
            Sheet::of(part, plan),
            &faces,
            &equations,
            &kinsoku,
            slide_size,
        )?;
        let record = report.take_installed();
        if let PartRef::Slide(s) = part {
            installed.add(s, &record);
        }
        apply(deck, part, writes)?;
        info.parts.push(Arc::new(part_info));
    }
    // Diagram frames have their final sizes now; their text is measured before the
    // substitutions are read so the report covers it.
    smartart::draw(
        deck,
        &faces,
        &kinsoku,
        &report,
        &mut installed,
        &mut info.diagram_notes,
    )?;
    info.substitutions = report.substitutions();
    info.installed = installed.into_list();
    Ok(info)
}

/// The faces `deck`'s text is measured in, recording into `report` which step answered
/// each family, with the deck's fonts that could not be read.
pub(crate) fn faces_of(
    deck: &Deck,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
    folder: &mut DocumentFaces,
    report: &Arc<FontReport>,
) -> Result<(Faces, Vec<UnreadFace>), LayoutFailure> {
    let (deck_fonts, unread_faces) = own_faces(&DeckEmbedded(deck), files, folder);
    let faces = match fonts {
        Some(app) => {
            require_readable(app)?;
            Faces::App {
                resolver: Box::new(deck_resolver_parsed(&deck_fonts.parsed()?, app, report)),
                mapping: shared_font_mapping(),
            }
        }
        None => Faces::Estimate,
    };
    Ok((faces, unread_faces))
}

/// The slide's width and height in EMU.
pub(crate) fn slide_size(presentation: &p::Presentation) -> (f64, f64) {
    let size = presentation.sld_sz.as_deref();
    let cx = size.and_then(|s| s.cx).map_or(12_192_000, |c| c.0);
    let cy = size.and_then(|s| s.cy).map_or(6_858_000, |c| c.0);
    (cx as f64, cy as f64)
}

pub(crate) fn scope_of(deck: &Deck, part: PartRef) -> Result<Scope<'_>, LayoutFailure> {
    match part {
        PartRef::Master(m) => Scope::master(deck, m),
        PartRef::Layout { master, layout } => Scope::layout(deck, master, layout),
        PartRef::Slide(s) => Scope::slide(deck, s),
        PartRef::NotesMaster => Scope::notes_master(deck),
        PartRef::HandoutMaster => Scope::handout_master(deck),
    }
    .map_err(LayoutFailure::Resolve)
}

/// A picture's file size in EMU, through the relationship its blip names.
fn picture_size(scope: &Scope<'_>, pic: &p::Picture) -> Option<(f64, f64)> {
    let id = pic
        .blip_fill
        .as_deref()?
        .blip
        .as_deref()?
        .r_embed
        .as_deref()?;
    let path = scope
        .rels(Source::Own)
        .iter()
        .find(|r| r.id == id)
        .and_then(|r| match &r.target {
            RelTarget::Asset(path) => Some(path),
            _ => None,
        })?;
    let (w, h) = pixel_size(&scope.deck().assets.load(path).ok()?)?;
    Some((w * EMU_PER_PX, h * EMU_PER_PX))
}

/// What text is measured with: the faces paired with the theme's script faces, or the
/// estimate, with each equation answered by the box it is typeset into in `equations`.
pub(crate) fn measurer<'a>(
    faces: &'a Faces,
    equations: &'a EquationFace<'a>,
    script: &'a ScriptFontContext,
) -> Box<dyn TextMeasurer + 'a> {
    named_measurer(faces, equations, script, None)
}

/// [`measurer`] taking the widths of text set in each family `named` names from the row
/// of the extracted table it maps that family to, rather than from the face drawing it
/// ([`PairedTextMeasurer::with_named_metrics`]), and kerning nothing, as a row holds no
/// kerning; the estimate reads no row.
pub(crate) fn named_measurer<'a>(
    faces: &'a Faces,
    equations: &'a EquationFace<'a>,
    script: &'a ScriptFontContext,
    named: Option<&'a BTreeMap<String, String>>,
) -> Box<dyn TextMeasurer + 'a> {
    let text: Box<dyn TextMeasurer + 'a> = match faces {
        Faces::App { resolver, mapping } => {
            let paired =
                PairedTextMeasurer::new(resolver.as_ref(), script, mapping, CjkPlatform::MacOs);
            Box::new(match named {
                Some(families) => paired
                    .with_shaping(MissingGlyphAdvance::Face, KernThreshold::Never)
                    .with_named_metrics(families),
                None => paired,
            })
        }
        Faces::Estimate => Box::new(HeuristicTextMeasurer),
    };
    Box::new(MathMeasurer::new(text, equations))
}

/// The face equations are set in ([`equation_source`]): the resolver chain's answer for
/// `Cambria Math`, or the STIX Two Math `typecore-math` carries, which is also what
/// the estimate sets them in.
pub(crate) fn equation_face_source(faces: &Faces) -> MathFontSource {
    match faces {
        Faces::App { resolver, .. } => equation_source(Some(resolver.as_ref())),
        Faces::Estimate => equation_source(None),
    }
}

/// The plans a build hands the layout, each with the part it lays out by its position in the
/// deck, one each in the order the layout takes them.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Planned<'a> {
    pub(crate) plan: &'a LayoutPlan,
    pub(crate) parts: &'a [PartRef],
}

impl<'a> Planned<'a> {
    /// Each plan with its part.
    fn parts(self) -> impl Iterator<Item = (PartRef, &'a Arc<PartPlan>)> {
        self.parts.iter().copied().zip(&self.plan.parts)
    }
}

/// The words of some elements of a slide at other sizes than the deck states.
pub struct WordSizes<'a> {
    /// The places of the elements in the slide's shape tree.
    pub elements: &'a BTreeSet<Vec<usize>>,
    /// The size a run takes in place of the one it has, points.
    pub size: &'a dyn Fn(f64) -> f64,
}

/// A part to lay out: the plan it is laid out by and, for a layout no build writes, the sizes
/// some of its words are measured at.
#[derive(Clone, Copy)]
struct Sheet<'a> {
    part: PartRef,
    plan: &'a PartPlan,
    words: Option<&'a WordSizes<'a>>,
}

impl<'a> Sheet<'a> {
    /// `part` as a build lays it out by `plan`.
    fn of(part: PartRef, plan: &'a PartPlan) -> Self {
        Sheet {
            part,
            plan,
            words: None,
        }
    }
}

/// Lays one part out, answering what to write and what to report.
fn measure_part(
    deck: &Deck,
    Sheet { part, plan, words }: Sheet<'_>,
    faces: &Faces,
    equations: &EquationFace<'_>,
    kinsoku: &Kinsoku,
    slide_size: (f64, f64),
) -> Result<(Vec<Write>, PartInfo), LayoutFailure> {
    let scope = scope_of(deck, part)?;
    let tree = tree_of(deck, part).ok_or(LayoutFailure::Missing {
        part,
        location: Vec::new(),
    })?;
    let script = script_fonts(&scope.theme());
    let mut ctx = MeasureContext::new(measurer(faces, equations, &script), kinsoku.clone());

    // The slide root is the slide; a picture keeps its file's proportions.
    let mut root = plan.tree();
    root.style.size.width = Dimension::length(slide_size.0 as f32);
    root.style.size.height = Dimension::length(slide_size.1 as f32);
    place_areas(&mut root, &plan.areas, &scope)?;
    let mut missing = None;
    keep_proportions(&mut root, &scope, tree, part, &mut missing);
    if let Some(m) = missing {
        return Err(m);
    }

    // Text requests by location, made once and read again after the layout.
    let mut requests: BTreeMap<Vec<usize>, TextLeaf> = BTreeMap::new();
    let mut tables: BTreeMap<Vec<usize>, TableGrid> = BTreeMap::new();
    let mut failure = None;
    collect_requests(&root, &scope, tree, &mut requests, &mut failure);
    collect_tables(&root, &scope, tree, &mut tables, &mut failure);
    if let Some(f) = failure {
        return Err(f);
    }
    if let Some(words) = words {
        let resized = requests
            .iter_mut()
            .filter(|(location, _)| words.elements.contains(*location));
        for (_, leaf) in resized {
            leaf.frame.request.resize_runs(words.size);
        }
    }

    let laid = compute(
        &root,
        (Some(slide_size.0), Some(slide_size.1)),
        |el: &Element, c: MeasureConstraint| -> Result<LeafSize, LayoutFailure> {
            let entry = entry_at(tree, &el.location).ok_or_else(|| LayoutFailure::Missing {
                part,
                location: el.location.clone(),
            })?;
            if let Some(leaf) = requests.get(&el.location) {
                // A shape that resizes to its text and wraps it is as tall as autofit makes
                // it at the width it is given, which is what is written after the layout.
                if leaf.fit_shape
                    && !leaf.frame.request.flow.runs_down()
                    && let Some(w) = c.width
                    && let Some(fitted) = leaf.fitted_frame(&mut ctx, w, None)
                {
                    return Ok(LeafSize {
                        width: fitted.cx as f64,
                        height: fitted.cy as f64,
                    });
                }
                let request = leaf.with_geometry(c.width, c.height, &mut ctx);
                let m = measure_box(&mut ctx, &request, c.width, c.height);
                return Ok(LeafSize {
                    width: m.width,
                    height: m.height,
                });
            }
            if let Some(table) = tables.get(&el.location) {
                let size = table.measure(&mut ctx, c.width);
                return Ok(LeafSize {
                    width: size.width(),
                    height: size.height(),
                });
            }
            if let p::GroupShapeChoiceChoice::Pic(pic) = entry
                && let Some((w, h)) = picture_size(&scope, pic)
            {
                return Ok(LeafSize {
                    width: w,
                    height: h,
                });
            }
            Ok(own_extent(entry))
        },
    )
    .map_err(|e| match e {
        LayoutError::Measure { error, .. } => error,
        other => LayoutFailure::Layout(format!("{part:?}: {other:?}")),
    })?;

    let mut writes = Vec::new();
    let mut elements = Vec::new();
    walk_leaves(&root, &mut |key, el| {
        let mut frame = laid.frames[key];
        // A shape that resizes to its text takes the size autofit gives the frame the
        // layout placed it in, where the layout placed it.
        if let Some(leaf) = requests.get(&el.location)
            && leaf.fit_shape
            && let Some(fitted) = leaf.fitted_frame(
                &mut ctx,
                frame.cx as f64,
                Some(ShapeFrame {
                    x: frame.x,
                    y: frame.y,
                    cx: frame.cx,
                    cy: frame.cy,
                    rotated: false,
                }),
            )
        {
            frame.cx = fitted.cx;
            frame.cy = fitted.cy;
        }
        writes.push(Write::Element {
            location: el.location.clone(),
            frame,
        });
        let (mut lines, mut overflow) = (0, 0);
        if let Some(leaf) = requests.get(&el.location) {
            let (w, h) = (frame.cx as f64, frame.cy as f64);
            let mut request = leaf.with_geometry(Some(w), Some(h), &mut ctx);
            if leaf.shrink {
                let fit = leaf.fitted_settings(&mut ctx, w, h);
                request = request_with(&request, fit);
                writes.push(Write::NormalFit {
                    location: el.location.clone(),
                    fit,
                });
            }
            let m = measure_box(&mut ctx, &request, Some(w), Some(h));
            lines = m.lines;
            overflow = (m.height.ceil() as i64 - frame.cy).max(0);
        }
        if let Some(table) = tables.get(&el.location) {
            let size = table.measure(&mut ctx, Some(frame.cx as f64));
            let rows = table_rows(&size.rows, frame.cy);
            overflow = (rows.iter().sum::<i64>() - frame.cy).max(0);
            writes.push(Write::Table {
                location: el.location.clone(),
                columns: whole_emu(&size.columns, frame.cx),
                rows,
            });
        }
        elements.push(ElementInfo {
            key: key.clone(),
            frame,
            lines,
            overflow,
        });
    });
    for (key, location) in &plan.groups {
        if let Some(laid_frame) = laid.frames.get(key) {
            // A member that resizes to its text may reach past the box it was laid out in;
            // the group still holds every member.
            let mut frame = *laid_frame;
            for w in &writes {
                if let Write::Element {
                    location: member,
                    frame: m,
                } = w
                    && member.len() > location.len()
                    && member.starts_with(location)
                {
                    let bottom = (frame.y + frame.cy).max(m.y + m.cy);
                    let right = (frame.x + frame.cx).max(m.x + m.cx);
                    frame.x = frame.x.min(m.x);
                    frame.y = frame.y.min(m.y);
                    frame.cx = right - frame.x;
                    frame.cy = bottom - frame.y;
                }
            }
            writes.push(Write::Group {
                location: location.clone(),
                frame,
            });
        }
    }
    // The shapes at the top of a slide that ask the build to fit their text.
    if matches!(part, PartRef::Slide(_)) && !plan.fits.is_empty() {
        writes.extend(free::fit_requested(&scope, tree, &plan.fits, &mut ctx)?);
    }
    // The connectors between the shapes whose frames are known now.
    if !plan.routes.is_empty() {
        let routed = connectors::route_writes(&scope, tree, part, &plan.routes, &writes)?;
        writes.extend(routed);
    }
    // The sketched paths of the shapes whose frames are written now, at those frames.
    if !plan.sketches.is_empty() {
        let sketched = sketch::sketch_writes(&scope, tree, part, &plan.sketches, &writes)?;
        writes.extend(sketched);
    }
    let overlaps = overlaps(&elements);
    Ok((
        writes,
        PartInfo {
            part,
            elements,
            overlaps,
            grids: laid.grids.clone(),
            laid,
        },
    ))
}

pub(super) fn walk_leaves<'a>(
    node: &'a LayoutNode<PlanKey, Element>,
    f: &mut impl FnMut(&'a PlanKey, &'a Element),
) {
    match &node.kind {
        NodeKind::Leaf(el) => f(&node.key, el),
        NodeKind::Container(children) => {
            for c in children {
                walk_leaves(c, f);
            }
        }
    }
}

/// Gives each picture leaf its file's proportions, unless its props state one, and checks
/// that every leaf is where the plan says and is what it says.
/// Places each `Box` with an `area` at the frame its placeholder takes from the slide's
/// layout and master: absolutely, at that frame's position and size. An area whose
/// placeholder pairs with none keeps the `Box` where its own style puts it.
fn place_areas(
    node: &mut LayoutNode<PlanKey, Element>,
    areas: &BTreeMap<PlanKey, PlanArea>,
    scope: &Scope<'_>,
) -> Result<(), LayoutFailure> {
    let area = match areas.get(&node.key) {
        Some(area) => Some(area.get::<Area>().ok_or_else(|| {
            LayoutFailure::Layout(format!(
                "{:?}: an area that is no placeholder area",
                node.key
            ))
        })?),
        None => None,
    };
    if let Some(area) = area
        && let Some(ty) = p::PlaceholderType::from_token(&area.placeholder)
        && let Some(xfrm) = scope.placeholder_transform(ty, area.idx.map(i64::from))
    {
        let xfrm = xfrm.value;
        let off = xfrm.off.as_deref();
        let ext = xfrm.ext.as_deref();
        let (x, y) = off.map_or((0, 0), |o| (o.x.map_or(0, |v| v.0), o.y.map_or(0, |v| v.0)));
        let (cx, cy) = ext.map_or((0, 0), |e| {
            (e.cx.map_or(0, |v| v.0), e.cy.map_or(0, |v| v.0))
        });
        node.style.position = Position::Absolute;
        node.style.inset = TaffyRect {
            left: LengthPercentageAuto::length(x as f32),
            top: LengthPercentageAuto::length(y as f32),
            right: LengthPercentageAuto::auto(),
            bottom: LengthPercentageAuto::auto(),
        };
        node.style.size = Size {
            width: Dimension::length(cx as f32),
            height: Dimension::length(cy as f32),
        };
    }
    if let NodeKind::Container(children) = &mut node.kind {
        for c in children {
            place_areas(c, areas, scope)?;
        }
    }
    Ok(())
}

fn keep_proportions(
    node: &mut LayoutNode<PlanKey, Element>,
    scope: &Scope<'_>,
    tree: &p::GroupShape,
    part: PartRef,
    missing: &mut Option<LayoutFailure>,
) {
    match &mut node.kind {
        NodeKind::Leaf(el) => {
            let entry = entry_at(tree, &el.location);
            if entry.and_then(kind_of) != Some(el.kind) {
                missing.get_or_insert(LayoutFailure::Missing {
                    part,
                    location: el.location.clone(),
                });
                return;
            }
            if let Some(p::GroupShapeChoiceChoice::Pic(pic)) = entry {
                node.style.item_is_replaced = true;
                if node.style.aspect_ratio.is_none()
                    && let Some((w, h)) = picture_size(scope, pic).filter(|(_, h)| *h > 0.0)
                {
                    node.style.aspect_ratio = Some((w / h) as f32);
                }
            }
        }
        NodeKind::Container(children) => {
            for c in children {
                keep_proportions(c, scope, tree, part, missing);
            }
        }
    }
}

/// Every pair of laid-out elements whose frames share area.
fn overlaps(elements: &[ElementInfo]) -> Vec<(PlanKey, PlanKey)> {
    let mut out = Vec::new();
    for (i, a) in elements.iter().enumerate() {
        for b in &elements[i + 1..] {
            let (fa, fb) = (a.frame, b.frame);
            let x = (fa.x + fa.cx).min(fb.x + fb.cx) - fa.x.max(fb.x);
            let y = (fa.y + fa.cy).min(fb.y + fb.cy) - fa.y.max(fb.y);
            if x > 0 && y > 0 {
                out.push((a.key.clone(), b.key.clone()));
            }
        }
    }
    out
}
