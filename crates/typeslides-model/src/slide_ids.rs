//! The identifiers a slide is written with, and the anchor its comments take from them.

use typecore_model::ids::id32;

use crate::schema::{p, p188, pc};

/// The extension URI of a slide's `p14:creationId`.
pub const CREATION_ID_URI: &str = "{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}";

/// The first ID of `p:sldIdLst`: the slide at `i` of the deck is written with `FIRST_SLIDE_ID + i`.
pub const FIRST_SLIDE_ID: i64 = 256;

/// The `p14:creationId` a slide keyed `key` is written with when it states none.
pub fn slide_creation_id(key: &str) -> i64 {
    i64::from(id32(&format!("slide:{key}")))
}

/// The `p14:creationId` the slide `slide` keyed `key` is written with: the one it states, or
/// else the one its key gives.
pub fn written_creation_id(slide: &p::Slide, key: &str) -> i64 {
    slide
        .c_sld
        .as_deref()
        .and_then(|c| c.ext_lst.as_deref())
        .and_then(|l| l.ext.iter().find_map(|e| e.creation_id.as_ref()?.val))
        .unwrap_or_else(|| slide_creation_id(key))
}

/// The anchor a comment that states none is written with: the slide it stands on, by the
/// slide's `p14:creationId` `c_id` and its ID in `p:sldIdLst` `slide_id`.
pub fn slide_anchor(c_id: i64, slide_id: i64) -> p188::CommentChoiceChoice {
    p188::CommentChoiceChoice::SldMkLst(Box::new(pc::SlideMonikerList {
        doc_mk: Some(Box::default()),
        sld_mk: Some(Box::new(pc::SlideMoniker {
            c_id: Some(c_id),
            sld_id: Some(slide_id),
            ..Default::default()
        })),
        ..Default::default()
    }))
}
