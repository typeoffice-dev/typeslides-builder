//! What starts an effect that plays in a sequence of its own (the prop `trigger`): a click on a
//! shape, or a sound or a video reaching one of its bookmarks.

use std::collections::BTreeMap;

use super::super::{js, num, obj, text};
use super::nodes::at;
use super::props::given;
use typecore_registry::node::{Node, Prop};

/// The fields of the prop that names a bookmark.
const MEDIA: &str = "media";
const BOOKMARK: &str = "bookmark";
/// The events of the two in the file (`p:cond@evt`).
const ON_CLICK: &str = "onClick";
const ON_BOOKMARK: &str = "onMediaBookmark";

/// What starts the effects of one sequence.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Trigger {
    /// A click on the shape of this key.
    Click(String),
    /// The media of the shape `media` reaching its bookmark `bookmark`.
    Bookmark { media: String, bookmark: String },
}

impl Trigger {
    /// The trigger the call `n` states, none for an effect of the slide's own sequence.
    pub(super) fn of(n: &Node) -> Result<Option<Self>, String> {
        let Some(stated) = given(n, "trigger") else {
            return Ok(None);
        };
        Self::stated(stated).map(Some).ok_or_else(|| {
            format!(
                "trigger names a shape by its key, or a bookmark as {{ media, bookmark }}, not {}",
                js::string(stated)
            )
        })
    }

    /// The trigger the value `stated` of the prop names.
    pub(super) fn stated(stated: &Prop) -> Option<Self> {
        match stated {
            Prop::String(shape) => Some(Trigger::Click(shape.clone())),
            Prop::Object(o) if o.len() == 2 => {
                let word = |name: &str| match o.get(name)? {
                    Prop::String(word) if !word.is_empty() => Some(word.clone()),
                    _ => None,
                };
                Some(Trigger::Bookmark {
                    media: word(MEDIA)?,
                    bookmark: word(BOOKMARK)?,
                })
            }
            _ => None,
        }
    }

    /// The value of the prop that names it.
    pub(super) fn prop(&self) -> Prop {
        match self {
            Trigger::Click(shape) => text(shape),
            Trigger::Bookmark { media, bookmark } => Prop::Object(BTreeMap::from([
                (MEDIA.to_string(), text(media)),
                (BOOKMARK.to_string(), text(bookmark)),
            ])),
        }
    }

    /// The condition the sequence starts and goes on at (`p:stCondLst`, `p:nextCondLst`).
    pub(super) fn conds(&self) -> Prop {
        let (event, target) = match self {
            Trigger::Click(shape) => (ON_CLICK, ("spTgt", obj([("spid", text(shape))]))),
            Trigger::Bookmark { media, bookmark } => (
                ON_BOOKMARK,
                (
                    "bmkTgt",
                    obj([("spid", text(media)), ("bmkName", text(bookmark))]),
                ),
            ),
        };
        obj([(
            "cond",
            obj([
                ("evt", text(event)),
                ("delay", num(0.0)),
                ("tgtEl", obj([target])),
            ]),
        )])
    }

    /// The trigger the time node `ctn` of a sequence starts at; `None` where it starts at anything
    /// else.
    pub(super) fn of_sequence(ctn: &Prop) -> Option<Self> {
        let cond = at(ctn, &["stCondLst", "cond"])?;
        let event = match at(cond, &["evt"]) {
            Some(Prop::String(event)) => event.as_str(),
            _ => return None,
        };
        let target = at(cond, &["tgtEl"])?;
        match event {
            ON_CLICK => Some(Trigger::Click(js::string(at(target, &["spTgt", "spid"])?))),
            ON_BOOKMARK => Some(Trigger::Bookmark {
                media: js::string(at(target, &["bmkTgt", "spid"])?),
                bookmark: js::string(at(target, &["bmkTgt", "bmkName"])?),
            }),
            _ => None,
        }
    }
}
