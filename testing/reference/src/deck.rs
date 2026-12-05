//! Which slides a deck shows, in deck order, and which slide each page of
//! `PowerPoint`'s PDF is.
//!
//! `PowerPoint` leaves a hidden slide (`<p:sld show="0">`) out of the PDF
//! it saves, so page `i` is the `i`-th slide the deck shows, not slide
//! `i`. The corpus names a reference page after the slide's position in
//! the deck, so the pages are renamed through [`map_pages`].
//!
//! Deck order is the order of `<p:sldIdLst>` in `ppt/presentation.xml`,
//! resolved through the presentation's relationships to the slide parts.
//! A part's file name says nothing about its position: a deck whose
//! slides were reordered keeps `slide3.xml` first if that is where it was
//! moved to.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};

use sha2::{Digest as _, Sha256};

/// Why a deck's slide list could not be read.
#[derive(Debug, thiserror::Error)]
pub enum DeckError {
    /// The deck could not be opened or one of its parts read.
    #[error("{path}: {source}")]
    Io {
        /// The deck.
        path: PathBuf,
        /// What the file system said.
        source: io::Error,
    },
    /// The deck is not a ZIP package, or a part is missing from it.
    #[error("{path}: {why}")]
    Package {
        /// The deck.
        path: PathBuf,
        /// What the archive reader said.
        why: String,
    },
    /// `ppt/presentation.xml` names a slide its relationships do not
    /// resolve.
    #[error(
        "the presentation lists slide relationship `{0}` and its relationships have no such id"
    )]
    UnresolvedSlide(String),
    /// `ppt/presentation.xml` has no `<p:sldIdLst>`, or the list is empty.
    #[error("the presentation lists no slides")]
    NoSlides,
}

/// Why the PDF's pages cannot be assigned to the deck's slides.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MappingError {
    /// The PDF has a different number of pages from the slides the deck
    /// shows. Nothing in `PowerPoint`'s PDF names the slide a page was
    /// drawn from (no page labels, outline or metadata), so no page can be
    /// named with confidence; the message names the slides that were
    /// expected and the ones left out as hidden.
    #[error(
        "the PDF has {pages} pages and the deck shows {} slides ({}){}, so no page can be \
         matched to a slide",
        shown.len(),
        ranges(shown),
        if hidden.is_empty() { String::new() } else { format!(" and hides {}", ranges(hidden)) }
    )]
    PageCount {
        /// Pages in the PDF.
        pages: usize,
        /// The slides the deck shows, by position in the deck.
        shown: Vec<u32>,
        /// The slides the deck hides, by position in the deck.
        hidden: Vec<u32>,
    },
}

/// Slide numbers as runs, `1-3, 5, 7-9`.
fn ranges(numbers: &[u32]) -> String {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for &n in numbers {
        match runs.last_mut() {
            Some((_, end)) if *end + 1 == n => *end = n,
            _ => runs.push((n, n)),
        }
    }
    let text: Vec<String> = runs
        .iter()
        .map(|&(a, b)| {
            if a == b {
                a.to_string()
            } else {
                format!("{a}-{b}")
            }
        })
        .collect();
    if text.is_empty() {
        String::from("none")
    } else {
        text.join(", ")
    }
}

/// The deck's slides in deck order: `hidden[i]` is whether slide `i + 1`
/// is hidden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckSlides {
    /// One entry per slide, in `<p:sldIdLst>` order.
    pub hidden: Vec<bool>,
}

impl DeckSlides {
    /// The 1-based positions of the hidden slides.
    pub fn hidden_numbers(&self) -> Vec<u32> {
        numbers_where(&self.hidden, true)
    }
}

fn numbers_where(hidden: &[bool], wanted: bool) -> Vec<u32> {
    hidden
        .iter()
        .zip(1u32..)
        .filter(|(h, _)| **h == wanted)
        .map(|(_, n)| n)
        .collect()
}

