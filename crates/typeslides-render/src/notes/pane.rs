//! A slide's notes as the notes pane under the slide shows them (PowerPoint 16.114에서 측정):
//! the paragraphs of the notes page's body placeholder, one column as wide as the pane, with
//! their bold, italic and underline, their bullets and indents, their alignment across the
//! column, their leading spaces and their empty paragraphs, all at the pane's one size, in the
//! pane's faces and in the pane's one colour. Run colour, run size and run face are not drawn.
//!
//! The words are keyed as the notes page keys its body placeholder (`notes:<slide key>/<place>`)
//! and counted as it counts them, so a caret, a selection, an input method's composition, a
//! find's hit and a replace stand at the same characters in the pane and on the notes page, and
//! a letter typed in either is the same edit of the slide's `Notes` paragraphs.

use typecore_color::ResolvedColor;
use typecore_draw::DisplayList;
use typecore_model::schema::a;
use typecore_ooxml::Element;
use typecore_ooxml::value::{Emu, FontSize};
use typecore_render::element_style::{Composing, ElementStyle};
use typecore_render::error::RenderError;
use typecore_render::shape;
use typeslides_model::deck::{Deck, Notes};
use typeslides_model::element::presentation;
use typeslides_model::resolve::{ResolveError, Scope};
use typeslides_model::schema::p;

use super::page::{body_of, notes_master};
use super::view::body_foot;
use crate::deck_resources::DeckResources;
use crate::resolve_failure;
use crate::slide::fields::slide_fields;
use crate::slide::{RenderOptions, Rendered, SlidePart, TextAt, deck_renderer, top_place};

/// EMU in a px at 96 px to the inch.
const EMU_PER_PX: f64 = 9525.0;

/// How the notes pane sets a slide's notes: one column as wide as the pane,
/// as tall as the notes need.
#[derive(Debug, Clone, PartialEq)]
pub struct NotesPaneOptions {
    /// The pane's width, in px.
    pub width: f64,
    /// The space between the pane's edges and the text, in px.
    pub inset: f64,
    /// The one size every word is set at, in pt, whatever size the notes state.
    pub font_size_pt: f64,
    /// The family Latin and complex-script characters are set in, whatever faces the notes
    /// state. A pane that names none sets them in the faces the notes resolve them to.
    pub font_family: Option<String>,
    /// The family East Asian characters are set in, whatever faces the notes state. A pane that
    /// names none sets them in `font_family`, or in the faces the notes resolve them to when that
    /// names none either. The app's pane names the UI's faces for both, as PowerPoint 16.114's
    /// notes pane draws every run in its UI face whatever face the run states (PowerPoint
    /// 16.114에서 측정).
    pub font_family_ea: Option<String>,
    /// The colour every word is drawn in, whatever colour the notes state:
    /// PowerPoint's notes pane draws its text in the pane's own text colour
    /// (white on the dark pane, every run colour alike). `None` draws the
    /// text in the colour the run resolves to.
    pub colour: Option<ResolvedColor>,
}

/// The notes of the slide at `index` as the notes pane shows them: the paragraphs of its notes
/// page's body placeholder set once at the pane's width, on a list as wide as the pane and as
/// tall as the paragraphs with the pane's insets. The words' boxes and their characters are
/// recorded whatever `options` says ([`Rendered::text`]), so
/// [`typecore_render::boxes::text::SlideText`] finds a query in the notes with the boxes the
/// pane marks, and edit mode's caret stands in them. A slide without notes gives the empty body
/// its first letter of notes gives it, which draws no words; a notes page that holds no body
/// placeholder gives a list `inset` twice tall that draws nothing; without fonts the words are
/// reported in [`Rendered::not_drawn`].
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
    if let Some(drawn) = draw_pane(deck, index, pane, None, options)? {
        return Ok(drawn);
    }
    let scope = Scope::slide(deck, index).map_err(resolve_failure)?;
    let resources = DeckResources(deck);
    let r = deck_renderer(
        deck,
        &resources,
        scope.palette()?,
        DisplayList::new(pane.width, 2.0 * pane.inset)?,
        options,
        slide_fields(deck, index, options.timestamp),
    );
    r.finish(Vec::new())
}

