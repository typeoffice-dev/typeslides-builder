//! Links to custom shows (`ppaction://customshow?id=<id>`) and the custom shows a deck has.
//!
//! PowerPoint 16.114 opens a deck whose slide links to a custom show id the deck does not have,
//! then asks to repair it, saved or not (`testing/powerpoint-probes/link-forms`, `showMissing`).
//! An authored slide stating such a link is refused (`reference-dangling`); an imported one is
//! kept as read and told by the import.

use std::collections::BTreeSet;

use typeslides_model::deck::Deck;

/// What a custom show link's action starts with, before its id.
const CUSTOM_SHOW: &str = "ppaction://customshow?id=";

/// The custom show ids the links of a part written as `xml` name, in order, each once.
pub(crate) fn show_ids_in(xml: &str) -> Vec<i64> {
    let mut out = Vec::new();
    let mut met = BTreeSet::new();
    for rest in xml.split(CUSTOM_SHOW).skip(1) {
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if let Ok(id) = digits.parse::<i64>()
            && met.insert(id)
        {
            out.push(id);
        }
    }
    out
}

/// The ids of the custom shows `deck` has.
pub(crate) fn custom_show_ids(deck: &Deck) -> BTreeSet<i64> {
    deck.presentation
        .cust_show_lst
        .iter()
        .flat_map(|l| l.cust_show.iter().filter_map(|c| c.id))
        .collect()
}

/// The links of `deck`'s slides to a custom show it does not have, one line each.
#[must_use]
pub fn missing_custom_shows(deck: &Deck) -> Vec<String> {
    let shows = custom_show_ids(deck);
    deck.slides
        .iter()
        .flat_map(|s| {
            let xml = typecore_ooxml::write_fragment(&s.slide, "p:sld");
            show_ids_in(&xml)
                .into_iter()
                .filter(|id| !shows.contains(id))
                .map(|id| {
                    format!(
                        "slide {}: a link names the custom show {id}, which the deck does not have",
                        s.key
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ids_a_part_links_to_are_read_once_each_in_order() {
        let xml = r#"<a:hlinkClick r:id="" action="ppaction://customshow?id=3&amp;return=true"/><a:hlinkClick r:id="" action="ppaction://customshow?id=0"/><a:hlinkClick r:id="" action="ppaction://customshow?id=3"/><a:hlinkClick r:id="" action="ppaction://customshow?id="/>"#;
        assert_eq!(show_ids_in(xml), vec![3, 0]);
    }
}