/// Assigns the PDF's pages to the slides the deck shows, in order:
/// element `i` is the deck slide number of page `i + 1`.
///
/// # Errors
///
/// [`MappingError::PageCount`] when the page count differs from the
/// number of slides the deck shows.
pub fn map_pages(hidden: &[bool], page_count: usize) -> Result<Vec<u32>, MappingError> {
    let visible = numbers_where(hidden, false);
    if visible.len() != page_count {
        return Err(MappingError::PageCount {
            pages: page_count,
            shown: visible,
            hidden: numbers_where(hidden, true),
        });
    }
    Ok(visible)
}

/// Reads the deck's slide list and each slide's `show` flag.
///
/// # Errors
///
/// [`DeckError`] when the package or a part cannot be read, or the
/// presentation's slide list does not resolve.
pub fn read_slides(deck: &Path) -> Result<DeckSlides, DeckError> {
    let file = File::open(deck).map_err(|source| DeckError::Io {
        path: deck.to_path_buf(),
        source,
    })?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| DeckError::Package {
        path: deck.to_path_buf(),
        why: e.to_string(),
    })?;
    let mut read = |name: &str| -> Result<String, DeckError> {
        let mut text = String::new();
        zip.by_name(name)
            .map_err(|e| DeckError::Package {
                path: deck.to_path_buf(),
                why: format!("{name}: {e}"),
            })?
            .read_to_string(&mut text)
            .map_err(|source| DeckError::Io {
                path: deck.to_path_buf(),
                source,
            })?;
        Ok(text)
    };
    let presentation = read("ppt/presentation.xml")?;
    let rels = read("ppt/_rels/presentation.xml.rels")?;
    let parts = slide_parts(&presentation, &rels)?;
    let mut hidden = Vec::with_capacity(parts.len());
    for part in parts {
        hidden.push(is_hidden(&read(&part)?));
    }
    Ok(DeckSlides { hidden })
}

/// What [`write_copy`] changes in the slide parts of the copy it writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyEdits {
    /// Remove every slide's `show` attribute. `PowerPoint` saves an empty PDF for a deck whose
    /// slides are all hidden, so such a deck can only be drawn through a copy that shows them.
    pub show_slides: bool,
    /// Turn every date and time field into a plain run holding the field's stored text.
    /// `PowerPoint` draws the current time in such a field, so two exports of one deck differ
    /// by the time between them.
    pub freeze_clock: bool,
}

/// Writes a copy of `deck` at `dest` whose slide parts carry `edits`; every other part is
/// copied byte for byte.
///
/// # Errors
///
/// [`DeckError`] when the package or a part cannot be read, or the copy cannot be written.
pub fn write_copy(deck: &Path, dest: &Path, edits: CopyEdits) -> Result<(), DeckError> {
    let io = |path: &Path| {
        let path = path.to_path_buf();
        move |source| DeckError::Io { path, source }
    };
    let package = |why: String| DeckError::Package {
        path: deck.to_path_buf(),
        why,
    };
    let mut zip = zip::ZipArchive::new(File::open(deck).map_err(io(deck))?)
        .map_err(|e| package(e.to_string()))?;
    let text = |zip: &mut zip::ZipArchive<File>, name: &str| -> Result<String, DeckError> {
        let mut text = String::new();
        zip.by_name(name)
            .map_err(|e| package(format!("{name}: {e}")))?
            .read_to_string(&mut text)
            .map_err(io(deck))?;
        Ok(text)
    };
    let presentation = text(&mut zip, "ppt/presentation.xml")?;
    let rels = text(&mut zip, "ppt/_rels/presentation.xml.rels")?;
    let slides = slide_parts(&presentation, &rels)?;
    let mut out = zip::ZipWriter::new(File::create(dest).map_err(io(dest))?);
    for index in 0..zip.len() {
        let name = zip
            .name_for_index(index)
            .ok_or_else(|| package(format!("entry {index} has no name")))?
            .map_err(|e| package(e.to_string()))?
            .into_owned();
        if slides.contains(&name) {
            let mut xml = text(&mut zip, &name)?;
            if edits.show_slides {
                xml = show_slide(&xml);
            }
            if edits.freeze_clock {
                xml = freeze_clock(&xml);
            }
            out.start_file(&name, zip::write::SimpleFileOptions::default())
                .map_err(|e| package(e.to_string()))?;
            out.write_all(xml.as_bytes()).map_err(io(dest))?;
        } else {
            let entry = zip
                .by_index_raw(index)
                .map_err(|e| package(e.to_string()))?;
            out.raw_copy_file(entry)
                .map_err(|e| package(e.to_string()))?;
        }
    }
    out.finish().map_err(|e| package(e.to_string()))?;
    Ok(())
}

