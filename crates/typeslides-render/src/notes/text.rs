//! A slide's speaker notes as pages of text alone: the slide's number at
//! the top right, a rule under it, and the note's text, as many pages as
//! the text needs (SlideGlance 1's `notes.rs`).
//!
//! The page carries no picture of the slide: in a deck exported to PDF the
//! slide is the page before its notes, so a thumbnail is a smaller copy of
//! the page the reader has just turned past. A long note is neither cut nor
//! shrunk: it is wrapped once, its lines dealt out by how many fit, and each
//! page drawn from its own lines alone, so a page holds the text it shows
//! and no other. The number is the slide's in its deck. A note that is
//! empty is still a page, carrying the number and the rule.
//!
//! The page for a notes page as PowerPoint prints it, from the notes master
//! and the notes page's own shapes, is [`super::render_notes_page`].

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, DisplayList, Fill, FillRule, Group, Item, NodeKey, Paint, Path, PathItem, Rect,
};
use typecore_font::text_model::{
    BodyProperties, Paragraph, ParagraphAlignment, ParagraphProperties, RunProperties, TextBody,
    TextRun, VerticalAnchor, WrapMode,
};
use typecore_model::schema::a;
use typecore_text::applied::{ParagraphPaint, RunPaint, TextFill};
use typecore_text::body::{MeasureConstraint, MeasureContext, TextRequest};
use typecore_text::drawn::frame::ShapeBox;
use typecore_text::get_default_line_height_ratio;
use typecore_units::{Emu, Pt};
use typeslides_model::deck::Deck;
use typeslides_model::resolve::{ResolveError, Scope};
use typeslides_model::schema::p;
use typeslides_text::applied::deck_kinsoku;

use super::page::notes_size;
use crate::deck_resources::DeckResources;
use crate::resolve_failure;
use crate::slide::deck_renderer;
use crate::slide::fields::slide_fields;
use crate::slide::{Place, RenderOptions, Rendered, Renderer, TextAt};
use typecore_render::error::RenderError;
use typecore_render::text::{BodyInput, TextState, body_items, measuring};

/// px per pt at 96 dpi.
const PX_PER_PT: f64 = 96.0 / 72.0;

/// The grey the slide's number and the rule under it are drawn in: legible,
/// and plainly not part of the note.
const RULE_GREY: u8 = 0x99;

/// A line break inside a paragraph of the notes text (`a:br`), as the text model writes one.
const LINE_BREAK: &str = "\u{b}";

/// How far under the number the rule sits, in pt.
const RULE_GAP_PT: f64 = 6.0;

/// The rule's thickness, in pt.
const RULE_THICKNESS_PT: f64 = 0.75;

/// How far under the rule the text starts, in pt.
const TEXT_GAP_PT: f64 = 12.0;

/// How tall a line of the number is, as a share of its size.
const FOLIO_LINE_RATIO: f64 = 1.2;

/// How a page of notes text is set.
#[derive(Debug, Clone, PartialEq)]
pub struct NotesTextOptions {
    /// The margin round the page, in pt.
    pub margin_pt: f64,
    /// The size the text is set at, in pt.
    pub font_size_pt: f64,
    /// The size the slide's number is set at, in pt.
    pub folio_size_pt: f64,
    /// The family the page is set in. A page that names none is set in
    /// whatever the font chain answers for a run naming no face.
    pub font_family: Option<String>,
    /// The family its East Asian characters are set in.
    pub font_family_ea: Option<String>,
}

impl Default for NotesTextOptions {
    fn default() -> Self {
        Self {
            margin_pt: 36.0,
            font_size_pt: 12.0,
            folio_size_pt: 10.0,
            font_family: None,
            font_family_ea: None,
        }
    }
}

