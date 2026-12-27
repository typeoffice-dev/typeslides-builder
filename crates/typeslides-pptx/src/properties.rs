//! The document properties a package states (`docProps/core.xml`, ECMA-376 Part 2, 11): its title,
//! its author, when it was made and saved, and who saved it last. A deck keeps the part as the
//! package wrote it, so they are read of the part when they are asked for and nothing is kept; the
//! title and the time of a save are written into the part's text, the rest of which stands
//! ([`titled_part`], [`date_package`]).

use std::borrow::Cow;
use std::ops::Range;

use roxmltree::{Document, Node};
use typeslides_model::deck::{Deck, DocumentFile};

#[cfg(doc)]
use crate::date_package;
use crate::saved::{SavedAt, Times};

/// The namespaces of the part: its own, and the Dublin Core elements and terms it holds.
const CORE: &str = "http://schemas.openxmlformats.org/package/2006/metadata/core-properties";
const ELEMENTS: &str = "http://purl.org/dc/elements/1.1/";
const TERMS: &str = "http://purl.org/dc/terms/";
/// The namespace of the attribute that types a time (XML Schema Part 1, 2.6).
const INSTANCE: &str = "http://www.w3.org/2001/XMLSchema-instance";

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
    // The element is written anew: the part gives it no attribute (ECMA-376 Part 2, 11).
    with_element(without_mark(written), (ELEMENTS, "title"), |root| {
        title_element(root, &title)
    })
}

/// The core properties part `part` with `at` as the time of its last save, and as the time it was
/// made too when `times` says so and it states none, everything else as it is written; a new part
/// that states the times alone for none. `None` for a part that does not read as one.
pub(crate) fn dated_part(part: Option<&str>, at: SavedAt, times: Times) -> Option<String> {
    let made = |root: Node<'_, '_>| time_element(root, "created", at);
    let saved = |root: Node<'_, '_>| time_element(root, "modified", at);
    let made_too = times == Times::ModifiedAndCreated;
    let Some(written) = part else {
        let empty = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
             <cp:coreProperties xmlns:cp=\"{CORE}\" xmlns:dc=\"{ELEMENTS}\" \
             xmlns:dcterms=\"{TERMS}\" xmlns:xsi=\"{INSTANCE}\"></cp:coreProperties>"
        );
        let started = match made_too {
            true => with_element(&empty, (TERMS, "created"), made)?,
            false => empty,
        };
        return with_element(&started, (TERMS, "modified"), saved);
    };
    let xml = without_mark(written);
    let dated = with_element(xml, (TERMS, "modified"), saved)?;
    match made_too && core_properties(xml).created.is_none() {
        true => with_element(&dated, (TERMS, "created"), made),
        false => Some(dated),
    }
}

