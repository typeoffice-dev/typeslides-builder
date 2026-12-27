//! Slide jumps that name their slide by number rather than by relationship
//! (`ppaction://hlinksldjump?num=<n>&sid=<id>&cid=<id>` with an empty or missing `r:id`), read as
//! PowerPoint 16.114 reads them: `num` is the slide's 1-based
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
//! Only a slide whose XML names such a jump is written and read again, so a deck without one
//! costs one search of each slide's text.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use typecore_model::relationship::{ProductTarget, RelTarget, Relationship};
use typeslides_model::deck::{SLIDE_RELATIONSHIP, Slide};

use crate::Root;

/// The elements that state a link: a shape's and words' for a click, a shape's and words' for the
/// pointer.
pub(super) const LINKS: [&str; 3] = ["<a:hlinkClick ", "<a:hlinkHover ", "<a:hlinkMouseOver "];

/// What the slides of the deck are known by: the keys in their order, and the first slide of each
/// `p:sldId@id`, of each `p14:creationId` and of each pair of both.
#[derive(Default)]
struct Known {
    keys: Vec<String>,
    by_id: HashMap<i64, usize>,
    by_creation: HashMap<i64, usize>,
    by_both: HashMap<(i64, i64), usize>,
}

impl Known {
    /// The slides given in their order, each as its key, its id and its creation id.
    fn of(slides: impl Iterator<Item = (String, Option<i64>, Option<i64>)>) -> Self {
        let mut known = Self::default();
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

/// Turns every slide jump of `slides` that names its slide by number into a relationship, by
/// the slides' ids (`ids`, `p:sldId@id` to the slide's key). `written` is given each slide with
/// its XML as it goes by, which is written once for every reader of its links.
pub(super) fn resolve(
    slides: &mut [Arc<Slide>],
    ids: &BTreeMap<i64, String>,
    mut written: impl FnMut(&Slide, &str),
) {
    let mut id_of: HashMap<&str, i64> = HashMap::with_capacity(ids.len());
    for (id, key) in ids {
        id_of.entry(key).or_insert(*id);
    }
    let known = Known::of(slides.iter().map(|s| {
        let id = id_of.get(s.key.as_str()).copied();
        (s.key.clone(), id, creation_id(s))
    }));
    for shared in slides.iter_mut() {
        let xml = Root::Slide(Box::new(shared.slide.clone())).write();
        written(shared, &xml);
        if !xml.contains("hlinksldjump") {
            continue;
        }
        // Only a slide with a numbered jump is copied out of its share and written again.
        let slide = Arc::make_mut(shared);
        let mut rels = std::mem::take(&mut slide.rels);
        let rewritten = rewrite(&xml, &known, &mut rels);
        if let Some(rewritten) = rewritten
            && let Ok(read) = typeslides_model::read_part(rewritten.as_bytes())
        {
            slide.slide = read;
        }
        slide.rels = rels;
    }
}

/// The slide's `p14:creationId`, which the reader keeps in its common slide data.
fn creation_id(slide: &Slide) -> Option<i64> {
    slide
        .slide
        .c_sld
        .as_deref()?
        .ext_lst
        .as_deref()?
        .ext
        .iter()
        .find_map(|e| e.creation_id.as_deref()?.val)
}

/// `xml` with each numbered slide jump of a link ([`LINKS`]) made a relationship (added to `rels`)
/// or `ppaction://noaction`; `None` when it holds none.
fn rewrite(xml: &str, known: &Known, rels: &mut Vec<Relationship>) -> Option<String> {
    let mut ids = Ids::of(rels);
    relinked(xml, |tag| rewritten_tag(tag, known, rels, &mut ids))
}

/// The tag `tag` (from `<` to before its `>`) rewritten, when it is a slide jump by number.
fn rewritten_tag(
    tag: &str,
    known: &Known,
    rels: &mut Vec<Relationship>,
    ids: &mut Ids,
) -> Option<String> {
    let jump = Numbered::of(tag)?;
    Some(match find(known, jump.num, jump.sid, jump.cid) {
        Some(key) => {
            let id = ids.next();
            rels.push(Relationship {
                id: id.clone(),
                kind: SLIDE_RELATIONSHIP,
                target: RelTarget::Product(ProductTarget::Unit(key.to_owned())),
            });
            linked(tag, &id, SLIDE_JUMP)
        }
        None => linked(tag, "", NO_ACTION),
    })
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
        let num = Numbered::of(tag)?.num.filter(|n| goes(*n));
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
/// The action of a link that does nothing.
const NO_ACTION: &str = "ppaction://noaction";

/// What a slide jump without a relationship names its slide by.
struct Numbered {
    num: Option<i64>,
    sid: Option<i64>,
    cid: Option<i64>,
}

impl Numbered {
    /// What `tag` names its slide by, when it is a slide jump without a relationship.
    fn of(tag: &str) -> Option<Numbered> {
        let action = unescape(&attribute(tag, "action")?);
        let query = match action.strip_prefix(SLIDE_JUMP)? {
            "" => "",
            rest => rest.strip_prefix('?')?,
        };
        if attribute(tag, "r:id").is_some_and(|r| !r.trim().is_empty()) {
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

/// `tag` with the relationship `id` and the action `action` in place of its own.
fn linked(tag: &str, id: &str, action: &str) -> String {
    let tag = without(&without(tag, "r:id"), "action");
    let closing = if tag.ends_with('/') { "/" } else { "" };
    let open = tag.trim_end_matches('/').trim_end();
    format!(r#"{open} r:id="{id}" action="{action}"{closing}"#)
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

/// The relationship ids a slide uses and the next `rIdJump<n>` to try: each id the rewrite adds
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

    /// A relationship id no relationship of the slide uses, taken.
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
        let mut rels: Vec<Relationship> = (1..=jumps)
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
        for _ in 0..jumps {
            let _ = rewritten_tag(
                r#"<a:hlinkClick r:id="" action="ppaction://hlinksldjump?num=1"/"#,
                &k,
                &mut rels,
                &mut ids,
            );
        }
        // Each taken id costs at most one try past an id already used.
        assert!(ids.tried <= 2 * jumps as u64 + 1, "{}", ids.tried);
        let all: HashSet<&str> = rels.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(all.len(), rels.len(), "ids are unique");
        assert!(rewrite(&xml, &k, &mut rels).is_some());
    }

    #[test]
    fn a_jump_by_number_becomes_a_relationship_or_no_action() {
        let k = known();
        let mut rels = Vec::new();
        let xml = r#"<p:x><a:hlinkClick r:id="" action="ppaction://hlinksldjump?num=2&amp;sid=999"/><a:hlinkMouseOver action="ppaction://hlinksldjump?num=7"/><a:hlinkClick r:id="rId4" action="ppaction://hlinksldjump"/></p:x>"#;
        let out = rewrite(xml, &k, &mut rels).expect("rewritten");
        assert_eq!(
            out,
            r#"<p:x><a:hlinkClick r:id="rIdJump1" action="ppaction://hlinksldjump"/><a:hlinkMouseOver r:id="" action="ppaction://noaction"/><a:hlinkClick r:id="rId4" action="ppaction://hlinksldjump"/></p:x>"#
        );
        assert_eq!(
            rels,
            vec![Relationship {
                id: "rIdJump1".into(),
                kind: SLIDE_RELATIONSHIP,
                target: RelTarget::Product(ProductTarget::Unit("s2".into())),
            }]
        );
        assert_eq!(rewrite("<p:x/>", &k, &mut rels), None);
        // A shape's link for the pointer names its slide the same way.
        let mut rels = Vec::new();
        let hover = r#"<a:hlinkHover r:id="" action="ppaction://hlinksldjump?num=3"/>"#;
        assert_eq!(
            rewrite(hover, &k, &mut rels).as_deref(),
            Some(r#"<a:hlinkHover r:id="rIdJump1" action="ppaction://hlinksldjump"/>"#)
        );
    }
}
