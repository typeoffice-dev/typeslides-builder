//! The document properties a package states (`docProps/core.xml`, ECMA-376 Part 2, 11): its title,
//! its author and who saved it last. A deck keeps the part as the package wrote it, so they are
//! read of the part when they are asked for and nothing is kept.

use typeslides_model::deck::{Deck, DocumentFile};

/// The document properties the package states; a field the package leaves out is `None`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Properties {
    pub title: Option<String>,
    pub subject: Option<String>,
    pub author: Option<String>,
    pub keywords: Option<String>,
    pub description: Option<String>,
    pub last_modified_by: Option<String>,
    /// W3CDTF text, as the package states it.
    pub created: Option<String>,
    pub modified: Option<String>,
}

impl Properties {
    /// The properties the package of `deck` states; `None` for a deck that carries none.
    #[must_use]
    pub fn of(deck: &Deck) -> Option<Self> {
        let path = deck.document_files.get(&DocumentFile::Core)?;
        let bytes = deck.assets.get(path)?;
        Some(core_properties(&String::from_utf8_lossy(&bytes)))
    }
}

/// The fixed properties of a core properties part (ECMA-376 Part 2, 11), each the text of its
/// element.
fn core_properties(xml: &str) -> Properties {
    Properties {
        title: element_text(xml, "dc:title"),
        subject: element_text(xml, "dc:subject"),
        author: element_text(xml, "dc:creator"),
        keywords: element_text(xml, "cp:keywords"),
        description: element_text(xml, "dc:description"),
        last_modified_by: element_text(xml, "cp:lastModifiedBy"),
        created: element_text(xml, "dcterms:created"),
        modified: element_text(xml, "dcterms:modified"),
    }
}

/// The text of the first element `name`, with its entities read; `None` for an element the part
/// lacks or leaves empty.
fn element_text(xml: &str, name: &str) -> Option<String> {
    let open = format!("<{name}");
    let mut from = 0;
    let start = loop {
        let at = from + xml[from..].find(&open)?;
        let after = xml[at + open.len()..].chars().next()?;
        if after == '>' || after == ' ' || after == '/' {
            break at;
        }
        from = at + open.len();
    };
    let tag_end = start + xml[start..].find('>')?;
    if xml[start..tag_end].ends_with('/') {
        return None;
    }
    let close = format!("</{name}>");
    let end = tag_end + 1 + xml[tag_end + 1..].find(&close)?;
    let text = unescape(&xml[tag_end + 1..end]);
    (!text.trim().is_empty()).then_some(text)
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_properties_read_their_elements() {
        let xml = r#"<cp:coreProperties><dc:title>A &amp; B</dc:title><dc:creator>Ann</dc:creator>
            <dcterms:created xsi:type="dcterms:W3CDTF">2026-01-02T03:04:05Z</dcterms:created>
            <dc:subject/><cp:keywords> </cp:keywords></cp:coreProperties>"#;
        let p = core_properties(xml);
        assert_eq!(p.title.as_deref(), Some("A & B"));
        assert_eq!(p.author.as_deref(), Some("Ann"));
        assert_eq!(p.created.as_deref(), Some("2026-01-02T03:04:05Z"));
        assert_eq!(p.subject, None, "an empty element states nothing");
        assert_eq!(p.keywords, None, "a blank one neither");
        assert_eq!(p.modified, None);
    }

    #[test]
    fn an_element_name_is_not_taken_for_a_longer_one() {
        let xml = "<dc:titles>wrong</dc:titles><dc:title>right</dc:title>";
        assert_eq!(element_text(xml, "dc:title").as_deref(), Some("right"));
    }
}