/// The text of a notes page: the paragraphs of its shapes but the slide
/// number placeholder, each paragraph's runs and fields joined with a line
/// break as `\u{b}`, empty paragraphs left out, the paragraphs joined by line
/// feeds and the whole trimmed; `None` where that leaves nothing (SlideGlance 1's
/// `parse_notes_text`).
#[must_use]
pub fn notes_text(notes: &p::NotesSlide) -> Option<String> {
    let mut paragraphs = Vec::new();
    if let Some(tree) = notes.c_sld.as_deref().and_then(|c| c.sp_tree.as_deref()) {
        collect(tree, &mut paragraphs);
    }
    let joined = paragraphs.join("\n");
    let trimmed = joined.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// The non-empty paragraphs of the shapes of `group`, groups entered.
fn collect(group: &p::GroupShape, out: &mut Vec<String>) {
    for child in &group.choice {
        match child {
            p::GroupShapeChoiceChoice::Sp(s) => {
                let number = s
                    .nv_sp_pr
                    .as_deref()
                    .and_then(|nv| nv.nv_pr.as_deref())
                    .and_then(|nv| nv.ph.as_deref())
                    .is_some_and(|ph| ph.type_ == Some(p::PlaceholderType::SldNum));
                if number {
                    continue;
                }
                for para in s.tx_body.iter().flat_map(|b| &b.p) {
                    let text: String = para
                        .choice
                        .iter()
                        .filter_map(|c| match c {
                            a::TextParagraphChoiceChoice::R(r) => r.t.as_deref(),
                            a::TextParagraphChoiceChoice::Fld(f) => f.t.as_deref(),
                            // A line break stays one: the pane breaks the line there, and a
                            // search does not run across it.
                            a::TextParagraphChoiceChoice::Br(_) => Some(LINE_BREAK),
                            a::TextParagraphChoiceChoice::M(_) => None,
                        })
                        .collect();
                    if !text.is_empty() {
                        out.push(text);
                    }
                }
            }
            p::GroupShapeChoiceChoice::GrpSp(g) => collect(g, out),
            _ => {}
        }
    }
}

/// Where a page's parts sit, in pt from its top left.
struct Layout {
    column: f64,
    folio_height: f64,
    text_top: f64,
    text_height: f64,
}

impl NotesTextOptions {
    fn layout(&self, (width, height): (f64, f64)) -> Layout {
        let (width_pt, height_pt) = (width / PX_PER_PT, height / PX_PER_PT);
        let folio_height = self.folio_size_pt * FOLIO_LINE_RATIO;
        let text_top =
            self.margin_pt + folio_height + RULE_GAP_PT + RULE_THICKNESS_PT + TEXT_GAP_PT;
        Layout {
            column: (width_pt - 2.0 * self.margin_pt).max(0.0),
            folio_height,
            text_top,
            text_height: (height_pt - self.margin_pt - text_top).max(0.0),
        }
    }

    /// One paragraph of `text` at `size_pt` in the families the options name:
    /// one run, and a run of its own for each line break (`\u{b}`) it holds.
    fn paragraph(
        &self,
        text: &str,
        size_pt: f64,
        alignment: Option<ParagraphAlignment>,
    ) -> Paragraph {
        let properties = RunProperties {
            font_size: Some(Pt::new(size_pt)),
            font_family: self.font_family.clone(),
            font_family_ea: self.font_family_ea.clone(),
            ..RunProperties::default()
        };
        let run = |text: &str| TextRun {
            text: text.to_owned(),
            properties: properties.clone(),
            field_type: None,
        };
        let mut runs = Vec::new();
        for (n, piece) in text.split(LINE_BREAK).enumerate() {
            // A break is a run of a line feed, as a slide's `a:br` is.
            if n > 0 {
                runs.push(run("\n"));
            }
            if !piece.is_empty() || text.is_empty() {
                runs.push(run(piece));
            }
        }
        Paragraph {
            runs,
            properties: ParagraphProperties {
                alignment,
                ..ParagraphProperties::default()
            },
            end_para_run_properties: None,
        }
    }
}

/// A body of `paragraphs` with no insets, wrapped at its box and held at the
/// top.
fn body(paragraphs: Vec<Paragraph>) -> TextBody {
    TextBody {
        paragraphs,
        body_properties: BodyProperties {
            anchor: VerticalAnchor::T,
            margin_left: Emu::new(0),
            margin_right: Emu::new(0),
            margin_top: Emu::new(0),
            margin_bottom: Emu::new(0),
            wrap: WrapMode::Square,
            ..BodyProperties::default()
        },
    }
}

/// The pages of text the notes of the slide at `index` take, at the notes
/// page's size (`p:notesSz`, PowerPoint's 7.5 by 10 in where the deck states
/// none). Without fonts each page carries its number's place and the rule,
/// and the text is reported in [`Rendered::not_drawn`].
///
/// # Errors
///
/// a [`RenderError::Product`] failure to resolve when the slide is not in the deck, and the
/// errors of [`crate::render_slide`].
pub fn render_notes_text(
    deck: &Deck,
    index: usize,
    page: &NotesTextOptions,
    options: &RenderOptions<'_>,
) -> Result<Vec<Rendered>, RenderError> {
    let slide = deck
        .slides
        .get(index)
        .ok_or(resolve_failure(ResolveError::NoSlide(index)))?;
    let scope = Scope::slide(deck, index).map_err(resolve_failure)?;
    let text = slide
        .notes
        .as_ref()
        .and_then(|n| notes_text(&n.notes))
        .unwrap_or_default();
    let size = notes_size(deck);
    let layout = page.layout(size);
    let fields = slide_fields(deck, index, options.timestamp);
    let source: Vec<Paragraph> = text
        .split('\n')
        .map(|line| page.paragraph(line.trim_end_matches('\r'), page.font_size_pt, None))
        .collect();
    let (lines, per_page) = match options.text {
        Some(fonts) if !text.trim().is_empty() => {
            let state = TextState::new(fonts, deck_kinsoku(&deck.presentation), fields);
            measuring(&state, &scope.theme(), |ctx| {
                let lines =
                    wrapped_lines(&source, layout.column * PX_PER_PT, page.font_size_pt, ctx);
                let ratio = get_default_line_height_ratio(&body(source.clone()), ctx.fonts());
                (
                    lines,
                    lines_per_page(layout.text_height, page.font_size_pt, ratio),
                )
            })
        }
        _ => (Vec::new(), 1),
    };
    let chunks: Vec<&[String]> = if lines.is_empty() {
        vec![&[]]
    } else {
        lines.chunks(per_page).collect()
    };
    let key = format!("notes:{}", slide.key);
    let grey = ResolvedColor::new(Rgb::new(RULE_GREY, RULE_GREY, RULE_GREY), 1.0);
    let mut pages = Vec::with_capacity(chunks.len());
    for chunk in chunks {
        let resources = DeckResources(deck);
        let mut r = deck_renderer(
            deck,
            &resources,
            scope.palette()?,
            DisplayList::new(size.0, size.1)?,
            options,
            fields,
        );
        let mut items = vec![Item::Path(PathItem::filled(
            Path::rect(Rect::new(0.0, 0.0, size.0, size.1))?,
            Fill {
                paint: Paint::Solid(ResolvedColor::new(Rgb::new(0xFF, 0xFF, 0xFF), 1.0)),
                rule: FillRule::NonZero,
            },
        ))];
        let m = page.margin_pt;
        // The slide's number alone, with no word beside it: a word here would
        // have to be in some one language.
        let folio = body(vec![page.paragraph(
            &fields.slide_number.to_string(),
            page.folio_size_pt,
            Some(ParagraphAlignment::R),
        )]);
        let folio_paint = ParagraphPaint {
            runs: vec![RunPaint {
                fill: Some(TextFill::Solid(grey)),
                ..RunPaint::default()
            }],
            ..ParagraphPaint::default()
        };
        items.extend(text_box(
            &mut r,
            &scope,
            (folio, vec![folio_paint]),
            None,
            (m, m, layout.column, layout.folio_height),
            &format!("{key}/folio"),
        )?);
        // The rule, a filled rectangle: it belongs to the page rather than
        // outlining anything on it.
        let mut rule = Group::new(vec![Item::Path(PathItem::filled(
            Path::rect(Rect::new(
                m * PX_PER_PT,
                (m + layout.folio_height + RULE_GAP_PT) * PX_PER_PT,
                layout.column * PX_PER_PT,
                RULE_THICKNESS_PT * PX_PER_PT,
            ))?,
            Fill {
                paint: Paint::Solid(grey),
                rule: FillRule::NonZero,
            },
        ))]);
        rule.key = Some(NodeKey::new(format!("{key}/rule"))?);
        items.push(Item::Group(rule));
        if !chunk.is_empty() || (lines.is_empty() && !text.trim().is_empty()) {
            let paragraphs: Vec<Paragraph> = if chunk.is_empty() {
                source.clone()
            } else {
                chunk
                    .iter()
                    .map(|line| page.paragraph(line, page.font_size_pt, None))
                    .collect()
            };
            let paints = vec![ParagraphPaint::default(); paragraphs.len()];
            items.extend(text_box(
                &mut r,
                &scope,
                (body(paragraphs), paints),
                None,
                (m, layout.text_top, layout.column, layout.text_height),
                &format!("{key}/text"),
            )?);
        }
        pages.push(r.finish(items)?);
    }
    Ok(pages)
}

/// How the notes pane sets a slide's notes: one column as wide as the pane,
/// as tall as the notes need.
#[derive(Debug, Clone, PartialEq)]
pub struct NotesPaneOptions {
    /// The pane's width, in px.
    pub width: f64,
    /// The space between the pane's edges and the text, in px.
    pub inset: f64,
    /// The size the text is set at, in pt.
    pub font_size_pt: f64,
    /// The family the text is set in. A pane that names none is set in
    /// whatever the font chain answers for a run naming no face.
    pub font_family: Option<String>,
    /// The family its East Asian characters are set in.
    pub font_family_ea: Option<String>,
    /// The colour every word is drawn in, whatever colour the notes state:
    /// PowerPoint's notes pane draws its text in the pane's own text colour
    /// (white on the dark pane, every run colour alike). `None` draws the
    /// text in the colour the run resolves to.
    pub colour: Option<ResolvedColor>,
}

/// The notes of the slide at `index` as the notes pane shows them: the
/// notes' text ([`notes_text`]) wrapped once at the pane's width, every
/// paragraph in one column, on a list as wide as the pane and as tall as the
/// text with its insets. The words' boxes are recorded whatever `options`
/// says ([`Rendered::text`]), so [`typecore_render::boxes::text::SlideText`] finds a
/// query in the notes with the boxes the pane highlights and the excerpts a
/// list of results shows, as it does on a slide. The text is keyed
/// `notes:<slide key>/text`. A slide without notes gives a list `inset`
/// twice tall that draws nothing; without fonts the text is reported in
/// [`Rendered::not_drawn`].
///
/// # Errors
///
/// a [`RenderError::Product`] failure to resolve when the slide is not in the deck, and the
/// errors of [`crate::render_slide`].
pub fn render_notes_pane(
    deck: &Deck,
    index: usize,
    pane: &NotesPaneOptions,
    options: &RenderOptions<'_>,
) -> Result<Rendered, RenderError> {
    let slide = deck
        .slides
        .get(index)
        .ok_or(resolve_failure(ResolveError::NoSlide(index)))?;
    let scope = Scope::slide(deck, index).map_err(resolve_failure)?;
    let text = slide
        .notes
        .as_ref()
        .and_then(|n| notes_text(&n.notes))
        .unwrap_or_default();
    let options = RenderOptions {
        text_geometry: true,
        ..*options
    };
    let page = NotesTextOptions {
        font_size_pt: pane.font_size_pt,
        font_family: pane.font_family.clone(),
        font_family_ea: pane.font_family_ea.clone(),
        ..NotesTextOptions::default()
    };
    let column = (pane.width - 2.0 * pane.inset).max(0.0);
    let fields = slide_fields(deck, index, options.timestamp);
    let source: Vec<Paragraph> = text
        .split('\n')
        .map(|line| page.paragraph(line.trim_end_matches('\r'), page.font_size_pt, None))
        .collect();
    let text_height = match options.text {
        Some(fonts) if !text.is_empty() => {
            let state = TextState::new(fonts, deck_kinsoku(&deck.presentation), fields);
            measuring(&state, &scope.theme(), |ctx| {
                let lines = wrapped_lines(&source, column, page.font_size_pt, ctx);
                let ratio = get_default_line_height_ratio(&body(source.clone()), ctx.fonts());
                lines.len() as f64 * page.font_size_pt * ratio * PX_PER_PT
            })
        }
        _ => 0.0,
    };
    let height = text_height + 2.0 * pane.inset;
    let resources = DeckResources(deck);
    let mut r = deck_renderer(
        deck,
        &resources,
        scope.palette()?,
        DisplayList::new(pane.width, height)?,
        &options,
        fields,
    );
    let mut items = Vec::new();
    if !text.is_empty() {
        let paints = vec![ParagraphPaint::default(); source.len()];
        let colour = pane.colour;
        let recolour = move |_: TextAt, stated: ResolvedColor| colour.unwrap_or(stated);
        items.extend(text_box(
            &mut r,
            &scope,
            (body(source), paints),
            pane.colour
                .is_some()
                .then_some(&recolour as &dyn Fn(TextAt, ResolvedColor) -> ResolvedColor),
            (
                pane.inset / PX_PER_PT,
                pane.inset / PX_PER_PT,
                column / PX_PER_PT,
                text_height / PX_PER_PT,
            ),
            &format!("notes:{}/text", slide.key),
        )?);
    }
    r.finish(items)
}

/// `body` painted with `paints`, drawn in a box `(x, y, w, h)` pt, as one
/// group keyed `key`; nothing where it draws nothing.
fn text_box<'p>(
    r: &mut Renderer<'_>,
    scope: &Scope<'p>,
    (body, paints): (TextBody, Vec<ParagraphPaint<'p>>),
    recolour: Option<&dyn Fn(TextAt, ResolvedColor) -> ResolvedColor>,
    (x, y, w, h): (f64, f64, f64, f64),
    key: &str,
) -> Result<Option<Item>, RenderError> {
    let at = Affine::translate(x * PX_PER_PT, y * PX_PER_PT);
    let place = Place {
        to_page: at,
        ancestors: Vec::new(),
        stroke_scale: 1.0,
        scene: None,
    };
    let mut notes = Vec::new();
    let drawn = body_items(
        r,
        &scope.theme(),
        BodyInput {
            body,
            paints: &paints,
            frame: ShapeBox {
                width: w * PX_PER_PT,
                height: h * PX_PER_PT,
                rotation: 0.0,
                flip_v: false,
            },
            place: &place,
            box_to_page: place.to_page,
            rels: &[],
            is_table_cell: false,
            ranges: None,
            recolour,
        },
        &mut notes,
    )?;
    r.notes(key, notes)?;
    let Some(drawn) = drawn else {
        return Ok(None);
    };
    if let Some(geometry) = drawn.geometry {
        // The words' group is the element's own, placed by `at` and the
        // body's frame: inside it the boxes stand as they are.
        r.record_text(key, None, Affine::IDENTITY, geometry);
    }
    let Some(item) = drawn.item else {
        return Ok(None);
    };
    let mut group = Group::new(vec![item]);
    group.transform = at.then(drawn.to_shape);
    group.key = Some(NodeKey::new(key)?);
    Ok(Some(Item::Group(group)))
}

/// Every line `paragraphs` wrap to in a column `column` px wide, in order, as
/// that line's text; a paragraph with no text still takes its line.
fn wrapped_lines(
    paragraphs: &[Paragraph],
    column: f64,
    size_pt: f64,
    ctx: &mut MeasureContext<'_>,
) -> Vec<String> {
    let mut out = Vec::new();
    for paragraph in paragraphs {
        let request = TextRequest::new(vec![paragraph.clone()], Pt::new(size_pt));
        let measured = ctx.measure_text(
            &request,
            MeasureConstraint {
                width: Some(column),
                height: None,
            },
        );
        let chars: Vec<char> = paragraph.runs.iter().flat_map(|r| r.text.chars()).collect();
        if measured.lines.is_empty() {
            out.push(String::new());
        }
        for line in &measured.lines {
            let (start, end) = (
                line.line.start.min(chars.len()),
                line.line.end.min(chars.len()),
            );
            // A line ends at its break, which each page's paragraph per line already makes.
            out.push(
                chars[start..end.max(start)]
                    .iter()
                    .filter(|c| **c != '\n')
                    .collect(),
            );
        }
    }
    out
}

/// How many lines a page `text_height_pt` tall holds, at least one, so a box
/// too short for one line still makes progress.
fn lines_per_page(text_height_pt: f64, size_pt: f64, ratio: f64) -> usize {
    let line = size_pt * ratio;
    if line <= 0.0 || !line.is_finite() {
        return 1;
    }
    let fits = (text_height_pt / line).floor();
    if fits.is_finite() && fits >= 1.0 {
        fits as usize
    } else {
        1
    }
}
