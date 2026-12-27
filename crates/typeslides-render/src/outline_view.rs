//! A slide as the outline view lists it (PowerPoint 16.114, measured): the words of its title
//! placeholder, then the paragraphs of its body and subtitle placeholders in the order of their
//! indices, one under the other in a column as wide as the pane. Every word is set in the
//! pane's faces, at the pane's one size and in the pane's one colour, a title's bold and every
//! other regular; a run's italic stays. A paragraph keeps its bullet or its number, and the pane
//! indents it by its level alone: a bullet stands where the words of a paragraph without one
//! start. A title without words keeps its line, whether it writes a text body or none; a body
//! that writes none is not listed, nor are text boxes, tables, pictures and the date, footer and
//! slide number placeholders.
//!
//! Each placeholder is keyed as the slide keys it (`<slide key>/<place>`) and its characters are
//! counted as the slide counts them, so a caret, a selection, an input method's composition and
//! a typed letter stand at the same characters in the outline and on the slide, and a letter
//! typed in either is the same edit of the placeholder's paragraphs.
//!
//! One edit: a call sets the one slide it names, whatever the deck's length.

use std::borrow::Cow;

use typecore_color::ResolvedColor;
use typecore_draw::DisplayList;
use typecore_model::schema::a;
use typecore_ooxml::Element;
use typecore_ooxml::value::Emu;
use typecore_render::element_style::{Composing, ElementStyle};
use typecore_render::error::RenderError;
use typecore_render::shape;
use typeslides_model::deck::Deck;
use typeslides_model::element::presentation;
use typeslides_model::resolve::{Placed, ResolveError, Scope};
use typeslides_model::schema::p;

use crate::column::{ColumnWords, in_column, place};
use crate::deck_resources::DeckResources;
use crate::notes::body_foot;
use crate::resolve_failure;
use crate::slide::fields::slide_fields;
use crate::slide::{RenderOptions, Rendered, SlidePart, TextAt, deck_renderer, top_place};

/// EMU in a px at 96 px to the inch.
const EMU_PER_PX: f64 = 9525.0;

/// EMU in a point.
const EMU_PER_PT: f64 = 12_700.0;

/// How the outline sets a slide: one column as wide as the pane's words, as tall as the lines
/// it lists.
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineOptions {
    /// The column's width, in px.
    pub width: f64,
    /// The size every word is set at, in pt.
    pub size_pt: f64,
    /// How far apart a title's lines stand, in pt.
    pub title_line_pt: f64,
    /// How far apart every other line stands, in pt.
    pub body_line_pt: f64,
    /// How far each level of a paragraph stands right of the one above it, in pt.
    pub level_step_pt: f64,
    /// How far a paragraph's words stand right of its bullet, in pt.
    pub bullet_room_pt: f64,
    /// The family Latin and complex-script characters are set in, whatever faces the slide
    /// states; `None` sets them in the faces the slide resolves them to.
    pub font_family: Option<String>,
    /// The family East Asian characters are set in; `None` sets them in `font_family`, or in
    /// the faces the slide resolves them to when that names none either.
    pub font_family_ea: Option<String>,
    /// The colour every word and bullet is drawn in; `None` draws the colours they resolve to.
    pub colour: Option<ResolvedColor>,
}

/// What the outline lists of an element of a slide: its title, or paragraphs of its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutlineRow {
    Title,
    Body,
}

impl OutlineRow {
    /// What the outline lists a placeholder of type `kind` (none: a content placeholder) as;
    /// none for a type it does not list.
    #[must_use]
    pub fn of(kind: Option<&p::PlaceholderType>) -> Option<OutlineRow> {
        match kind.unwrap_or(&p::PlaceholderType::Obj) {
            p::PlaceholderType::Title | p::PlaceholderType::CtrTitle => Some(OutlineRow::Title),
            p::PlaceholderType::Body | p::PlaceholderType::SubTitle | p::PlaceholderType::Obj => {
                Some(OutlineRow::Body)
            }
            _ => None,
        }
    }

    /// What the placeholders of a slide the outline lists are sorted by, whatever their order in
    /// the shape tree: the title first, then the bodies by their index `idx`.
    #[must_use]
    pub fn order(self, idx: Option<i64>) -> (bool, i64) {
        (self != OutlineRow::Title, idx.unwrap_or_default())
    }
}

/// What the outline lists of `child`, or nothing.
fn listed(child: &p::GroupShapeChoiceChoice) -> Option<(OutlineRow, &p::Shape)> {
    let p::GroupShapeChoiceChoice::Sp(shape) = child else {
        return None;
    };
    let ph = Placed::Shape(shape).placeholder()?;
    let row = OutlineRow::of(ph.type_.as_ref())?;
    (row == OutlineRow::Title || shape.tx_body.is_some()).then_some((row, shape))
}

