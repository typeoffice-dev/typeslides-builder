//! What the `typeslides` tests share: the repository's folders are copied before a command runs on
//! them, so no test writes into the repository and no test's files change under another's.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

/// The repository's quarterly deck. A test reads it or copies it ([`quarterly_copy`]); `typeslides`
/// never runs on it in place, since a command keeps its measurements in the deck folder.
pub fn quarterly() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly")
}

/// A copy of the quarterly deck under the target directory, named for one test.
pub fn quarterly_copy(name: &str) -> PathBuf {
    copy_folder(&quarterly(), name)
}

/// A copy of the folder `from` (a deck, a kit, a package) under the target directory, named
/// for one test, without `node_modules`.
pub fn copy_folder(from: &Path, name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    // A run's leftovers from an earlier test run, named for this test.
    let _ = std::fs::remove_dir_all(&dir);
    let mut folders = vec![PathBuf::new()];
    while let Some(relative) = folders.pop() {
        std::fs::create_dir_all(dir.join(&relative)).expect("a folder");
        for entry in std::fs::read_dir(from.join(&relative)).expect("the folder reads") {
            let entry = entry.expect("an entry");
            if entry.file_name() == "node_modules" {
                continue;
            }
            let path = relative.join(entry.file_name());
            if entry.file_type().expect("a type").is_dir() {
                folders.push(path);
            } else {
                std::fs::copy(entry.path(), dir.join(&path)).expect("a copy");
            }
        }
    }
    dir
}
