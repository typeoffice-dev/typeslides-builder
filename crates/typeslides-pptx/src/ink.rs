//! Writing a slide's ink into a package as it is: InkML parts added, rewritten or taken out,
//! each with its `p:contentPart`, its relationship and its content type, every other entry
//! copied as it was stored.
//!
//! A part is added in the form PowerPoint 16.114 keeps a slide show's ink in
//! (`docs/design/viewer.md` 「잉크 저장」): `ppt/ink/inkN.xml` of content type
//! `application/inkml+xml`, related from the slide by the custom XML relationship, and a
//! `p:contentPart` inside `mc:AlternateContent`/`mc:Choice Requires="p14"` at the end of the
//! slide's shape tree, its `p14:xfrm` the box around the strokes' points. The namespaces the
//! element uses are declared on it, so it reads the same whatever prefixes the slide's root
//! declares. A part rewritten keeps its name, relationship and element; only its bytes and the
//! element's frame change. A part taken out loses its element (with the `mc:AlternateContent`
//! that holds it), its relationship, its content type override and its entry, and the slide's
//! timing names it no more.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Range;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use typecore_ooxml::attribute_value;

use crate::disassemble::{parse_rels, rels_name};
use crate::merge::{CONTENT_TYPES, FreeIds, MergeError, edit_content_types, relative, write_over};
use crate::saved::{SavedAt, date_entries};
use crate::shown::{SlideId, Written, slide_parts};
use crate::{PptxError, signature};
use typecore_model::ids::{UNSIGNED_INT_MAX, next_free};
use typecore_package::limits::{Entries, ReadLimits, UnzipError};
use typecore_package::{DECLARATION, compound};

mod timing;

/// The content type of an InkML part.
pub const INKML_CONTENT_TYPE: &str = "application/inkml+xml";

/// The relationship type that relates a slide to its ink.
pub const INK_RELATIONSHIP: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml";

/// Where a content part stands on its slide, in EMU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InkFrame {
    pub x: i64,
    pub y: i64,
    pub cx: i64,
    pub cy: i64,
}

/// One change of a slide's ink.
#[derive(Debug, Clone, PartialEq)]
pub enum InkPartEdit {
    /// A new content part holding `inkml` as the part `part` (a package part name no entry
    /// takes, such as `ppt/ink/ink3.xml`), at `frame`, its shape identifier `shape` or, when
    /// a shape of the slide holds that one already, the first past every shape's.
    Add {
        part: String,
        inkml: Vec<u8>,
        frame: InkFrame,
        shape: u64,
    },
    /// The content part related to the ink part `part` (a package part name, such as
    /// `ppt/ink/ink1.xml`) now holds `inkml`, at `frame`.
    Replace {
        part: String,
        inkml: Vec<u8>,
        frame: InkFrame,
    },
    /// The content part related to the ink part `part` is taken out.
    Remove { part: String },
}

/// Why a slide's ink could not be written into a package.
#[derive(Debug)]
pub enum InkError {
    /// The package could not be read or written.
    Package(PptxError),
    /// The package names no presentation part, or a part the edit reads is not XML that can be
    /// read.
    Xml { part: String, message: String },
    /// The presentation lists no slide with this identifier, or more than one.
    NoSlide(SlideId),
    /// The slide holds no content part related to this ink part.
    NoInk(String),
    /// An entry of the package takes the name of the part to add.
    Taken(String),
}

impl fmt::Display for InkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InkError::Package(e) => write!(f, "{e}"),
            InkError::Xml { part, message } => write!(f, "{part}: {message}"),
            InkError::NoSlide(id) => {
                write!(
                    f,
                    "the presentation does not list one slide with the identifier {id}"
                )
            }
            InkError::NoInk(part) => write!(f, "the slide holds no content part of {part}"),
            InkError::Taken(part) => write!(f, "the package holds {part} already"),
        }
    }
}

impl std::error::Error for InkError {}

impl From<UnzipError> for InkError {
    fn from(e: UnzipError) -> Self {
        InkError::Package(e.into())
    }
}

