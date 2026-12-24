//! `layout_report` and `typeslides layout`: every element of every slide's shape tree with its box,
//! its text measured at that box, its overlaps and how far it reaches past the slide, the
//! reasons it needs a picture to be judged, and each slide's structure fingerprint and
//! composition, in the deck's authoring unit (`docs/design/agent-authoring.md`, layout
//! report, structure fingerprint, when a render is needed). The masters' and layouts'
//! laid-out elements follow.

use crate::SlidesQueryError;
use std::collections::BTreeMap;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_doc::UnreadReason;
use typecore_font::{AppFonts, FontStep};
use typecore_layout::Frame;
use typecore_registry::layout::PlanKey;
use typecore_registry::sites::ShapeSite;
use typecore_registry::{Node, Source};
use typeslides_doc::{
    Autofit, Composition, DeckModel, ElementKind, ElementRecord, EmuBox, Inventory, Measured,
    PartInfo, RenderReason, SlideRecord, fingerprint_runs, slide_records_of,
};
use typeslides_registry::layout::PartRef;

use typecore_lang::QueryError;
use typecore_lang::{AuthoringUnit, EmuRect, Length, Rect, authoring_unit};

/// A part of the deck: a master, a slide layout or a slide, by its id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct PartName {
    /// `master`, `layout` or `slide`.
    pub kind: String,
    /// The master's or the layout's id, the slide's key.
    pub id: String,
}

/// What names a laid-out element: where it was written, its JSX key, and its place in
/// the part's layout tree, which tells apart the elements one JSX element makes in a loop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ElementName {
    pub source: Option<Source>,
    pub key: Option<String>,
    pub layout_path: Vec<usize>,
}

impl From<&PlanKey> for ElementName {
    fn from(key: &PlanKey) -> Self {
        ElementName {
            source: key.source.clone(),
            key: key.key.clone(),
            layout_path: key.path.clone(),
        }
    }
}

/// A face an element's text names, and the face it was measured in where another answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct FontUse {
    pub requested: String,
    pub substitute: Option<String>,
}

/// An element's text, measured at its final box.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct TextReport {
    /// The text rectangle: the box less its insets and its geometry's text rectangle.
    pub rect: Rect,
    /// The text's first 40 characters, paragraphs set apart by ` ¶ `, white space collapsed. A `…` follows a text cut short.
    pub excerpt: String,
    pub lines: usize,
    /// The lines the box holds: those that end within the text rectangle's height,
    /// counted from the first line's top to a pixel.
    pub capacity: usize,
    /// The lines past the capacity.
    pub overflow_lines: usize,
    /// How far the text runs past the bottom of the box.
    pub overflow: Length,
    /// The largest size a run states itself, in points; `None` where every size is
    /// inherited.
    pub authored_size: Option<f64>,
    /// The largest applied size, in points.
    pub applied_size: f64,
    /// Where the largest applied size was stated, where no run states its size: the part
    /// of the inheritance chain, as "slide layout `title-content`'s placeholder".
    pub size_from: Option<String>,
    /// The largest size drawn, in points: the applied size at the deck's autofit scale.
    pub autofit_size: f64,
    /// The largest size at which the text fits its box, in points, found by halving with
    /// the measurer; `None` where the text fits.
    pub fitting_size: Option<f64>,
    /// How the text fits its box: `none` (`a:noAutofit` or none stated), `shrink`
    /// (`a:normAutofit`) or `resize` (`a:spAutoFit`, the box grows to its text).
    pub autofit: String,
    pub fonts: Vec<FontUse>,
    /// The lines each paragraph takes, in order (`TextRecord::paragraph_lines`); read by
    /// `typeslides paginate`, not reported.
    #[serde(skip)]
    #[schemars(skip)]
    pub paragraph_lines: Vec<usize>,
}

/// A slide edge an element reaches past, and how far.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct OffSlide {
    /// `left`, `top`, `right` or `bottom`.
    pub edge: String,
    pub distance: Length,
}

