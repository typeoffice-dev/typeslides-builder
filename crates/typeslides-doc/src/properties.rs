//! The document properties a package states (`docProps/core.xml`, ECMA-376 Part 2, 11): its title,
//! its author and who saved it last. A deck keeps the part as the package wrote it, so they are
//! read of the part when they are asked for and nothing is kept; the title is written into the
//! part's text, the rest of which stands ([`titled_part`]).

use std::borrow::Cow;
use std::ops::Range;

use roxmltree::{Document, Node};
use typeslides_model::deck::{Deck, DocumentFile};

/// The namespaces of the part: its own, and the Dublin Core elements and terms it holds.
const CORE: &str = "http://schemas.openxmlformats.org/package/2006/metadata/core-properties";
const ELEMENTS: &str = "http://purl.org/dc/elements/1.1/";
const TERMS: &str = "http://purl.org/dc/terms/";

/// The longest part read, in bytes: far more than a package states of itself, and a bound for one
/// made to be costly.
const PART_MOST: usize = 1 << 20;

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
/// element; none of them of a part that does not read.
fn core_properties(xml: &str) -> Properties {
    let Some(part) = read(without_mark(xml)) else {
        return Properties::default();
    };
    let of = |namespace, name| {
        let text = element(&part, namespace, name)?.text()?;
        (!text.trim().is_empty()).then(|| text.to_owned())
    };
    Properties {
        title: of(ELEMENTS, "title"),
        subject: of(ELEMENTS, "subject"),
        author: of(ELEMENTS, "creator"),
        keywords: of(CORE, "keywords"),
        description: of(ELEMENTS, "description"),
        last_modified_by: of(CORE, "lastModifiedBy"),
        created: of(TERMS, "created"),
        modified: of(TERMS, "modified"),
    }
}

/// The part `xml` as a tree; `None` for text that is no XML, that declares entities, or that is
/// longer than a part is ([`PART_MOST`]).
fn read(xml: &str) -> Option<Document<'_>> {
    if xml.len() > PART_MOST {
        return None;
    }
    Document::parse(xml).ok()
}

/// The first element `name` of `namespace` the part's root holds.
fn element<'a, 'input>(
    part: &'a Document<'input>,
    namespace: &str,
    name: &str,
) -> Option<Node<'a, 'input>> {
    part.root_element()
        .children()
        .find(|e| e.has_tag_name((namespace, name)))
}

/// `xml` without the byte order mark a package may write before it.
fn without_mark(xml: &str) -> &str {
    xml.strip_prefix('\u{feff}').unwrap_or(xml)
}

/// The core properties part `part` with `title` as the title it states, everything else as it is
/// written; a new part that states the title alone for none. `None` for a part that does not read
/// as one, whose title has no place.
///
/// The title is one line of text: what XML 1.0 has no character for (2.2) and every line break or
/// tab in it is written as a space.
#[must_use]
pub fn titled_part(part: Option<&str>, title: &str) -> Option<String> {
    let line = one_line(title);
    let title = escaped(&line);
    let Some(written) = part else {
        return Some(format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
             <cp:coreProperties xmlns:cp=\"{CORE}\" xmlns:dc=\"{ELEMENTS}\" \
             xmlns:dcterms=\"{TERMS}\"><dc:title>{title}</dc:title></cp:coreProperties>"
        ));
    };
    let xml = without_mark(written);
    let tree = read(xml)?;
    let root = tree.root_element();
    if !root.has_tag_name((CORE, "coreProperties")) {
        return None;
    }
    let (range, text) = match element(&tree, ELEMENTS, "title") {
        // The element is written anew: the part gives it no attribute (ECMA-376 Part 2, 11).
        Some(stated) => (stated.range(), title_element(root, &title)),
        None => last_in(xml, root, &title_element(root, &title)),
    };
    Some(format!(
        "{}{text}{}",
        &xml[..range.start],
        &xml[range.end..]
    ))
}

/// The title's element as a child of `root` writes it: by the prefix the part gives the Dublin
/// Core elements, or by one it declares itself.
fn title_element(root: Node<'_, '_>, title: &str) -> String {
    match root.lookup_prefix(ELEMENTS).filter(|p| !p.is_empty()) {
        Some(prefix) => format!("<{prefix}:title>{title}</{prefix}:title>"),
        None => format!("<title xmlns=\"{ELEMENTS}\">{title}</title>"),
    }
}

/// Where `child` is written to stand last in `root`, and what is written there: before the root's
/// closing tag, or in place of the end of a root that is one empty tag.
fn last_in(xml: &str, root: Node<'_, '_>, child: &str) -> (Range<usize>, String) {
    let range = root.range();
    let tag = &xml[range.clone()];
    match tag.strip_suffix("/>") {
        // A root that holds nothing has no other tag to mistake for its end.
        Some(open) if !root.has_children() => {
            let name = tag[1..]
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or_default();
            (
                range.start + open.len()..range.end,
                format!(">{child}</{name}>"),
            )
        }
        _ => {
            let close = range.start + tag.rfind("</").unwrap_or(tag.len());
            (close..close, child.to_owned())
        }
    }
}

