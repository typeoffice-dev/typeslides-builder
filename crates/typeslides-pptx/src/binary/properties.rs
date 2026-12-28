//! What a binary presentation says of itself: its title, its author and so on, which the streams of
//! property sets beside the presentation hold ([MS-OLEPS] 2.21; [MS-OSHARED] 2.3.3.2).

use std::collections::BTreeMap;
use std::fmt::Write;

use encoding_rs::{
    BIG5, EUC_KR, Encoding, GBK, MACINTOSH, SHIFT_JIS, UTF_8, WINDOWS_874, WINDOWS_1250,
    WINDOWS_1251, WINDOWS_1252, WINDOWS_1253, WINDOWS_1254, WINDOWS_1255, WINDOWS_1256,
    WINDOWS_1257, WINDOWS_1258, X_MAC_CYRILLIC,
};

use super::DECL;
use super::document::Streams;
use super::record::{u16_at, u32_at};
use super::xml::{Rels, esc};
use crate::assemble::{content_type, rel};

/// How much of a stream of property sets is read: [MS-OLEPS] 2.21 asks for as much.
pub(crate) const STREAM: u64 = 2_097_152;

/// The most bytes one byte of a stream is read into: each of its sets may state it again as a text of
/// UTF-8, whose characters take up to three.
const READ_INTO: u64 = 1 + 3 * SETS as u64;

/// What reading the property sets of `streams` takes at most.
pub(crate) fn weight(streams: &Streams) -> u64 {
    READ_INTO * (streams.summary.len() + streams.document_summary.len()) as u64
}

/// The most properties of a set.
const PROPERTIES: usize = 4096;

/// The most property sets of a stream: beside those of the document the ones its user names.
const SETS: usize = 2;

/// The formats of the sets, by which they are told apart ([MS-OLEPS] 2.25).
const SUMMARY: [u8; 16] = [
    0xE0, 0x85, 0x9F, 0xF2, 0xF9, 0x4F, 0x68, 0x10, 0xAB, 0x91, 0x08, 0x00, 0x2B, 0x27, 0xB3, 0xD9,
];
const DOCUMENT: [u8; 16] = [
    0x02, 0xD5, 0xCD, 0xD5, 0x9C, 0x2E, 0x1B, 0x10, 0x93, 0x97, 0x08, 0x00, 0x2B, 0x2C, 0xF9, 0xAE,
];
const NAMED: [u8; 16] = [
    0x05, 0xD5, 0xCD, 0xD5, 0x9C, 0x2E, 0x1B, 0x10, 0x93, 0x97, 0x08, 0x00, 0x2B, 0x2C, 0xF9, 0xAE,
];

/// The code page whose strings are UTF-16 ([MS-OLEPS] 2.18.2 `CP_WINUNICODE`).
const UTF_16: u16 = 1200;

/// The identifiers with a meaning of their own in every set: the names and the code page.
const DICTIONARY: u32 = 0;
const CODE_PAGE: u32 = 1;

/// A value a property holds; one of another type is left out.
#[derive(Debug, Clone, PartialEq)]
enum Value {
    Text(String),
    Whole(i64),
    Real(f64),
    Flag(bool),
    /// Hundreds of nanoseconds since 1601, UTC.
    Time(u64),
}

/// A property set: its values, and the names of those a user added.
#[derive(Debug, Default)]
struct Set {
    values: BTreeMap<u32, Value>,
    names: BTreeMap<u32, String>,
}

/// The parts that state the properties of the document.
#[derive(Debug, Default)]
pub(crate) struct Properties {
    /// Each part with its content type.
    pub parts: Vec<(&'static str, &'static str, String)>,
    /// How many properties hold a value no part can state.
    pub unread: usize,
}

