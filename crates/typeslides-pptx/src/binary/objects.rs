//! The objects of other programs a presentation holds or is linked to ([MS-PPT] 2.10), which a
//! picture on a page names by number.
//!
//! An embedded object is a storage of its own, written as the part it would be in a package. A
//! linked object states its file in its storage's `\x01Ole` stream ([MS-OLEDS] 2.3.3) as a
//! moniker ([MS-OSHARED] 2.3.7).

use std::cell::Cell;
use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use super::document::{Streams, exceeded, read_stream};
use super::links::file_address;
use super::record::{Record, kind, u16_at, u32_at};
use super::unread::Left;
use super::xml::{Rels, esc};
use crate::PptxError;
use typecore_package::limits::{Limit, ReadLimits};

const REL_OLE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject";

/// The stream of an object's storage that states what it is linked to.
const OLE_STREAM: &str = "/\u{1}Ole";

/// The view of an object that shows its icon (`DataViewAspectEnum`).
const AS_ICON: u32 = 4;
/// A linked object that is updated whenever its file is (`ObjectUpdateEnum`).
const ALWAYS_UPDATED: u32 = 1;

/// The longest path a moniker states ([MS-OSHARED] 2.3.7.8).
const LONGEST_PATH: usize = 32_767;

/// An object: how it is shown, and where its data are.
#[derive(Debug)]
struct Object {
    name: String,
    program: String,
    icon: bool,
    source: Source,
}

#[derive(Debug)]
enum Source {
    Embedded {
        part: String,
        data: Vec<u8>,
        /// Which colours of the page the object takes.
        colors: Option<&'static str>,
        /// Whether a page shows it: the package holds no part no page names.
        shown: Cell<bool>,
    },
    Linked {
        target: String,
        automatic: bool,
    },
    /// An object whose data cannot be read.
    Unread(Left),
}

/// The objects of the presentation by the number a page names them with.
#[derive(Debug, Default)]
pub(crate) struct Objects {
    named: BTreeMap<u32, Object>,
}

impl Objects {
    /// The objects the document `doc` lists. The storage of one is bounded by `limits`' part
    /// bytes, and all of them together by its total bytes.
    pub fn read(
        doc: &Record<'_>,
        streams: &Streams,
        limits: &ReadLimits,
    ) -> Result<Objects, PptxError> {
        let mut objects = Objects::default();
        let mut total = 0u64;
        for r in doc
            .child(kind::EX_OBJ_LIST)
            .into_iter()
            .flat_map(|list| list.children())
        {
            let linked = match r.kind {
                kind::EX_OLE_EMBED => false,
                kind::EX_OLE_LINK => true,
                _ => continue,
            };
            let Some(atom) = r.child(kind::EX_OLE_OBJ_ATOM) else {
                continue;
            };
            let (Some(aspect), Some(id), Some(persist)) = (atom.u32(0), atom.u32(8), atom.u32(16))
            else {
                continue;
            };
            if objects.named.contains_key(&id) {
                continue;
            }
            let string = |instance: u16| {
                r.children()
                    .find(|c| c.kind == kind::CSTRING && c.instance == instance)
                    .map(|c| c.string())
                    .filter(|s| !s.is_empty())
            };
            let part = format!("ppt/embeddings/oleObject{}.bin", objects.named.len() + 1);
            let data = match streams
                .object(persist)
                .filter(|s| s.kind == kind::EX_OLE_OBJ_STG)
            {
                Some(storage) => read_storage(&storage, &part, limits)?,
                None => None,
            };
            total = total.saturating_add(data.as_ref().map_or(0, |d| d.len() as u64));
            if total > limits.total_bytes {
                return Err(exceeded(Limit::TotalBytes, &part, limits.total_bytes));
            }
            let source = match (linked, data) {
                (false, Some(data)) => Source::Embedded {
                    part,
                    data,
                    colors: r
                        .child(kind::EX_OLE_EMBED_ATOM)
                        .and_then(|a| match a.u32(0)? {
                            1 => Some("full"),
                            2 => Some("textAndBackground"),
                            _ => None,
                        }),
                    shown: Cell::new(false),
                },
                (true, Some(data)) => match link_target(&data, limits)? {
                    Some(target) => Source::Linked {
                        target,
                        automatic: r
                            .child(kind::EX_OLE_LINK_ATOM)
                            .and_then(|a| a.u32(4))
                            .is_some_and(|mode| mode == ALWAYS_UPDATED),
                    },
                    None => Source::Unread(Left::LinkedObject),
                },
                (false, None) => Source::Unread(Left::EmbeddedObject),
                (true, None) => Source::Unread(Left::LinkedObject),
            };
            objects.named.insert(
                id,
                Object {
                    name: string(1).or_else(|| string(3)).unwrap_or_default(),
                    program: string(2).unwrap_or_default(),
                    icon: aspect == AS_ICON,
                    source,
                },
            );
        }
        Ok(objects)
    }