fn xml_error(part: &str, e: impl fmt::Display) -> InkError {
    InkError::Xml {
        part: part.to_string(),
        message: e.to_string(),
    }
}

/// The names of `package`'s entries, read within `limits`: what a part added must not take.
pub fn part_names(package: &[u8], limits: &ReadLimits) -> Result<Vec<String>, InkError> {
    if compound::holds_encrypted_package(package) {
        return Err(InkError::Package(PptxError::Encrypted));
    }
    Ok(Entries::open(package, limits)?.names())
}

/// `package` with the ink of `slide` changed by `edits` in order, read within `limits`. Only the
/// slide part, its relationships, the content types and the ink parts the edits name are written;
/// with no edit, the package's own bytes come back. A digital signature that signs a part the
/// edits change is dropped with a warning. With `at`, edits that change the slide state it as the
/// time the package is saved ([`SavedAt`]).
pub fn set_slide_ink(
    package: &[u8],
    slide: SlideId,
    edits: &[InkPartEdit],
    limits: &ReadLimits,
    at: Option<SavedAt>,
) -> Result<Written, InkError> {
    if compound::holds_encrypted_package(package) {
        return Err(InkError::Package(PptxError::Encrypted));
    }
    if edits.is_empty() {
        return Ok(Written {
            bytes: package.to_vec(),
            warnings: Vec::new(),
        });
    }
    let mut entries = Entries::open(package, limits)?;
    let names: BTreeSet<String> = entries.names().into_iter().collect();
    let parts = slide_parts(&mut entries).map_err(|e| xml_error("ppt/presentation.xml", e))?;
    let part = parts.of(slide).ok_or(InkError::NoSlide(slide))?.clone();
    let rels_part = rels_name(&part);
    let mut xml = entries
        .xml(&part)?
        .ok_or_else(|| xml_error(&part, "the slide part is missing"))?;
    let mut rels = match entries.get(&rels_part)? {
        Some(bytes) => bytes,
        None => format!(
            "{}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>",
            DECLARATION
        )
        .into_bytes(),
    };
    let types = entries
        .get(CONTENT_TYPES)?
        .ok_or_else(|| xml_error(CONTENT_TYPES, "the package has no content types"))?;

    // The slide as it stood: edits that take each other back are no save.
    let stood = (xml.clone(), rels.clone());
    let mut rewritten: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut added_parts: BTreeSet<String> = BTreeSet::new();
    let mut removed: BTreeSet<String> = BTreeSet::new();
    let mut overrides: Vec<(String, String)> = Vec::new();
    let mut gone: BTreeSet<String> = BTreeSet::new();
    let mut taken: BTreeSet<String> = names.clone();
    let mut shapes_gone: BTreeSet<String> = BTreeSet::new();

    for edit in edits {
        let related = parse_rels(&part, &rels).map_err(|e| xml_error(&rels_part, e))?;
        let id_of = |ink: &str| {
            related
                .iter()
                .find(|r| !r.external && r.target == ink)
                .map(|r| r.id.clone())
        };
        match edit {
            InkPartEdit::Add {
                part: ink,
                inkml,
                frame,
                shape,
            } => {
                if !taken.insert(ink.clone()) {
                    return Err(InkError::Taken(ink.clone()));
                }
                let id = FreeIds::beside(&related).take("rId1");
                let ids = shape_ids(&xml).map_err(|e| xml_error(&part, e))?;
                let shape = if ids.contains(shape) {
                    next_free(&ids, 1, UNSIGNED_INT_MAX)
                        .ok_or_else(|| xml_error(&part, "no shape number is free"))?
                } else {
                    *shape
                };
                let end = tree_end(&xml).map_err(|e| xml_error(&part, e))?;
                let effects =
                    std::str::from_utf8(inkml).is_ok_and(|x| x.contains("name=\"inkEffects\""));
                let element = content_part_xml(&id, shape, *frame, effects);
                xml.splice(end..end, element.into_bytes());
                rels = with_relationship(&rels, &id, INK_RELATIONSHIP, &relative(&part, ink))
                    .ok_or_else(|| xml_error(&rels_part, "no closing Relationships tag"))?;
                rewritten.insert(ink.clone(), inkml.clone());
                added_parts.insert(ink.clone());
                overrides.push((format!("/{ink}"), INKML_CONTENT_TYPE.to_string()));
            }
            InkPartEdit::Replace {
                part: ink,
                inkml,
                frame,
            } => {
                let id = id_of(ink).ok_or_else(|| InkError::NoInk(ink.clone()))?;
                let found = find_content_part(&xml, &id)
                    .map_err(|e| xml_error(&part, e))?
                    .ok_or_else(|| InkError::NoInk(ink.clone()))?;
                let Some((range, prefix)) = found.xfrm else {
                    return Err(xml_error(&part, "the content part has no frame"));
                };
                xml.splice(range, frame_xml(&prefix, *frame).into_bytes());
                rewritten.insert(ink.clone(), inkml.clone());
            }
            InkPartEdit::Remove { part: ink } => {
                let id = id_of(ink).ok_or_else(|| InkError::NoInk(ink.clone()))?;
                let found = find_content_part(&xml, &id)
                    .map_err(|e| xml_error(&part, e))?
                    .ok_or_else(|| InkError::NoInk(ink.clone()))?;
                let numbers =
                    shape_ids(&xml[found.outer.clone()]).map_err(|e| xml_error(&part, e))?;
                shapes_gone.extend(numbers.iter().map(u64::to_string));
                xml.drain(found.outer);
                rels = without_relationship(&rels, &id)
                    .ok_or_else(|| xml_error(&rels_part, "the relationship is not written"))?;
                rewritten.remove(ink);
                taken.remove(ink);
                if added_parts.remove(ink) {
                    overrides.retain(|(p, _)| p != &format!("/{ink}"));
                } else {
                    removed.insert(ink.clone());
                    gone.insert(format!("/{ink}"));
                }
            }
        }
    }
    // A part added since may take the number of one taken out: what named that one named it.
    if !shapes_gone.is_empty() {
        let shapes = shapes_gone.iter().map(String::as_str).collect();
        xml = timing::without_shapes(xml, &shapes).map_err(|e| xml_error(&part, e))?;
    }
    let changed = !rewritten.is_empty() || !removed.is_empty() || xml != stood.0 || rels != stood.1;
    let types = edit_content_types(&types, &gone, &[], &overrides).map_err(|e| match e {
        MergeError::Package(p) => InkError::Package(p),
        other => xml_error(CONTENT_TYPES, other),
    })?;
    rewritten.insert(part.clone(), xml);
    if !names.contains(&rels_part) {
        added_parts.insert(rels_part.clone());
    }
    rewritten.insert(rels_part, rels);
    rewritten.insert(CONTENT_TYPES.to_string(), types);
    if let (true, Some(at)) = (changed, at) {
        date_entries(&mut entries, &names, at, &mut rewritten, &mut added_parts);
    }
    let names: Vec<String> = names.into_iter().collect();
    let warnings = signature::keep_or_drop(
        &mut entries,
        &names,
        &mut rewritten,
        &mut added_parts,
        &mut removed,
    )?;
    let bytes = write_over(package, limits, &rewritten, &added_parts, &removed)
        .map_err(InkError::Package)?;
    Ok(Written { bytes, warnings })
}