/// The date and time fields of the deck's slides, in deck order, each as `<type> <stored
/// text>`.
///
/// # Errors
///
/// [`DeckError`] when the package or a part cannot be read, or the presentation's slide list
/// does not resolve.
pub fn clock_fields(deck: &Path) -> Result<Vec<String>, DeckError> {
    let io = |source| DeckError::Io {
        path: deck.to_path_buf(),
        source,
    };
    let mut zip =
        zip::ZipArchive::new(File::open(deck).map_err(io)?).map_err(|e| DeckError::Package {
            path: deck.to_path_buf(),
            why: e.to_string(),
        })?;
    let mut text = |name: &str| -> Result<String, DeckError> {
        let mut text = String::new();
        zip.by_name(name)
            .map_err(|e| DeckError::Package {
                path: deck.to_path_buf(),
                why: format!("{name}: {e}"),
            })?
            .read_to_string(&mut text)
            .map_err(io)?;
        Ok(text)
    };
    let presentation = text("ppt/presentation.xml")?;
    let rels = text("ppt/_rels/presentation.xml.rels")?;
    let mut found = Vec::new();
    for part in slide_parts(&presentation, &rels)? {
        let xml = text(&part)?;
        for field in clock_field_spans(&xml) {
            found.push(format!("{} {}", field.kind, field.stored));
        }
    }
    Ok(found)
}

/// A date and time field found in a slide part.
struct ClockField<'a> {
    /// Where `<prefix:fld ...>...</prefix:fld>` starts and ends in the part.
    span: (usize, usize),
    /// The namespace prefix of the field's elements, with its colon, or nothing.
    prefix: &'a str,
    /// The field's `type`, `datetime1` and so on.
    kind: String,
    /// The `rPr` element of the field, or nothing.
    properties: &'a str,
    /// The text between the field's `t` tags.
    stored: &'a str,
}

/// The fields of `slide_xml` whose type starts with `datetime`, in document order.
fn clock_field_spans(slide_xml: &str) -> Vec<ClockField<'_>> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(open) = slide_xml[from..].find('<').map(|i| from + i) {
        let Some(close) = slide_xml[open..].find('>').map(|i| open + i) else {
            break;
        };
        let tag = &slide_xml[open + 1..close];
        let name = tag
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or_default();
        let (prefix, local) = name.rsplit_once(':').map_or(("", name), |(p, l)| {
            (&slide_xml[open + 1..=open + 1 + p.len()], l)
        });
        from = close + 1;
        if local != "fld" || tag.ends_with('/') {
            continue;
        }
        let kind = attributes(tag)
            .into_iter()
            .find(|(k, _)| k == "type")
            .map(|(_, v)| v)
            .unwrap_or_default();
        if !kind.starts_with("datetime") {
            continue;
        }
        let end_tag = format!("</{prefix}fld>");
        let Some(end) = slide_xml[from..].find(&end_tag).map(|i| from + i) else {
            continue;
        };
        let body = &slide_xml[from..end];
        found.push(ClockField {
            span: (open, end + end_tag.len()),
            prefix,
            kind,
            properties: element_with_tag(body, &format!("{prefix}rPr")).unwrap_or(""),
            stored: element_with_tag(body, &format!("{prefix}t")).map_or("", inner),
        });
        from = end + end_tag.len();
    }
    found
}