    /// The `p:oleObj` of the object `id` on the page `rels` belong to, shown by `picture`; none
    /// when the presentation lists no such object, and what is left out when its data cannot be
    /// read.
    pub fn element(&self, id: u32, picture: &str, rels: &mut Rels) -> Option<Result<String, Left>> {
        let object = self.named.get(&id)?;
        let (rid, source) = match &object.source {
            Source::Embedded {
                part,
                colors,
                shown,
                ..
            } => {
                shown.set(true);
                let colors = colors
                    .map(|c| format!(" followColorScheme=\"{c}\""))
                    .unwrap_or_default();
                (
                    rels.add(REL_OLE, &part.replacen("ppt/", "../", 1), false),
                    format!("<p:embed{colors}/>"),
                )
            }
            Source::Linked { target, automatic } => (
                rels.add(REL_OLE, target, true),
                format!(
                    "<p:link{}/>",
                    if *automatic {
                        " updateAutomatic=\"1\""
                    } else {
                        ""
                    }
                ),
            ),
            Source::Unread(left) => return Some(Err(*left)),
        };
        let program = match object.program.as_str() {
            "" => String::new(),
            p => format!(" progId=\"{}\"", esc(p)),
        };
        Some(Ok(format!(
            "<p:oleObj name=\"{}\"{} r:id=\"{rid}\"{program}>{source}{picture}</p:oleObj>",
            esc(&object.name),
            if object.icon { " showAsIcon=\"1\"" } else { "" },
        )))
    }

    /// The parts of the embedded objects a page shows.
    pub fn shown(self) -> impl Iterator<Item = (String, Vec<u8>)> {
        self.named.into_values().filter_map(|o| match o.source {
            Source::Embedded {
                part, data, shown, ..
            } if shown.get() => Some((part, data)),
            _ => None,
        })
    }
}

/// The compound file the record `storage` holds ([MS-PPT] 2.10.34): as it is, or deflated after
/// the length it has. None when it is damaged.
fn read_storage(
    storage: &Record<'_>,
    part: &str,
    limits: &ReadLimits,
) -> Result<Option<Vec<u8>>, PptxError> {
    if storage.instance == 0 {
        if storage.data.len() as u64 > limits.part_bytes {
            return Err(exceeded(Limit::PartBytes, part, limits.part_bytes));
        }
        return Ok(Some(storage.data.to_vec()));
    }
    let (Some(length), Some(deflated)) = (storage.u32(0), storage.data.get(4..)) else {
        return Ok(None);
    };
    if u64::from(length) > limits.part_bytes {
        return Err(exceeded(Limit::PartBytes, part, limits.part_bytes));
    }
    let mut data = Vec::new();
    // PowerPoint leaves out the checksum at the end, so no more is asked for than is stated.
    let read = flate2::read::ZlibDecoder::new(deflated)
        .take(u64::from(length))
        .read_to_end(&mut data);
    Ok((read.is_ok() && data.len() as u64 == u64::from(length)).then_some(data))
}

/// The file the storage `data` of a linked object names; none when it names none that is read.
fn link_target(data: &[u8], limits: &ReadLimits) -> Result<Option<String>, PptxError> {
    let Ok(mut file) = cfb::CompoundFile::open(Cursor::new(data)) else {
        return Ok(None);
    };
    Ok(read_stream(&mut file, OLE_STREAM, limits.part_bytes)?.and_then(|s| linked_file(&s)))
}

/// The file an `\x01Ole` stream names: the moniker relative to the presentation where there is
/// one, else the absolute one.
fn linked_file(stream: &[u8]) -> Option<String> {
    let linked = u32_at(stream, 4)? & 1 != 0;
    let mut at = 16usize;
    let mut next = || {
        // A moniker's length counts the four bytes it is stated in.
        let length = u32_at(stream, at)? as usize;
        let moniker = stream.get(at + 4..at.checked_add(length.max(4))?)?;
        at += length.max(4);
        Some(moniker)
    };
    let (_reserved, relative, absolute) = (next()?, next()?, next()?);
    [relative, absolute]
        .into_iter()
        .filter(|m| linked && !m.is_empty())
        .find_map(|m| Moniker::read(m, true).map(|(target, _)| target.0))
}

/// What a moniker names, as the target of a relationship.
struct Moniker(String);

