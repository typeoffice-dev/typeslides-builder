//! Hiding slides in a package as it is: the `show` attribute of each slide part's root
//! written or removed, every other entry copied as it was stored.
//!
//! A slide's `p:sld@show="0"` keeps it out of a slide show (ECMA-376 Part 1, 19.3.1.38;
//! `docs/design/playback.md`). Hiding a slide writes `show="0"` on its root; showing it again
//! removes the attribute, so a slide hidden and shown again holds the bytes it was read with.
//! Only the slide parts that change are inflated and written again; every other entry,
//! compressed data and all, is copied from the package as stored. A digital signature that
//! signs a slide changed is dropped with a warning, as any edit of a part it signs drops it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::ops::Range;

use quick_xml::Reader;
use quick_xml::events::Event;
use typecore_ooxml::attribute_value;

use crate::disassemble::{parse_rels, rels_name};
use crate::merge::{entry_names, write_over};
use crate::saved::{SavedAt, date_entries};
use crate::{PptxError, signature};
use typecore_package::compound;
use typecore_package::limits::{Entries, ReadLimits, UnzipError};

/// A slide of a package by its identifier in the presentation's slide list (`p:sldId@id`), which
/// stays the slide's own when the list is put in another order or the package is saved again. A
/// slide's place in a deck read from the package is no name for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SlideId(pub u32);

impl fmt::Display for SlideId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Why the slides of a package could not be hidden or shown.
#[derive(Debug)]
pub enum ShownError {
    /// The package could not be read or written.
    Package(PptxError),
    /// The package names no presentation part, or its presentation part or a relationships
    /// part is not XML that can be read.
    Presentation(String),
    /// The presentation lists no slide with this identifier, or more than one.
    NoSlide(SlideId),
    /// The slide part has no root element that can be rewritten.
    SlidePart(String),
}

impl fmt::Display for ShownError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShownError::Package(e) => write!(f, "{e}"),
            ShownError::Presentation(m) => write!(f, "presentation: {m}"),
            ShownError::NoSlide(id) => {
                write!(
                    f,
                    "the presentation does not list one slide with the identifier {id}"
                )
            }
            ShownError::SlidePart(part) => write!(f, "{part}: no slide root element to rewrite"),
        }
    }
}

impl std::error::Error for ShownError {}

impl From<UnzipError> for ShownError {
    fn from(e: UnzipError) -> Self {
        ShownError::Package(e.into())
    }
}

/// A package an edit was written into in place, and what writing it lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub bytes: Vec<u8>,
    /// A digital signature dropped because a part it signs changed.
    pub warnings: Vec<String>,
}

/// `package` with `slides` hidden from the slide show (`hidden`) or shown in it again, read
/// within `limits`. A slide already so is left as it is; when no slide changes, the package's
/// own bytes come back. Nothing is written when the presentation does not list one of them. With
/// `at`, a change states it as the time the package is saved ([`SavedAt`]).
pub fn set_slides_hidden(
    package: &[u8],
    slides: &BTreeSet<SlideId>,
    hidden: bool,
    limits: &ReadLimits,
    at: Option<SavedAt>,
) -> Result<Written, ShownError> {
    if compound::holds_encrypted_package(package) {
        return Err(ShownError::Package(PptxError::Encrypted));
    }
    let mut entries = Entries::open(package, limits)?;
    let parts = slide_parts(&mut entries)?;
    let mut rewritten = BTreeMap::new();
    for &slide in slides {
        let part = parts.of(slide).ok_or(ShownError::NoSlide(slide))?;
        let xml = entries
            .xml(part)?
            .ok_or_else(|| ShownError::SlidePart(part.clone()))?;
        if let Some(xml) =
            with_show(&xml, hidden).ok_or_else(|| ShownError::SlidePart(part.clone()))?
        {
            rewritten.insert(part.clone(), xml);
        }
    }
    if rewritten.is_empty() {
        return Ok(Written {
            bytes: package.to_vec(),
            warnings: Vec::new(),
        });
    }
    let names = entry_names(package, limits).map_err(ShownError::Package)?;
    let (mut added, mut removed) = (BTreeSet::new(), BTreeSet::new());
    if let Some(at) = at {
        date_entries(&mut entries, &names, at, &mut rewritten, &mut added);
    }
    let warnings = signature::keep_or_drop(
        &mut entries,
        &names,
        &mut rewritten,
        &mut added,
        &mut removed,
    )?;
    let bytes =
        write_over(package, limits, &rewritten, &added, &removed).map_err(ShownError::Package)?;
    Ok(Written { bytes, warnings })
}

/// The slide parts of a presentation by the identifiers its slide list gives them.
#[derive(Default)]
pub(crate) struct SlideParts {
    /// None for an identifier two entries of the list have, or whose entry lists the part of an
    /// entry before it: it names no slide.
    by_id: HashMap<SlideId, Option<String>>,
}