impl Properties {
    /// The properties the streams `summary` and `document` state, with their parts named by `root`.
    pub fn read(summary: &[u8], document: &[u8], root: &mut Rels) -> Properties {
        let mut unread = 0;
        let mut sets: BTreeMap<[u8; 16], Set> = BTreeMap::new();
        for stream in [summary, document] {
            for (format, set) in read_sets(stream, &mut unread) {
                sets.entry(format).or_insert(set);
            }
        }
        let mut of = |format| sets.remove(&format).unwrap_or_default();
        let (summary, document, named) = (of(SUMMARY), of(DOCUMENT), of(NAMED));
        let parts = [
            (
                rel::CORE_PROPERTIES,
                "docProps/core.xml",
                content_type::CORE_PROPERTIES,
                core(&summary, &document),
            ),
            (
                rel::EXTENDED_PROPERTIES,
                "docProps/app.xml",
                content_type::EXTENDED_PROPERTIES,
                extended(&summary, &document, &named),
            ),
            (
                rel::CUSTOM_PROPERTIES,
                "docProps/custom.xml",
                content_type::CUSTOM_PROPERTIES,
                custom(&named),
            ),
        ];
        let parts = parts
            .into_iter()
            .filter_map(|(kind, name, content_type, xml)| {
                let xml = xml?;
                root.add(kind, name, false);
                Some((name, content_type, xml))
            })
            .collect();
        Properties { parts, unread }
    }
}

/// The property sets of `stream` with their formats; `unread` counts the values of types no part
/// can state.
fn read_sets(stream: &[u8], unread: &mut usize) -> Vec<([u8; 16], Set)> {
    if u16_at(stream, 0) != Some(0xFFFE) {
        return Vec::new();
    }
    let count = u32_at(stream, 24).unwrap_or(0) as usize;
    (0..count.min(SETS))
        .filter_map(|i| {
            let at = 28 + i * 20;
            let format = stream.get(at..at + 16)?.try_into().ok()?;
            let set = stream.get(u32_at(stream, at + 16)? as usize..)?;
            Some((format, read_set(set, unread)))
        })
        .collect()
}

/// The property set at the start of `data`.
fn read_set(data: &[u8], unread: &mut usize) -> Set {
    let count = (u32_at(data, 4).unwrap_or(0) as usize).min(PROPERTIES);
    let places: BTreeMap<u32, usize> = (0..count)
        .map_while(|i| {
            let at = 8 + i * 8;
            Some((u32_at(data, at)?, u32_at(data, at + 4)? as usize))
        })
        .collect();
    let page = places
        .get(&CODE_PAGE)
        .and_then(|at| u16_at(data, at.checked_add(4)?))
        .unwrap_or(1252);
    let mut reader = Reader {
        data,
        page,
        left: data.len(),
    };
    let mut set = Set::default();
    for (id, at) in places {
        match id {
            DICTIONARY => set.names = reader.names(at).unwrap_or_default(),
            CODE_PAGE => {}
            // The language and how names are compared.
            0x8000_0000.. => {}
            _ => match reader.value(at) {
                Some(value) => {
                    set.values.insert(id, value);
                }
                None => *unread += usize::from(set.names.contains_key(&id)),
            },
        }
    }
    set
}

/// Reads the values of one property set.
struct Reader<'a> {
    data: &'a [u8],
    page: u16,
    /// The bytes of texts still read: properties that name the same text again and again hold no
    /// more of it than the set does.
    left: usize,
}

