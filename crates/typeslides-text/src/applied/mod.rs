//! A presentation's text bodies as the font crate measures them: a shape's or a table cell's
//! chain from its scope, read through the deck ([`DeckText`]).

mod deck;

use typecore_font::text_model::{BodyProperties, KinsokuSets, TextBody};
use typecore_font::{Kinsoku, KinsokuLevel};
use typecore_model::resolve::ColorError;
use typecore_model::schema::a;
use typecore_text::applied::{
    ParagraphPaint, TextError, body_paint, body_properties, empty_body, text_body,
};
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;

use deck::DeckText;

/// A shape's text body, or `None` for a shape with no `p:txBody`.
pub fn shape_text_body<'a>(
    scope: &Scope<'a>,
    shape: &'a p::Shape,
) -> Result<Option<TextBody>, TextError> {
    let Some(body) = shape.tx_body.as_deref() else {
        return Ok(None);
    };
    let chain = scope.shape_text(shape);
    let body_properties = body_properties(&scope.body_properties(shape));
    Ok(Some(text_body(
        &DeckText(scope),
        &chain,
        body,
        body_properties,
    )?))
}

/// The text body of a shape that states none, as its words would stand once the first one is
/// typed: one empty paragraph in the styles and the body properties the shape inherits (its
/// placeholder's, its master's other text). `None` for a shape that states a body.
pub fn bare_shape_text_body<'a>(
    scope: &Scope<'a>,
    shape: &'a p::Shape,
) -> Result<Option<TextBody>, TextError> {
    if shape.tx_body.is_some() {
        return Ok(None);
    }
    let chain = scope.shape_text(shape);
    let body_properties = body_properties(&scope.body_properties(shape));
    Ok(Some(text_body(
        &DeckText(scope),
        &chain,
        empty_body(),
        body_properties,
    )?))
}

/// A table cell's text body. A cell's insets and anchor are cell properties
/// (`a:tcPr`), which the caller reads into `body_properties`; `regions` are the text
/// styles of the table style's parts covering the cell, the most specific first
/// (`Scope::table_cell`).
pub fn cell_text_body<'a>(
    scope: &Scope<'a>,
    body: &'a a::TextBody,
    regions: &[&'a a::TableStyleTextStyle],
    body_properties: BodyProperties,
) -> Result<TextBody, TextError> {
    let chain = scope.cell_text(Some(body), regions);
    text_body(&DeckText(scope), &chain, body, body_properties)
}

/// The text body of a SmartArt's node as its layout measures it, before its shape is drawn
/// (`Scope::diagram_text`); the caller gives the insets and the anchor of the node.
pub fn diagram_text_body<'a>(
    scope: &Scope<'a>,
    body: &'a a::TextBody,
    body_properties: BodyProperties,
) -> Result<TextBody, TextError> {
    let chain = scope.diagram_text(body);
    text_body(&DeckText(scope), &chain, body, body_properties)
}

/// The deck's line-breaking rules: its `p:kinsoku` sets at the level
/// `strictFirstAndLastChars` asks for, the default tables where it states none. The layout
/// and the drawing break lines by these alike.
#[must_use]
pub fn deck_kinsoku(presentation: &p::Presentation) -> Kinsoku {
    let level = match presentation.strict_first_and_last_chars {
        Some(false) => KinsokuLevel::Standard,
        Some(true) | None => KinsokuLevel::Strict,
    };
    let stated = presentation.kinsoku.as_deref().map(|k| KinsokuSets {
        lang: k.lang.clone(),
        no_start_chars: k.inval_st_chars.clone().unwrap_or_default(),
        no_end_chars: k.inval_end_chars.clone().unwrap_or_default(),
    });
    Kinsoku::of(level, stated)
}

/// The paint of a shape's text body, or `None` for a shape with no `p:txBody`.
pub fn shape_text_paint<'a>(
    scope: &Scope<'a>,
    shape: &'a p::Shape,
) -> Result<Option<Vec<ParagraphPaint<'a>>>, ColorError> {
    let Some(body) = shape.tx_body.as_deref() else {
        return Ok(None);
    };
    let chain = scope.shape_text(shape);
    body_paint(&scope.palette()?, &DeckText(scope), &chain, body).map(Some)
}

/// The paint of a table cell's text body; `regions` as [`super::cell_text_body`] takes
/// them.
pub fn cell_text_paint<'a>(
    scope: &Scope<'a>,
    body: &'a a::TextBody,
    regions: &[&'a a::TableStyleTextStyle],
) -> Result<Vec<ParagraphPaint<'a>>, ColorError> {
    let chain = scope.cell_text(Some(body), regions);
    body_paint(&scope.palette()?, &DeckText(scope), &chain, body)
}