const NS_MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const NS_P14: &str = "http://schemas.microsoft.com/office/powerpoint/2010/main";
const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

fn frame_xml(prefix: &str, f: InkFrame) -> String {
    format!(
        "<{prefix}xfrm><a:off xmlns:a=\"{NS_A}\" x=\"{}\" y=\"{}\"/><a:ext xmlns:a=\"{NS_A}\" cx=\"{}\" cy=\"{}\"/></{prefix}xfrm>",
        f.x, f.y, f.cx, f.cy
    )
}

/// The namespace of ink effects (MS-ODRAWXML `aink`).
const NS_AINK: &str = "http://schemas.microsoft.com/office/drawing/2016/ink";

/// The content part `id` as PowerPoint 16.114 keeps a show's ink; a part whose InkML draws an ink
/// effect requires `aink` too, as PowerPoint writes its pencil.
fn content_part_xml(id: &str, shape: u64, frame: InkFrame, effects: bool) -> String {
    let requires = match effects {
        true => format!("xmlns:aink=\"{NS_AINK}\" Requires=\"p14 aink\""),
        false => "Requires=\"p14\"".to_string(),
    };
    format!(
        "<mc:AlternateContent xmlns:mc=\"{NS_MC}\"><mc:Choice xmlns:p14=\"{NS_P14}\" {requires}><p:contentPart xmlns:p=\"{NS_P}\" xmlns:r=\"{NS_R}\" p14:bwMode=\"auto\" r:id=\"{id}\"><p14:nvContentPartPr><p14:cNvPr id=\"{shape}\" name=\"Ink {}\"/><p14:cNvContentPartPr/><p14:nvPr/></p14:nvContentPartPr>{}</p:contentPart></mc:Choice></mc:AlternateContent>",
        shape.saturating_sub(1),
        frame_xml("p14:", frame)
    )
}