impl Reader<'_> {
    /// `count` characters of the set's code page at `at`, up to the first that ends the text.
    fn text(&mut self, at: usize, count: usize, wide: bool) -> Option<String> {
        let length = count.checked_mul(1 + usize::from(wide))?;
        self.left = self.left.checked_sub(length)?;
        let bytes = self.data.get(at..at.checked_add(length)?)?;
        if wide {
            let units = bytes.as_chunks::<2>().0.iter().copied();
            let units: Vec<u16> = units
                .map(u16::from_le_bytes)
                .take_while(|c| *c != 0)
                .collect();
            return Some(String::from_utf16_lossy(&units));
        }
        let end = bytes.iter().position(|b| *b == 0).unwrap_or(length);
        let (text, _) = encoding(self.page).decode_without_bom_handling(&bytes[..end]);
        Some(text.into_owned())
    }

    /// The `TypedPropertyValue` at `at` ([MS-OLEPS] 2.15).
    fn value(&mut self, at: usize) -> Option<Value> {
        let kind = u16_at(self.data, at)?;
        let at = at.checked_add(4)?;
        let word = |at| u32_at(self.data, at);
        let long =
            |at: usize| Some(u64::from(word(at)?) | u64::from(word(at.checked_add(4)?)?) << 32);
        Some(match kind {
            0x02 => Value::Whole(i64::from(u16_at(self.data, at)? as i16)),
            0x03 | 0x16 => Value::Whole(i64::from(word(at)? as i32)),
            0x04 => Value::Real(f64::from(f32::from_bits(word(at)?))),
            0x05 => Value::Real(f64::from_bits(long(at)?)),
            0x0B => Value::Flag(u16_at(self.data, at)? != 0),
            0x10 => Value::Whole(i64::from(*self.data.get(at)? as i8)),
            0x11 => Value::Whole(i64::from(*self.data.get(at)?)),
            0x12 => Value::Whole(i64::from(u16_at(self.data, at)?)),
            0x13 | 0x17 => Value::Whole(i64::from(word(at)?)),
            0x14 => Value::Whole(long(at)? as i64),
            0x15 => Value::Whole(i64::try_from(long(at)?).ok()?),
            0x08 | 0x1E if self.page == UTF_16 => {
                Value::Text(self.text(at + 4, word(at)? as usize / 2, true)?)
            }
            0x08 | 0x1E => Value::Text(self.text(at + 4, word(at)? as usize, false)?),
            0x1F => Value::Text(self.text(at + 4, word(at)? as usize, true)?),
            0x40 => Value::Time(long(at)?),
            // The address links are relative to stands as bytes of UTF-16.
            0x41 => Value::Text(self.text(at + 4, word(at)? as usize / 2, true)?),
            _ => return None,
        })
    }

    /// The `Dictionary` at `at` ([MS-OLEPS] 2.17): the names of properties by their identifiers.
    fn names(&mut self, at: usize) -> Option<BTreeMap<u32, String>> {
        let count = (u32_at(self.data, at)? as usize).min(PROPERTIES);
        let mut at = at.checked_add(4)?;
        let wide = self.page == UTF_16;
        let mut names = BTreeMap::new();
        for _ in 0..count {
            let (Some(id), Some(length)) = (u32_at(self.data, at), u32_at(self.data, at + 4))
            else {
                break;
            };
            let length = length as usize;
            let Some(name) = self.text(at + 8, length, wide) else {
                break;
            };
            names.insert(id, name);
            // A name of wide characters is filled up to a multiple of four bytes.
            at += 8 + if wide {
                (length * 2).next_multiple_of(4)
            } else {
                length
            };
        }
        Some(names)
    }
}

/// The characters of the code page `page`, those of western Europe for one not known here. The
/// pages from 10000 on are those of the Macintosh.
fn encoding(page: u16) -> &'static Encoding {
    match page {
        874 => WINDOWS_874,
        932 | 10001 => SHIFT_JIS,
        936 | 10008 => GBK,
        949 | 10003 => EUC_KR,
        950 | 10002 => BIG5,
        1250 => WINDOWS_1250,
        1251 => WINDOWS_1251,
        1253 => WINDOWS_1253,
        1254 => WINDOWS_1254,
        1255 => WINDOWS_1255,
        1256 => WINDOWS_1256,
        1257 => WINDOWS_1257,
        1258 => WINDOWS_1258,
        10000 => MACINTOSH,
        10007 => X_MAC_CYRILLIC,
        65001 => UTF_8,
        _ => WINDOWS_1252,
    }
}

impl Set {
    /// The text of property `id` as XML, none where it is blank.
    fn text(&self, id: u32) -> Option<String> {
        match self.values.get(&id)? {
            Value::Text(text) if !text.is_empty() => Some(esc(&text.replace("\r\n", "\n"))),
            _ => None,
        }
    }

    fn time(&self, id: u32) -> Option<String> {
        match self.values.get(&id)? {
            Value::Time(at) => moment(*at),
            _ => None,
        }
    }

    /// The identifier of the property a user or a program named `name`.
    fn named(&self, name: &str) -> Option<u32> {
        let (id, _) = self.names.iter().find(|(_, own)| own.as_str() == name)?;
        Some(*id)
    }
}

