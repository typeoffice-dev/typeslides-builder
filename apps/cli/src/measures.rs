//! The text measurements a command keeps in the deck folder between runs: read before the
//! deck is analysed and written after it where they changed.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use sha2::{Digest, Sha256};
use typeslides_doc::{InventoryCache, MEASURES, VariantSelection};
use typeslides_doc::{read_deck_path, write_deck_path};

/// The folder of the measurements of the deck's variants, one file per selection.
pub const VARIANT_MEASURES: &str = ".typeslides/measures";

/// A deck folder's kept measurements, held in the cache a command analyses with.
pub struct KeptMeasures {
    root: PathBuf,
    path: String,
    read: Vec<u8>,
    pub texts: InventoryCache,
}

impl KeptMeasures {
    /// The measurements kept for `selection` of the deck in `folder`, taken into a cache;
    /// `None` for a package file, and for a program whose file cannot be read to name it.
    pub fn open(folder: &str, selection: &VariantSelection) -> Option<Self> {
        let root = Path::new(folder);
        if !root.is_dir() {
            return None;
        }
        let identity = format!("{} {selection}", identity()?);
        let path = path_of(selection);
        let read = read_deck_path(root, &path).unwrap_or_default();
        let mut texts = InventoryCache::default();
        texts.read_stored(&identity, read.clone());
        Some(Self {
            root: root.to_path_buf(),
            path,
            read,
            texts,
        })
    }

    /// Writes the measurements the cache holds now where they differ from the ones read; a
    /// file that cannot be written is reported on stderr under `command` and changes nothing
    /// else.
    pub fn keep(&self, command: &str) {
        if let Some(bytes) = self.texts.stored_bytes()
            && bytes != self.read
            && let Err(e) = write_deck_path(&self.root, &self.path, &bytes)
        {
            eprintln!(
                "typeslides {command}: the measurements are not kept in {}: {e}",
                self.path
            );
        }
    }
}

/// [`MEASURES`] for every default, else a file of [`VARIANT_MEASURES`] named by the digest of
/// the selection as written.
fn path_of(selection: &VariantSelection) -> String {
    if selection.is_default() {
        return MEASURES.to_string();
    }
    let digest = Sha256::digest(selection.to_string().as_bytes());
    let mut name = String::new();
    for byte in &digest[..8] {
        let _ = write!(name, "{byte:02x}");
    }
    format!("{VARIANT_MEASURES}/{name}.json")
}

/// What names this program for the measurements it keeps: its version, and the size and
/// modification time of its file, which a new build of the same version changes.
fn identity() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let meta = std::fs::metadata(exe).ok()?;
    let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(format!(
        "typeslides {} {} {}",
        env!("CARGO_PKG_VERSION"),
        meta.len(),
        modified.as_nanos()
    ))
}
