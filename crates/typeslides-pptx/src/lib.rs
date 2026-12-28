//! PPTX packages: reading every part into the model or as bytes, and writing them back.
//!
//! A part whose root element the model types ([`Root`]) is read into its schema
//! struct; every other XML part (content types, relationships, parts of a namespace
//! the model does not type) and every binary part is kept as its bytes. Writing
//! puts the parts back in the order read, each typed part behind the XML
//! declaration it was read with, into a ZIP whose entries carry a fixed timestamp,
//! so the same package always gives the same bytes.
//!
//! A Strict package (ECMA-376 Part 1 namespaces under `http://purl.oclc.org/ooxml/`)
//! is read by mapping its namespaces and relationship types to their transitional
//! forms; a deck read from one is written back Strict ([`to_strict`]).
//!
//! A package encrypted with a password is a compound file, not a ZIP. Reading without a password
//! refuses it with [`PptxError::Encrypted`]; [`read_unlocked`] decrypts it first with what
//! [`Unlocking`] holds ([`crypto`]), and [`encrypt`] writes a package back encrypted.
//!
//! Reading inflates within [`ReadLimits`] the caller passes: a package past one is refused
//! with [`PptxError::Limit`], and inflating a part stops at its bound.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use typecore_package as package;
use typecore_package::limits::{self, UnzipError, unzip};
use typecore_package::recover;
use typecore_package::{
    CryptoError, Finding, Integrity, LimitExceeded, ReadLimits, RepairDate, Unlocking, WriteError,
    compound, crypto, zip_parts,
};

mod assemble;
mod binary;
mod check;
pub mod clipboard;
pub mod default_master;
mod deferred;
mod diagram_drawing;
mod disassemble;
mod ids;
mod ink;
mod layout_table;
mod merge;
mod properties;
mod repair;
mod repair_again;
mod repair_held;
mod repair_layers;
#[cfg(test)]
mod repair_limit_tests;
mod repair_missing;
mod repair_parts;
mod repair_text;
mod roots;
mod saved;
mod sections;
mod shown;
mod signature;
pub mod xlsx;

pub use assemble::{AssembleError, assemble, assemble_with, content_type, rel, rel_type};
pub use check::{Checked, PartScan, check, check_deferred, check_with};
pub use default_master::{
    default_master_package, inserted_layout_name, inserted_theme_name, page_master_words,
};
pub use deferred::{Deferred, read_deferred, read_deferred_unlocked};
pub use disassemble::{DisassembleError, Disassembled, disassemble, disassemble_deferred};
pub use ink::{
    INK_RELATIONSHIP, INKML_CONTENT_TYPE, InkError, InkFrame, InkPartEdit, part_names,
    set_slide_ink,
};
pub use merge::{Base, Merge, MergeError, merge_edit, merge_parts, rewrite_differences};
pub use properties::{Properties, titled_part};
pub use repair_text::RepairLanguage;
pub use roots::{ROOT_ELEMENTS, Root};
pub use typecore_ooxml::{ReadError, ReadFailure};

/// A presentation package: its parts read into the presentation's roots ([`Root`]).
pub type Package = package::Package<Root>;
/// One part of a presentation package.
pub type Part = package::Part<Root>;
/// A presentation part's content.
pub type Content = package::Content<Root>;
pub use saved::{NotSavedAt, SavedAt, date_package, date_zip};
pub use shown::{ShownError, SlideId, Written, set_slides_hidden};