/// The elements of `tree` the outline lists, each with its place in it, in the outline's order
/// ([`OutlineRow::order`]).
pub(crate) fn places(tree: &p::GroupShape) -> Vec<(usize, OutlineRow, &p::Shape)> {
    let mut out: Vec<(usize, OutlineRow, &p::Shape)> = tree
        .choice
        .iter()
        .enumerate()
        .filter_map(|(i, c)| listed(c).map(|(row, shape)| (i, row, shape)))
        .collect();
    out.sort_by_key(|(_, row, shape)| {
        let ph = Placed::Shape(shape).placeholder();
        row.order(ph.and_then(|ph| ph.idx))
    });
    out
}

/// `shape` with the paragraphs the outline lists of it: its own, or one without words where it
/// writes none.
fn with_paragraphs(shape: &p::Shape) -> Cow<'_, p::Shape> {
    if shape.tx_body.as_deref().is_some_and(|b| !b.p.is_empty()) {
        return Cow::Borrowed(shape);
    }
    let mut shape = shape.clone();
    let body = shape.tx_body.get_or_insert_with(Box::default);
    body.p.push(a::TextParagraph::default());
    Cow::Owned(shape)
}

/// The shape tree of the slide at `index`.
pub(crate) fn tree_of(deck: &Deck, index: usize) -> Option<&p::GroupShape> {
    let slide = &deck.slides.get(index)?.slide;
    slide.c_sld.as_deref()?.sp_tree.as_deref()
}

/// The elements of the slide at `index` the outline lists, by their places in its shape tree and
/// in the order [`render_outline_slide`] draws them, each with the number of paragraphs it
/// holds, one for a title without words. Nothing for a slide that lists none, or is not in the
/// deck.
#[must_use]
pub fn outline_rows(deck: &Deck, index: usize) -> Vec<(usize, OutlineRow, usize)> {
    let paragraphs = |shape: &p::Shape| shape.tx_body.as_deref().map_or(1, |b| b.p.len().max(1));
    tree_of(deck, index)
        .map(places)
        .unwrap_or_default()
        .into_iter()
        .map(|(at, row, shape)| (at, row, paragraphs(shape)))
        .collect()
}

/// The slide at `index` as the outline lists it: its title and its bodies one under the other
/// across `outline.width`, on a list as wide as the column and as tall as their lines. The words'
/// boxes and their characters are recorded whatever `options` says ([`Rendered::text`]), so edit
/// mode's caret stands in them. A slide that lists nothing gives a list one title line tall that
/// draws nothing; without fonts the words are reported in [`Rendered::not_drawn`].
///
/// # Errors
///
/// a [`RenderError::Product`] failure to resolve when the slide is not in the deck, and the
/// errors of [`crate::render_slide`].
pub fn render_outline_slide(
    deck: &Deck,
    index: usize,
    outline: &OutlineOptions,
    options: &RenderOptions<'_>,
) -> Result<Rendered, RenderError> {
    draw_outline(deck, index, outline, &[], options)
}

/// The slide at `index` as the outline lists it ([`render_outline_slide`]) with the words of the
/// placeholders `composing` names as their edits leave them, the rows under each where those
/// words push them: what edit mode draws while the build of a typed letter or an input method's
/// composition is on its way. `None` when `composing` names no element the outline lists.
///
/// # Errors
///
/// the errors of [`render_outline_slide`].
pub fn render_outline_slide_composing<'a>(
    deck: &'a Deck,
    index: usize,
    outline: &OutlineOptions,
    composing: &'a [Composing<'a>],
    options: &RenderOptions<'a>,
) -> Result<Option<Rendered>, RenderError> {
    let slide = deck
        .slides
        .get(index)
        .ok_or(resolve_failure(ResolveError::NoSlide(index)))?;
    let named = outline_rows(deck, index)
        .iter()
        .any(|(at, ..)| edits_of(composing, &format!("{}/{at}", slide.key)).is_some());
    if !named {
        return Ok(None);
    }
    draw_outline(deck, index, outline, composing, options).map(Some)
}

/// The edits of the words of the placeholder `key` among `composing`.
fn edits_of<'a>(composing: &'a [Composing<'a>], key: &str) -> Option<&'a Composing<'a>> {
    composing.iter().find(|c| c.key == key && c.cell.is_none())
}