/// One element of a slide's shape tree.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ElementReport {
    pub source: Option<Source>,
    pub key: Option<String>,
    /// The JSX element path of where it was written (`Deck[0]/Slide["intro"]/Box[1]`).
    pub path: Option<String>,
    /// The component it was written as.
    pub component: Option<String>,
    /// Its place in the shape tree: indices into the slide's tree, then a group's.
    pub location: Vec<usize>,
    /// `shape`, `picture`, `frame`, `connector`, `group` or `other`.
    pub kind: String,
    /// What placed it: `layout` (a `Box`, item props or a connector's route between the
    /// shapes it joins), `frame` (its own frame) or `placeholder` (the frame its placeholder
    /// inherits).
    pub placed_by: String,
    /// `type` and `idx` of a placeholder.
    pub placeholder: Option<(String, Option<i64>)>,
    pub frame: Option<Rect>,
    pub text: Option<TextReport>,
    pub off_slide: Vec<OffSlide>,
    /// `chart`, `smartart`, `picture-effect`, `transform`, `kept-warning`,
    /// `background-not-solid`.
    pub render_reasons: Vec<String>,
}

/// Two elements of a slide whose boxes overlap, the pairs the author placed together left
/// out (members of one `Box group`, a decoration without text the other covers whole).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Overlap {
    /// The two elements, by their index in the slide's elements, the lower first.
    pub first: usize,
    pub second: usize,
    pub width: Length,
    pub height: Length,
}

/// A track of a grid: where it starts and ends from the part's origin.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, JsonSchema)]
pub struct Track {
    pub start: Length,
    pub end: Length,
}

/// A grid container's tracks.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Grid {
    pub container: ElementName,
    pub columns: Vec<Track>,
    pub rows: Vec<Track>,
}

/// What a slide or a run of slides is made of.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CompositionReport {
    /// Library component calls by component name.
    pub library: BTreeMap<String, usize>,
    /// Shapes by preset geometry name.
    pub presets: BTreeMap<String, usize>,
    pub connectors: usize,
    pub charts: usize,
    pub tables: usize,
    pub pictures: usize,
    /// The lines of every element's text, summed.
    pub text_lines: usize,
    /// The elements of the slide's own shape tree, its title left out.
    pub groups: usize,
}

impl CompositionReport {
    /// Adds `other`'s counts to these.
    fn add(&mut self, other: &CompositionReport) {
        for (name, n) in &other.library {
            *self.library.entry(name.clone()).or_default() += n;
        }
        for (name, n) in &other.presets {
            *self.presets.entry(name.clone()).or_default() += n;
        }
        self.connectors += other.connectors;
        self.charts += other.charts;
        self.tables += other.tables;
        self.pictures += other.pictures;
        self.text_lines += other.text_lines;
        self.groups += other.groups;
    }
}

impl From<&Composition> for CompositionReport {
    fn from(c: &Composition) -> Self {
        CompositionReport {
            library: c.library.clone(),
            presets: c.presets.clone(),
            connectors: c.connectors,
            charts: c.charts,
            tables: c.tables,
            pictures: c.pictures,
            text_lines: c.text_lines,
            groups: c.groups,
        }
    }
}

/// A slide's structure fingerprint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct FingerprintReport {
    /// The top-level layout (the slide root and each top-level `Box`: display, direction,
    /// grid tracks, children), the library components used and the filled placeholders'
    /// types, as one line.
    pub description: String,
    /// The FNV-1a 64-bit hash of the description, as 16 hexadecimal digits.
    pub hash: String,
}

/// One slide's layout.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct SlideReport {
    pub key: String,
    /// The id of its slide layout.
    pub layout: String,
    /// Every element of its shape tree, in drawing order.
    pub elements: Vec<ElementReport>,
    pub overlaps: Vec<Overlap>,
    pub grids: Vec<Grid>,
    pub fingerprint: FingerprintReport,
    pub composition: CompositionReport,
    /// How many of its elements carry a render reason.
    pub to_render: usize,
}

/// A laid-out element of a master or a slide layout.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct PartElement {
    #[serde(flatten)]
    pub name: ElementName,
    pub frame: Rect,
    /// The lines its text takes at its frame; zero for an element with no text.
    pub lines: usize,
    /// How far its text runs past the bottom of its frame; zero where it fits.
    pub overflow: Length,
}

/// The layout of a master or a slide layout: what its `Box`es placed.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct PartReport {
    pub part: PartName,
    pub elements: Vec<PartElement>,
    pub grids: Vec<Grid>,
}

/// A run of two or more consecutive slides of one structure fingerprint.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct FingerprintRun {
    pub first: String,
    pub last: String,
    pub slides: usize,
    pub hash: String,
    /// The run's slides' compositions, summed.
    pub composition: CompositionReport,
}

/// A font of the deck that could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct UnreadFont {
    pub typeface: Option<String>,
    /// The relationship id of an embedded face, or the deck path of a file under `fonts/`.
    pub source: String,
    /// `missing`, `compressed`, `malformed`, `not-a-font`, `not-enabled`, `bare` or
    /// `too-large`.
    pub reason: String,
}