/// A failure to read or write a package.
#[derive(Debug)]
pub enum PptxError {
    Zip(String),
    Io(std::io::Error),
    /// The file is a package encrypted with a password (MS-OFFCRYPTO): a compound file that
    /// holds the package encrypted, not a ZIP, read without a password.
    Encrypted,
    /// The file is an encrypted package that the password given does not open, that is encrypted
    /// in a way reading does not implement, or whose encryption streams are damaged.
    Encryption(CryptoError),
    /// The file is a presentation in a format from before PowerPoint 97 (PowerPoint 95 or 4.0),
    /// which is not read.
    OldFormat,
    /// The package is damaged in a way PowerPoint asks to repair (its ZIP directory lost, a part
    /// without the content type its relationship requires, a missing slide layout); reading
    /// repairs it as PowerPoint does when [`Unlocking::repair`] says so.
    NeedsRepair(Vec<String>),
    /// The package passes one of the [`ReadLimits`] it was read with.
    Limit(LimitExceeded),
}

impl fmt::Display for PptxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PptxError::Zip(m) => write!(f, "zip: {m}"),
            PptxError::Io(e) => write!(f, "io: {e}"),
            PptxError::Encrypted => write!(
                f,
                "encrypted: the file is a package protected with a password; give the password \
                 to open it"
            ),
            PptxError::Encryption(e) => write!(f, "encrypted: {e}"),
            PptxError::NeedsRepair(why) => write!(
                f,
                "damaged: the package needs repair ({}); it can be repaired as PowerPoint repairs it",
                why.join("; ")
            ),
            PptxError::OldFormat => write!(
                f,
                "old format: the file is a presentation saved by PowerPoint 95 or earlier, which \
                 cannot be read; open it in an older PowerPoint and save it as a newer format"
            ),
            PptxError::Limit(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PptxError {}

impl From<std::io::Error> for PptxError {
    fn from(e: std::io::Error) -> Self {
        PptxError::Io(e)
    }
}

impl From<UnzipError> for PptxError {
    fn from(e: UnzipError) -> Self {
        match e {
            UnzipError::Zip(m) => PptxError::Zip(m),
            UnzipError::Io(e) => PptxError::Io(e),
            UnzipError::Limit(e) => PptxError::Limit(e),
        }
    }
}

/// Reads a package within the default [`ReadLimits`]. A package encrypted with a password
/// is refused as [`PptxError::Encrypted`].
pub fn read(bytes: &[u8]) -> Result<Package, PptxError> {
    read_with(bytes, &ReadLimits::default())
}

/// Reads a package within `limits`: a package past one is refused as [`PptxError::Limit`].
/// A package encrypted with a password is refused as [`PptxError::Encrypted`].
pub fn read_with(bytes: &[u8], limits: &ReadLimits) -> Result<Package, PptxError> {
    read_unlocked(bytes, limits, &Unlocking::default())
}

/// The ZIP bytes [`unlock`] gives, and what is to be told about them.
#[derive(Debug)]
pub struct Unlocked<'a> {
    pub zip: Cow<'a, [u8]>,
    /// What the integrity check showed; `None` for a package that is not encrypted.
    pub integrity: Option<Integrity>,
    /// What a binary presentation holds that the package does not, a finding for each part it
    /// belongs to; empty for a package.
    pub unread: Vec<Finding>,
}

impl Unlocked<'_> {
    /// The findings the package read from these bytes carries.
    fn findings(&self) -> impl Iterator<Item = Finding> + '_ {
        self.unverified()
            .into_iter()
            .chain(self.unread.iter().cloned())
    }

    /// The finding a package whose integrity was not verified carries.
    fn unverified(&self) -> Option<Finding> {
        let message = match self.integrity? {
            Integrity::Verified => return None,
            Integrity::Unverifiable => {
                "the package is encrypted with standard encryption, which has no integrity \
                 check: whether it was changed after it was encrypted cannot be verified"
            }
            Integrity::Failed => {
                "the encrypted package's integrity check is missing or does not match: it was \
                 opened as asked and may have been changed or damaged"
            }
        };
        Some(Finding {
            part: "EncryptedPackage".into(),
            message: message.into(),
        })
    }
}

