//! What starts an effect that plays in a sequence of its own (the prop `trigger`): a click on a
//! shape, or a sound or a video reaching one of its bookmarks.

use std::collections::BTreeMap;

use super::super::{js, num, obj, text};
use super::nodes::{at, list};
use super::props::given;
use typecore_registry::diagnostic::{Code, Problem};
use typecore_registry::node::{Node, Prop};

/// The fields of the prop that names a bookmark.
const MEDIA: &str = "media";
const BOOKMARK: &str = "bookmark";
/// The events of the two in the file (`p:cond@evt`).
const ON_CLICK: &str = "onClick";
const ON_BOOKMARK: &str = "onMediaBookmark";

/// The elements that say of a picture which media it plays (`EG_Media`), and the props of a
/// call that do.
const FILES: [&str; 5] = [
    "audioCd",
    "wavAudioFile",
    "audioFile",
    "videoFile",
    "quickTimeFile",
];
const PLAYED: [&str; 2] = ["video", "audio"];

/// The bookmarks of the media the picture `node` plays, by name in the order it lists them;
/// `None` for a picture that plays none.
pub(crate) fn bookmarks_of(node: &Node) -> Option<Vec<String>> {
    let stated = node.props.get("nvPicPr").and_then(|nv| at(nv, &["nvPr"]));
    let extensions = stated.and_then(|stated| at(stated, &["extLst", "ext"]));
    let media = extensions
        .into_iter()
        .flat_map(list)
        .find_map(|extension| at(extension, &["media"]));
    let plays = media.is_some()
        || PLAYED.iter().any(|prop| node.props.contains_key(*prop))
        || stated.is_some_and(|stated| FILES.iter().any(|file| at(stated, &[*file]).is_some()));
    let marks = media.and_then(|media| at(media, &["bmkLst", "bmk"]));
    plays.then(|| {
        let marks = marks.into_iter().flat_map(list);
        marks
            .filter_map(|mark| at(mark, &["name"]).map(js::string))
            .collect()
    })
}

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

    /// Why nothing of a slide whose sounds and videos have the bookmarks `media`, by the key of
    /// each, can start at it: PowerPoint repairs a slide whose timing names a bookmark its media does
    /// not have. A click on a shape the slide lacks is told where the reference to it is written.
    pub(super) fn missing(&self, media: &BTreeMap<&str, Vec<String>>) -> Option<Problem> {
        let Trigger::Bookmark {
            media: key,
            bookmark,
        } = self
        else {
            return None;
        };
        let problem = |message: String, actual: &str| {
            Problem::new(Code::ReferenceDangling, message)
                .prop("trigger")
                .actual(actual)
        };
        let Some(marks) = media.get(key.as_str()) else {
            let message = format!("trigger: no sound or video of the slide has the key {key:?}");
            return Some(problem(message, key).expected(media.keys().copied()));
        };
        if marks.contains(bookmark) {
            return None;
        }
        let message = format!("trigger: {key:?} has no bookmark {bookmark:?}");
        Some(problem(message, bookmark).expected(marks))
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
