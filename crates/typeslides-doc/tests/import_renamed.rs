//! A deck that imports TypeSlides's package names builds as the same deck importing
//! TypeSlides' names, with one `import-renamed` warning whose fix renames every such import.

use std::path::Path;

use typecore_doc::Built;
use typecore_doc::Files;
use typeslides_doc::{Code, DeckModel, ENTRY, build, read_folder};

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .unwrap()
}

#[test]
fn the_earlier_names_build_the_same_deck_with_one_warning() {
    let now = quarterly();
    let mut earlier = now.clone();
    let mut renamed = 0;
    for (path, bytes) in earlier.iter_mut() {
        if !path.ends_with(".tsx") {
            continue;
        }
        let text = String::from_utf8(bytes.clone()).unwrap();
        if text.contains("\"@typeslides/") {
            renamed += 1;
            *bytes = text
                .replace("\"@typeslides/", "\"@slideglance/")
                .into_bytes();
        }
    }
    assert!(
        renamed > 1,
        "the deck imports the packages in several modules"
    );
    let built_now = build(&now, ENTRY, None).unwrap();
    let built_earlier = build(&earlier, ENTRY, None).unwrap();
    assert_eq!(
        DeckModel::of(&built_now).deck,
        DeckModel::of(&built_earlier).deck
    );
    let warnings = |built: &Built| {
        built
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::ImportRenamed)
            .cloned()
            .collect::<Vec<_>>()
    };
    assert!(warnings(&built_now).is_empty());
    let found = warnings(&built_earlier);
    assert_eq!(found.len(), 1, "{found:?}");
    let files: std::collections::BTreeSet<_> = found[0].fixes[0]
        .edits
        .iter()
        .map(|e| e.file.as_str())
        .collect();
    assert!(
        files.len() > 1,
        "the one warning's fix renames every module's imports: {files:?}"
    );
}
