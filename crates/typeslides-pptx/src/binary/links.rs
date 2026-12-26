//! What a click on a shape or a text does, and what the pointer over it does ([MS-PPT] 2.6.7 to
//! 2.6.12), with the hyperlinks such an action follows (2.10.16 to 2.10.24).

use std::collections::BTreeMap;

use super::record::{Record, kind};
use super::sheet::program_tag;
use super::unread::Left;
use super::xml::{Context, Numbered, REL_HYPERLINK, Rels, esc};

const REL_SLIDE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide";

/// What an action does (`InteractiveInfoActionEnum`).
const NOTHING: u8 = 0;
const RUN_MACRO: u8 = 1;
const RUN_PROGRAM: u8 = 2;
const JUMP: u8 = 3;
const FOLLOW_LINK: u8 = 4;
const OBJECT_VERB: u8 = 5;
const PLAY: u8 = 6;
const NAMED_SHOW: u8 = 7;

/// What a hyperlink leads to outside this presentation (`LinkToEnum`).
const TO_PRESENTATION: u8 = 9;
const TO_FILE: u8 = 10;

/// How an action is taken: the shape lights up, the sounds stop, and a named show comes back.
const ANIMATED: u8 = 1;
const STOPS_SOUND: u8 = 2;
const RETURNS: u8 = 4;

/// What a hyperlink's flags say: it leads to a named show, which comes back.
const TO_NAMED_SHOW: u32 = 2;
const SHOW_RETURNS: u32 = 4;

/// An action ([MS-PPT] 2.6.10 `InteractiveInfoAtom`) with the name it states: a macro, a program or
/// a named show.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Interactive {
    pub action: u8,
    pub verb: u8,
    /// 1 next, 2 previous, 3 first, 4 last slide, 5 last viewed, 6 end of the show.
    pub jump: u8,
    pub flags: u8,
    /// What the hyperlink leads to.
    pub to: u8,
    pub hyperlink: u32,
    pub sound: u32,
    pub name: String,
}

impl Interactive {
    /// The action the container `info` states.
    pub fn read(info: &Record<'_>) -> Option<Interactive> {
        let atom = info.child(kind::INTERACTIVE_INFO_ATOM)?;
        Some(Interactive {
            sound: atom.u32(0)?,
            hyperlink: atom.u32(4)?,
            action: atom.u8(8)?,
            verb: atom.u8(9)?,
            jump: atom.u8(10)?,
            flags: atom.u8(11).unwrap_or(0),
            to: atom.u8(12).unwrap_or(0),
            name: info
                .child(kind::CSTRING)
                .map(|name| name.string())
                .unwrap_or_default(),
        })
    }
}

/// An action on a range of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TextLink {
    pub start: usize,
    pub end: usize,
    /// Whether the pointer over the text takes it, not a click.
    pub pointed: bool,
    pub action: Interactive,
}

/// Reads the actions among the records of a text: each is followed by the range it stands on.
#[derive(Debug, Default)]
pub(crate) struct TextLinks {
    pending: Option<TextLink>,
}

impl TextLinks {
    /// Takes the record `r`; the link it completes.
    pub fn take(&mut self, r: &Record<'_>) -> Option<TextLink> {
        match r.kind {
            kind::INTERACTIVE_INFO => {
                self.pending = Interactive::read(r).map(|action| TextLink {
                    start: 0,
                    end: 0,
                    pointed: r.instance != 0,
                    action,
                });
                None
            }
            kind::TEXT_INTERACTIVE_INFO_ATOM => {
                let (start, end) = (r.u32(0)? as usize, r.u32(4)? as usize);
                self.pending
                    .take()
                    .map(|link| TextLink { start, end, ..link })
            }
            _ => None,
        }
    }
}

/// A hyperlink of the presentation.
#[derive(Debug, Default)]
struct Hyperlink {
    address: String,
    location: String,
    tip: String,
    flags: u32,
}

/// The hyperlinks of the presentation by the number an action names them with.
#[derive(Debug, Default)]
pub(crate) struct Hyperlinks {
    named: BTreeMap<u32, Hyperlink>,
}

