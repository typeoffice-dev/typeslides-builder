//! What can stop the playback from answering.

use std::fmt;

use typecore_draw::DrawError;
use typecore_render::RenderError;
use typecore_render::merge::MergeError;

/// Why a position or a transition could not be drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum PlaybackError {
    /// The deck has no slide at this index.
    NoSlide(usize),
    /// The slide at this index states no transition: it shows at once.
    NoTransition(usize),
    /// An item the playback made was refused by the display list.
    Draw(DrawError),
    /// The two pictures of a transition are not the same size.
    SizeMismatch,
    /// A drawing would name more faces or images than a display list holds: the two pictures
    /// of a transition, or a slide and the mask images its filters draw.
    TooManyEntries,
    /// The renderer refused to draw an element again in the colours or the text format a
    /// position gives it.
    Render(RenderError),
}

impl fmt::Display for PlaybackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSlide(i) => write!(f, "the deck has no slide at index {i}"),
            Self::NoTransition(i) => write!(f, "the slide at index {i} states no transition"),
            Self::Draw(e) => write!(f, "a playback item was refused: {e}"),
            Self::SizeMismatch => write!(f, "the two slides of a transition differ in size"),
            Self::TooManyEntries => write!(
                f,
                "the drawing names more faces or images than a display list holds"
            ),
            Self::Render(e) => write!(f, "an element could not be drawn again: {e}"),
        }
    }
}

impl std::error::Error for PlaybackError {}

impl From<MergeError> for PlaybackError {
    fn from(e: MergeError) -> Self {
        match e {
            MergeError::Draw(e) => Self::Draw(e),
            MergeError::TooManyEntries => Self::TooManyEntries,
        }
    }
}

impl From<DrawError> for PlaybackError {
    fn from(e: DrawError) -> Self {
        Self::Draw(e)
    }
}

/// An element a position could not draw: it is left out of the frame (or, for a colour or text
/// change, drawn as it rests) and the rest of the slide is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Skipped {
    /// The key of the group that draws the element.
    pub key: String,
    /// Why the element could not be drawn.
    pub error: PlaybackError,
}
