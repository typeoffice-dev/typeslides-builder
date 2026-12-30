//! The links of a part that name what the package does not hold: a relationship, or a custom show.
//! What they are on is drawn, and they lead nowhere; reading the package says how many there are.

use std::collections::{BTreeSet, HashSet};
use std::fmt::Display;

use typecore_model::relationship::Relationship;
use typeslides_model::references::show_ids_in;

use super::numbered_jumps::{LINKS, attribute, unescape};

/// The most characters of an id a warning names.
const NAMED: usize = 40;

/// What is told of the links of the part called `of`, read from its `xml`, whose relationship is
/// not among `rels`; `None` when there are none.
pub(super) fn leading_nowhere(
    of: impl Display,
    xml: &str,
    rels: &[Relationship],
) -> Option<String> {
    let held: HashSet<&str> = rels.iter().map(|rel| rel.id.as_str()).collect();
    let (count, id) = counted(xml, |tag| {
        let id = id_of(tag).filter(|id| !held.contains(id.as_str()))?;
        needs_relationship(tag).then_some(id)
    })?;
    let id: String = id.chars().take(NAMED).collect();
    Some(format!(
        "{of}: links that lead nowhere, their relationship is not in the file: {count}, the \
         first names {id:?}"
    ))
}

/// What is told of the links of the part called `of`, read from its `xml`, to a custom show that is
/// not among `shows`; `None` when there are none.
pub(super) fn to_lost_shows(of: impl Display, xml: &str, shows: &BTreeSet<i64>) -> Option<String> {
    let (count, id) = counted(xml, |tag| {
        let id = *show_ids_in(tag).first()?;
        (!shows.contains(&id)).then_some(id)
    })?;
    Some(format!(
        "{of}: links to a custom show the presentation does not have, which do nothing: {count}, \
         the first names the show {id}"
    ))
}

/// The ids of the relationships the links of `xml` name.
pub(super) fn linked_ids(xml: &str) -> HashSet<String> {
    tags(xml).filter_map(|(_, tag)| id_of(tag)).collect()
}

/// The id of the relationship the link of `tag` names; `None` for an empty one.
fn id_of(tag: &str) -> Option<String> {
    let id = attribute(tag, "r:id").map(|id| unescape(&id))?;
    (!id.is_empty()).then_some(id)
}

/// How many links of `xml` `found` finds something at, with what it finds at the first of them.
fn counted<T>(xml: &str, found: impl Fn(&str) -> Option<T>) -> Option<(usize, T)> {
    let mut first: Option<(usize, T)> = None;
    let mut count = 0_usize;
    for (at, tag) in tags(xml) {
        if let Some(what) = found(tag) {
            count += 1;
            if first.as_ref().is_none_or(|(before, _)| at < *before) {
                first = Some((at, what));
            }
        }
    }
    first.map(|(_, what)| (count, what))
}

/// The tag of each link ([`LINKS`]) of `xml`, from past its `<` to before its `>`, with where it
/// stands: each element's in the order of the part, one element after the other.
fn tags(xml: &str) -> impl Iterator<Item = (usize, &str)> {
    LINKS.iter().flat_map(move |element| {
        xml.match_indices(element).map(move |(at, _)| {
            // A start tag holds no `<`.
            let tag = xml[at + 1..].split(['<', '>']).next().unwrap_or_default();
            (at, tag)
        })
    })
}

/// Whether the link of `tag` goes where its relationship says: the moves of a show, a macro and an
/// object's action go without one, and a jump to a slide may name it by number.
fn needs_relationship(tag: &str) -> bool {
    let action = attribute(tag, "action")
        .map(|action| unescape(&action))
        .unwrap_or_default();
    let Some(action) = action.strip_prefix("ppaction://") else {
        return true;
    };
    let (verb, query) = action.split_once('?').unwrap_or((action, ""));
    match verb {
        "hlinkfile" | "hlinkpres" | "program" => true,
        "hlinksldjump" => !query.split('&').any(|pair| pair.starts_with("num=")),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use typecore_model::relationship::{RelKind, RelTarget};

    use super::*;

    fn told(xml: &str) -> Option<String> {
        let rels = [Relationship {
            id: "rId1".into(),
            kind: RelKind::Hyperlink,
            target: RelTarget::External("https://example.com/".into()),
        }];
        leading_nowhere("slide1", xml, &rels)
    }

    #[test]
    fn links_whose_relationship_the_slide_lacks_are_counted() {
        let xml = [
            r#"<a:hlinkMouseOver r:id="rId8" action="ppaction://hlinkfile"/>"#,
            r#"<a:hlinkClick r:id="rId1"/>"#,
            r#"<a:hlinkClick r:id="rId9" tooltip="x"/>"#,
            r#"<a:hlinkHover r:id="rId9" action="ppaction://hlinksldjump"/>"#,
        ];
        assert_eq!(
            told(&xml.concat()).as_deref(),
            Some(
                "slide1: links that lead nowhere, their relationship is not in the file: 3, the \
                 first names \"rId8\""
            )
        );
    }

    #[test]
    fn a_link_that_needs_no_relationship_or_has_it_is_not_told() {
        for link in [
            r#"<a:hlinkClick r:id="rId1"/>"#,
            r#"<a:hlinkClick r:id=""/>"#,
            r#"<a:hlinkClick r:id="rId9" action="ppaction://hlinkshowjump?jump=nextslide"/>"#,
            r#"<a:hlinkClick r:id="rId9" action="ppaction://hlinksldjump?num=2"/>"#,
            r#"<a:hlinkClick r:id="rId9" action="ppaction://macro?name=M"/>"#,
            r#"<a:hlinkClick r:id="rId9" action="ppaction://noaction"/>"#,
            r#"<a:t>r:id="rId9"</a:t>"#,
        ] {
            assert_eq!(told(link), None, "{link}");
        }
    }

    #[test]
    fn links_to_a_custom_show_that_is_not_there_are_counted() {
        let show = |id: usize| {
            format!(r#"<a:hlinkClick r:id="" action="ppaction://customshow?id={id}"/>"#)
        };
        let xml = [show(0), show(7), show(9), show(7)].concat();
        let shows = BTreeSet::from([0]);
        assert_eq!(
            to_lost_shows("slide1", &xml, &shows).as_deref(),
            Some(
                "slide1: links to a custom show the presentation does not have, which do nothing: \
                 3, the first names the show 7"
            )
        );
        assert_eq!(to_lost_shows("slide1", &show(0), &shows), None);
    }

    #[test]
    fn the_relationships_links_name_are_listed() {
        let xml = r#"<a:hlinkClick r:id="rId3"/><a:hlinkHover r:id=""/><a:hlinkMouseOver r:id="rId5" action="ppaction://hlinksldjump"/><a:blip r:embed="rId7"/>"#;
        assert_eq!(
            linked_ids(xml),
            HashSet::from(["rId3".to_owned(), "rId5".to_owned()])
        );
    }

    #[test]
    fn an_id_of_any_length_is_named_by_its_first_characters() {
        let xml = format!(r#"<a:hlinkClick r:id="{}"/>"#, "링".repeat(10_000)).repeat(3);
        let line = told(&xml).expect("a line");
        assert!(
            line.contains(": 3,") && line.chars().count() < 160,
            "{line}"
        );
    }
}