impl SlideParts {
    /// The part of `slide`, when one entry of the slide list has its identifier.
    pub(crate) fn of(&self, slide: SlideId) -> Option<&String> {
        self.by_id.get(&slide)?.as_ref()
    }
}

/// The slide parts of the presentation, by the identifiers of its slide list.
pub(crate) fn slide_parts(entries: &mut Entries<'_>) -> Result<SlideParts, ShownError> {
    let bad = |m: String| ShownError::Presentation(m);
    let root_rels = entries
        .get("_rels/.rels")?
        .ok_or_else(|| bad("the package has no _rels/.rels".to_string()))?;
    let presentation = parse_rels("", &root_rels)
        .map_err(|e| bad(e.to_string()))?
        .into_iter()
        .find(|r| !r.external && r.kind.ends_with("/officeDocument"))
        .map(|r| r.target)
        .ok_or_else(|| bad("the package names no presentation part".to_string()))?;
    let xml = entries
        .xml(&presentation)?
        .ok_or_else(|| bad(format!("{presentation} is missing")))?;
    let rels = entries
        .get(&rels_name(&presentation))?
        .ok_or_else(|| bad(format!("{presentation} has no relationships")))?;
    let rels = parse_rels(&presentation, &rels).map_err(|e| bad(e.to_string()))?;
    let mut targets: HashMap<&str, &str> = HashMap::new();
    for rel in rels.iter().filter(|rel| !rel.external) {
        targets.entry(&rel.id).or_insert(&rel.target);
    }
    let mut reader = Reader::from_reader(xml.as_slice());
    let mut buf = Vec::new();
    let mut parts = SlideParts::default();
    // The slide list is the root's own `p:sldIdLst`; a section list in an extension lists
    // `p14:sldId` elements of its own, which name no relationship.
    let mut depth = 0usize;
    let mut in_list = false;
    // A part listed again is the slide of its first entry alone.
    let mut listed: HashSet<&str> = HashSet::new();
    loop {
        let event = reader
            .read_event_into(&mut buf)
            .map_err(|e| bad(e.to_string()))?;
        match &event {
            Event::Start(e) => {
                depth += 1;
                if depth == 2 && e.local_name().as_ref() == "sldIdLst" {
                    in_list = true;
                }
            }
            Event::End(_) => {
                if depth == 2 {
                    in_list = false;
                }
                depth = depth.saturating_sub(1);
            }
            _ => {}
        }
        match event {
            Event::Start(e) | Event::Empty(e)
                if in_list && depth <= 3 && e.local_name().as_ref() == "sldId" =>
            {
                let (mut slide, mut id) = (None, None);
                for a in e.attributes() {
                    let a = a.map_err(|e| bad(e.to_string()))?;
                    if a.key.local_name().as_ref() == "id" {
                        let value = attribute_value(&a).map_err(|e| bad(e.to_string()))?;
                        match a.key.prefix() {
                            Some(_) => id = Some(value.into_owned()),
                            None => slide = value.trim().parse().ok().map(SlideId),
                        }
                    }
                }
                let id = id.ok_or_else(|| {
                    bad("a slide of the slide list names no relationship".to_string())
                })?;
                let target = targets
                    .get(id.as_str())
                    .ok_or_else(|| bad(format!("relationship {id} is missing")))?;
                let first = listed.insert(target);
                if let Some(slide) = slide {
                    parts
                        .by_id
                        .entry(slide)
                        .and_modify(|part| *part = None)
                        .or_insert_with(|| first.then(|| (*target).to_owned()));
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(parts)
}

/// `xml` with its root element's `show` attribute set for `hidden`: `show="0"` written in place
/// of the value or after the last attribute, or the attribute removed with the space before
/// it. `Some(None)` when the root is already so; `None` when the part has no root element.
fn with_show(xml: &[u8], hidden: bool) -> Option<Option<Vec<u8>>> {
    let (start, end) = root_tag(xml)?;
    let tag = &xml[start..end];
    let show = attribute(tag, b"show");
    let shown_now = show
        .as_ref()
        .is_none_or(|(_, value)| !matches!(value.as_slice(), b"0" | b"false"));
    if shown_now != hidden {
        return Some(None);
    }
    let mut out = Vec::with_capacity(xml.len() + 9);
    match (hidden, show) {
        (true, Some((range, _))) => {
            out.extend_from_slice(&xml[..start + range.start]);
            out.extend_from_slice(b" show=\"0\"");
            out.extend_from_slice(&xml[start + range.end..]);
        }
        (true, None) => {
            let close = if tag.ends_with(b"/>") { 2 } else { 1 };
            let mut at = end - close;
            while at > start && xml[at - 1].is_ascii_whitespace() {
                at -= 1;
            }
            out.extend_from_slice(&xml[..at]);
            out.extend_from_slice(b" show=\"0\"");
            out.extend_from_slice(&xml[at..]);
        }
        (false, Some((range, _))) => {
            out.extend_from_slice(&xml[..start + range.start]);
            out.extend_from_slice(&xml[start + range.end..]);
        }
        (false, None) => return Some(None),
    }
    Some(Some(out))
}

/// The byte range of the root element's start tag, `<` to `>` included.
fn root_tag(xml: &[u8]) -> Option<(usize, usize)> {
    let mut at = 0;
    loop {
        let open = at + xml[at..].iter().position(|c| *c == b'<')?;
        match xml.get(open + 1)? {
            b'?' => at = open + find(&xml[open..], b"?>")? + 2,
            b'!' if xml[open..].starts_with(b"<!--") => {
                at = open + find(&xml[open..], b"-->")? + 3;
            }
            b'!' => at = open + xml[open..].iter().position(|c| *c == b'>')? + 1,
            _ => {
                let mut quote = None;
                for (i, c) in xml[open..].iter().enumerate() {
                    match (quote, *c) {
                        (None, b'"' | b'\'') => quote = Some(*c),
                        (Some(q), c) if c == q => quote = None,
                        (None, b'>') => return Some((open, open + i + 1)),
                        _ => {}
                    }
                }
                return None;
            }
        }
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// The attribute `name` (no prefix) of the start tag `tag`: the range from the whitespace
/// before it to its closing quote, and its value as written.
fn attribute(tag: &[u8], name: &[u8]) -> Option<(Range<usize>, Vec<u8>)> {
    let mut i = tag.iter().position(|c| c.is_ascii_whitespace())?;
    while i < tag.len() {
        let space = i;
        while i < tag.len() && tag[i].is_ascii_whitespace() {
            i += 1;
        }
        let key = i;
        while i < tag.len()
            && !tag[i].is_ascii_whitespace()
            && !matches!(tag[i], b'=' | b'>' | b'/')
        {
            i += 1;
        }
        let key_end = i;
        while i < tag.len() && tag[i].is_ascii_whitespace() {
            i += 1;
        }
        if tag.get(i) != Some(&b'=') {
            return None;
        }
        i += 1;
        while i < tag.len() && tag[i].is_ascii_whitespace() {
            i += 1;
        }
        let quote = *tag.get(i)?;
        if !matches!(quote, b'"' | b'\'') {
            return None;
        }
        let value = i + 1;
        let close = value + tag[value..].iter().position(|c| *c == quote)?;
        i = close + 1;
        if &tag[key..key_end] == name {
            return Some((space..i, tag[value..close].to_vec()));
        }
        if !tag.get(i).is_some_and(u8::is_ascii_whitespace) {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(xml: &str, hidden: bool) -> Option<String> {
        with_show(xml.as_bytes(), hidden)
            .expect("a root element")
            .map(|b| String::from_utf8(b).expect("utf-8"))
    }

    #[test]
    fn hiding_writes_show_after_the_last_attribute_and_showing_removes_it() {
        let xml = "<?xml version=\"1.0\"?>\r\n<p:sld xmlns:p=\"p\" xmlns:a='a'><p:cSld/></p:sld>";
        let hidden = shown(xml, true).expect("changed");
        assert_eq!(
            hidden,
            "<?xml version=\"1.0\"?>\r\n<p:sld xmlns:p=\"p\" xmlns:a='a' show=\"0\"><p:cSld/></p:sld>"
        );
        assert_eq!(shown(&hidden, false).as_deref(), Some(xml));
        assert_eq!(shown(&hidden, true), None, "already hidden");
        assert_eq!(shown(xml, false), None, "already shown");
    }

    #[test]
    fn a_show_value_is_replaced_and_one_in_any_place_removed() {
        let xml = "<p:sld show=\"1\" xmlns:p=\"p\"/>";
        assert_eq!(
            shown(xml, true).as_deref(),
            Some("<p:sld show=\"0\" xmlns:p=\"p\"/>")
        );
        let xml = "<!-- c --><p:sld  show = 'false'\n xmlns:p=\"p\">";
        assert_eq!(
            shown(xml, false).as_deref(),
            Some("<!-- c --><p:sld\n xmlns:p=\"p\">")
        );
    }

    #[test]
    fn a_prefixed_show_is_not_the_slide_attribute() {
        let xml = "<p:sld x:show=\"0\" xmlns:p=\"p\" xmlns:x=\"x\">";
        assert_eq!(
            shown(xml, true).as_deref(),
            Some("<p:sld x:show=\"0\" xmlns:p=\"p\" xmlns:x=\"x\" show=\"0\">")
        );
    }
}