/// A family the deck's text asked for that something other than its own face answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Substitution {
    pub requested: String,
    /// The step of the font chain that answered: `theme-script`, `listed`, `mapped`,
    /// `cjk-fallback`, `system`, `last-resort` or `unresolved`.
    pub step: String,
    /// The face the text was measured in; `None` where nothing answered.
    pub used: Option<String>,
}

/// A family the deck names that slides were laid out in with a face installed on the machine,
/// read only where the faces installed on it are turned on (`typeslides --system-fonts`): what
/// another machine may lay out otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct InstalledFont {
    /// The family the deck named.
    pub family: String,
    /// The family of the installed face it was laid out in.
    pub face: String,
    /// The SHA-256 of the face's file, in hexadecimal.
    pub sha256: String,
    /// The keys of the slides laid out in it, in deck order.
    pub slides: Vec<String>,
}

/// The layout report of a deck.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct LayoutReport {
    pub unit: AuthoringUnit,
    pub measured: Measured,
    pub slides: Vec<SlideReport>,
    /// The masters and layouts whose `Box`es placed anything.
    pub parts: Vec<PartReport>,
    /// The runs of consecutive slides that share one structure fingerprint; empty where the
    /// report holds `selected` slides only, since a run is read across every slide.
    pub runs: Vec<FingerprintRun>,
    /// The composition of every slide the report holds, summed.
    pub composition: CompositionReport,
    pub unread_fonts: Vec<UnreadFont>,
    pub substitutions: Vec<Substitution>,
    /// The families laid out in faces installed on the machine; empty unless those are read.
    pub installed: Vec<InstalledFont>,
    /// The keys of the slides the report was asked for (`typeslides layout --slide`), in deck order;
    /// empty, and left out, where it holds every slide. Each slide's report is the one the
    /// whole deck's report gives it, and the masters, the layouts and the fonts are the deck's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub selected: Vec<String>,
}

impl LayoutReport {
    /// The report of the slides keyed `keys` alone, as [`LayoutReport::selected`] describes;
    /// a key no slide has is an [`SlidesQueryError::UnknownSlide`].
    pub fn of_slides(mut self, keys: &[String]) -> Result<LayoutReport, QueryError> {
        if let Some(key) = keys
            .iter()
            .find(|key| !self.slides.iter().any(|s| &s.key == *key))
        {
            return Err(SlidesQueryError::UnknownSlide {
                key: key.clone(),
                slides: self.slides.iter().map(|s| s.key.clone()).collect(),
            }
            .error());
        }
        self.slides.retain(|s| keys.contains(&s.key));
        self.selected = self.slides.iter().map(|s| s.key.clone()).collect();
        self.runs.clear();
        self.composition = CompositionReport::default();
        for s in &self.slides {
            self.composition.add(&s.composition);
        }
        Ok(self)
    }
}

fn rect(frame: &Frame, unit: AuthoringUnit) -> Rect {
    Rect::new(
        EmuRect {
            x: frame.x,
            y: frame.y,
            cx: frame.cx,
            cy: frame.cy,
        },
        unit,
    )
}

fn emu_rect(b: EmuBox, unit: AuthoringUnit) -> Rect {
    Rect::new(
        EmuRect {
            x: b.x,
            y: b.y,
            cx: b.w,
            cy: b.h,
        },
        unit,
    )
}

fn part_name(built: &Built, part: &PartRef) -> PartName {
    let deck_model = DeckModel::of(built);
    let deck = &deck_model.deck;
    let (kind, id) = match *part {
        PartRef::Master(m) => ("master", deck.masters.get(m).map(|m| m.key.clone())),
        PartRef::Layout { master, layout } => (
            "layout",
            deck.masters
                .get(master)
                .and_then(|m| m.layouts.get(layout))
                .map(|l| l.key.clone()),
        ),
        PartRef::Slide(s) => ("slide", deck.slides.get(s).map(|s| s.key.clone())),
        PartRef::NotesMaster => ("notesMaster", None),
        PartRef::HandoutMaster => ("handoutMaster", None),
    };
    PartName {
        kind: kind.to_string(),
        id: id.unwrap_or_default(),
    }
}

