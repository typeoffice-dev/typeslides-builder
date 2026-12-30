//! Slide jumps whose slide no relationship names (`ppaction://hlinksldjump` with an empty or a
//! missing `r:id`, or one the part's relationships do not hold), read by the numbers they name it
//! by (`?num=<n>&sid=<id>&cid=<id>`) as PowerPoint 16.114 reads them: `num` is the slide's 1-based
//! position, `sid` its `p:sldId@id`, `cid` its `p14:creationId`. Walking the slides in order, a
//! slide whose id is `sid` and whose creation id is `cid` wins at once; otherwise the first slide
//! whose creation id is `cid`, then a slide whose id is `sid`, then the slide at position `num`.
//! Without `sid` the slide at position `num` is taken. The jump found becomes a relationship to
//! that slide, the form a deck holds and the writer writes; a jump that finds no slide becomes
//! `ppaction://noaction`, as PowerPoint makes it. Measured in PowerPoint 16.114 by pasting such
//! jumps over six slides with a creation id shared by two of them: each tier and the order
//! between them chose the slide the rule names, a `cid` equal to a custom show's id changed
//! nothing, and a jump with neither slide found became `ppaction://noaction`
//! (`testing/powerpoint-probes/numbered-jumps`).
//!
//! A link to a custom show the deck does not have, which PowerPoint asks to repair too, becomes
//! `ppaction://noaction` with them, or by itself ([`without_lost_shows`]). [`super::deck_links`]
//! says which parts of a deck are read so.

use std::collections::{BTreeSet, HashMap, HashSet};

use typecore_model::relationship::{ProductTarget, RelTarget, Relationship};
use typecore_ooxml::{Element, ReadError};
use typeslides_model::deck::SLIDE_RELATIONSHIP;
use typeslides_model::read_part;
use typeslides_model::references::show_ids_in;

/// The elements that state a link: a shape's and words' for a click, a shape's and words' for the
/// pointer.
pub(super) const LINKS: [&str; 3] = ["<a:hlinkClick ", "<a:hlinkHover ", "<a:hlinkMouseOver "];

/// What the links of a deck lead to: the slides' keys in their order, the first slide of each
/// `p:sldId@id`, of each `p14:creationId` and of each pair of both, and the ids of the custom shows.
#[derive(Default)]
pub(super) struct Known {
    keys: Vec<String>,
    by_id: HashMap<i64, usize>,
    by_creation: HashMap<i64, usize>,
    by_both: HashMap<(i64, i64), usize>,
    shows: BTreeSet<i64>,
}

impl Known {
    /// The slides given in their order, each as its key, its id and its creation id, and the ids of
    /// the custom shows.
    pub(super) fn of(
        slides: impl Iterator<Item = (String, Option<i64>, Option<i64>)>,
        shows: &BTreeSet<i64>,
    ) -> Self {
        let mut known = Self {
            shows: shows.clone(),
            ..Self::default()
        };
        for (at, (key, id, creation)) in slides.enumerate() {
            known.keys.push(key);
            if let Some(id) = id {
                known.by_id.entry(id).or_insert(at);
            }
            if let Some(creation) = creation {
                known.by_creation.entry(creation).or_insert(at);
            }
            if let (Some(id), Some(creation)) = (id, creation) {
                known.by_both.entry((id, creation)).or_insert(at);
            }
        }
        known
    }
}

impl Known {
    /// The part written as `xml`, which relates `rels`, with its links read, and the relationships
    /// they add; `None` when it holds none to change. Only a part that names one of the two actions
    /// is read again. Fails when what the links become does not read back.
    pub(super) fn relinked<T: Element>(
        &self,
        xml: &str,
        rels: &[Relationship],
    ) -> Result<Option<(T, Vec<Relationship>)>, ReadError> {
        if !xml.contains(SLIDE_JUMP) && !xml.contains(CUSTOM_SHOW) {
            return Ok(None);
        }
        match rewrite(xml, self, rels) {
            Some((xml, added)) => Ok(Some((read_part(xml.as_bytes())?, added))),
            None => Ok(None),
        }
    }
}

