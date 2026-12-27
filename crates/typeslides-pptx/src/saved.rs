//! The time a package is saved at, written into its core properties (`docProps/core.xml`,
//! ECMA-376 Part 2, 11).
//!
//! PowerPoint states the time of every save in `dcterms:modified` and leaves `dc:creator` and
//! `dcterms:created` as they were (PowerPoint 16.114에서 측정). A package written here does the
//! same when it is given a time: this crate reads no clock, so the time is an input
//! ([`SavedAt`]), and without one a package is written as before, byte for byte. Who saved
//! (`cp:lastModifiedBy`) and how often (`cp:revision`) are left as the part states them.
//!
//! A part that does not read as core properties, that is longer than such a part is, or that lies
//! outside the package is left as it is, and the package is written all the same.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::ops::Range;
use std::str::FromStr;

use typecore_package::limits::{Entries, ReadLimits};

use crate::assemble::{content_type, rel};
use crate::disassemble::parse_rels;
use crate::ink::with_relationship;
use crate::merge::{CONTENT_TYPES, FreeIds, edit_content_types, entry_names, write_over};
use crate::properties::dated_part;
use crate::{Content, Package, Part, PptxError, Written, signature};

/// The package's own relationships.
const ROOT_RELS: &str = "_rels/.rels";
/// The name PowerPoint gives the core properties part.
const CORE_PART: &str = "docProps/core.xml";
/// What the type of a relationship to core properties ends with, in the form packages use and in
/// the other forms some writers give it.
const CORE_KIND: &str = "/metadata/core-properties";

/// The time a package is saved at, in UTC to the second, as a package states it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedAt {
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
}

impl SavedAt {
    /// The time `hour`, `minute`, `second` of a date in UTC; `None` for one no calendar or clock
    /// has, and for a year outside 1 to 9999, which the package's form cannot state.
    #[must_use]
    pub fn new(
        (year, month, day): (u16, u8, u8),
        (hour, minute, second): (u8, u8, u8),
    ) -> Option<Self> {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return None,
        };
        let stated = (1..=9999).contains(&year)
            && (1..=days).contains(&day)
            && hour < 24
            && minute < 60
            && second < 60;
        stated.then_some(SavedAt {
            year,
            month,
            day,
            hour,
            minute,
            second,
        })
    }
}

/// W3CDTF, as PowerPoint writes it: `2026-01-02T03:04:05Z`.
impl fmt::Display for SavedAt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

/// A text that is not the time of a save as a package states it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotSavedAt;

impl fmt::Display for NotSavedAt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a time in UTC to the second, 2026-01-02T03:04:05Z, is expected")
    }
}

impl Error for NotSavedAt {}

/// Reads the one form [`SavedAt`] is written in: every digit there, `T` and `Z` in capitals, no
/// offset, no fraction of a second and nothing around it.
impl FromStr for SavedAt {
    type Err = NotSavedAt;

    fn from_str(text: &str) -> Result<Self, NotSavedAt> {
        let number = |at: Range<usize>| -> Option<u16> { text.get(at)?.parse().ok() };
        let small = |at: usize| u8::try_from(number(at..at + 2)?).ok();
        let read = || {
            SavedAt::new(
                (number(0..4)?, small(5)?, small(8)?),
                (small(11)?, small(14)?, small(17)?),
            )
        };
        // The marks between the numbers, and digits alone in them, are what writing it again gives.
        read().filter(|at| at.to_string() == text).ok_or(NotSavedAt)
    }
}

/// Which times a save writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Times {
    /// The time of the save alone: a package someone else made, whose making is not known.
    Modified,
    /// The time of the save, and the same time as the making of a package that states none.
    ModifiedAndCreated,
}