fn grids(info: &PartInfo, unit: AuthoringUnit) -> Vec<Grid> {
    let tracks = |spans: &[(i64, i64)]| -> Vec<Track> {
        spans
            .iter()
            .map(|(start, end)| Track {
                start: Length::new(*start, unit),
                end: Length::new(*end, unit),
            })
            .collect()
    };
    info.grids
        .iter()
        .map(|(key, g)| Grid {
            container: key.into(),
            columns: tracks(&g.columns),
            rows: tracks(&g.rows),
        })
        .collect()
}

fn part_report(built: &Built, info: &PartInfo, unit: AuthoringUnit) -> PartReport {
    PartReport {
        part: part_name(built, &info.part),
        elements: info
            .elements
            .iter()
            .map(|e| PartElement {
                name: ElementName::from(&e.key),
                frame: rect(&e.frame, unit),
                lines: e.lines,
                overflow: Length::new(e.overflow, unit),
            })
            .collect(),
        grids: grids(info, unit),
    }
}

fn kind(k: ElementKind) -> &'static str {
    match k {
        ElementKind::Shape => "shape",
        ElementKind::Picture => "picture",
        ElementKind::Frame => "frame",
        ElementKind::Connector => "connector",
        ElementKind::Group => "group",
        ElementKind::Other => "other",
    }
}

fn render_reason(r: RenderReason) -> &'static str {
    match r {
        RenderReason::Chart => "chart",
        RenderReason::Smartart => "smartart",
        RenderReason::PictureEffect => "picture-effect",
        RenderReason::Transform => "transform",
        RenderReason::KeptWarning => "kept-warning",
        RenderReason::BackgroundNotSolid => "background-not-solid",
    }
}

fn element(e: &ElementRecord, unit: AuthoringUnit) -> ElementReport {
    let placed_by = if e.laid_out {
        "layout"
    } else if e.placeholder.is_some() && !e.own_frame {
        "placeholder"
    } else {
        "frame"
    };
    let site = e.site.as_ref();
    ElementReport {
        source: site.and_then(|s| s.site.source.clone()),
        key: site
            .and_then(|s| s.site.element.as_ref())
            .and_then(|el| el.key.clone()),
        path: site
            .and_then(|s| s.site.element.as_ref())
            .filter(|el| !el.path.is_empty())
            .map(|el| el.path.to_string()),
        component: site.map(|s| s.component.clone()),
        location: e.location.clone(),
        kind: kind(e.kind).to_string(),
        placed_by: placed_by.to_string(),
        placeholder: e.placeholder.clone(),
        frame: e.frame.map(|f| emu_rect(f, unit)),
        text: e.text.as_ref().map(|t| TextReport {
            rect: emu_rect(t.rect, unit),
            excerpt: t.excerpt.clone(),
            lines: t.lines,
            capacity: t.capacity,
            overflow_lines: t.lines.saturating_sub(t.capacity),
            overflow: Length::new(t.overflow, unit),
            authored_size: t.authored_size,
            applied_size: t.applied_size,
            size_from: t.size_from.clone(),
            autofit_size: t.autofit_size,
            fitting_size: t.fitting_size,
            paragraph_lines: t.paragraph_lines.clone(),
            autofit: match t.autofit {
                Autofit::None => "none",
                Autofit::Shrink => "shrink",
                Autofit::Resize => "resize",
            }
            .to_string(),
            fonts: t
                .fonts
                .iter()
                .map(|f| FontUse {
                    requested: f.requested.clone(),
                    substitute: f.substitute.clone(),
                })
                .collect(),
        }),
        off_slide: e
            .off_slide
            .iter()
            .map(|(edge, d)| OffSlide {
                edge: (*edge).to_string(),
                distance: Length::new(*d, unit),
            })
            .collect(),
        render_reasons: e
            .render_reasons
            .iter()
            .map(|r| render_reason(*r).to_string())
            .collect(),
    }
}

fn hash(h: u64) -> String {
    format!("{h:016x}")
}

fn slide_report(built: &Built, record: &SlideRecord, unit: AuthoringUnit) -> SlideReport {
    let laid = DeckModel::of(built)
        .layout
        .parts
        .iter()
        .find(|p| p.part == PartRef::Slide(record.index));
    SlideReport {
        key: record.key.clone(),
        layout: record.layout.clone(),
        elements: record.elements.iter().map(|e| element(e, unit)).collect(),
        overlaps: record
            .overlaps
            .iter()
            .map(|o| Overlap {
                first: o.first,
                second: o.second,
                width: Length::new(o.width, unit),
                height: Length::new(o.height, unit),
            })
            .collect(),
        grids: laid.map(|p| grids(p, unit)).unwrap_or_default(),
        fingerprint: FingerprintReport {
            description: record.fingerprint.description.clone(),
            hash: hash(record.fingerprint.hash),
        },
        composition: (&record.fingerprint.composition).into(),
        to_render: record.to_render(),
    }
}