impl Hyperlinks {
    /// The hyperlinks the document `doc` lists, the first of a number winning, with what
    /// PowerPoint 2000 states beside them.
    pub fn read(doc: &Record<'_>) -> Hyperlinks {
        let mut links = Hyperlinks::default();
        for h in doc
            .child(kind::EX_OBJ_LIST)
            .into_iter()
            .flat_map(|list| list.children())
            .filter(|r| r.kind == kind::EX_HYPERLINK)
        {
            let Some(id) = h.child(kind::EX_HYPERLINK_ATOM).and_then(|a| a.u32(0)) else {
                continue;
            };
            let string = |instance: u16| {
                h.children()
                    .find(|r| r.kind == kind::CSTRING && r.instance == instance)
                    .map(|r| r.string())
                    .unwrap_or_default()
            };
            links.named.entry(id).or_insert_with(|| Hyperlink {
                address: string(1),
                location: string(3),
                ..Hyperlink::default()
            });
        }
        let more = doc
            .child(kind::DOC_INFO_LIST)
            .and_then(|list| program_tag(&list, "___PPT9"));
        for r in more
            .iter()
            .flat_map(|tag| tag.held())
            .filter(|r| r.kind == kind::EX_HYPERLINK_9)
        {
            let link = r
                .child(kind::EX_HYPERLINK_ATOM)
                .and_then(|a| a.u32(0))
                .and_then(|id| links.named.get_mut(&id));
            if let Some(link) = link {
                link.tip = r
                    .child(kind::CSTRING)
                    .map(|tip| tip.string())
                    .unwrap_or_default();
                link.flags = r
                    .child(kind::EX_HYPERLINK_FLAGS_ATOM)
                    .and_then(|a| a.u32(0))
                    .unwrap_or(0);
            }
        }
        links
    }
}

/// For each of `len` characters, the index of the first of `ranges` (a start and an end) that covers
/// it. Ranges may overlap and run past the text: a character takes the first that reaches it, and
/// each character is visited once, through a pointer to the next character none has taken yet.
pub(crate) fn link_index(ranges: &[(usize, usize)], len: usize) -> Vec<Option<usize>> {
    let mut taken: Vec<Option<usize>> = vec![None; len];
    let mut next: Vec<usize> = (0..=len).collect();
    let root = |next: &mut Vec<usize>, mut at: usize| {
        let mut top = at;
        while next[top] != top {
            top = next[top];
        }
        while next[at] != top {
            let after = next[at];
            next[at] = top;
            at = after;
        }
        top
    };
    for (n, (start, end)) in ranges.iter().enumerate() {
        let end = (*end).min(len);
        let mut at = root(&mut next, (*start).min(len));
        while at < end {
            taken[at] = Some(n);
            next[at] = at + 1;
            at = root(&mut next, at + 1);
        }
    }
    taken
}

/// The element `tag` of the action `l`; none for one that does nothing. A target that is not found
/// is counted.
pub(crate) fn link_xml(
    tag: &str,
    l: &Interactive,
    cx: &Context<'_>,
    rels: &mut Rels,
) -> Option<String> {
    let link = matches!(l.action, JUMP | FOLLOW_LINK | NAMED_SHOW)
        .then(|| cx.hyperlinks.named.get(&l.hyperlink))
        .flatten();
    let target = match l.action {
        NOTHING => None,
        _ => match target(l, link, cx, rels) {
            Some(target) => Some(target),
            None => {
                cx.leave(Left::ClickAction);
                None
            }
        },
    };
    let sound = (l.sound != 0)
        .then(|| {
            let sound = cx.sounds.attributes(l.sound, rels);
            if sound.is_none() {
                cx.leave(Left::ActionSound);
            }
            sound
        })
        .flatten()
        .map(|sound| format!("<a:snd {sound}/>"))
        .unwrap_or_default();
    let has = |flag: u8| l.flags & flag != 0;
    if target.is_none() && sound.is_empty() && !has(ANIMATED) && !has(STOPS_SOUND) {
        return None;
    }
    let (rid, action) = target.unwrap_or((String::new(), "ppaction://noaction".into()));
    let mut attributes = format!(" r:id=\"{rid}\"");
    if !action.is_empty() {
        attributes += &format!(" action=\"{}\"", esc(&action));
    }
    if let Some(tip) = link.map(|link| &link.tip).filter(|tip| !tip.is_empty()) {
        attributes += &format!(" tooltip=\"{}\"", esc(tip));
    }
    if has(ANIMATED) {
        attributes += " highlightClick=\"1\"";
    }
    if has(STOPS_SOUND) && sound.is_empty() {
        attributes += " endSnd=\"1\"";
    }
    Some(format!("<{tag}{attributes}>{sound}</{tag}>"))
}