/// `xml`, a part that relates `rels`, with each slide jump of a link ([`LINKS`]) that no
/// relationship names the slide of made a relationship or `ppaction://noaction`, and each link to a
/// custom show that is not there made the latter; and the relationships to add. `None` when it
/// holds none.
fn rewrite(xml: &str, known: &Known, rels: &[Relationship]) -> Option<(String, Vec<Relationship>)> {
    let mut ids = Ids::of(rels);
    let mut added = Vec::new();
    let xml = relinked(xml, |tag| rewritten_tag(tag, known, &mut added, &mut ids))?;
    Some((xml, added))
}

/// The tag `tag` (from `<` to before its `>`) rewritten, when it is a link to change.
fn rewritten_tag(
    tag: &str,
    known: &Known,
    added: &mut Vec<Relationship>,
    ids: &mut Ids,
) -> Option<String> {
    if let Some(nothing) = lost_show(tag, &known.shows) {
        return Some(nothing);
    }
    let jump = Numbered::of(tag, |id| ids.used.contains(id))?;
    Some(match find(known, jump.num, jump.sid, jump.cid) {
        Some(key) => {
            let id = ids.next();
            added.push(Relationship {
                id: id.clone(),
                kind: SLIDE_RELATIONSHIP,
                target: RelTarget::Product(ProductTarget::Unit(key.to_owned())),
            });
            linked(tag, &id, SLIDE_JUMP)
        }
        None => linked(tag, "", NO_ACTION),
    })
}

/// The part written as `xml` with each link to a custom show that is not among `shows` made one that
/// does nothing; `None` when it holds none. Fails when that does not read back.
pub(super) fn without_lost_shows<T: Element>(
    xml: &str,
    shows: &BTreeSet<i64>,
) -> Result<Option<T>, ReadError> {
    relinked(xml, |tag| lost_show(tag, shows))
        .map(|xml| read_part(xml.as_bytes()))
        .transpose()
}

/// The link `tag` as one that does nothing, when it goes to a custom show that is not among `shows`.
fn lost_show(tag: &str, shows: &BTreeSet<i64>) -> Option<String> {
    let [show] = show_ids_in(tag)[..] else {
        return None;
    };
    (!shows.contains(&show)).then(|| linked(tag, "", NO_ACTION))
}

/// `xml`, a slide that stands apart from its presentation, with each slide its jumps name by
/// number named by the place of that number among those found, the first of them at `first`; and
/// the numbers in that order. The ids a jump names beside its number are the other
/// presentation's and are left out. A jump without a number, one to a slide `goes` refuses, and
/// one to a further slide than the first `most` becomes `ppaction://noaction`.
pub(crate) fn apart(
    xml: &str,
    first: usize,
    most: usize,
    goes: impl Fn(i64) -> bool,
) -> (String, Vec<i64>) {
    let mut numbers: Vec<i64> = Vec::new();
    let out = relinked(xml, |tag| {
        let num = Numbered::of(tag, |_| true)?.num.filter(|n| goes(*n));
        let at = num.and_then(|num| {
            numbers.iter().position(|n| *n == num).or_else(|| {
                (numbers.len() < most).then(|| {
                    numbers.push(num);
                    numbers.len() - 1
                })
            })
        });
        Some(match at {
            Some(at) => linked(tag, "", &format!("{SLIDE_JUMP}?num={}", first + at)),
            None => linked(tag, "", NO_ACTION),
        })
    });
    (out.unwrap_or_else(|| xml.to_owned()), numbers)
}

/// `xml`, elements that leave their presentation, with each slide jump a relationship makes named
/// by the slide's number, which `number` gives by the relationship's id: the form PowerPoint
/// 16.114 copies a jump in.
pub(crate) fn numbered(xml: &str, number: impl Fn(&str) -> Option<usize>) -> String {
    relinked(xml, |tag| {
        let number = number(&unescape(&attribute(tag, "r:id")?))?;
        Some(linked(tag, "", &format!("{SLIDE_JUMP}?num={number}")))
    })
    .unwrap_or_else(|| xml.to_owned())
}

