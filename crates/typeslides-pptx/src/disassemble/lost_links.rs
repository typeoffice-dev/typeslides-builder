//! The links of a slide and of its comments that name a relationship the part does not hold. What
//! they are on is drawn, and they lead nowhere; reading the package says how many there are.

use std::collections::HashSet;

use typecore_model::relationship::Relationship;

use super::numbered_jumps::{LINKS, attribute, unescape};

/// The most characters of an id a warning names.
const NAMED: usize = 40;

/// What is told of the links of the part called `of`, read from its `xml`, whose relationship is
/// not among `rels`; `None` when there are none.
pub(super) fn leading_nowhere(of: &str, xml: &str, rels: &[Relationship]) -> Option<String> {
    let held: HashSet<&str> = rels.iter().map(|rel| rel.id.as_str()).collect();
    let lost = |tag: &str| {
        let id = attribute(tag, "r:id").map(|id| unescape(&id))?;
        let named = !id.is_empty() && !held.contains(id.as_str());
        (named && needs_relationship(tag)).then_some(id)
    };
    let mut first: Option<(usize, String)> = None;
    let mut count = 0_usize;
    for element in LINKS {
        for (at, _) in xml.match_indices(element) {
            // A start tag holds no `<`.
            let tag = xml[at + 1..].split(['<', '>']).next().unwrap_or_default();
            if let Some(id) = lost(tag) {
                count += 1;
                if first.as_ref().is_none_or(|(before, _)| at < *before) {
                    first = Some((at, id));
                }
            }
        }
    }
    let (_, id) = first?;
    let id: String = id.chars().take(NAMED).collect();
    Some(format!(
        "{of}: links that lead nowhere, their relationship is not in the file: {count}, the \
         first names {id:?}"
    ))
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
    fn an_id_of_any_length_is_named_by_its_first_characters() {
        let xml = format!(r#"<a:hlinkClick r:id="{}"/>"#, "링".repeat(10_000)).repeat(3);
        let line = told(&xml).expect("a line");
        assert!(
            line.contains(": 3,") && line.chars().count() < 160,
            "{line}"
        );
    }
}