/// The first element in `xml` whose start tag is named `name`, from its `<` to the end of its
/// closing tag (or to its `/>`).
fn element_with_tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}");
    let mut from = 0;
    loop {
        let start = from + xml[from..].find(&open)?;
        let after = xml[start + open.len()..].chars().next()?;
        if !(after.is_whitespace() || after == '/' || after == '>') {
            from = start + open.len();
            continue;
        }
        let close = start + xml[start..].find('>')?;
        if xml[..close].ends_with('/') {
            return Some(&xml[start..=close]);
        }
        let end_tag = format!("</{name}>");
        let end = close + xml[close..].find(&end_tag)?;
        return Some(&xml[start..end + end_tag.len()]);
    }
}

/// The text between an element's start and end tags; nothing for an empty element.
fn inner(element: &str) -> &str {
    match (element.find('>'), element.rfind("</")) {
        (Some(open), Some(close)) if open < close && !element[..open].ends_with('/') => {
            &element[open + 1..close]
        }
        _ => "",
    }
}

/// A slide part's XML with every date and time field replaced by a run holding the field's
/// properties and stored text.
pub fn freeze_clock(slide_xml: &str) -> String {
    let mut out = String::with_capacity(slide_xml.len());
    let mut copied = 0;
    for field in clock_field_spans(slide_xml) {
        out.push_str(&slide_xml[copied..field.span.0]);
        let prefix = field.prefix;
        let _ = write!(
            out,
            "<{prefix}r>{}<{prefix}t>{}</{prefix}t></{prefix}r>",
            field.properties, field.stored
        );
        copied = field.span.1;
    }
    out.push_str(&slide_xml[copied..]);
    out
}

/// A slide part's XML without the `show` attribute of its root element.
pub fn show_slide(slide_xml: &str) -> String {
    let Some(tag) = start_tags(slide_xml, "sld").first().copied() else {
        return slide_xml.to_owned();
    };
    let Some(start) = slide_xml.find(tag) else {
        return slide_xml.to_owned();
    };
    let mut kept = String::with_capacity(tag.len());
    let mut rest = tag;
    while let Some(eq) = rest.find('=') {
        let name_start = rest[..eq]
            .rfind(|c: char| c.is_whitespace())
            .map_or(0, |i| i + 1);
        let after = &rest[eq + 1..];
        let value = after.trim_start();
        let Some(quote) = value.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            break;
        };
        let Some(end) = value[1..].find(quote) else {
            break;
        };
        let consumed = eq + 1 + (after.len() - value.len()) + 1 + end + 1;
        if &rest[name_start..eq] == "show" {
            // Drop the attribute and the space before it.
            kept.push_str(rest[..name_start].trim_end());
        } else {
            kept.push_str(&rest[..consumed]);
        }
        rest = &rest[consumed..];
    }
    kept.push_str(rest);
    format!(
        "{}{kept}{}",
        &slide_xml[..start],
        &slide_xml[start + tag.len()..]
    )
}

