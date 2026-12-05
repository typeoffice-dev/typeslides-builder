//! A build over an app font set whose files arrive while it is used ends where a build over
//! the whole set starts: each build measures with the faces arrived so far, asks for the rest,
//! and once every face asked for has arrived the build is the one the eager set makes.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_font::{AppFonts, ArrivingSource, DirectorySource};
use typeslides_doc::{ENTRY, Memo, read_folder};

fn font_dir() -> PathBuf {
    typecore_font::env::FONTS.get().map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
        PathBuf::from,
    )
}

/// Two builds are the same deck, layout and diagnostics. Compared by their debug text, since
/// a SmartArt drawing may hold a `NaN` that makes a build unequal to itself.
fn same(a: &Built, b: &Built) -> bool {
    format!("{a:?}") == format!("{b:?}")
}

#[test]
fn faces_arriving_one_by_one_end_in_the_eager_build() {
    let files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let dir = font_dir();
    let eager = Arc::new(AppFonts::new(DirectorySource::new(&dir)).expect("the lock reads"));
    let expected = Memo::default()
        .build(&files, ENTRY, Some(&eager), &Changed::All)
        .expect("the deck builds over the whole set");

    let source = ArrivingSource::new();
    let first = "LiberationSans-Regular.ttf";
    source.insert(
        first,
        Arc::new(std::fs::read(dir.join(first)).expect("run TypeCORE's scripts/fetch-fonts.py")),
    );
    let lazy = Arc::new(AppFonts::new(source.clone()).expect("the lock reads"));
    let mut memo = Memo::default();
    let mut built = memo
        .build(&files, ENTRY, Some(&lazy), &Changed::All)
        .expect("the deck builds with one face");
    assert!(
        !lazy.pending().is_empty(),
        "the deck asks for faces it was not given"
    );
    assert!(lazy.failures().is_empty(), "{:?}", lazy.failures());
    let mut arrived = BTreeSet::new();
    while let Some(file) = lazy.pending().into_iter().next() {
        assert!(arrived.insert(file.clone()), "{file} was asked for again");
        let bytes = std::fs::read(dir.join(&file)).expect("run TypeCORE's scripts/fetch-fonts.py");
        source.insert(file, Arc::new(bytes));
        // No file of the deck changed: only the faces did.
        built = memo
            .build(&files, ENTRY, Some(&lazy), &Changed::Files(BTreeSet::new()))
            .expect("the deck builds");
    }
    assert!(
        same(&built, &expected),
        "after {} faces arrived the build differs from the eager one",
        arrived.len()
    );
}