/// `title` as one line XML can hold: each run of control characters a space, the characters XML
/// 1.0 leaves out taken away, and no space around it.
fn one_line(title: &str) -> String {
    let mut line = String::with_capacity(title.len());
    let mut broken = false;
    for c in title.trim().chars() {
        match c {
            '\u{fffe}' | '\u{ffff}' => {}
            c if c.is_control() => broken = true,
            c => {
                if broken {
                    line.push(' ');
                }
                broken = false;
                line.push(c);
            }
        }
    }
    line
}

/// `text` as the content of an element (XML 1.0, 2.4).
fn escaped(text: &str) -> Cow<'_, str> {
    if !text.contains(['&', '<', '>']) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part as a package writes it: `inside` in its root.
    fn part(inside: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="{CORE}" xmlns:dc="{ELEMENTS}" xmlns:dcterms="{TERMS}" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">{inside}</cp:coreProperties>"#
        )
    }

    #[test]
    fn core_properties_read_their_elements() {
        let p = core_properties(&part(
            r#"<dc:title>A &amp; B</dc:title><dc:creator>Ann</dc:creator>
            <dcterms:created xsi:type="dcterms:W3CDTF">2026-01-02T03:04:05Z</dcterms:created>
            <dc:subject/><cp:keywords> </cp:keywords>"#,
        ));
        assert_eq!(p.title.as_deref(), Some("A & B"));
        assert_eq!(p.author.as_deref(), Some("Ann"));
        assert_eq!(p.created.as_deref(), Some("2026-01-02T03:04:05Z"));
        assert_eq!(p.subject, None, "an empty element states nothing");
        assert_eq!(p.keywords, None, "a blank one neither");
        assert_eq!(p.modified, None);
    }

    /// An element is known by its namespace: by another prefix it is the same property, and of
    /// another namespace or by a longer name it is none.
    #[test]
    fn an_element_is_read_by_its_namespace() {
        let xml = format!(
            r#"<coreProperties xmlns="{CORE}" xmlns:d="{ELEMENTS}" xmlns:o="urn:other"><o:title>wrong</o:title><d:titles>wrong</d:titles><d:title>right</d:title></coreProperties>"#
        );
        assert_eq!(core_properties(&xml).title.as_deref(), Some("right"));
        assert_eq!(core_properties("no part"), Properties::default());
    }

    /// The title takes the place of the one stated and everything else of the part stands as it
    /// is written, whichever way the part writes the element or leaves it out.
    #[test]
    fn a_title_is_written_into_the_part() {
        let rest = "<dc:creator>Ann</dc:creator><!-- kept --><cp:keywords>k</cp:keywords>";
        let new = "<dc:title>B</dc:title>";
        for (stated, written) in [
            (
                format!("<dc:title>A</dc:title>{rest}"),
                format!("{new}{rest}"),
            ),
            (format!("<dc:title/>{rest}"), format!("{new}{rest}")),
            (
                format!("<dc:title></dc:title>{rest}"),
                format!("{new}{rest}"),
            ),
            (rest.to_owned(), format!("{rest}{new}")),
            (String::new(), new.to_owned()),
        ] {
            assert_eq!(
                titled_part(Some(&part(&stated)), "B"),
                Some(part(&written)),
                "{stated}"
            );
        }
        // A root that is one empty tag, its elements under no prefix.
        let empty = format!(r#"<coreProperties xmlns="{CORE}"/>"#);
        assert_eq!(
            titled_part(Some(&empty), "B"),
            Some(format!(
                r#"<coreProperties xmlns="{CORE}"><title xmlns="{ELEMENTS}">B</title></coreProperties>"#
            ))
        );
    }

    /// What is typed as a title never becomes markup of the part, and the part it makes reads
    /// again whatever characters the title holds.
    #[test]
    fn a_title_is_text_whatever_it_holds() {
        let hostile = "</dc:title><dc:creator>x</dc:creator>&#0; ]]> \"'";
        for at in [None, Some(part("<dc:creator>Ann</dc:creator>"))] {
            let written = titled_part(at.as_deref(), hostile).unwrap();
            let read = core_properties(&written);
            assert_eq!(read.title.as_deref(), Some(hostile));
            assert_eq!(read.author.as_deref(), at.map(|_| "Ann"));
        }
        let written = titled_part(None, " two\r\nlines\tand\u{0}\u{1b}more\u{ffff} ").unwrap();
        assert_eq!(
            core_properties(&written).title.as_deref(),
            Some("two lines and more")
        );
    }

    #[test]
    fn a_part_that_does_not_read_takes_no_title() {
        for broken in ["", "<cp:coreProperties>", "<other/>", "<!DOCTYPE a><a/>"] {
            assert_eq!(titled_part(Some(broken), "B"), None, "{broken}");
        }
        // One made to be costly is not read either.
        let long = part(&format!("<dc:title>{}</dc:title>", "a".repeat(PART_MOST)));
        assert_eq!(titled_part(Some(&long), "B"), None);
        assert_eq!(core_properties(&long), Properties::default());
    }
}