/// States `at` as the time the package is saved in its core properties, and as the time it was
/// made when it states none; a package without core properties gets them.
pub fn date_package(package: &mut Package, at: SavedAt) {
    let bytes = |name: &str| {
        let part = package.parts.iter().find(|p| p.name == name)?;
        match &part.content {
            Content::Xml(bytes) | Content::Binary(bytes) => Some(bytes.clone()),
            Content::Typed { .. } => None,
        }
    };
    let taken = |name: &str| {
        package
            .parts
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(name))
    };
    let Some(dated) = dated(bytes, taken, at, Times::ModifiedAndCreated) else {
        return;
    };
    for (name, bytes) in dated.written() {
        match package.parts.iter_mut().find(|p| p.name == name) {
            Some(part) => {
                part.content = match &part.content {
                    Content::Xml(_) => Content::Xml(bytes),
                    Content::Binary(_) | Content::Typed { .. } => Content::Binary(bytes),
                }
            }
            None => package.parts.push(Part {
                name,
                content: Content::Binary(bytes),
            }),
        }
    }
}

/// The package `package`, read within `limits`, with `at` stated as the time it is saved and every
/// other entry copied as it is stored: a file that is another than the one it was read from though
/// no one changed its slides, as a repaired package is.
///
/// # Errors
///
/// [`PptxError`] for a package that does not read.
pub fn date_zip(package: &[u8], limits: &ReadLimits, at: SavedAt) -> Result<Written, PptxError> {
    let mut entries = Entries::open(package, limits)?;
    let names = entry_names(package, limits)?;
    let mut rewritten = BTreeMap::new();
    let (mut added, mut removed) = (BTreeSet::new(), BTreeSet::new());
    date_entries(&mut entries, &names, at, &mut rewritten, &mut added);
    let warnings = signature::keep_or_drop(
        &mut entries,
        &names,
        &mut rewritten,
        &mut added,
        &mut removed,
    )?;
    let bytes = write_over(package, limits, &rewritten, &added, &removed)?;
    Ok(Written { bytes, warnings })
}

/// States `at` as the time the package read through `entries` is saved, among the parts an edit in
/// place writes: `rewritten` with their new bytes, `added` for those the package lacks. `names`
/// are the names of the package's entries.
pub(crate) fn date_entries(
    entries: &mut Entries<'_>,
    names: impl IntoIterator<Item = impl AsRef<str>>,
    at: SavedAt,
    rewritten: &mut BTreeMap<String, Vec<u8>>,
    added: &mut BTreeSet<String>,
) {
    let taken = names
        .into_iter()
        .any(|n| n.as_ref().eq_ignore_ascii_case(CORE_PART))
        || added.iter().any(|n| n.eq_ignore_ascii_case(CORE_PART));
    // A part that cannot be read is copied as it is stored, as every part the edit leaves alone.
    let bytes = |name: &str| match rewritten.get(name) {
        Some(bytes) => Some(bytes.clone()),
        None => entries.xml(name).ok().flatten(),
    };
    let Some(dated) = dated(bytes, |_| taken, at, Times::Modified) else {
        return;
    };
    if dated.listed.is_some() {
        added.insert(dated.part.clone());
    }
    rewritten.extend(dated.written());
}

/// The parts a package's time is written into.
struct Dated {
    part: String,
    xml: Vec<u8>,
    /// The package's relationships and content types with the part in them, for a part the package
    /// lacks.
    listed: Option<(Vec<u8>, Vec<u8>)>,
}

impl Dated {
    /// Each part's name with its new bytes.
    fn written(self) -> impl Iterator<Item = (String, Vec<u8>)> {
        let listed = self.listed.map(|(rels, types)| {
            [
                (ROOT_RELS.to_owned(), rels),
                (CONTENT_TYPES.to_owned(), types),
            ]
        });
        listed.into_iter().flatten().chain([(self.part, self.xml)])
    }
}