/// As [`read_with`], decrypting a package encrypted with a password with `unlocking` first.
pub fn read_unlocked(
    bytes: &[u8],
    limits: &ReadLimits,
    unlocking: &Unlocking,
) -> Result<Package, PptxError> {
    let unlocked = unlock_within(bytes, unlocking, limits)?;
    let (raw, repaired) = unzip_repairing(
        &unlocked.zip,
        limits,
        unlocking.repair,
        (unlocking.language, unlocking.today),
    )?;
    let mut package = package::parse(raw);
    package.findings.extend(unlocked.findings());
    package.findings.extend(repaired);
    Ok(package)
}

/// Whether `bytes` is a package encrypted with a password: a compound file whose root storage
/// holds the `EncryptionInfo` and `EncryptedPackage` streams.
pub fn is_encrypted(bytes: &[u8]) -> bool {
    compound::holds_encrypted_package(bytes)
}

/// The ZIP bytes of the package `bytes` holds: `bytes` itself; for a package encrypted with a
/// password, the package decrypted with `unlocking`; for a binary presentation (`.ppt`), the
/// package PowerPoint would save it as. Without a password an encrypted package is refused as
/// [`PptxError::Encrypted`], with a wrong one as [`PptxError::Encryption`], and one whose
/// integrity check fails as [`CryptoError::Integrity`] unless `unlocking` opens it unverified.
pub fn unlock<'a>(bytes: &'a [u8], unlocking: &Unlocking) -> Result<Unlocked<'a>, PptxError> {
    unlock_within(bytes, unlocking, &ReadLimits::default())
}

/// [`unlock`], a binary presentation's pictures bounded by `limits` as the parts of a package
/// read within them are.
pub(crate) fn unlock_within<'a>(
    bytes: &'a [u8],
    unlocking: &Unlocking,
    limits: &ReadLimits,
) -> Result<Unlocked<'a>, PptxError> {
    let password = unlocking.password.as_deref();
    if !compound::holds_encrypted_package(bytes) {
        let (zip, unread) = if binary::is_binary_presentation(bytes) {
            let converted = binary::convert(bytes, password, limits)?;
            (Cow::Owned(zip_parts(&converted.parts)?), converted.unread)
        } else {
            (Cow::Borrowed(bytes), Vec::new())
        };
        return Ok(Unlocked {
            zip,
            integrity: None,
            unread,
        });
    }
    let password = password.ok_or(PptxError::Encrypted)?;
    let decrypted = crypto::decrypt(bytes, password, unlocking.open_unverified)
        .map_err(PptxError::Encryption)?;
    Ok(Unlocked {
        zip: Cow::Owned(decrypted.zip),
        integrity: Some(decrypted.integrity),
        unread: Vec::new(),
    })
}

/// The package `zip` encrypted with `password` into a compound file, as PowerPoint encrypts a
/// package it saves with a password (agile encryption, AES-256, SHA-512). `random` fills the
/// salts and keys.
pub fn encrypt(
    zip: &[u8],
    password: &str,
    random: &mut dyn FnMut(&mut [u8]),
) -> Result<Vec<u8>, PptxError> {
    crypto::encrypt(zip, password, random).map_err(PptxError::Encryption)
}

/// `limits` for a file of `file` bytes whose parts, the binary ones too, stand in memory together.
fn in_memory(limits: &ReadLimits, file: usize) -> ReadLimits {
    ReadLimits {
        total_bytes: binary::most_loaded(limits, file),
        ..*limits
    }
}

/// A package's parts by name, in ZIP order.
type RawParts = Vec<(String, Vec<u8>)>;