/// The notes pane of the slide at `index` ([`render_notes_pane`]) with the words of its body
/// as the edits `composing` names leave them: what edit mode draws while the build of a typed
/// letter or an input method's composition is on its way. `None` when `composing` names no
/// body placeholder of the slide's notes page.
///
/// One call lays out the one body; nothing else of the deck is drawn, so its cost does not
/// grow with the deck.
///
/// # Errors
///
/// the errors of [`render_notes_pane`].
pub fn render_notes_pane_composing<'a>(
    deck: &'a Deck,
    index: usize,
    pane: &NotesPaneOptions,
    composing: &'a Composing<'a>,
    options: &RenderOptions<'a>,
) -> Result<Option<Rendered>, RenderError> {
    draw_pane(deck, index, pane, Some(composing), options)
}

/// The pane of the slide at `index`, its body drawn with `composing` when it names the body;
/// `None` for a notes page with no body placeholder, or a `composing` naming another element.
fn draw_pane<'a>(
    deck: &'a Deck,
    index: usize,
    pane: &NotesPaneOptions,
    composing: Option<&'a Composing<'a>>,
    options: &RenderOptions<'a>,
) -> Result<Option<Rendered>, RenderError> {
    let slide = deck
        .slides
        .get(index)
        .ok_or(resolve_failure(ResolveError::NoSlide(index)))?;
    // A slide without notes draws the empty body its first letter of notes gives it.
    let blank;
    let notes = match &slide.notes {
        Some(notes) => notes,
        None => {
            blank = blank_notes();
            &blank
        }
    };
    let Some(tree) = notes
        .notes
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
    else {
        return Ok(None);
    };
    let Some((place, body)) = body_of(tree) else {
        return Ok(None);
    };
    let page_key = format!("notes:{}", slide.key);
    let key = format!("{page_key}/{place}");
    if composing.is_some_and(|c| c.key != key || c.cell.is_some()) {
        return Ok(None);
    }
    let master = notes_master(deck)?;
    let scope = Scope::notes_page(deck, notes, master.as_ref());
    let options = RenderOptions {
        text_geometry: true,
        ..*options
    };
    let column = (pane.width - 2.0 * pane.inset).max(0.0);
    let mut shape = in_pane(body, pane, (column, 0.0));
    let edits = composing.map_or(&[][..], |c| c.edits);
    let foot = body_foot(deck, &scope, &shape, edits, &options, index)?;
    let text_height = (foot - pane.inset).max(0.0);
    shape = in_pane(body, pane, (column, text_height));
    let colour = pane.colour;
    let recolour = move |_: TextAt, stated: ResolvedColor| colour.unwrap_or(stated);
    let style = ElementStyle {
        fill_on: Some(false),
        line_on: Some(false),
        text: colour
            .is_some()
            .then_some(&recolour as &dyn Fn(TextAt, ResolvedColor) -> ResolvedColor),
        ..ElementStyle::default()
    };
    let resources = DeckResources(deck);
    let mut r = deck_renderer(
        deck,
        &resources,
        scope.palette()?,
        DisplayList::new(pane.width, text_height + 2.0 * pane.inset)?,
        &options,
        slide_fields(deck, index, options.timestamp),
    );
    r.style = Some((&key, &style));
    r.composing = composing;
    let part = SlidePart::new(scope, &page_key, &notes.rels, true);
    let at = top_place(tree);
    let items = shape::draw(
        &mut r,
        &part,
        &at,
        &presentation::shape_view(&shape),
        &|f| shape.walk(f),
        &key,
    )?
    .into_iter()
    .collect();
    r.finish(items).map(Some)
}

