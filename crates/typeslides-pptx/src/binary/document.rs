//! The streams of a binary presentation and the persist objects they hold ([MS-PPT] 2.1).
//!
//! The `Current User` stream names the offset of the newest `UserEditAtom` in the
//! `PowerPoint Document` stream. Each user edit points at the edit before it and at a persist
//! directory, which maps persist identifiers to stream offsets; walking the chain from the
//! newest edit, the first offset found for an identifier is the object's current version. The
//! newest edit names the document container's identifier. A `Current User` stream that is
//! missing or points at no user edit is refused, and so is a chain of user edits that comes back
//! to an edit it passed, as PowerPoint 16.114 refuses to read such a file (POI's
//! 57272_corrupted_usereditatom.ppt, whose oldest edit names itself as the one before it).

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Seek};

use super::crypt::Rc4Key;
use super::held::{Held, weight};
use super::properties::STREAM;
use super::record::{Record, kind, u32_at};
use crate::PptxError;
use typecore_package::crypto::CryptoError;
use typecore_package::limits::{Limit, LimitExceeded, ReadLimits};

/// The stream that names the newest user edit.
const CURRENT_USER: &str = "/Current User";
/// The stream that holds the presentation's records.
const DOCUMENT: &str = "/PowerPoint Document";
/// The stream that holds the pictures the drawings refer to.
const PICTURES: &str = "/Pictures";
/// The streams of the property sets that describe the document.
const SUMMARY: &str = "/\u{5}SummaryInformation";
const DOCUMENT_SUMMARY: &str = "/\u{5}DocumentSummaryInformation";
/// The header token of an encrypted document.
const TOKEN_ENCRYPTED: u32 = 0xF3D1_C4DF;
/// The password a document is encrypted with when its author set none.
const DEFAULT_PASSWORD: &str = "\u{1}Hannes Ruescher\u{1}";
/// The streams of PowerPoint 95 and PowerPoint 4.0 documents, which this format reader (and
/// PowerPoint) does not open.
const OLD_FORMAT_STREAMS: [&str; 2] = ["/PersistentStorage Directory", "/PP40"];

/// The streams of a binary presentation, with its persist objects found and decrypted.
pub(crate) struct Streams {
    pub document: Vec<u8>,
    pub pictures: Vec<u8>,
    /// Persist identifier to the offset of its object in `document`.
    pub persist: BTreeMap<u32, usize>,
    /// The persist identifier of the document container.
    pub document_ref: u32,
    /// The view the file was saved in ([MS-PPT] 2.13.42 `ViewTypeEnum`).
    pub last_view: u16,
    /// The property sets that describe the document: the summary, and what adds to it.
    pub summary: Vec<u8>,
    pub document_summary: Vec<u8>,
}

impl Streams {
    /// The record a persist identifier names.
    pub fn object(&self, id: u32) -> Option<Record<'_>> {
        Record::at(&self.document, self.offset(id)?)
    }

    /// Where the record a persist identifier names stands.
    pub fn offset(&self, id: u32) -> Option<usize> {
        self.persist.get(&id).copied()
    }

    /// The document container.
    pub fn document_container(&self) -> Option<Record<'_>> {
        self.object(self.document_ref)
            .filter(|r| r.kind == kind::DOCUMENT)
    }
}

/// The pages of a presentation as they are read: every master, slide and notes page is one object of
/// the document, so together they hold no more bytes than its stream does, whatever their
/// identifiers say.
pub(crate) struct Pages<'a> {
    streams: &'a Streams,
    held: &'a Held,
    /// The bytes that may still be read as pages.
    left: Cell<usize>,
}

impl<'a> Pages<'a> {
    pub fn new(streams: &'a Streams, held: &'a Held) -> Pages<'a> {
        Pages {
            streams,
            held,
            left: Cell::new(streams.document.len()),
        }
    }

    /// The page of one of `kinds` that the persist identifier `id` names, to be read once; refuses
    /// one past the stream's length or past what a conversion may hold.
    pub fn page(&self, id: u32, kinds: &[u16]) -> Result<Option<Record<'a>>, PptxError> {
        let Some(page) = (self.streams.object(id)).filter(|page| kinds.contains(&page.kind)) else {
            return Ok(None);
        };
        let left = self
            .left
            .get()
            .checked_sub(page.data.len())
            .ok_or_else(|| damaged(OVERLAPPING_OBJECTS))?;
        self.left.set(left);
        self.texts(&page)?;
        Ok(Some(page))
    }

    /// Counts what reading the texts of the slide list `list` takes.
    pub fn texts(&self, list: &Record<'_>) -> Result<(), PptxError> {
        self.held
            .take(DOCUMENT.trim_start_matches('/'), weight(list))
            .map_err(PptxError::Limit)
    }
}