/// The moment `at`, in hundreds of nanoseconds since 1601, by the calendar and to the second; none
/// for a moment not stated or past the year 9999.
fn moment(at: u64) -> Option<String> {
    let seconds = at / 10_000_000;
    // Days since 1 March of the year 0, in cycles of 400 years.
    let days = seconds / 86_400 + 584_694;
    let (cycle, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let date = day - (153 * month + 2) / 5 + 1;
    let (month, next) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    let year = cycle * 400 + year + next;
    let clock = seconds % 86_400;
    (at != 0 && year <= 9999).then(|| {
        format!(
            "{year:04}-{month:02}-{date:02}T{:02}:{:02}:{:02}Z",
            clock / 3600,
            clock / 60 % 60,
            clock % 60
        )
    })
}

/// The elements `items` states, each by its tag, its attributes and its content.
fn elements(items: &[(&str, &str, Option<String>)]) -> String {
    let mut out = String::new();
    for (tag, attributes, content) in items {
        if let Some(content) = content {
            let _ = write!(out, "<{tag}{attributes}>{content}</{tag}>");
        }
    }
    out
}

/// The core properties ([MS-OLEPS] 2.25.1; [MS-OSHARED] 2.3.3.2.1).
fn core(summary: &Set, document: &Set) -> Option<String> {
    const TIME: &str = " xsi:type=\"dcterms:W3CDTF\"";
    let items = elements(&[
        ("dc:title", "", summary.text(2)),
        ("dc:subject", "", summary.text(3)),
        ("dc:creator", "", summary.text(4)),
        ("cp:keywords", "", summary.text(5)),
        ("dc:description", "", summary.text(6)),
        ("cp:lastModifiedBy", "", summary.text(8)),
        ("cp:revision", "", summary.text(9)),
        ("cp:lastPrinted", "", summary.time(11)),
        ("dcterms:created", TIME, summary.time(12)),
        ("dcterms:modified", TIME, summary.time(13)),
        ("cp:category", "", document.text(2)),
        ("cp:contentStatus", "", document.text(27)),
    ]);
    (!items.is_empty()).then(|| {
        format!("{DECL}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">{items}</cp:coreProperties>")
    })
}

/// The extended properties: the program, the time spent, the manager, the company and the address
/// links are relative to ([MS-OSHARED] 2.3.3.2.2 and 2.3.3.2.3).
fn extended(summary: &Set, document: &Set, named: &Set) -> Option<String> {
    let minutes = match summary.values.get(&10) {
        Some(Value::Time(spent)) => Some((spent / 600_000_000).to_string()),
        _ => None,
    };
    let base = named.named("_PID_LINKBASE").and_then(|id| named.text(id));
    let items = elements(&[
        ("TotalTime", "", minutes),
        ("Application", "", summary.text(18)),
        ("PresentationFormat", "", document.text(3)),
        ("Manager", "", document.text(14)),
        ("Company", "", document.text(15)),
        ("HyperlinkBase", "", base),
    ]);
    (!items.is_empty()).then(|| {
        format!("{DECL}<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\">{items}</Properties>")
    })
}

/// The properties a user named; what a program keeps under names of its own is left out.
fn custom(named: &Set) -> Option<String> {
    let mut items = String::new();
    let mut number = 2;
    for (id, name) in &named.names {
        let Some(value) = named.values.get(id).filter(|_| !name.starts_with("_PID_")) else {
            continue;
        };
        let (kind, value) = match value {
            Value::Text(text) => ("lpwstr", esc(&text.replace("\r\n", "\n"))),
            Value::Whole(n) if i32::try_from(*n).is_ok() => ("i4", n.to_string()),
            Value::Whole(n) => ("i8", n.to_string()),
            Value::Real(n) if n.is_finite() => ("r8", n.to_string()),
            Value::Real(_) => continue,
            Value::Flag(on) => ("bool", on.to_string()),
            Value::Time(at) => match moment(*at) {
                Some(at) => ("filetime", at),
                None => continue,
            },
        };
        let _ = write!(
            items,
            "<property fmtid=\"{{D5CDD505-2E9C-101B-9397-08002B2CF9AE}}\" pid=\"{number}\" name=\"{}\"><vt:{kind}>{value}</vt:{kind}></property>",
            esc(name)
        );
        number += 1;
    }
    (!items.is_empty()).then(|| {
        format!("{DECL}<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/custom-properties\" xmlns:vt=\"http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes\">{items}</Properties>")
    })
}

#[cfg(test)]
mod tests;
