//! The events on shapes and their media a slide's timing waits for (`docs/design/playback.md`,
//! 「시퀀스와 단계」, 「시간 노드의 시각」): the start of a trigger sequence (`p:cond@evt` of a
//! `nodeType="interactiveSeq"` sequence), the start and the end of any other time node, and the
//! input that delivers one at the show's time ([`crate::ShowPlan::fire`]).

use typeslides_model::schema::p;

/// An event on a shape or on its media.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TriggerEvent {
    /// `evt="onClick"`: a click on the shape.
    Click,
    /// `evt="onDblClick"`: a double click on the shape.
    DoubleClick,
    /// `evt="onMouseOver"`: the pointer moving onto the shape.
    PointerOver,
    /// `evt="onMouseOut"`: the pointer leaving the shape.
    PointerOut,
    /// `evt="onMediaBookmark"` on `p14:bmkTgt`: the shape's media reaching the bookmark of
    /// this name (`bmkName`).
    MediaBookmark(String),
    /// `evt="begin"` of the shape's media node (`p:tn`): its media starting to play.
    MediaBegan,
    /// `evt="end"` of the shape's media node: its media played out, or something ended the node.
    MediaEnded,
}

impl TriggerEvent {
    /// The event a condition with `evt` waits for, its target being a shape; `None` for a
    /// condition that waits for no input on it (`onBegin`, `onNext`, `onStopAudio`, a timed one) or
    /// whose event needs a target of another kind (`onMediaBookmark` names a bookmark).
    pub(crate) fn on_shape(evt: &p::TLTriggerEvent) -> Option<Self> {
        Some(match evt {
            p::TLTriggerEvent::OnClick => Self::Click,
            p::TLTriggerEvent::OnDblClick => Self::DoubleClick,
            p::TLTriggerEvent::OnMouseOver => Self::PointerOver,
            p::TLTriggerEvent::OnMouseOut => Self::PointerOut,
            _ => return None,
        })
    }

    /// Whether the event comes from media playing (`docs/design/playback.md`, 「미디어 시계」):
    /// the media clock sends it, not the pointer.
    #[must_use]
    pub fn from_media(&self) -> bool {
        matches!(
            self,
            Self::MediaBookmark(_) | Self::MediaBegan | Self::MediaEnded
        )
    }
}

/// An input the show receives on a shape: the event, on the shape of `p:cNvPr@id` `spid`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fired {
    pub spid: String,
    pub event: TriggerEvent,
}

impl Fired {
    /// A click on the shape `spid`.
    #[must_use]
    pub fn click(spid: &str) -> Self {
        Self {
            spid: spid.to_owned(),
            event: TriggerEvent::Click,
        }
    }
}
