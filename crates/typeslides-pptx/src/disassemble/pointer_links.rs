//! The links a deck asks to follow when the pointer comes onto an element (`a:hlinkHover` of a
//! shape, `a:hlinkMouseOver` of words) that leave the presentation. A show moves by such a link
//! and opens nothing by it: an address, a file, another presentation, a program, a macro and an
//! object's action wait for a click. Reading the package says how many of each a slide holds.

use std::collections::BTreeMap;

use typecore_model::relationship::{RelTarget, Relationship};

use super::numbered_jumps::{attribute, unescape};

/// The elements that state a link for the pointer.
const FOR_THE_POINTER: [&str; 2] = ["<a:hlinkHover ", "<a:hlinkMouseOver "];

/// What the links for the pointer of the slide `slide` would open outside the presentation, read
/// from its `xml` and its relationships `rels`; `None` when they open nothing.
pub(super) fn left_to_a_click(slide: &str, xml: &str, rels: &[Relationship]) -> Option<String> {
    let mut found: BTreeMap<&'static str, usize> = BTreeMap::new();
    for element in FOR_THE_POINTER {
        for (at, _) in xml.match_indices(element) {
            // A start tag holds no `<`. What stands in the text of an element kept as it was read
            // may have the look of one that never ends.
            let tag = &xml[at + 1..];
            let tag = tag.split(['<', '>']).next().unwrap_or_default();
            if let Some(what) = outside(tag, rels) {
                *found.entry(what).or_default() += 1;
            }
        }
    }
    if found.is_empty() {
        return None;
    }
    let what: Vec<String> = found
        .iter()
        .map(|(what, n)| format!("{what} ({n})"))
        .collect();
    Some(format!(
        "{slide}: a link the pointer follows without a click opens {}; a show opens it on a click \
         alone",
        what.join(", ")
    ))
}

/// What the link of `tag` opens outside the presentation; `None` for a move of the show, a link
/// that does nothing and one that names no target.
fn outside(tag: &str, rels: &[Relationship]) -> Option<&'static str> {
    let action = attribute(tag, "action")
        .map(|a| unescape(&a))
        .unwrap_or_default();
    let named = match action.strip_prefix("ppaction://") {
        Some(verb) => verb.split('?').next().unwrap_or_default(),
        None => {
            let id = attribute(tag, "r:id")?;
            let target = &rels.iter().find(|r| r.id == id)?.target;
            return match target {
                RelTarget::Product(_) => None,
                _ => Some("an address or a file"),
            };
        }
    };
    match named {
        "hlinkfile" => Some("an address or a file"),
        "hlinkpres" => Some("another presentation"),
        "program" => Some("a program"),
        "macro" => Some("a macro"),
        "ole" => Some("an object's action"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use typecore_model::relationship::RelKind;

    use super::*;

    #[test]
    fn what_only_looks_like_a_link_is_read_up_to_the_next_element() {
        let rels = [Relationship {
            id: "rId1".into(),
            kind: RelKind::Hyperlink,
            target: RelTarget::External("https://example.com/".into()),
        }];
        let text = format!(
            r#"<x><![CDATA[{} r:id="rId1"]]></x>"#,
            "<a:hlinkHover ".repeat(1000)
        );
        // Only the last holds the attribute; read up to the next `>`, all of them would.
        let line = left_to_a_click("slide1", &text, &rels).expect("the last one");
        assert!(line.contains("an address or a file (1)"), "{line}");
    }

    #[test]
    fn only_what_leaves_the_presentation_is_told_of() {
        let rels = [Relationship {
            id: "rId1".into(),
            kind: RelKind::Hyperlink,
            target: RelTarget::External("https://example.com/".into()),
        }];
        let told = |xml: &str| left_to_a_click("slide1", xml, &rels);
        for inside in [
            r#"<a:hlinkHover r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/>"#,
            r#"<a:hlinkMouseOver r:id="" action="ppaction://customshow?id=0&amp;return=true"/>"#,
            r#"<a:hlinkHover r:id="" action="ppaction://noaction"><a:snd r:embed="rId2"/></a:hlinkHover>"#,
            r#"<a:hlinkHover r:id="rId9"/>"#,
            r#"<a:hlinkClick r:id="rId1"/>"#,
        ] {
            assert_eq!(told(inside), None, "{inside}");
        }
        let line = told(
            r#"<a:hlinkHover r:id="rId1"/><a:hlinkMouseOver r:id="rId1" action="ppaction://hlinkfile"/><a:hlinkHover r:id="" action="ppaction://macro?name=M"/><a:hlinkHover r:id="rId1" action="ppaction://program"/>"#,
        );
        assert_eq!(
            line.as_deref(),
            Some(
                "slide1: a link the pointer follows without a click opens a macro (1), a program \
                 (1), an address or a file (2); a show opens it on a click alone"
            )
        );
    }
}
