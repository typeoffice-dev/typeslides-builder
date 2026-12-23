//! The structure indexes a build holds of its modules: made on first ask, kept by the builds
//! after it while no edit writes the module, made again from the new text once one does,
//! also when the edit leaves the evaluated tree as it was and the build returns the kept one.
//! Read by position, a held index answers what a parse answers, over every module of the
//! feature deck and of the quarterly deck.

use crate::common;

use std::path::Path;
use std::sync::Arc;

use typecore_author::edit::{move_written, written_children};
use typecore_author::{IndexedModule, offset};
use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typeslides_author::presentation;
use typeslides_doc::{ENTRY, Memo, build, read_folder};

fn folder(path: &str) -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).expect("the deck reads")
}

/// `files` with `from` replaced by `to` in `path`, once.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

fn memo_build(memo: &mut Memo, files: &Files, fonts: &Arc<AppFonts>, changed: &[&str]) -> Built {
    let changed = Changed::Files(changed.iter().map(|p| (*p).to_string()).collect());
    let kept = memo
        .build(files, ENTRY, Some(fonts), &changed)
        .expect("the deck builds");
    let full = build(files, ENTRY, Some(fonts)).expect("the deck builds");
    assert!(
        kept == full,
        "the memoized build differs from the full build"
    );
    kept
}

#[test]
fn a_module_index_lasts_until_an_edit_writes_the_module() {
    let fonts = common::app_fonts();
    let mut files = folder("../../testing/decks/quarterly");
    let mut memo = Memo::default();
    let built = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the deck builds");
    assert_eq!(
        built.modules.held(),
        0,
        "nothing is indexed before it is asked"
    );
    let list = built.modules.module(&files, ENTRY).unwrap();
    assert_eq!(built.modules.indexed(), 1);
    assert!(Arc::ptr_eq(
        &list,
        &built.modules.module(&files, ENTRY).unwrap()
    ));
    assert_eq!(built.modules.indexed(), 1, "asked again, it is held");
    assert_eq!(list.text.as_bytes(), files[ENTRY].as_slice());

    // A slide's text edited: the list module's index is the same one.
    edit(&mut files, "slides/results.tsx", "증가</P>", "늘었다</P>");
    let built = memo_build(&mut memo, &files, &fonts, &["slides/results.tsx"]);
    assert!(Arc::ptr_eq(
        &list,
        &built.modules.module(&files, ENTRY).unwrap()
    ));
    assert_eq!(built.modules.indexed(), 1);
    let slide = built.modules.module(&files, "slides/results.tsx").unwrap();
    assert!(slide.text.contains("늘었다"));
    assert_eq!(built.modules.indexed(), 2);

    // The slide list reordered: the list module is indexed again from its new text, and the
    // slide's index stays.
    edit(
        &mut files,
        ENTRY,
        "      <Results />\n      <Charts />\n",
        "      <Charts />\n      <Results />\n",
    );
    let built = memo_build(&mut memo, &files, &fonts, &[ENTRY]);
    let moved = built.modules.module(&files, ENTRY).unwrap();
    assert!(!Arc::ptr_eq(&list, &moved));
    assert_eq!(moved.text.as_bytes(), files[ENTRY].as_slice());
    assert!(Arc::ptr_eq(
        &slide,
        &built.modules.module(&files, "slides/results.tsx").unwrap()
    ));
    assert_eq!(built.modules.indexed(), 3);

    // A comment written into the list module moves its bytes and leaves the tree as it was,
    // so the build returns the kept build: that build reads the new text too.
    edit(
        &mut files,
        ENTRY,
        "export default (",
        "export default ( /* note */",
    );
    let builds = memo.work().builds;
    let built = memo_build(&mut memo, &files, &fonts, &[ENTRY]);
    assert_eq!(memo.work().builds, builds, "the kept build is returned");
    let commented = built.modules.module(&files, ENTRY).unwrap();
    assert!(!Arc::ptr_eq(&moved, &commented));
    assert_eq!(commented.text.as_bytes(), files[ENTRY].as_slice());
    for (held, now) in moved.index.elements.iter().zip(&commented.index.elements) {
        assert_eq!(
            held.ranges.range.start + " /* note */".len(),
            now.ranges.range.start
        );
    }

    // A build of every file keeps no index, and an index made before it is not handed out.
    let built = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the deck builds");
    assert_eq!(built.modules.held(), 0);
    assert_eq!(built.modules.indexed(), 4);
}

#[test]
fn a_held_index_finds_what_a_parse_finds_in_every_module_of_the_decks() {
    let mut elements = 0;
    for deck in [
        "../../testing/feature-deck/deck",
        "../../testing/decks/quarterly",
    ] {
        let files = folder(deck);
        for (path, bytes) in files.iter().filter(|(p, _)| p.ends_with(".tsx")) {
            let text = String::from_utf8(bytes.clone()).unwrap();
            let Ok(module) = IndexedModule::new(path, Arc::from(text.as_str()), presentation())
            else {
                continue;
            };
            for (i, element) in module.index.elements.iter().enumerate() {
                let start = element.ranges.range.start;
                assert_eq!(
                    module.element_starting(start),
                    Some(i),
                    "{deck}/{path}: {start}"
                );
                assert_eq!(
                    module.written_children(i),
                    written_children(path, &text, start).unwrap().as_slice(),
                    "{deck}/{path}: children of the element at {start}"
                );
            }
            for (number, line) in text.split('\n').enumerate() {
                let number = u32::try_from(number + 1).unwrap();
                for column in [1, 2, u32::try_from(line.len()).unwrap() + 1] {
                    assert_eq!(
                        module.offset(number, column),
                        offset(&text, number, column),
                        "{deck}/{path}: {number}:{column}"
                    );
                }
            }
            elements += module.index.elements.len();
        }
    }
    assert!(elements > 1000, "{elements}");
}

#[test]
fn an_index_brought_through_the_patches_of_a_move_is_held_in_place_of_a_parse() {
    let fonts = common::app_fonts();
    let mut files = folder("../../testing/decks/quarterly");
    let mut memo = Memo::default();
    let built = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the deck builds");
    let list = built.modules.module(&files, ENTRY).unwrap();
    let text = String::from_utf8(files[ENTRY].clone()).unwrap();
    let results = list
        .element_starting(text.find("<Results />").unwrap())
        .unwrap();
    let section = list.written_parent(results).unwrap();
    // Results moved after Charts.
    let patches = move_written(&list, results, &list, section, Some(1)).unwrap();
    let patched = Arc::new(list.patched(&patches).expect("a move of a written child"));
    let mut sorted = patches.clone();
    sorted.sort_by_key(|p| p.range.start);
    let mut moved = text.clone();
    for p in sorted.iter().rev() {
        moved.replace_range(p.range.clone(), &p.text);
    }
    assert!(moved.contains("      <Charts />\n      <Results />\n"));
    files.insert(ENTRY.into(), moved.into_bytes());
    let built = memo_build(&mut memo, &files, &fonts, &[ENTRY]);
    assert_eq!(
        built.modules.held_module(ENTRY),
        None,
        "the build forgets it"
    );
    // The index of the old text is refused; the patched one is held and read unparsed.
    assert!(!built.modules.hold(&files, Arc::clone(&list)));
    let indexed = built.modules.indexed();
    assert!(built.modules.hold(&files, Arc::clone(&patched)));
    let read = built.modules.module(&files, ENTRY).unwrap();
    assert!(Arc::ptr_eq(&read, &patched));
    assert_eq!(built.modules.indexed(), indexed);
    assert!(*read == IndexedModule::new(ENTRY, read.text.clone(), presentation()).unwrap());
}