fn draw_outline<'a>(
    deck: &'a Deck,
    index: usize,
    outline: &OutlineOptions,
    composing: &'a [Composing<'a>],
    options: &RenderOptions<'a>,
) -> Result<Rendered, RenderError> {
    let slide = deck
        .slides
        .get(index)
        .ok_or(resolve_failure(ResolveError::NoSlide(index)))?;
    let scope = Scope::slide(deck, index).map_err(resolve_failure)?;
    let options = RenderOptions {
        text_geometry: true,
        ..*options
    };
    let line = outline.title_line_pt * EMU_PER_PT / EMU_PER_PX;
    let tree = tree_of(deck, index);
    // Each placeholder set across the column, one under the other, as tall as its lines with the
    // edits that name it.
    let mut set: Vec<(String, p::Shape)> = Vec::new();
    let mut top = 0.0;
    for (at, row, shape) in tree.map(places).unwrap_or_default() {
        let key = format!("{}/{at}", slide.key);
        let edits = edits_of(composing, &key).map_or(&[][..], |c| c.edits);
        let mut listed = in_outline(&scope, &with_paragraphs(shape), row, outline, top);
        let foot = body_foot(deck, &scope, &listed, edits, &options, index)?;
        let height = (foot - top).max(0.0);
        place(&mut listed, (0.0, top), (outline.width, height));
        set.push((key, listed));
        top += height;
    }
    let colour = outline.colour;
    let recolour = move |_: TextAt, stated: ResolvedColor| colour.unwrap_or(stated);
    let style = ElementStyle {
        fill_on: Some(false),
        line_on: Some(false),
        text: colour
            .is_some()
            .then_some(&recolour as &dyn Fn(TextAt, ResolvedColor) -> ResolvedColor),
        ..ElementStyle::default()
    };
    let resources = DeckResources::of(deck);
    let mut r = deck_renderer(
        deck,
        &resources,
        scope.palette()?,
        DisplayList::new(outline.width, top.max(line))?,
        &options,
        slide_fields(deck, index, options.timestamp),
    );
    let mut items = Vec::new();
    if let Some(tree) = tree {
        let part = SlidePart::new(scope, &slide.key, &slide.rels, true);
        let at = top_place(tree);
        for (key, shape) in &set {
            r.style = Some((key, &style));
            r.composing = edits_of(composing, key);
            items.extend(shape::draw(
                &mut r,
                &part,
                &at,
                &presentation::shape_view(shape),
                &|f| shape.walk(f),
                key,
            )?);
        }
    }
    r.finish(items)
}

/// `shape` with its words as the outline sets them across the column, its box `top` px down:
/// every word in the outline's faces and at its one size, a title's bold and every other regular;
/// every paragraph left aligned at its level's indent, its bullet in the words' size and colour,
/// with no space before or after it and its lines as far apart as the outline sets a title's or a
/// body's.
fn in_outline(
    scope: &Scope<'_>,
    shape: &p::Shape,
    row: OutlineRow,
    outline: &OutlineOptions,
    top: f64,
) -> p::Shape {
    let pt = |v: f64| Emu((v * EMU_PER_PT).round() as i64);
    let chain = scope.shape_text(shape);
    let line_pt = match row {
        OutlineRow::Title => outline.title_line_pt,
        OutlineRow::Body => outline.body_line_pt,
    };
    let words = ColumnWords::new(
        outline.size_pt,
        outline.font_family.as_deref(),
        outline.font_family_ea.as_deref(),
    );
    let mut set = in_column(shape, (0.0, top), (outline.width, 0.0));
    let stated = shape.tx_body.iter().flat_map(|text| &text.p);
    let paragraphs = set.tx_body.iter_mut().flat_map(|text| &mut text.p);
    for (stated, paragraph) in stated.zip(paragraphs) {
        // The level and whether a bullet shows are the slide's, read before anything is replaced.
        let applied = chain.paragraph(stated);
        let bullet = applied.bullet.as_ref().is_some_and(|b| {
            !matches!(b.value, a::TextParagraphPropertiesChoice4Choice::BuNone(_))
        });
        let room = if bullet { outline.bullet_room_pt } else { 0.0 };
        let p_pr = paragraph.p_pr.get_or_insert_with(Box::default);
        p_pr.mar_l = Some(pt(outline.level_step_pt * f64::from(applied.level) + room));
        p_pr.mar_r = Some(Emu(0));
        p_pr.indent = Some(pt(-room));
        p_pr.algn = Some(a::TextAlignType::L);
        p_pr.ln_spc = spacing(line_pt);
        p_pr.spc_bef = spacing(0.0);
        p_pr.spc_aft = spacing(0.0);
        p_pr.choice = Some(a::TextParagraphPropertiesChoiceChoice::BuClrTx(
            Box::default(),
        ));
        p_pr.choice_2 = Some(a::TextParagraphPropertiesChoice2Choice::BuSzTx(
            Box::default(),
        ));
        words.set(paragraph, |props| {
            props.b = Some(row == OutlineRow::Title);
        });
    }
    set
}

/// A spacing of `points` points.
fn spacing(points: f64) -> Option<Box<a::TextSpacing>> {
    Some(Box::new(a::TextSpacing {
        choice: Some(a::TextSpacingChoiceChoice::SpcPts(Box::new(
            a::TextSpacingPoint {
                val: Some((points * 100.0).round() as i64),
                ..a::TextSpacingPoint::default()
            },
        ))),
        ..a::TextSpacing::default()
    }))
}

#[cfg(test)]
mod tests;