impl Moniker {
    /// The moniker `data` begin with, and the bytes it takes. A composite one is read when
    /// `composite`: its parts are not composites themselves.
    fn read(data: &[u8], composite: bool) -> Option<(Moniker, usize)> {
        const URL: [u8; 16] = [
            0xE0, 0xC9, 0xEA, 0x79, 0xF9, 0xBA, 0xCE, 0x11, 0x8C, 0x82, 0x00, 0xAA, 0x00, 0x4B,
            0xA9, 0x0B,
        ];
        /// The classes of the system's own monikers, `000003xx-0000-0000-C000-000000000046`,
        /// after their first byte, by which they differ ([MS-OSHARED] 2.3.7.1).
        const SYSTEM: [u8; 15] = [3, 0, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
        let (class, rest) = data.split_first_chunk::<16>()?;
        let system = class[1..] == SYSTEM;
        let (name, length) = match class[0] {
            _ if *class == URL => url(rest)?,
            0x03 if system => file(rest)?,
            0x04 if system => item(rest)?,
            0x09 if system && composite => {
                let count = u32_at(rest, 0)?;
                let (mut name, mut at) = (String::new(), 4);
                for _ in 0..count {
                    let (part, length) = Moniker::read(rest.get(at..)?, false)?;
                    name.push_str(&part.0);
                    at += length;
                    if name.len() > LONGEST_PATH {
                        return None;
                    }
                }
                (name, at)
            }
            _ => return None,
        };
        (!name.is_empty()).then_some((Moniker(name), 16 + length))
    }
}

/// The address a `URLMoniker` states, and the bytes it takes.
fn url(data: &[u8]) -> Option<(String, usize)> {
    let length = u32_at(data, 0)? as usize;
    let url = utf16(data.get(4..length.checked_add(4)?)?)?;
    // PowerPoint writes a file named without a host as the path alone.
    let path = url.strip_prefix("file:").filter(|p| !p.starts_with('/'));
    Some((path.unwrap_or(&url).replace(' ', "%20"), length + 4))
}

/// The path a `FileMoniker` states, and the bytes it takes.
fn file(data: &[u8]) -> Option<(String, usize)> {
    let parents = usize::from(u16_at(data, 0)?);
    let length = u32_at(data, 2)? as usize;
    let path = data.get(6..length.checked_add(6)?)?;
    // What follows the path: the length of its server, the version and twenty reserved bytes.
    let at = 6 + length + 24;
    let wide = u32_at(data, at)? as usize;
    let end = at.checked_add(4)?.checked_add(wide)?;
    let path = if wide == 0 {
        // The code page of the path is not stated, so only what every one shares is read.
        let path = &path[..path.iter().position(|b| *b == 0).unwrap_or(path.len())];
        path.is_ascii()
            .then(|| String::from_utf8_lossy(path).into_owned())?
    } else {
        utf16(data.get(at + 10..end)?)?
    };
    if parents * 3 + path.len() > LONGEST_PATH {
        return None;
    }
    let path = format!("{}{path}", "..\\".repeat(parents));
    Some((file_address(&path), end))
}

/// The name of an item in a file an `ItemMoniker` states, and the bytes it takes: the sign that
/// sets it off and the name, each in one byte a character and, where that does not hold it, in
/// two.
fn item(data: &[u8]) -> Option<(String, usize)> {
    let mut at = 0usize;
    let mut next = || {
        let length = u32_at(data, at)? as usize;
        let text = data.get(at + 4..at.checked_add(4)?.checked_add(length)?)?;
        at += 4 + length;
        let end = text.iter().position(|b| *b == 0).unwrap_or(text.len());
        match text.get(end + 1..).filter(|wide| !wide.is_empty()) {
            Some(wide) => utf16(wide),
            None => text[..end]
                .is_ascii()
                .then(|| String::from_utf8_lossy(&text[..end]).into_owned()),
        }
    };
    let (sign, name) = (next()?, next()?);
    let name = name.replace('%', "%25").replace(' ', "%20");
    Some((format!("{sign}{name}"), at))
}

/// The UTF-16 text `data` begin with, up to its first zero; none for a text that is too long for
/// a path or is no UTF-16.
fn utf16(data: &[u8]) -> Option<String> {
    let (units, _) = data.as_chunks::<2>();
    let units: Vec<u16> = units
        .iter()
        .map(|u| u16::from_le_bytes(*u))
        .take_while(|u| *u != 0)
        .take(LONGEST_PATH + 1)
        .collect();
    (units.len() <= LONGEST_PATH)
        .then(|| String::from_utf16(&units).ok())
        .flatten()
}

#[cfg(test)]
mod tests;
