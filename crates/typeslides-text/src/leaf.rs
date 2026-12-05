//! A presentation shape's text leaf ([`TextLeaf`]): its text body as the slide's scope resolves
//! it, in the shape's geometry.

use typecore_text::applied::TextError;
use typecore_text::leaf::TextLeaf;
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;

use crate::applied::shape_text_body;

/// A shape's text leaf: its text body at the settings the deck records, whether it shrinks
/// or resizes to fit, and the geometry that insets its words; `None` for a shape with no
/// text body.
///
/// # Errors
///
/// [`TextError`] when the body names something the deck does not hold.
pub fn leaf_of(scope: &Scope<'_>, shape: &p::Shape) -> Result<Option<TextLeaf>, TextError> {
    let Some(body) = shape_text_body(scope, shape)? else {
        return Ok(None);
    };
    Ok(Some(TextLeaf::of_applied(
        &scope.shape_properties(shape),
        &body,
    )))
}