/// The core properties part `xml` with the element `write` makes for its root in the place of the
/// element `name` of a namespace, last in the root where the part states none. `None` for a part
/// that does not read as one.
fn with_element(
    xml: &str,
    (namespace, name): (&str, &str),
    write: impl Fn(Node<'_, '_>) -> String,
) -> Option<String> {
    let tree = read(xml)?;
    let root = tree.root_element();
    if !root.has_tag_name((CORE, "coreProperties")) {
        return None;
    }
    let (range, text) = match element(&tree, namespace, name) {
        Some(stated) => (stated.range(), write(root)),
        None => last_in(xml, root, &write(root)),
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

/// The element `name` of the Dublin Core terms that states `at`, as a child of `root` writes it. Its
/// type is a name with a prefix (ECMA-376 Part 2, 11), so the element uses the prefixes the root
/// binds and declares the ones it does not.
fn time_element(root: Node<'_, '_>, name: &str, at: SavedAt) -> String {
    let bound = |namespace: &str, prefix: &str| match root.lookup_prefix(namespace) {
        Some(prefix) if !prefix.is_empty() => (prefix.to_owned(), String::new()),
        _ => (
            prefix.to_owned(),
            format!(" xmlns:{prefix}=\"{namespace}\""),
        ),
    };
    let (terms, terms_bound) = bound(TERMS, "dcterms");
    let (typed, typed_bound) = bound(INSTANCE, "xsi");
    format!(
        "<{terms}:{name}{terms_bound}{typed_bound} {typed}:type=\"{terms}:W3CDTF\">{at}</{terms}:{name}>"
    )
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

    fn at() -> SavedAt {
        SavedAt::new((2026, 1, 2), (3, 4, 5)).unwrap()
    }

    const SAVED: &str =
        r#"<dcterms:modified xsi:type="dcterms:W3CDTF">2026-01-02T03:04:05Z</dcterms:modified>"#;

    /// The time of a save takes the place of the one before and nothing else of the part moves:
    /// who made it and when, who saved it and how often stand as they are written.
    #[test]
    fn a_save_writes_its_time_and_leaves_the_rest() {
        let made = r#"<dc:creator>Ann</dc:creator><cp:lastModifiedBy>Bo</cp:lastModifiedBy><cp:revision>4</cp:revision><dcterms:created xsi:type="dcterms:W3CDTF">2020-01-02T00:00:00Z</dcterms:created>"#;
        let before = r#"<dcterms:modified xsi:type="dcterms:W3CDTF">2021-02-03T00:00:00Z</dcterms:modified>"#;
        for times in [Times::Modified, Times::ModifiedAndCreated] {
            for (stated, written) in [
                (format!("{before}{made}"), format!("{SAVED}{made}")),
                (
                    format!("<dcterms:modified/>{made}"),
                    format!("{SAVED}{made}"),
                ),
                (made.to_owned(), format!("{made}{SAVED}")),
            ] {
                assert_eq!(
                    dated_part(Some(&part(&stated)), at(), times),
                    Some(part(&written)),
                    "{stated}"
                );
            }
        }
    }

    /// The time a package was made is written where it states none, and only when it is asked for.
    #[test]
    fn a_part_that_states_no_making_gets_one_when_asked() {
        let titled = part("<dc:title>A</dc:title>");
        let made = SAVED.replace("modified", "created");
        assert_eq!(
            dated_part(Some(&titled), at(), Times::Modified),
            Some(part(&format!("<dc:title>A</dc:title>{SAVED}")))
        );
        assert_eq!(
            dated_part(Some(&titled), at(), Times::ModifiedAndCreated),
            Some(part(&format!("<dc:title>A</dc:title>{SAVED}{made}")))
        );
        assert_eq!(dated_part(None, at(), Times::Modified), Some(part(SAVED)));
        assert_eq!(
            dated_part(None, at(), Times::ModifiedAndCreated),
            Some(part(&format!("{made}{SAVED}")))
        );
    }

    /// The type of a time is a name with a prefix, so the element is written with the prefixes the
    /// part binds, and binds the ones it does not.
    #[test]
    fn a_time_is_typed_by_the_prefixes_of_its_part() {
        for root in [
            format!(
                r#"<c:coreProperties xmlns:c="{CORE}" xmlns:t="{TERMS}" xmlns:i="{INSTANCE}">"#
            ),
            format!(r#"<c:coreProperties xmlns:c="{CORE}" xmlns:t="{TERMS}">"#),
            format!(r#"<c:coreProperties xmlns:c="{CORE}">"#),
            // The usual prefix, bound to something else.
            format!(r#"<c:coreProperties xmlns:c="{CORE}" xmlns:dcterms="urn:other">"#),
        ] {
            let xml = format!("{root}</c:coreProperties>");
            let written = dated_part(Some(&xml), at(), Times::ModifiedAndCreated).unwrap();
            let tree = Document::parse(&written).unwrap();
            for name in ["modified", "created"] {
                let time = element(&tree, TERMS, name).unwrap();
                let stated = time.attribute((INSTANCE, "type")).unwrap();
                let (prefix, kind) = stated.split_once(':').unwrap();
                assert_eq!(kind, "W3CDTF", "{written}");
                assert_eq!(time.lookup_namespace_uri(Some(prefix)), Some(TERMS));
                assert_eq!(time.text(), Some("2026-01-02T03:04:05Z"));
            }
        }
        let unprefixed = format!(r#"<coreProperties xmlns="{CORE}"/>"#);
        let written = dated_part(Some(&unprefixed), at(), Times::Modified).unwrap();
        assert_eq!(
            core_properties(&written).modified.as_deref(),
            Some("2026-01-02T03:04:05Z")
        );
    }

    #[test]
    fn a_part_that_does_not_read_takes_no_time() {
        let long = part(&format!("<dc:title>{}</dc:title>", "a".repeat(PART_MOST)));
        for broken in [
            "",
            "<cp:coreProperties>",
            "<other/>",
            "<!DOCTYPE a><a/>",
            &long,
        ] {
            for times in [Times::Modified, Times::ModifiedAndCreated] {
                assert_eq!(dated_part(Some(broken), at(), times), None);
            }
        }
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