/// The parts that state `at` in the package `bytes` reads the parts of; `None` when it has no place
/// for it. `taken` says whether the package has a part of a name, whatever its letters' case.
fn dated(
    mut bytes: impl FnMut(&str) -> Option<Vec<u8>>,
    taken: impl Fn(&str) -> bool,
    at: SavedAt,
    times: Times,
) -> Option<Dated> {
    let rels = bytes(ROOT_RELS)?;
    let related = parse_rels("", &rels).ok()?;
    // The last one is the part a package is read with.
    let core = related
        .iter()
        .rfind(|r| r.kind == rel::CORE_PROPERTIES && !r.external);
    if let Some(core) = core {
        let stated = bytes(&core.target)?;
        let xml = dated_part(Some(std::str::from_utf8(&stated).ok()?), at, times)?;
        return Some(Dated {
            part: core.target.clone(),
            xml: xml.into_bytes(),
            listed: None,
        });
    }
    let types = bytes(CONTENT_TYPES)?;
    // What is added is written under no prefix, so the parts must name their own elements so.
    let writable = names_plainly(&rels, "Relationships") && names_plainly(&types, "Types");
    let stated_elsewhere = related.iter().any(|r| r.kind.ends_with(CORE_KIND));
    if stated_elsewhere || taken(CORE_PART) || !writable {
        return None;
    }
    let id = FreeIds::beside(&related).take("rId1");
    let rels = with_relationship(&rels, &id, rel::CORE_PROPERTIES, CORE_PART)?;
    let listing = (
        format!("/{CORE_PART}"),
        content_type::CORE_PROPERTIES.to_owned(),
    );
    let types = edit_content_types(&types, &BTreeSet::new(), &[], &[listing]).ok()?;
    Some(Dated {
        part: CORE_PART.to_owned(),
        xml: dated_part(None, at, times)?.into_bytes(),
        listed: Some((rels, types)),
    })
}