/// The parts of the ZIP `zip` read within `limits`, a damaged package repaired when `repair`
/// says so (or refused as [`PptxError::NeedsRepair`]), with a finding for each repair.
fn unzip_repairing(
    zip: &[u8],
    limits: &ReadLimits,
    repair: bool,
    (language, today): (RepairLanguage, Option<RepairDate>),
) -> Result<(RawParts, Vec<Finding>), PptxError> {
    let mut raw = match unzip(zip, limits) {
        Ok(raw) => raw,
        // Only a ZIP whose directory cannot be read needs repair; an entry that does not
        // inflate as its header states is refused.
        Err(UnzipError::Zip(why))
            if recover::starts_as_zip(zip) && limits::open_archive(zip, limits).is_err() =>
        {
            if !repair {
                return Err(PptxError::NeedsRepair(vec![format!("its ZIP: {why}")]));
            }
            let mut found = recover::recover_zip(zip, &in_memory(limits, zip.len()))?;
            let mut repaired = vec![repaired_finding(
                "the ZIP's entries found again from their local headers",
            )];
            repaired.extend(
                repair::repair(&mut found, limits, language, today)
                    .map_err(PptxError::Limit)?
                    .iter()
                    .map(|r| repaired_finding(r)),
            );
            return Ok((found, repaired));
        }
        Err(e) => return Err(e.into()),
    };
    let damage = repair::damage(&raw);
    if damage.is_empty() {
        return Ok((raw, Vec::new()));
    }
    if !repair {
        return Err(PptxError::NeedsRepair(damage));
    }
    let repaired = repair::repair(&mut raw, limits, language, today)
        .map_err(PptxError::Limit)?
        .iter()
        .map(|r| repaired_finding(r))
        .collect();
    Ok((raw, repaired))
}

/// A package repaired.
#[derive(Debug)]
pub struct Repaired<'a> {
    /// The package's ZIP bytes: `zip` itself when nothing was damaged, else the ZIP of the
    /// repaired parts, in the order the package listed them (the ones a repair made again last).
    pub zip: Cow<'a, [u8]>,
    /// A finding for each repair, none when the package was whole.
    pub findings: Vec<Finding>,
}

/// The package `zip` as PowerPoint 16.114 repairs it, as ZIP bytes that read without repair:
/// a ZIP whose directory is lost has its entries found again, and a slide without its content
/// type or a layout the master names but the package lacks is made good, the same repair
/// [`Unlocking::repair`] reads a damaged package with. Read within `limits`, as every reader
/// reads. A package that is whole comes back as it is; one that is no ZIP, or damaged past
/// repair, is refused as reading refuses it.
///
/// # Errors
///
/// [`PptxError::Limit`] for a package past `limits`; [`PptxError::Zip`] for one that is no ZIP.
pub fn repair_zip<'a>(
    zip: &'a [u8],
    limits: &ReadLimits,
    language: RepairLanguage,
    today: Option<RepairDate>,
) -> Result<Repaired<'a>, PptxError> {
    let limits = in_memory(limits, zip.len());
    let (raw, findings) = unzip_repairing(zip, &limits, true, (language, today))?;
    if findings.is_empty() {
        return Ok(Repaired {
            zip: Cow::Borrowed(zip),
            findings,
        });
    }
    // A part a repair made again beside one the package kept is one part in the package read: the
    // one made last, standing where the package listed it first.
    let mut places: HashMap<String, usize> = HashMap::new();
    let mut parts: RawParts = Vec::with_capacity(raw.len());
    for (name, data) in raw {
        match places.get(&name) {
            Some(place) => parts[*place].1 = data,
            None => {
                places.insert(name.clone(), parts.len());
                parts.push((name, data));
            }
        }
    }
    Ok(Repaired {
        zip: Cow::Owned(zip_parts(&parts)?),
        findings,
    })
}

pub(crate) fn repaired_finding(what: &str) -> Finding {
    Finding {
        part: "the package".into(),
        message: format!("repaired as PowerPoint repairs it: {what}"),
    }
}

/// Writes a package; a Strict package's XML parts are written in their Strict form.
pub fn write(package: &Package) -> Result<Vec<u8>, PptxError> {
    Ok(package::write(package)?)
}

impl From<WriteError> for PptxError {
    fn from(e: WriteError) -> Self {
        match e {
            WriteError::Zip(m) => PptxError::Zip(m),
            WriteError::Io(e) => PptxError::Io(e),
        }
    }
}
