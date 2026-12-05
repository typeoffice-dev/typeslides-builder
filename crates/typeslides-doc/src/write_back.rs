//! Writing a deck imported from a PPTX package back into that package, and whether a deck
//! comes back from import unchanged.
//!
//! [`WriteBack`] keeps the original package and the package the imported deck writes before
//! any edit. Writing the edited deck compares the package it writes with that one: the parts
//! the edit changed, added or took out are written into the original package and every other
//! entry is copied as stored ([`typeslides_pptx::merge_edit`]), so a part no edit reached
//! keeps its bytes, its compression and its shape identifiers, and an unedited deck writes
//! the original file.

use crate::DeckError;
use std::sync::Arc;

use typecore_font::AppFonts;
use typecore_model::assets::DocumentFiles;
use typecore_package::{Parts, ReadLimits};
use typeslides_pptx::{Base, Content, Merge, Package, Part};

use crate::{DeckModel, ImportForm, ImportOptions, build, export_pptx, import_pptx_with_options};
use typecore_doc::DocError;

/// A deck imported from a PPTX package, ready to be written back into it.
#[derive(Clone)]
pub struct WriteBack {
    original: Arc<[u8]>,
    base: Base,
    limits: ReadLimits,
}

impl WriteBack {
    /// The write-back of `original`, the package the deck in `files` (from `entry`) was
    /// imported from before any edit, read within `limits`.
    pub fn new(
        original: impl Into<Arc<[u8]>>,
        files: &dyn DocumentFiles,
        entry: &str,
        fonts: Option<&Arc<AppFonts>>,
        limits: ReadLimits,
    ) -> Result<Self, DocError> {
        Ok(WriteBack {
            original: original.into(),
            base: Base::of(&parts(files, entry, fonts)?)
                .map_err(|e| DocError::from(DeckError::Merge(e)))?,
            limits,
        })
    }

    /// The original package with the deck in `files` written into it: the parts that differ
    /// from the deck as imported written, added or taken out, every other entry as stored.
    pub fn write(
        &self,
        files: &dyn DocumentFiles,
        entry: &str,
        fonts: Option<&Arc<AppFonts>>,
    ) -> Result<Merge, DocError> {
        let edited = parts(files, entry, fonts)?;
        typeslides_pptx::merge_parts(&self.original, &self.base, &edited, &self.limits)
            .map_err(|e| DocError::from(DeckError::Merge(e)))
    }
}

/// The parts the deck in `files` writes, unzipped.
fn parts(
    files: &dyn DocumentFiles,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<Parts, DocError> {
    let built = build(files, entry, fonts)?;
    let deck_model = DeckModel::of(&built);
    let package = typeslides_pptx::assemble(&deck_model.deck)
        .map_err(|e| DocError::from(DeckError::Assemble(e)))?;
    Ok(typecore_package::package_parts(&package))
}

/// Whether a deck comes back from import as the package it was read into.
///
/// An unedited deck written back through [`WriteBack`] is the original file whatever this
/// says. `differing` compares the package the imported deck writes with the one the model
/// writer writes from the deck as read, part by part and byte for byte: none differing is the
/// tier A round trip ([`RoundTrip::same`]). `from_original` compares it with the original
/// package as the write-back writes an edited part (relationship identifiers taken from the
/// original): a part listed there comes back with other bytes than the original's when an edit
/// reaches it, the edit aside ([`RoundTrip::carries_original`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoundTrip {
    /// Parts of the package written from the deck as read whose bytes the imported deck
    /// writes differently, or that one package has and the other lacks.
    pub differing: Vec<String>,
    /// Parts of the original package that come back with other bytes when written again
    /// into it, or that one package has and the other lacks.
    pub from_original: Vec<String>,
}

impl RoundTrip {
    /// Whether the imported deck writes the package written from the deck as read, byte for
    /// byte (tier A).
    pub fn same(&self) -> bool {
        self.differing.is_empty()
    }

    /// Whether every part of the original package comes back byte for byte when an edit
    /// writes it again.
    pub fn carries_original(&self) -> bool {
        self.from_original.is_empty()
    }
}

/// The round trip of the package `bytes` through import in `form`: the package written from
/// the deck as read is imported, built and written again, and compared part by part, byte
/// for byte, with that package and with `bytes`.
pub fn round_trip(
    bytes: &[u8],
    form: ImportForm,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<RoundTrip, DocError> {
    let package = typeslides_pptx::read(bytes).map_err(|e| DocError::from(DeckError::Read(e)))?;
    let back = typeslides_pptx::disassemble(&package)
        .map_err(|e| DocError::from(DeckError::Disassemble(e)))?;
    let assembled = typeslides_pptx::assemble(&back.deck)
        .map_err(|e| DocError::from(DeckError::Assemble(e)))?;
    let first =
        typeslides_pptx::write(&assembled).map_err(|e| DocError::from(DeckError::Write(e)))?;
    let options = ImportOptions {
        form,
        fonts: fonts.cloned(),
        ..ImportOptions::default()
    };
    let imported = import_pptx_with_options(&first, &options)?;
    let second = export_pptx(&imported.files, crate::ENTRY, fonts)?;
    Ok(RoundTrip {
        differing: differing_parts(&first, &second)?,
        from_original: typeslides_pptx::rewrite_differences(bytes, &second, &ReadLimits::default())
            .map_err(|e| DocError::from(DeckError::Merge(e)))?,
    })
}

/// The parts two packages hold with different bytes, or that only one holds.
fn differing_parts(a: &[u8], b: &[u8]) -> Result<Vec<String>, DocError> {
    let parts = |bytes: &[u8]| -> Result<Vec<(String, Vec<u8>)>, DocError> {
        let package: Package =
            typeslides_pptx::read(bytes).map_err(|e| DocError::from(DeckError::Read(e)))?;
        Ok(package
            .parts
            .iter()
            .map(|p| (p.name.clone(), part_bytes(p)))
            .collect())
    };
    let (a, b) = (parts(a)?, parts(b)?);
    let mut differing: Vec<String> = a
        .iter()
        .filter(|(n, d)| b.iter().find(|(m, _)| m == n).is_none_or(|(_, e)| e != d))
        .map(|(n, _)| n.clone())
        .collect();
    differing.extend(
        b.iter()
            .filter(|(n, _)| !a.iter().any(|(m, _)| m == n))
            .map(|(n, _)| n.clone()),
    );
    Ok(differing)
}

fn part_bytes(part: &Part) -> Vec<u8> {
    match &part.content {
        Content::Typed { prolog, root } => {
            let mut v = prolog.clone().into_bytes();
            v.extend_from_slice(root.write().as_bytes());
            v
        }
        Content::Xml(b) | Content::Binary(b) => b.clone(),
    }
}
