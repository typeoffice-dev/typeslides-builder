//! The records of a deck's component folders and of its kit copies' `kit.json`, read once and
//! kept by the identity of the file they were read from (`docs/design/component-model.md`, the live editing path): an edit of
//! one record reads that record alone, and an edit of anything else reads none.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use typecore_model::assets::AssetId;

use crate::deck_components::{CONTRACT_INVALID, DESIGN_INVALID, DeckComponents, Entry};
use crate::kits::KitFile;
use crate::library::files::{ContractFile, DesignFile};
use typecore_registry::{Code, Diagnostic, Source};

/// More records than this are dropped, those no list of files has asked for since the last
/// list first.
const MOST_RECORDS: usize = 4096;

/// A record file as read: its value, or the finding its bytes give.
#[derive(Debug)]
pub(crate) enum Record {
    Contract(Result<ContractFile, Box<Diagnostic>>),
    Design(Result<DesignFile, Box<Diagnostic>>),
    /// A strings file; `None` where its bytes are no UTF-8.
    Strings(Option<String>),
    /// A kit copy's `kit.json`, or why it does not read.
    Kit(Result<KitFile, String>),
}

impl Record {
    /// The record the file at `path` of kind `entry` holds in `bytes`; a module has none.
    pub(crate) fn parse(entry: &Entry<'_>, path: &str, bytes: &[u8]) -> Option<Record> {
        Some(match entry {
            Entry::Contract => Record::Contract(parse(CONTRACT_INVALID, path, bytes)),
            Entry::Design(_) | Entry::Kit(_, _, false) => {
                Record::Design(parse(DESIGN_INVALID, path, bytes))
            }
            Entry::Strings(_) | Entry::KitStrings(_) => {
                Record::Strings(String::from_utf8(bytes.to_vec()).ok())
            }
            Entry::KitRecord => {
                Record::Kit(serde_json::from_slice(bytes).map_err(|e| e.to_string()))
            }
            Entry::Module(_) | Entry::Kit(_, _, true) => return None,
        })
    }
}

/// A record file read as `T`, or `library-invalid` at the position its JSON fails.
fn parse<T: serde::de::DeserializeOwned>(
    check: &'static str,
    file: &str,
    bytes: &[u8],
) -> Result<T, Box<Diagnostic>> {
    serde_json::from_slice(bytes).map_err(|e| {
        let line = u32::try_from(e.line().max(1)).unwrap_or(u32::MAX);
        let column = u32::try_from(e.column().max(1)).unwrap_or(u32::MAX);
        Box::new(
            Diagnostic::new(Code::LibraryInvalid, format!("{file}: {e}"))
                .actual(check)
                .at(Some(Source {
                    file: file.to_string(),
                    line,
                    column,
                    end_line: line,
                    end_column: column,
                })),
        )
    })
}

#[derive(Default)]
struct State {
    /// By path and identity of the file; the generation of the list that last used it.
    records: HashMap<(String, [u8; 32]), (Arc<Record>, u64)>,
    generation: u64,
    /// The last list of files assembled, by the hash of its paths and identities.
    whole: Option<([u8; 32], Arc<DeckComponents>)>,
}

/// What [`DeckComponents::of_files_in`] keeps: each record by the identity of its file, and
/// the components the last list of files made. A record is read and parsed once per identity,
/// so an edit that changes one record reads that one.
#[derive(Default)]
pub struct RecordCache {
    state: Mutex<State>,
    parsed: AtomicUsize,
}

static SHARED: LazyLock<RecordCache> = LazyLock::new(RecordCache::default);

impl RecordCache {
    /// The cache every caller in the process shares.
    pub fn shared() -> &'static RecordCache {
        &SHARED
    }

    /// How many record files this cache has read and parsed since it was made.
    pub fn parsed(&self) -> usize {
        self.parsed.load(Ordering::Relaxed)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts the list of files [`DeckComponents::of_files_in`] is reading: the records it
    /// asks for are the ones kept when the cache is full.
    pub(crate) fn begin(&self) {
        self.state().generation += 1;
    }

    /// The components made from the list of files with `key`, where it was the last.
    pub(crate) fn whole(&self, key: [u8; 32]) -> Option<Arc<DeckComponents>> {
        let (kept, components) = self.state().whole.clone()?;
        (kept == key).then_some(components)
    }

    pub(crate) fn keep_whole(&self, key: [u8; 32], components: &Arc<DeckComponents>) {
        self.state().whole = Some((key, Arc::clone(components)));
    }

    /// The record of the file `path` with identity `id`: the kept one, else `read`'s, which
    /// is kept. `None` where the file cannot be read.
    pub(crate) fn record(
        &self,
        path: &str,
        id: AssetId,
        read: impl FnOnce() -> Option<Record>,
    ) -> Option<Arc<Record>> {
        let key = (path.to_string(), id.0);
        let generation = {
            let mut state = self.state();
            let generation = state.generation;
            if let Some((record, used)) = state.records.get_mut(&key) {
                *used = generation;
                return Some(Arc::clone(record));
            }
            generation
        };
        let record = Arc::new(read()?);
        self.parsed.fetch_add(1, Ordering::Relaxed);
        let mut state = self.state();
        if state.records.len() >= MOST_RECORDS {
            state.records.retain(|_, (_, used)| *used >= generation);
        }
        state.records.insert(key, (Arc::clone(&record), generation));
        Some(record)
    }
}
