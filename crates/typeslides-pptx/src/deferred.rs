//! Reading a package with its binary parts left in it ([`DeferredParts`]): every XML part read
//! into the model as [`read_with`](crate::read_with) reads it.
//!
//! Bound: the XML parts and the model read from them, and per binary part its name, identity
//! and length. Every part counts against the package's [`ReadLimits`] when it is opened, as
//! [`read_with`](crate::read_with) counts it.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::{Package, PptxError, in_memory, repair, repaired_finding, unlock_within};
use typecore_package as package;
use typecore_package::deferred::{DeferredPart, DeferredParts, PackageOrigin};
use typecore_package::limits::UnzipError;
use typecore_package::limits::{self, Entry, ReadLimits};
use typecore_package::{Unlocking, recover, zip_parts};

/// A package read with its binary parts left where it lives: the package of its XML parts,
/// and the binary parts read on demand.
#[derive(Debug, Clone)]
pub struct Deferred {
    /// The XML parts, as [`read_with`](crate::read_with) reads them; no binary part.
    pub package: Package,
    pub parts: Arc<DeferredParts>,
}

/// Reads the package at `origin` within `limits`, its XML parts as
/// [`read_with`](crate::read_with) reads them and its binary parts inflated only to hash
/// them. A package past one of the limits is refused as [`PptxError::Limit`]; one encrypted
/// with a password as [`PptxError::Encrypted`].
pub fn read_deferred(origin: PackageOrigin, limits: &ReadLimits) -> Result<Deferred, PptxError> {
    read_deferred_unlocked(origin, limits, &Unlocking::default())
}

/// As [`read_deferred`], decrypting a package encrypted with a password with `unlocking` first;
/// the decrypted package is held in memory.
pub fn read_deferred_unlocked(
    origin: PackageOrigin,
    limits: &ReadLimits,
    unlocking: &Unlocking,
) -> Result<Deferred, PptxError> {
    let mut told = Vec::new();
    let origin = match origin.compound_bytes(limits)? {
        Some(bytes) => {
            let unlocked = unlock_within(bytes.as_ref(), unlocking, limits)?;
            told.extend(unlocked.findings());
            match unlocked.zip {
                Cow::Owned(zip) => PackageOrigin::Memory(zip.into()),
                Cow::Borrowed(_) => PackageOrigin::Memory(bytes),
            }
        }
        None => origin,
    };
    let mut repaired = Vec::new();
    let (origin, entries) = match limits::unzip_xml(origin.reader()?, limits) {
        Ok(entries) => (origin, entries),
        Err(UnzipError::Zip(why)) => {
            // A ZIP whose directory is lost is found again from its local headers, in memory;
            // an entry that does not inflate as its header states is refused.
            let bytes = origin.whole(limits)?;
            if !recover::starts_as_zip(&bytes) || limits::open_archive(&bytes, limits).is_ok() {
                return Err(PptxError::Zip(why));
            }
            if !unlocking.repair {
                return Err(PptxError::NeedsRepair(vec![format!("its ZIP: {why}")]));
            }
            let found = recover::recover_zip(&bytes, &in_memory(limits, bytes.len()))?;
            repaired.push(repaired_finding(
                "the ZIP's entries found again from their local headers",
            ));
            let zip = zip_parts(&found)?;
            drop(found);
            let origin = PackageOrigin::Memory(zip.into());
            let entries = limits::unzip_xml(origin.reader()?, limits)?;
            (origin, entries)
        }
        Err(e) => return Err(e.into()),
    };
    let mut xml = Vec::new();
    let mut parts = BTreeMap::new();
    for (name, entry) in entries {
        match entry {
            Entry::Xml(bytes) => xml.push((name, bytes)),
            Entry::Binary { id, len } => {
                parts.insert(name, DeferredPart { id, len });
            }
        }
    }
    // The parts a repair judges: the XML parts with their bytes and every other part by name.
    let held = xml.len();
    let mut judged: Vec<(String, Vec<u8>)> = xml;
    judged.extend(parts.keys().map(|n| (n.clone(), Vec::new())));
    let damage = repair::damage(&judged);
    if damage.is_empty() {
        judged.truncate(held);
    } else {
        if !unlocking.repair {
            return Err(PptxError::NeedsRepair(damage));
        }
        let before = judged.len();
        let what = repair::repair(&mut judged, limits, unlocking.language, unlocking.today)
            .map_err(PptxError::Limit)?;
        repaired.extend(what.iter().map(|w| repaired_finding(w)));
        // The repair edits XML parts and adds XML parts only, after the others.
        judged = judged
            .into_iter()
            .enumerate()
            .filter(|(i, (n, _))| *i >= before || !parts.contains_key(n))
            .map(|(_, p)| p)
            .collect();
    }
    let mut package = package::parse(judged);
    package.findings.extend(repaired);
    package.findings.extend(told);
    Ok(Deferred {
        package,
        parts: Arc::new(DeferredParts::new(origin, *limits, parts)),
    })
}