/// `rels` with a relationship `id` of type `kind` to `target` before its closing tag.
pub(crate) fn with_relationship(
    rels: &[u8],
    id: &str,
    kind: &str,
    target: &str,
) -> Option<Vec<u8>> {
    let close = rfind(rels, b"</")?;
    let mut out = rels[..close].to_vec();
    let escape = |s: &str| quick_xml::escape::escape(s).into_owned();
    out.extend_from_slice(
        format!(
            "<Relationship Id=\"{}\" Type=\"{}\" Target=\"{}\"/>",
            escape(id),
            escape(kind),
            escape(target)
        )
        .as_bytes(),
    );
    out.extend_from_slice(&rels[close..]);
    Some(out)
}

/// `rels` without the relationship `id`.
fn without_relationship(rels: &[u8], id: &str) -> Option<Vec<u8>> {
    let mut reader = Reader::from_reader(rels);
    let mut buf = Vec::new();
    let skip = bom(rels);
    loop {
        let start = usize::try_from(reader.buffer_position()).ok()? + skip;
        let event = reader.read_event_into(&mut buf).ok()?;
        let end = usize::try_from(reader.buffer_position()).ok()? + skip;
        match &event {
            Event::Empty(e) | Event::Start(e) if e.local_name().as_ref() == "Relationship" => {
                if attr(e, "Id", false).as_deref() == Some(id) {
                    let end = match event {
                        Event::Start(_) => end + find(&rels[end..], b">")? + 1,
                        _ => end,
                    };
                    let mut out = rels[..start].to_vec();
                    out.extend_from_slice(&rels[end..]);
                    return Some(out);
                }
            }
            Event::Eof => return None,
            _ => {}
        }
        buf.clear();
    }
}