/// The notes page a slide without notes gets when its first letter of notes is typed, as an
/// authored `Notes` element writes it: the slide image placeholder, then the body placeholder
/// with one empty paragraph. Its body stands where that page's body stands, so the pane keys it
/// as that page keys it (`notes:<slide key>/1`), and a caret put in it, the letters composed in
/// it and the first letter typed into it are the same edit of the slide's `Notes`.
fn blank_notes() -> Notes {
    let placeholder = |type_: p::PlaceholderType, idx: Option<i64>, text: bool| {
        p::GroupShapeChoiceChoice::Sp(Box::new(p::Shape {
            nv_sp_pr: Some(Box::new(p::ShapeNonVisual {
                nv_pr: Some(Box::new(p::ApplicationNonVisualDrawingProps {
                    ph: Some(Box::new(p::Placeholder {
                        type_: Some(type_),
                        idx,
                        ..p::Placeholder::default()
                    })),
                    ..p::ApplicationNonVisualDrawingProps::default()
                })),
                ..p::ShapeNonVisual::default()
            })),
            sp_pr: Some(Box::default()),
            tx_body: text.then(|| {
                Box::new(a::TextBody {
                    body_pr: Some(Box::default()),
                    p: vec![a::TextParagraph::default()],
                    ..a::TextBody::default()
                })
            }),
            ..p::Shape::default()
        }))
    };
    Notes {
        notes: p::NotesSlide {
            c_sld: Some(Box::new(p::CommonSlideData {
                sp_tree: Some(Box::new(p::GroupShape {
                    choice: vec![
                        placeholder(p::PlaceholderType::SldImg, None, false),
                        placeholder(p::PlaceholderType::Body, Some(1), true),
                    ],
                    ..p::GroupShape::default()
                })),
                ..p::CommonSlideData::default()
            })),
            ..p::NotesSlide::default()
        },
        rels: Vec::new(),
    }
}

/// `body` as the pane sets it: its box the pane's column (`width` by `height` px, the pane's
/// insets in from its corner), its text unrotated and wrapped across that width with no inset
/// and no fit of its own, and every run, line break, field and paragraph end at the pane's one
/// size and in the pane's faces. A letter typed or composed into the body takes the faces of the
/// run or the paragraph end it stands in, so it is drawn in the pane's faces too.
fn in_pane(body: &p::Shape, pane: &NotesPaneOptions, (width, height): (f64, f64)) -> p::Shape {
    let emu = |px: f64| Emu((px * EMU_PER_PX).round() as i64);
    let mut shape = body.clone();
    let sp_pr = shape.sp_pr.get_or_insert_with(Box::default);
    sp_pr.xfrm = Some(Box::new(a::Transform2D {
        off: Some(Box::new(a::Point2D {
            x: Some(emu(pane.inset)),
            y: Some(emu(pane.inset)),
            ..a::Point2D::default()
        })),
        ext: Some(Box::new(a::PositiveSize2D {
            cx: Some(emu(width)),
            cy: Some(emu(height)),
            ..a::PositiveSize2D::default()
        })),
        ..a::Transform2D::default()
    }));
    let size = FontSize((pane.font_size_pt * 100.0).round() as i64);
    let face = |family: Option<&String>| {
        family.map(|f| {
            Box::new(a::TextFont {
                typeface: Some(f.clone()),
                ..a::TextFont::default()
            })
        })
    };
    let latin = face(pane.font_family.as_ref());
    let ea = face(pane.font_family_ea.as_ref().or(pane.font_family.as_ref()));
    let set = |props: &mut Option<Box<a::TextCharacterProperties>>| {
        let props = props.get_or_insert_with(Box::default);
        props.sz = Some(size);
        if latin.is_some() {
            props.latin.clone_from(&latin);
            props.cs.clone_from(&latin);
        }
        if ea.is_some() {
            props.ea.clone_from(&ea);
        }
    };
    if let Some(text) = shape.tx_body.as_deref_mut() {
        text.body_pr = Some(Box::new(a::TextBodyProperties {
            wrap: Some(a::TextWrappingType::Square),
            l_ins: Some(Emu(0)),
            t_ins: Some(Emu(0)),
            r_ins: Some(Emu(0)),
            b_ins: Some(Emu(0)),
            num_col: Some(1),
            vert: Some(a::TextVerticalType::Horz),
            anchor: Some(a::TextAnchoringType::T),
            rot: None,
            choice: Some(a::TextBodyPropertiesChoiceChoice::NoAutofit(Box::default())),
            ..a::TextBodyProperties::default()
        }));
        for paragraph in &mut text.p {
            for child in &mut paragraph.choice {
                let props = match child {
                    a::TextParagraphChoiceChoice::R(r) => &mut r.r_pr,
                    a::TextParagraphChoiceChoice::Br(b) => &mut b.r_pr,
                    a::TextParagraphChoiceChoice::Fld(f) => &mut f.r_pr,
                    a::TextParagraphChoiceChoice::M(_) => continue,
                };
                set(props);
            }
            set(&mut paragraph.end_para_r_pr);
        }
    }
    shape
}