/// Whether `bytes` is a compound file that holds a `PowerPoint Document` stream or the streams
/// of an earlier PowerPoint format.
pub(crate) fn is_binary_presentation(bytes: &[u8]) -> bool {
    cfb::CompoundFile::open(Cursor::new(bytes))
        .is_ok_and(|f| f.is_stream(DOCUMENT) || OLD_FORMAT_STREAMS.iter().any(|s| f.exists(s)))
}

/// The stream `name`, read through a bound of one past `bound` bytes; `None` when the file has
/// no such stream, a limit error when the stream passes the bound.
pub(crate) fn read_stream<F: Read + Seek>(
    file: &mut cfb::CompoundFile<F>,
    name: &str,
    bound: u64,
) -> Result<Option<Vec<u8>>, PptxError> {
    let Ok(stream) = file.open_stream(name) else {
        return Ok(None);
    };
    let mut data = Vec::new();
    if stream
        .take(bound.saturating_add(1))
        .read_to_end(&mut data)
        .is_err()
    {
        return Ok(None);
    }
    if data.len() as u64 > bound {
        return Err(exceeded(Limit::PartBytes, name, bound));
    }
    Ok(Some(data))
}

pub(crate) fn exceeded(limit: Limit, part: &str, bound: u64) -> PptxError {
    PptxError::Limit(LimitExceeded {
        limit,
        part: Some(part.trim_start_matches('/').to_string()),
        bound,
    })
}

const OVERLAPPING_DIRECTORIES: &str =
    "the persist directories hold more entries than the stream can hold";
const OVERLAPPING_OBJECTS: &str =
    "the persist objects overlap or hold more bytes than the stream does";

fn damaged(m: &str) -> PptxError {
    PptxError::Zip(format!("binary presentation: {m}"))
}

/// Reads the streams of the binary presentation `bytes`, decrypting an encrypted one with
/// `password`. A stream is read up to `limits.part_bytes`, and what decrypting the persist
/// objects takes is bounded by the length of the document stream: a persist directory that
/// names one offset under several identifiers, or offsets whose records overlap, is refused
/// rather than decrypted again and again.
pub(crate) fn open(
    bytes: &[u8],
    password: Option<&str>,
    limits: &ReadLimits,
) -> Result<Streams, PptxError> {
    if bytes.len() as u64 > limits.input_bytes {
        return Err(PptxError::Limit(LimitExceeded {
            limit: Limit::InputBytes,
            part: None,
            bound: limits.input_bytes,
        }));
    }
    let mut file = cfb::CompoundFile::open(Cursor::new(bytes))
        .map_err(|e| damaged(&format!("compound file: {e}")))?;
    if OLD_FORMAT_STREAMS.iter().any(|s| file.exists(s)) {
        return Err(PptxError::OldFormat);
    }
    let mut document = read_stream(&mut file, DOCUMENT, limits.part_bytes)?
        .ok_or_else(|| damaged("no PowerPoint Document"))?;
    let mut pictures = read_stream(&mut file, PICTURES, limits.part_bytes)?.unwrap_or_default();
    let current = read_stream(&mut file, CURRENT_USER, limits.part_bytes)?
        .and_then(|s| Record::read(&s).map(|(r, _)| (r.u32(4), r.u32(8))))
        .and_then(|(token, offset)| Some((token?, offset? as usize)));
    let newest = current
        .map(|(_, offset)| offset)
        .filter(|o| Record::at(&document, *o).is_some_and(|r| r.kind == kind::USER_EDIT_ATOM))
        .ok_or_else(|| damaged("the current user names no user edit"))?;
    let (persist, document_ref, crypt_ref) = walk_edits(&document, newest)?;
    let last_view = Record::at(&document, newest).and_then(|edit| edit.u16(24));
    if let Some(crypt_ref) = crypt_ref {
        let key = {
            let session = persist
                .get(&crypt_ref)
                .and_then(|o| Record::at(&document, *o))
                .filter(|r| r.kind == kind::CRYPT_SESSION_10)
                .ok_or_else(|| damaged("no encryption session"))?;
            // A document encrypted without a password the user chose is encrypted with the
            // default password, and opens without asking ([MS-PPT] 2.3.7).
            match password {
                Some(p) => Rc4Key::from_session(session.data, p).map_err(PptxError::Encryption)?,
                None => {
                    Rc4Key::from_session(session.data, DEFAULT_PASSWORD).map_err(|e| match e {
                        CryptoError::WrongPassword => PptxError::Encrypted,
                        e => PptxError::Encryption(e),
                    })?
                }
            }
        };
        // Each record is decrypted once, under the lowest identifier that names its offset, and
        // the records together cannot hold more bytes than the stream does.
        let budget = (document.len() as u64).min(limits.total_bytes);
        let mut decrypted = 0u64;
        let mut done = BTreeSet::new();
        for (&id, &offset) in &persist {
            if id == crypt_ref || !done.insert(offset) {
                continue;
            }
            decrypted += key.decrypt_record(&mut document, offset, id) as u64;
            if decrypted > budget {
                return Err(damaged(OVERLAPPING_OBJECTS));
            }
        }
        key.decrypt_pictures(&mut pictures);
    } else if current.is_some_and(|(token, _)| token == TOKEN_ENCRYPTED) {
        return Err(PptxError::Encryption(CryptoError::Damaged(
            "the document says it is encrypted and names no encryption session".into(),
        )));
    }
    // A file without properties, or with some that cannot be read, opens all the same.
    let mut described = |name| {
        let stream = file.open_stream(name).ok()?;
        let mut data = Vec::new();
        stream.take(STREAM).read_to_end(&mut data).ok()?;
        Some(data)
    };
    let summary = described(SUMMARY).unwrap_or_default();
    let document_summary = described(DOCUMENT_SUMMARY).unwrap_or_default();
    Ok(Streams {
        document,
        pictures,
        persist,
        document_ref,
        last_view: last_view.unwrap_or(1),
        summary,
        document_summary,
    })
}

