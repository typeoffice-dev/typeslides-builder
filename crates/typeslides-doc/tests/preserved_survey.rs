//! Every deck under `testing/fixtures`, `testing/corpus/decks` and `testing/feature-deck` imported
//! as TSX, with
//! the fragments the import keeps as `Preserved` counted by the element each one is and
//! the complex type it sits in (`preserved/manifest.json`). The counts are pinned: an
//! element the model types that comes back as a fragment, or a new kind of fragment, fails
//! the survey until it is typed or added to [`KEPT`] with the reason it stays preserved.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use typeslides_doc::import_pptx;

const DIRS: [&str; 3] = [
    "testing/fixtures",
    "testing/corpus/decks",
    "testing/feature-deck",
];

/// The fragments that stay preserved, `(element, parent type, count)`. None is an element
/// a schema declares where it sits, so none is a binding the model lacks:
/// - `a:xfrm` inside `a:blip`: the transform effect is not among a blip's effects in the
///   schema, and no document or PowerPoint save places it there; the feature deck's
///   `pictures/blip-transform` writes one into four of its pictures.
/// - the monikers of a modern comment's `ac:deMkLst` (`pc:docMk`, `pc:sldMk`, `ac:picMk`,
///   `ac:spMk`): `oac:CT_DrawingElementMonikerList` holds any element (MS-ODRAWXML, a sequence
///   of `xsd:any`), so the model has no field for them; zenodo/13347639 comments on a picture
///   and powerpoint/comments-modern on a shape.
/// - `ma14:wrappingTextBoxFlag` in a shape properties extension: the namespace
///   (`http://schemas.microsoft.com/office/mac/drawingml/2011/main`, PowerPoint for Mac 2011) has
///   no published schema: neither [MS-ODRAWXML] rev 35.0 nor [MS-PPTX] rev 25.0 defines it and the
///   Open XML SDK describes no such namespace; shapecrawler/014 writes it on nine shapes.
const KEPT: [(&str, &str, usize); 6] = [
    ("a:xfrm", "a:CT_Blip", 4),
    (
        "ma14:wrappingTextBoxFlag",
        "a:CT_ShapePropertiesExtension",
        9,
    ),
    ("ac:picMk", "oac:CT_DrawingElementMonikerList", 1),
    ("ac:spMk", "oac:CT_DrawingElementMonikerList", 1),
    ("pc:docMk", "oac:CT_DrawingElementMonikerList", 2),
    ("pc:sldMk", "oac:CT_DrawingElementMonikerList", 2),
];

/// The decks under `dir`, at any depth, relative to the repository root, in path order.
fn decks(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            decks(&path, out);
        } else if path.extension().is_some_and(|x| x == "pptx") {
            out.push(path);
        }
    }
}

/// The qualified name of the first element in `xml`.
fn root_name(xml: &str) -> String {
    let start = xml
        .match_indices('<')
        .map(|(i, _)| &xml[i + 1..])
        .find(|rest| !rest.starts_with('?') && !rest.starts_with('!'))
        .unwrap_or_default();
    start
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != '>' && *c != '/')
        .collect()
}

/// The preserved fragments of every deck, counted by `(element, parent type)`, with the
/// first deck each pair was seen in.
fn survey() -> BTreeMap<(String, String), (usize, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut paths = Vec::new();
    for dir in DIRS {
        decks(&root.join(dir), &mut paths);
    }
    paths.sort();
    assert!(!paths.is_empty(), "no deck under {DIRS:?}");
    let mut counts: BTreeMap<(String, String), (usize, String)> = BTreeMap::new();
    for path in paths {
        let label = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .to_string_lossy()
            .into_owned();
        let bytes = fs::read(&path).unwrap();
        let imported = import_pptx(&bytes).unwrap_or_else(|e| panic!("{label}: {e}"));
        let Some(manifest) = imported.files.get("preserved/manifest.json") else {
            continue;
        };
        let manifest: serde_json::Value = serde_json::from_slice(manifest).unwrap();
        for entry in manifest["files"].as_array().unwrap() {
            let file = entry["path"].as_str().unwrap();
            let parent = entry["parent"].as_str().unwrap().to_owned();
            let xml = String::from_utf8_lossy(&imported.files[file]).into_owned();
            let slot = counts
                .entry((root_name(&xml), parent))
                .or_insert_with(|| (0, label.clone()));
            slot.0 += 1;
        }
    }
    counts
}

#[test]
fn preserved_fragments_are_only_the_kept_ones() {
    let counts = survey();
    let mut rows: Vec<_> = counts.iter().collect();
    rows.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(b.0)));
    let table: Vec<String> = rows
        .iter()
        .map(|((element, parent), (n, deck))| format!("{n:6} | {element} | {parent} | {deck}"))
        .collect();
    let found: Vec<(&str, &str, usize)> = counts
        .iter()
        .map(|((element, parent), (n, _))| (element.as_str(), parent.as_str(), *n))
        .collect();
    let mut kept = KEPT.to_vec();
    kept.sort();
    assert_eq!(found, kept, "preserved fragments:\n{}", table.join("\n"));
}
