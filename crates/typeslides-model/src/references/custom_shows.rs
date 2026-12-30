//! Links to custom shows (`ppaction://customshow?id=<id>`) and the custom shows a presentation has.
//!
//! PowerPoint 16.114 opens a deck that links to a custom show id the deck does not have, then asks
//! to repair it, saved or not (`testing/powerpoint-probes/link-forms`, `showMissing`). An authored
//! slide stating such a link is refused (`reference-dangling`); one read from a package is read as
//! a link that does nothing, and told.

use std::collections::BTreeSet;

use crate::schema::p;

/// What a custom show link's action starts with, before its id.
const CUSTOM_SHOW: &str = "ppaction://customshow?id=";

/// The custom show ids the links of a part written as `xml` name, in order, each once.
pub fn show_ids_in(xml: &str) -> Vec<i64> {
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

/// The ids of the custom shows `presentation` has.
pub fn custom_show_ids(presentation: &p::Presentation) -> BTreeSet<i64> {
    presentation
        .cust_show_lst
        .iter()
        .flat_map(|l| l.cust_show.iter().filter_map(|c| c.id))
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
