//! An OLE object frame (`p:oleObj`) drawn from the preview picture the presentation stores
//! beside the embedded object.

use typecore_draw::Item;
use typecore_model::schema::a;
use typecore_render::error::RenderError;
use typecore_render::transform::Frame;
use typeslides_model::element::presentation;
use typeslides_model::schema::p;

use crate::slide::{Place, Renderer, SlidePart};
use typecore_render::picture;

/// Why an OLE object draws nothing: it carries no preview picture.
pub(crate) const OLE_WITHOUT_PREVIEW: &str = "an OLE object with no preview picture: nothing drawn";

/// The embedded object `frame` holds; `None` for a frame of anything else.
fn object(frame: &p::GraphicalObjectFrame) -> Option<&p::OleObject> {
    let data = frame.graphic.as_deref()?.graphic_data.as_deref()?;
    data.content.iter().find_map(|content| match content {
        a::GraphicalObjectDataContentChoice::OleObj(ole) => ole.get::<p::OleObject>(),
        _ => None,
    })
}

/// The preview picture `frame` shows for its embedded object.
pub(crate) fn preview(frame: &p::GraphicalObjectFrame) -> Option<&p::Picture> {
    object(frame)?.pic.as_deref()
}

/// The still picture an OLE frame shows: the `p:pic` PowerPoint stores
/// beside the embedded object, drawn at the frame's own box rather than at
/// the preview's, because the frame is what the deck placed (TypeSlides
/// 1's `ole_preview`). `None` for a frame holding no OLE object, which the
/// caller reports as a graphic frame; `Some(None)` for one drawing nothing.
pub(crate) fn draw<'a>(
    r: &mut Renderer<'a>,
    part: &SlidePart<'a>,
    place: &Place<'a>,
    frame: &'a p::GraphicalObjectFrame,
    key: &str,
) -> Result<Option<Option<Item>>, RenderError> {
    if object(frame).is_none() {
        return Ok(None);
    }
    let view = presentation::frame_view(frame);
    let Some(xfrm) = part.inheritance().frame(&view)? else {
        return Ok(Some(None));
    };
    let Some(preview) = preview(frame) else {
        r.approximated(key, OLE_WITHOUT_PREVIEW);
        return Ok(Some(None));
    };
    let preview = presentation::picture_view(preview);
    picture::draw_in(
        r,
        part,
        place,
        &preview,
        Frame::of(xfrm.value),
        &view.non_visual,
        key,
    )
    .map(Some)
}