/// A persist directory, the document's persist identifier and the encryption session's.
type Edits = (BTreeMap<u32, usize>, u32, Option<u32>);

/// The persist directory the chain of user edits from `newest` gives, the document's persist
/// identifier and the encryption session's, if any. A chain that comes back to an edit it
/// passed is damage, and so are persist directories that hold more words than the stream does:
/// directories laid end to end cannot, so a count past it means directories that overlap.
/// A directory several edits name is read once.
fn walk_edits(document: &[u8], newest: usize) -> Result<Edits, PptxError> {
    let mut persist = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut at = newest;
    let mut document_ref = None;
    let mut crypt_ref = None;
    let mut directories = BTreeSet::new();
    let mut words_left = document.len() / 4;
    while let Some(edit) = Record::at(document, at).filter(|r| r.kind == kind::USER_EDIT_ATOM) {
        if !seen.insert(at) {
            return Err(damaged("the user edits come back to an edit they passed"));
        }
        if document_ref.is_none() {
            document_ref = edit.u32(16);
            // The encryption session's identifier follows the fixed fields when present.
            if edit.data.len() >= 32 {
                crypt_ref = edit.u32(28).filter(|r| *r != 0);
            }
        }
        if let Some((directory_at, directory)) = edit.u32(12).and_then(|o| {
            Record::at(document, o as usize)
                .filter(|r| r.kind == kind::PERSIST_DIRECTORY_ATOM)
                .map(|r| (o, r))
        }) && directories.insert(directory_at)
        {
            let data = directory.data;
            let mut i = 0;
            while let Some(word) = u32_at(data, i) {
                let first = word & 0x000F_FFFF;
                let count = (word >> 20) as usize;
                i += 4;
                words_left = words_left
                    .checked_sub(1)
                    .ok_or_else(|| damaged(OVERLAPPING_DIRECTORIES))?;
                for n in 0..count {
                    let Some(offset) = u32_at(data, i) else {
                        break;
                    };
                    words_left = words_left
                        .checked_sub(1)
                        .ok_or_else(|| damaged(OVERLAPPING_DIRECTORIES))?;
                    persist.entry(first + n as u32).or_insert(offset as usize);
                    i += 4;
                }
            }
        }
        match edit.u32(8) {
            Some(0) | None => break,
            Some(previous) => at = previous as usize,
        }
    }
    Ok((persist, document_ref.unwrap_or(1), crypt_ref))
}