fn reason(r: UnreadReason) -> &'static str {
    match r {
        UnreadReason::Missing => "missing",
        UnreadReason::Compressed => "compressed",
        UnreadReason::Malformed => "malformed",
        UnreadReason::NotAFont => "not-a-font",
        UnreadReason::NotEnabled => "not-enabled",
        UnreadReason::Bare => "bare",
        UnreadReason::TooLarge => "too-large",
    }
}

fn step(s: FontStep) -> &'static str {
    match s {
        FontStep::Supplied => "supplied",
        FontStep::Installed => "installed",
        FontStep::ThemeScript => "theme-script",
        FontStep::Mapped => "mapped",
        FontStep::CjkFallback => "cjk-fallback",
        FontStep::Listed => "listed",
        FontStep::System => "system",
        FontStep::LastResort => "last-resort",
        FontStep::Unresolved => "unresolved",
    }
}

/// The keys of the slides of `built` that hold an element whose tag starts at
/// `file:line:column`, in deck order: the slides whose layout reports name that source. Reads
/// where the build recorded each element, and measures nothing.
pub fn slides_with_source(built: &Built, file: &str, line: u32, column: u32) -> Vec<String> {
    let here = |site: &ShapeSite| {
        site.site
            .source
            .as_ref()
            .is_some_and(|s| s.line == line && s.column == column && s.file == file)
    };
    DeckModel::of(built)
        .deck
        .slides
        .iter()
        .enumerate()
        .filter(|(at, _)| built.sites.unit_run(*at).iter().any(here))
        .map(|(_, slide)| slide.key.clone())
        .collect()
}

/// The layout report of a built deck: `tree` is what its sources evaluated to, which
/// names the unit its lengths are written in; `files` are the deck's files and `fonts` the
/// app font set its text is measured in, by estimate where none is given.
pub fn layout_report(
    built: &Built,
    tree: &Node,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
) -> LayoutReport {
    layout_report_of(built, tree, &Inventory::read(built, files, fonts))
}

/// [`layout_report`] with the deck's slides already read (`inventory`, of `built`).
pub fn layout_report_of(built: &Built, tree: &Node, inventory: &Inventory<'_>) -> LayoutReport {
    let unit = authoring_unit(tree);
    let deck_model = DeckModel::of(built);
    let info = &deck_model.layout;
    let records = slide_records_of(inventory);
    let mut total = Composition::default();
    for r in &records {
        total.add(&r.fingerprint.composition);
    }
    LayoutReport {
        unit,
        measured: if info.estimated {
            Measured::Estimate
        } else {
            Measured::Faces
        },
        slides: records
            .iter()
            .map(|r| slide_report(built, r, unit))
            .collect(),
        parts: info
            .parts
            .iter()
            .filter(|p| !matches!(p.part, PartRef::Slide(_)))
            .map(|p| part_report(built, p, unit))
            .collect(),
        runs: fingerprint_runs(&records)
            .iter()
            .map(|r| FingerprintRun {
                first: r.first.clone(),
                last: r.last.clone(),
                slides: r.slides,
                hash: hash(r.hash),
                composition: (&r.composition).into(),
            })
            .collect(),
        composition: (&total).into(),
        unread_fonts: info
            .unread_faces
            .iter()
            .map(|f| UnreadFont {
                typeface: f.typeface.clone(),
                source: f.source.clone(),
                reason: reason(f.reason).to_string(),
            })
            .collect(),
        substitutions: info
            .substitutions
            .iter()
            .map(|s| Substitution {
                requested: s.requested.clone(),
                step: step(s.step).to_string(),
                used: s.used.clone(),
            })
            .collect(),
        installed: info
            .installed
            .iter()
            .map(|u| InstalledFont {
                family: u.family.clone(),
                face: u.face.clone(),
                sha256: u.file.iter().map(|b| format!("{b:02x}")).collect(),
                slides: u
                    .slides
                    .iter()
                    .filter_map(|s| {
                        deck_model
                            .deck
                            .slides
                            .get(*s)
                            .map(|slide| slide.key.clone())
                    })
                    .collect(),
            })
            .collect(),
        selected: Vec::new(),
    }
}