/// `xml` with each tag of a link ([`LINKS`]), from `<` to before its `>`, as `with` writes it;
/// `None` when it writes none.
fn relinked(xml: &str, mut with: impl FnMut(&str) -> Option<String>) -> Option<String> {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    let mut changed = false;
    while let Some(at) = rest.find("<a:hlink") {
        let Some(end) = rest[at..].find('>').map(|e| at + e) else {
            break;
        };
        out.push_str(&rest[..at]);
        let tag = &rest[at..end];
        let is_link = LINKS.iter().any(|link| tag.starts_with(link));
        match is_link.then(|| with(tag)).flatten() {
            Some(new) => {
                out.push_str(&new);
                changed = true;
            }
            None => out.push_str(tag),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    changed.then_some(out)
}

/// The action of a jump to the slide its relationship names.
const SLIDE_JUMP: &str = "ppaction://hlinksldjump";
/// What the action of a link to a custom show starts with.
const CUSTOM_SHOW: &str = "ppaction://customshow";
/// The action of a link that does nothing.
const NO_ACTION: &str = "ppaction://noaction";

/// What a slide jump without a relationship names its slide by.
struct Numbered {
    num: Option<i64>,
    sid: Option<i64>,
    cid: Option<i64>,
}

impl Numbered {
    /// What `tag` names its slide by, when it is a slide jump without a relationship: `related`
    /// says whether its part has the relationship of an id.
    fn of(tag: &str, related: impl Fn(&str) -> bool) -> Option<Numbered> {
        let action = unescape(&attribute(tag, "action")?);
        let query = match action.strip_prefix(SLIDE_JUMP)? {
            "" => "",
            rest => rest.strip_prefix('?')?,
        };
        let id = attribute(tag, "r:id").map(|id| unescape(&id));
        if id.is_some_and(|id| !id.trim().is_empty() && related(&id)) {
            return None;
        }
        let value = |key: &str| {
            query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .find_map(|(k, v)| (k == key).then(|| v.trim().parse::<i64>().ok()))
                .flatten()
        };
        Some(Numbered {
            num: value("num"),
            sid: value("sid"),
            cid: value("cid"),
        })
    }
}

/// The declaration of the prefix of a relationship's id.
const RELATING: &str =
    r#" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

/// `tag` with the relationship `id` and the action `action` in place of its own. A link that states
/// no relationship may stand in a part that declares no prefix for one, so it gets the declaration.
fn linked(tag: &str, id: &str, action: &str) -> String {
    let declared = match attribute(tag, "r:id") {
        Some(_) => "",
        None => RELATING,
    };
    let tag = without(&without(tag, "r:id"), "action");
    let closing = if tag.ends_with('/') { "/" } else { "" };
    let open = tag.trim_end_matches('/').trim_end();
    format!(r#"{open}{declared} r:id="{id}" action="{action}"{closing}"#)
}

/// The key of the slide a jump by `num`, `sid` and `cid` names, by PowerPoint's order.
fn find(known: &Known, num: Option<i64>, sid: Option<i64>, cid: Option<i64>) -> Option<&str> {
    let at_num = || usize::try_from(num?).ok()?.checked_sub(1);
    let at = match sid {
        None => at_num(),
        Some(sid) => cid
            .and_then(|cid| known.by_both.get(&(sid, cid)))
            .or_else(|| known.by_creation.get(&cid?))
            .or_else(|| known.by_id.get(&sid))
            .copied()
            .or_else(at_num),
    };
    known.keys.get(at?).map(String::as_str)
}

/// The value of the attribute `name` of `tag`, as written (escaped).
pub(super) fn attribute(tag: &str, name: &str) -> Option<String> {
    let needle = format!(" {name}=\"");
    let at = tag.find(&needle)? + needle.len();
    let end = tag[at..].find('"')?;
    Some(tag[at..at + end].to_owned())
}

/// `tag` without its attribute `name`.
fn without(tag: &str, name: &str) -> String {
    let needle = format!(" {name}=\"");
    let Some(at) = tag.find(&needle) else {
        return tag.to_owned();
    };
    let value = at + needle.len();
    let Some(end) = tag[value..].find('"') else {
        return tag.to_owned();
    };
    format!("{}{}", &tag[..at], &tag[value + end + 1..])
}

/// `text` with the XML entities the writer escapes turned back.
pub(super) fn unescape(text: &str) -> String {
    text.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// The relationship ids a part uses and the next `rIdJump<n>` to try: each id the rewrite adds
/// is found in time that does not grow with the ids already there.
struct Ids {
    used: HashSet<String>,
    next: u64,
    /// How many candidate ids were tried, for the tests' bound.
    #[cfg(test)]
    tried: u64,
}

impl Ids {
    fn of(rels: &[Relationship]) -> Self {
        Self {
            used: rels.iter().map(|r| r.id.clone()).collect(),
            next: 1,
            #[cfg(test)]
            tried: 0,
        }
    }

    /// A relationship id no relationship of the part uses, taken.
    fn next(&mut self) -> String {
        loop {
            let id = format!("rIdJump{}", self.next);
            self.next += 1;
            #[cfg(test)]
            {
                self.tried += 1;
            }
            if self.used.insert(id.clone()) {
                return id;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_model::relationship::RelKind;

    fn known() -> Known {
        let slides = [(256, 11), (257, 12), (258, 13)].into_iter().enumerate();
        Known::of(
            slides.map(|(i, (id, creation))| (format!("s{}", i + 1), Some(id), Some(creation))),
            &BTreeSet::from([0]),
        )
    }

    #[test]
    fn a_jump_by_a_relationship_is_written_by_the_number_of_its_slide() {
        let link =
            |id: &str, action: &str| format!(r#"<a:hlinkClick r:id="{id}" tooltip="x"{action}/>"#);
        let xml = [
            link("rId1", r#" action="ppaction://hlinksldjump""#),
            link("rId2", ""),
        ]
        .concat();
        let written = numbered(&xml, |id| (id == "rId1").then_some(12));
        assert_eq!(
            written,
            [
                r#"<a:hlinkClick tooltip="x" r:id="" action="ppaction://hlinksldjump?num=12"/>"#
                    .to_owned(),
                link("rId2", ""),
            ]
            .concat()
        );
    }

    #[test]
    fn a_slide_apart_from_its_presentation_names_each_slide_by_the_place_of_its_number() {
        let link = |action: &str| format!(r#"<a:hlinkClick r:id="" action="{action}"/>"#);
        let jump = |query: &str| link(&format!("ppaction://hlinksldjump{query}"));
        let said = "<a:t>ppaction://hlinksldjump?num=7</a:t>";
        let xml = [
            jump("?num=12"),
            jump("?num=3&amp;sid=256&amp;cid=9"),
            said.to_owned(),
            jump("?num=12"),
            jump("?num=0"),
            jump(""),
            jump("?num=99"),
            link("ppaction://hlinkshowjump?jump=nextslide"),
        ]
        .concat();
        let (apart, numbers) = apart(&xml, 2, 2, |number| number > 0);
        assert_eq!(numbers, [12, 3]);
        let expected = [
            jump("?num=2"),
            jump("?num=3"),
            said.to_owned(),
            jump("?num=2"),
            link(NO_ACTION),
            link(NO_ACTION),
            link(NO_ACTION),
            link("ppaction://hlinkshowjump?jump=nextslide"),
        ]
        .concat();
        assert_eq!(apart, expected);
    }

    #[test]
    fn the_slide_is_found_in_powerpoints_order() {
        let k = known();
        assert_eq!(find(&k, Some(2), None, None), Some("s2"));
        assert_eq!(find(&k, Some(9), None, None), None);
        // sid and cid agree: that slide.
        assert_eq!(find(&k, Some(1), Some(258), Some(13)), Some("s3"));
        // cid wins over sid, sid over num.
        assert_eq!(find(&k, Some(1), Some(258), Some(12)), Some("s2"));
        assert_eq!(find(&k, Some(1), Some(258), Some(99)), Some("s3"));
        // Neither matches: the position.
        assert_eq!(find(&k, Some(1), Some(999), Some(99)), Some("s1"));
        assert_eq!(find(&k, None, Some(999), None), None);
    }

    #[test]
    fn many_jumps_on_one_slide_take_ids_in_linear_time() {
        let k = known();
        let jumps = 5000;
        let rels: Vec<Relationship> = (1..=jumps)
            .map(|n| Relationship {
                id: format!("rIdJump{}", n * 2),
                kind: RelKind::Hyperlink,
                target: RelTarget::External("x".into()),
            })
            .collect();
        let xml: String = (0..jumps)
            .map(|_| r#"<a:hlinkClick r:id="" action="ppaction://hlinksldjump?num=1"/>"#)
            .collect();
        let mut ids = Ids::of(&rels);
        let mut added = Vec::new();
        for _ in 0..jumps {
            let _ = rewritten_tag(
                r#"<a:hlinkClick r:id="" action="ppaction://hlinksldjump?num=1"/"#,
                &k,
                &mut added,
                &mut ids,
            );
        }
        // Each taken id costs at most one try past an id already used.
        assert!(ids.tried <= 2 * jumps as u64 + 1, "{}", ids.tried);
        let all: HashSet<&str> = rels.iter().chain(&added).map(|r| r.id.as_str()).collect();
        assert_eq!(all.len(), 2 * jumps, "ids are unique");
        assert!(rewrite(&xml, &k, &rels).is_some());
    }

    #[test]
    fn a_jump_by_number_becomes_a_relationship_or_no_action() {
        let k = known();
        let to_slide = |id: &str, key: &str| Relationship {
            id: id.into(),
            kind: SLIDE_RELATIONSHIP,
            target: RelTarget::Product(ProductTarget::Unit(key.into())),
        };
        let rels = [to_slide("rId4", "s1")];
        let xml = r#"<p:x><a:hlinkClick r:id="" action="ppaction://hlinksldjump?num=2&amp;sid=999"/><a:hlinkMouseOver action="ppaction://hlinksldjump?num=7"/><a:hlinkClick r:id="rId4" action="ppaction://hlinksldjump"/></p:x>"#;
        let (out, added) = rewrite(xml, &k, &rels).expect("rewritten");
        assert_eq!(
            out,
            format!(
                r#"<p:x><a:hlinkClick r:id="rIdJump1" action="ppaction://hlinksldjump"/><a:hlinkMouseOver{RELATING} r:id="" action="ppaction://noaction"/><a:hlinkClick r:id="rId4" action="ppaction://hlinksldjump"/></p:x>"#
            )
        );
        assert_eq!(added, [to_slide("rIdJump1", "s2")]);
        assert_eq!(rewrite("<p:x/>", &k, &rels), None);
        // A shape's link for the pointer names its slide the same way.
        let hover = r#"<a:hlinkHover r:id="" action="ppaction://hlinksldjump?num=3"/>"#;
        assert_eq!(
            rewrite(hover, &k, &rels).map(|(xml, _)| xml).as_deref(),
            Some(r#"<a:hlinkHover r:id="rIdJump1" action="ppaction://hlinksldjump"/>"#)
        );
    }

    #[test]
    fn a_jump_whose_relationship_is_not_there_is_read_by_its_number() {
        let k = known();
        let jump = |id: &str, query: &str| {
            format!(r#"<a:hlinkClick r:id="{id}" action="ppaction://hlinksldjump{query}"/>"#)
        };
        let xml = [jump("rId9", "?num=2"), jump("rId9", "")].concat();
        let (out, added) = rewrite(&xml, &k, &[]).expect("rewritten");
        assert_eq!(
            out,
            [
                jump("rIdJump1", ""),
                r#"<a:hlinkClick r:id="" action="ppaction://noaction"/>"#.to_owned(),
            ]
            .concat()
        );
        assert_eq!(added.len(), 1);
    }

    #[test]
    fn a_link_to_a_custom_show_that_is_not_there_does_nothing() {
        let k = known();
        let show = |id: usize| {
            format!(
                r#"<a:hlinkClick r:id="" action="ppaction://customshow?id={id}&amp;return=true"/>"#
            )
        };
        let xml = [show(0), show(7)].concat();
        let (out, added) = rewrite(&xml, &k, &[]).expect("rewritten");
        let nothing = r#"<a:hlinkClick r:id="" action="ppaction://noaction"/>"#;
        assert_eq!(out, [&show(0), nothing].concat());
        assert_eq!(added, []);
        assert_eq!(rewrite(&show(0), &k, &[]), None);
    }
}
