//! Reading and writing a deck fit in the 1 MB stack the wasm build runs on: every
//! committed deck is read and written on a thread with that stack, in the
//! unoptimized test build, whose frames are larger than a release build's.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

const STACK: usize = 1 << 20;

fn decks() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing");
    let mut out = Vec::new();
    let mut dirs = vec![root.join("corpus/decks"), root.join("consistency/decks")];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| {
                matches!(
                    e.to_str(),
                    Some("pptx" | "pptm" | "ppsx" | "ppsm" | "potx" | "potm")
                )
            }) {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

#[test]
fn every_committed_deck_reads_and_writes_on_a_small_stack() {
    let decks = decks();
    assert!(decks.len() > 50, "found only {} decks", decks.len());
    for deck in decks {
        let bytes = fs::read(&deck).unwrap();
        let worker = thread::Builder::new()
            .stack_size(STACK)
            .spawn(move || {
                let package = typeslides_pptx::read(&bytes).map_err(|e| e.to_string())?;
                typeslides_pptx::write(&package).map_err(|e| e.to_string())
            })
            .unwrap();
        let written = worker.join().expect("the worker thread panicked");
        assert!(written.is_ok(), "{}: {:?}", deck.display(), written.err());
    }
}