/// The slide part names in deck order, from the presentation part and its
/// relationships part.
///
/// # Errors
///
/// [`DeckError::NoSlides`] when the list is absent or empty, and
/// [`DeckError::UnresolvedSlide`] when an entry names a relationship
/// that is not there.
pub fn slide_parts(presentation_xml: &str, rels_xml: &str) -> Result<Vec<String>, DeckError> {
    let targets: BTreeMap<String, String> = start_tags(rels_xml, "Relationship")
        .into_iter()
        .filter_map(|tag| {
            let attrs = attributes(tag);
            let id = attrs.iter().find(|(k, _)| k == "Id")?.1.clone();
            let target = attrs.iter().find(|(k, _)| k == "Target")?.1.clone();
            Some((id, target))
        })
        .collect();
    let Some(list) = element_body(presentation_xml, "sldIdLst") else {
        return Err(DeckError::NoSlides);
    };
    let mut parts = Vec::new();
    for tag in start_tags(list, "sldId") {
        // The relationship id is the prefixed `id` (conventionally `r:id`);
        // the unprefixed `id` is the slide's numeric identifier.
        let Some(rel) = attributes(tag)
            .into_iter()
            .find(|(k, _)| k.ends_with(":id"))
            .map(|(_, v)| v)
        else {
            continue;
        };
        let target = targets
            .get(&rel)
            .ok_or_else(|| DeckError::UnresolvedSlide(rel.clone()))?;
        parts.push(resolve_target(target));
    }
    if parts.is_empty() {
        return Err(DeckError::NoSlides);
    }
    Ok(parts)
}

/// A relationship target of the presentation part as a package part name:
/// relative targets resolve against `ppt/`, absolute ones lose their `/`.
fn resolve_target(target: &str) -> String {
    let joined = match target.strip_prefix('/') {
        Some(absolute) => absolute.to_string(),
        None => format!("ppt/{target}"),
    };
    let mut segments: Vec<&str> = Vec::new();
    for segment in joined.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }
    segments.join("/")
}

/// Whether a slide part's root element hides it: `show` is an
/// `xsd:boolean`, so both `0` and `false` hide the slide.
pub fn is_hidden(slide_xml: &str) -> bool {
    start_tags(slide_xml, "sld")
        .first()
        .and_then(|tag| {
            attributes(tag)
                .into_iter()
                .find(|(k, _)| k == "show")
                .map(|(_, v)| matches!(v.trim(), "0" | "false"))
        })
        .unwrap_or(false)
}

/// The text of every start tag whose local name is `local`, from the
/// name to the closing `>`, in document order.
fn start_tags<'a>(xml: &'a str, local: &str) -> Vec<&'a str> {
    let mut tags = Vec::new();
    let mut rest = xml;
    while let Some(open) = rest.find('<') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('>') else { break };
        let tag = &after[..close];
        let name = tag
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or_default();
        let local_name = name.rsplit(':').next().unwrap_or(name);
        if local_name == local && !name.starts_with('/') {
            tags.push(tag);
        }
        rest = &after[close + 1..];
    }
    tags
}

/// The text between the start and end tags of the first element whose
/// local name is `local`.
fn element_body<'a>(xml: &'a str, local: &str) -> Option<&'a str> {
    let tag = *start_tags(xml, local).first()?;
    let start = xml.find(tag)? + tag.len() + 1;
    let name = tag.split_whitespace().next()?.trim_end_matches('/');
    let end = xml[start..].find(&format!("</{name}>"))?;
    Some(&xml[start..start + end])
}

/// The `name="value"` pairs of a start tag, either quote style.
fn attributes(tag: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    let mut rest = tag;
    while let Some(eq) = rest.find('=') {
        let name = rest[..eq]
            .rsplit(|c: char| c.is_whitespace())
            .next()
            .unwrap_or_default()
            .to_string();
        let after = rest[eq + 1..].trim_start();
        let Some(quote) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            break;
        };
        let body = &after[1..];
        let Some(end) = body.find(quote) else { break };
        pairs.push((name, body[..end].to_string()));
        rest = &body[end + 1..];
    }
    pairs
}

/// The SHA-256 of a file's bytes, as lower-case hex.
///
/// # Errors
///
/// The file cannot be read.
pub fn sha256_file(path: &Path) -> io::Result<String> {
    let bytes = std::fs::read(path)?;
    Ok(hex(&Sha256::digest(bytes)))
}

/// Lower-case hex of a byte string.
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}