/// Where the action `l` leads by `link`, the hyperlink it follows: the relationship and the action
/// of the element.
fn target(
    l: &Interactive,
    link: Option<&Hyperlink>,
    cx: &Context<'_>,
    rels: &mut Rels,
) -> Option<(String, String)> {
    let alone = |action: String| Some((String::new(), action));
    let jump = |to: &str| alone(format!("ppaction://hlinkshowjump?jump={to}"));
    let show = |name: &str, returns: bool| {
        let id = cx.shows.number(name)?;
        let returns = if returns { "&return=true" } else { "" };
        alone(format!("ppaction://customshow?id={id}{returns}"))
    };
    match l.action {
        RUN_MACRO if !l.name.is_empty() => alone(format!("ppaction://macro?name={}", l.name)),
        RUN_PROGRAM if !l.name.is_empty() => {
            let rid = rels.add(REL_HYPERLINK, &file_address(&l.name), true);
            Some((rid, "ppaction://program".into()))
        }
        JUMP => jump(match l.jump {
            1 => "nextslide",
            2 => "previousslide",
            3 => "firstslide",
            4 => "lastslide",
            5 => "lastslideviewed",
            6 => "endshow",
            _ => return None,
        }),
        OBJECT_VERB => alone(format!("ppaction://ole?verb={}", l.verb)),
        PLAY => alone("ppaction://media".to_string()),
        NAMED_SHOW => show(&l.name, l.flags & RETURNS != 0),
        FOLLOW_LINK => {
            let link = link?;
            if !link.address.is_empty() {
                let action = match l.to {
                    TO_PRESENTATION => other_show(&link.location),
                    TO_FILE => "ppaction://hlinkfile".into(),
                    _ => String::new(),
                };
                let file = matches!(l.to, TO_PRESENTATION | TO_FILE);
                let number = Numbered::Hyperlink(l.hyperlink, file);
                let rid = rels.numbered(number, REL_HYPERLINK, || {
                    let address = match file {
                        true => file_address(&link.address),
                        false => link.address.clone(),
                    };
                    match link.location.as_str() {
                        "" => address,
                        location => format!("{address}#{location}"),
                    }
                });
                return Some((rid, action));
            }
            // A place in this presentation: "slide identifier,slide number,title", where a
            // named one has no identifier.
            let mut place = link.location.splitn(3, ',');
            let (id, _, title) = (place.next()?, place.next(), place.next());
            if let Ok(id) = id.trim().parse::<u32>() {
                let (_, part) = cx
                    .slide_parts
                    .binary_search_by_key(&id, |(sid, _)| *sid)
                    .ok()
                    .map(|n| &cx.slide_parts[n])?;
                let part = format!("../slides/{}", part.rsplit('/').next()?);
                let rid = rels.add(REL_SLIDE, &part, false);
                return Some((rid, "ppaction://hlinksldjump".into()));
            }
            match title? {
                name if link.flags & TO_NAMED_SHOW != 0 => {
                    show(name, link.flags & SHOW_RETURNS != 0)
                }
                "NEXT" => jump("nextslide"),
                "PREV" => jump("previousslide"),
                "FIRST" => jump("firstslide"),
                "LAST" => jump("lastslide"),
                name => show(name, false),
            }
        }
        _ => None,
    }
}

/// The action that opens another presentation at `location` ("slide identifier,slide number,title"),
/// at its first slide when nothing is stated.
fn other_show(location: &str) -> String {
    let mut place = location.splitn(3, ',').skip(1);
    let number = place.next().and_then(|n| n.trim().parse::<u32>().ok());
    format!(
        "ppaction://hlinkpres?slideindex={}&slidetitle={}",
        number.unwrap_or(1),
        place.next().unwrap_or_default()
    )
}

/// The address of the file at `path`, which PowerPoint states as the system writes it.
pub(crate) fn file_address(path: &str) -> String {
    let path = path
        .replace('%', "%25")
        .replace(' ', "%20")
        .replace('\\', "/");
    match path.as_bytes() {
        [drive, b':', ..] if drive.is_ascii_alphabetic() => format!("file:///{path}"),
        // The name of a server comes first.
        [b'/', b'/', ..] => format!("file:{path}"),
        _ => path,
    }
}

#[cfg(test)]
mod tests;