/// Whether the XML part `xml` closes its root `name` under no prefix.
fn names_plainly(xml: &[u8], name: &str) -> bool {
    std::str::from_utf8(xml).is_ok_and(|x| x.trim_end().ends_with(&format!("</{name}>")))
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read, Write};

    use base64::Engine;
    use base64::engine::general_purpose::STANDARD as BASE64;
    use sha2::{Digest, Sha256};
    use zip::write::SimpleFileOptions;
    use zip::{ZipArchive, ZipWriter};

    use super::*;
    use crate::signature::{ORIGIN, SIGNATURE};
    use crate::{SlideId, disassemble, read, set_slides_hidden};

    #[test]
    fn a_time_is_read_in_the_one_form_it_is_written_in() {
        for text in [
            "2026-01-02T03:04:05Z",
            "0001-01-01T00:00:00Z",
            "9999-12-31T23:59:59Z",
            "2024-02-29T00:00:00Z",
        ] {
            assert_eq!(text.parse::<SavedAt>().unwrap().to_string(), text);
        }
        for text in [
            "",
            "yesterday",
            "2026",
            "2026-01-02",
            "2026-01-02T03:04Z",
            "2026-01-02T03:04:05",
            "2026-01-02T03:04:05z",
            "2026-01-02t03:04:05Z",
            "2026-01-02 03:04:05Z",
            "2026-01-02T03:04:05.0Z",
            "2026-01-02T03:04:05+00:00",
            "2026-01-02T12:04:05+09:00",
            "2026-1-2T03:04:05Z",
            "2026-01-02T03:04:05Z ",
            " 2026-01-02T03:04:05Z",
            "+026-01-02T03:04:05Z",
            "2026-02-29T00:00:00Z",
            "2026-13-01T00:00:00Z",
            "2026-01-02T24:00:00Z",
            "2026-01-02T23:59:60Z",
            "0000-01-01T00:00:00Z",
            "10000-01-01T00:00:00Z",
            "2026-01-0\u{0662}T03:04:05Z",
            "2026\u{2010}01-02T03:04:05Z",
        ] {
            assert_eq!(text.parse::<SavedAt>(), Err(NotSavedAt), "{text:?}");
        }
    }

    /// A package whose one signature signs its core properties alone.
    fn signed_properties() -> Vec<u8> {
        let original = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/embedded-objects.pptx"
        ))
        .unwrap();
        let mut zip = ZipArchive::new(Cursor::new(original)).unwrap();
        let mut parts = Vec::new();
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).unwrap();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            parts.push((entry.name().unwrap().into_owned(), bytes));
        }
        let mut digest = String::new();
        for (name, bytes) in &mut parts {
            match name.as_str() {
                ROOT_RELS => {
                    let target = "_xmlsignatures/origin.sigs";
                    *bytes = with_relationship(bytes, "rIdSigned", ORIGIN, target).unwrap();
                }
                CORE_PART => digest = BASE64.encode(Sha256::digest(&bytes)),
                _ => {}
            }
        }
        let empty = b"<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>";
        parts.push(("_xmlsignatures/origin.sigs".to_owned(), Vec::new()));
        parts.push((
            "_xmlsignatures/_rels/origin.sigs.rels".to_owned(),
            with_relationship(empty, "rId1", SIGNATURE, "sig1.xml").unwrap(),
        ));
        parts.push((
            "_xmlsignatures/sig1.xml".to_owned(),
            format!(
                "<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\"><Object><Manifest>\
                 <Reference URI=\"/{CORE_PART}?ContentType={}\">\
                 <DigestMethod Algorithm=\"http://www.w3.org/2001/04/xmlenc#sha256\"/>\
                 <DigestValue>{digest}</DigestValue></Reference></Manifest></Object></Signature>",
                content_type::CORE_PROPERTIES
            )
            .into_bytes(),
        ));
        let mut out = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in parts {
            out.start_file(name.as_str(), SimpleFileOptions::default())
                .unwrap();
            out.write_all(&bytes).unwrap();
        }
        out.finish().unwrap().into_inner()
    }

    /// The time is written before the signatures are held against the parts, so one that signs the
    /// properties is dropped and told, never left standing over bytes it did not sign.
    #[test]
    fn a_signature_over_the_properties_is_dropped_with_the_time_written() {
        let package = signed_properties();
        let read = disassemble(&read(&package).unwrap()).unwrap();
        let first = SlideId(read.slide_ids[&read.deck.slides[0].key]);
        let hide = |at| {
            let slides = BTreeSet::from([first]);
            set_slides_hidden(&package, &slides, true, &ReadLimits::default(), at).unwrap()
        };
        let signatures = |bytes: &[u8]| {
            let zip = ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
            zip.file_names()
                .filter(|n| n.as_ref().unwrap().starts_with("_xmlsignatures"))
                .count()
        };
        let undated = hide(None);
        assert_eq!(undated.warnings, Vec::<String>::new());
        assert_eq!(signatures(&undated.bytes), 3);
        let dated = hide(SavedAt::new((2026, 1, 2), (3, 4, 5)));
        assert_eq!(dated.warnings.len(), 1, "{:?}", dated.warnings);
        assert!(
            dated.warnings[0].contains(CORE_PART),
            "{:?}",
            dated.warnings
        );
        assert_eq!(signatures(&dated.bytes), 0);
    }

    #[test]
    fn a_time_is_one_a_calendar_and_a_clock_have() {
        let at = SavedAt::new((2026, 1, 2), (3, 4, 5)).unwrap();
        assert_eq!(at.to_string(), "2026-01-02T03:04:05Z");
        for (date, stated) in [
            ((2024, 2, 29), true),
            ((2000, 2, 29), true),
            ((1900, 2, 29), false),
            ((2026, 2, 29), false),
            ((2026, 4, 31), false),
            ((2026, 13, 1), false),
            ((2026, 0, 1), false),
            ((2026, 1, 0), false),
            ((0, 1, 1), false),
            ((10_000, 1, 1), false),
        ] {
            assert_eq!(SavedAt::new(date, (0, 0, 0)).is_some(), stated, "{date:?}");
        }
        for clock in [(24, 0, 0), (0, 60, 0), (0, 0, 60)] {
            assert_eq!(SavedAt::new((2026, 1, 1), clock), None, "{clock:?}");
        }
    }
}