/// How many bytes a byte order mark takes at the start of `xml`: the reader's positions count
/// from after it.
pub(crate) fn bom(xml: &[u8]) -> usize {
    if xml.starts_with(b"\xEF\xBB\xBF") {
        3
    } else {
        0
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn rfind(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).rposition(|w| w == needle)
}

/// The value of the attribute of local name `local` of `e`, prefixed or not as `prefixed`.
fn attr(e: &BytesStart<'_>, local: &str, prefixed: bool) -> Option<String> {
    e.attributes().with_checks(false).flatten().find_map(|a| {
        (a.key.local_name().as_ref() == local && a.key.prefix().is_some() == prefixed)
            .then(|| attribute_value(&a).ok().map(|v| v.into_owned()))
            .flatten()
    })
}

/// The shape identifiers the `cNvPr` elements of the slide take, sorted.
fn shape_ids(xml: &[u8]) -> Result<BTreeSet<u64>, quick_xml::Error> {
    let mut reader = Reader::from_reader(xml);
    let mut buf = Vec::new();
    let mut ids = BTreeSet::new();
    loop {
        match reader.read_event_into(&mut buf)? {
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == "cNvPr" => {
                if let Some(id) = attr(&e, "id", false).and_then(|v| v.parse::<u64>().ok()) {
                    ids.insert(id);
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(ids)
}

/// Where the slide's shape tree closes: the byte offset of its end tag.
fn tree_end(xml: &[u8]) -> Result<usize, String> {
    let mut reader = Reader::from_reader(xml);
    let mut buf = Vec::new();
    let skip = bom(xml);
    loop {
        let start = usize::try_from(reader.buffer_position()).map_err(|e| e.to_string())? + skip;
        match reader
            .read_event_into(&mut buf)
            .map_err(|e| e.to_string())?
        {
            Event::End(e) if e.local_name().as_ref() == "spTree" => return Ok(start),
            Event::Eof => return Err("the slide has no shape tree".to_string()),
            _ => {}
        }
        buf.clear();
    }
}

/// A content part found in a slide part.
#[derive(Debug, PartialEq)]
struct FoundPart {
    /// The element, or the `mc:AlternateContent` holding it in its `mc:Choice`.
    outer: Range<usize>,
    /// The frame element and the prefix (with its colon) it is written with.
    xfrm: Option<(Range<usize>, String)>,
}

/// The content part of `xml` related by `id`.
fn find_content_part(xml: &[u8], id: &str) -> Result<Option<FoundPart>, String> {
    struct Open {
        local: String,
        prefix: String,
        start: usize,
    }
    let mut reader = Reader::from_reader(xml);
    let mut buf = Vec::new();
    let mut stack: Vec<Open> = Vec::new();
    // The depth of the content part found, and of its wrapper when it has one.
    let mut part: Option<(usize, Option<usize>)> = None;
    let mut xfrm = None;
    let mut closed = false;
    let skip = bom(xml);
    loop {
        let start = usize::try_from(reader.buffer_position()).map_err(|e| e.to_string())? + skip;
        let event = reader
            .read_event_into(&mut buf)
            .map_err(|e| e.to_string())?;
        let end = usize::try_from(reader.buffer_position()).map_err(|e| e.to_string())? + skip;
        // An element that ended here: its depth, local name, prefix and range.
        let ended = match &event {
            Event::Start(e) | Event::Empty(e) => {
                let local = e.local_name().as_ref().to_owned();
                let depth = stack.len();
                if part.is_none()
                    && local == "contentPart"
                    && attr(e, "id", true).as_deref() == Some(id)
                {
                    let wrapped = depth >= 2
                        && stack[depth - 1].local == "Choice"
                        && stack[depth - 2].local == "AlternateContent";
                    part = Some((depth, wrapped.then(|| depth - 2)));
                }
                if matches!(event, Event::Empty(_)) {
                    Some((depth, local, prefix_of(e), start..end))
                } else {
                    stack.push(Open {
                        local,
                        prefix: prefix_of(e),
                        start,
                    });
                    None
                }
            }
            Event::End(_) => {
                let open = stack.pop().ok_or("an end tag closes nothing")?;
                Some((stack.len(), open.local, open.prefix, open.start..end))
            }
            Event::Eof => return Ok(None),
            _ => None,
        };
        buf.clear();
        let (Some((d, wrapper)), Some((depth, local, prefix, range))) = (part, ended) else {
            continue;
        };
        if !closed && depth == d + 1 && local == "xfrm" {
            xfrm = Some((range, prefix));
        } else if !closed && depth == d {
            closed = true;
            if wrapper.is_none() {
                return Ok(Some(FoundPart { outer: range, xfrm }));
            }
        } else if closed && Some(depth) == wrapper {
            return Ok(Some(FoundPart { outer: range, xfrm }));
        }
    }
}

/// The prefix (with its colon) an element is written with.
fn prefix_of(e: &BytesStart<'_>) -> String {
    e.name()
        .prefix()
        .map(|p| format!("{}:", p.as_ref()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
