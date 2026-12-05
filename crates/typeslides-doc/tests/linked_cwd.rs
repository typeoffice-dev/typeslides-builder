//! A linked-file reader never falls back to the current directory (this file runs in a
//! process of its own, since it changes the directory).

use std::fs;
use std::sync::Arc;

use typecore_doc::LinkedReader;
use typecore_model::linked::LinkedSource;

/// A deck path with no folder names no place to read links from, and a bare file name is
/// anchored where the process stood when the reader was made.
#[test]
fn a_bare_deck_name_is_anchored_where_the_reader_was_made_and_no_folder_reads_nothing() {
    let dir = std::env::temp_dir().join(format!("typeslides-linked-cwd-{}", std::process::id()));
    let elsewhere = dir.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::write(dir.join("a.png"), b"here").unwrap();
    fs::write(elsewhere.join("a.png"), b"there").unwrap();

    std::env::set_current_dir(&dir).unwrap();
    let beside = LinkedReader::beside(std::path::Path::new("deck.pptx")).expect("a folder");
    let empty = LinkedReader::new(std::path::Path::new(""));
    std::env::set_current_dir(&elsewhere).unwrap();

    let bytes: Arc<[u8]> = beside
        .get("a.png")
        .expect("read from where the reader was made");
    assert_eq!(&*bytes, b"here");
    assert_eq!(
        empty.get("a.png"),
        None,
        "an empty folder read the current directory"
    );
    assert!(LinkedReader::beside(std::path::Path::new("/")).is_none());
}
