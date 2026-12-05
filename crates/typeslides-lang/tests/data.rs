//! The data queries over the quarterly deck reading a CSV (`docs/design/deck-inputs.md`,
//! 「질의」): the files and reads with the elements that show them, the data read an
//! element's value came from, a row's read named by its row, and a sheet's cells.

use std::path::Path;
use typeslides_lang::SLIDES_LANG;

use typecore_doc::Files;
use typecore_lang::QueryError;
use typecore_lang::{data_read, data_sources, data_value};
use typecore_registry::{Child, Node};
use typeslides_doc::{ENTRY, evaluate, read_folder};

const SUMMARY: &str = "slides/summary.tsx";

fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

/// The quarterly deck whose summary slide shows a cell in its list and a tile per row.
fn deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    files.insert(
        "data/summary.csv".into(),
        "구분,값\n매출,12\n고객,40\n".as_bytes().to_vec(),
    );
    edit(
        &mut files,
        SUMMARY,
        "import { BulletList, DataTable,",
        "import { Box, KpiTile, data } from \"@typeslides/components\";\nimport { BulletList, DataTable,",
    );
    edit(
        &mut files,
        SUMMARY,
        "export default function Summary() {",
        "const figures = data(\"data/summary.csv\");\n\nexport default function Summary() {",
    );
    edit(
        &mut files,
        SUMMARY,
        "items={[\"매출 12% 증가\",",
        "items={[figures.cell(\"B2\", { format: \"0\" }),",
    );
    edit(
        &mut files,
        SUMMARY,
        "      <DateTime key=\"date\" />",
        "      <Box key=\"figures\" position=\"absolute\" inset=\"13cm auto auto 1.27cm\" width=\"20cm\" flexDirection=\"row\" gap=\"1cm\">\n        {figures.rows(\"A1:B3\", { key: \"구분\" }).map((r) => (\n          <KpiTile key={r.key} flexGrow={1} flexBasis=\"0cm\" label={r.text(\"구분\")} value={r.text(\"값\")} />\n        ))}\n      </Box>\n      <DateTime key=\"date\" />",
    );
    files
}

fn find<'n>(node: &'n Node, key: &str) -> Option<&'n Node> {
    if node.key.as_deref() == Some(key) {
        return Some(node);
    }
    node.children.iter().find_map(|c| match c {
        Child::Node(n) => find(n, key),
        _ => None,
    })
}

#[test]
fn data_sources_names_each_read_and_the_elements_that_show_it() {
    let files = deck();
    let tree = evaluate(&files, ENTRY).unwrap().root;
    let sources = data_sources(&SLIDES_LANG, &files, Some(&tree));
    assert_eq!(sources.files.len(), 1);
    let source = &sources.files[0];
    assert_eq!(source.file.path, "data/summary.csv");
    let cell = source
        .uses
        .iter()
        .find(|u| u.read.method == "cell")
        .unwrap();
    let points = find(&tree, "points").unwrap();
    assert_eq!(cell.elements, [points.path.to_string()]);
    let values: Vec<_> = source
        .uses
        .iter()
        .filter(|u| u.read.method == "text" && u.read.column.as_deref() == Some("값"))
        .collect();
    assert_eq!(values.len(), 2);
    let tile = find(&tree, "고객").unwrap();
    assert_eq!(
        values[1].elements,
        [tile.path.to_string()],
        "a row's read is on its row's tile"
    );
}

#[test]
fn data_value_answers_the_read_a_value_came_from() {
    let files = deck();
    let tree = evaluate(&files, ENTRY).unwrap().root;
    let tile = find(&tree, "고객").unwrap();
    let answer = data_value(
        &SLIDES_LANG,
        &files,
        &tree,
        &tile.path.to_string(),
        &["value".to_string()],
    )
    .unwrap();
    assert_eq!(answer.value, serde_json::json!("40"));
    let read = answer.data.expect("the value came from a row's read");
    assert_eq!(read.at.as_deref(), Some("summary!B3"));
    assert_eq!(read.row, Some(1));
    let points = find(&tree, "points").unwrap();
    let list = data_value(
        &SLIDES_LANG,
        &files,
        &tree,
        &points.path.to_string(),
        &["items".to_string(), "0".to_string()],
    )
    .unwrap();
    assert_eq!(list.data.and_then(|d| d.at), Some("summary!B2".to_string()));
    let literal = data_value(
        &SLIDES_LANG,
        &files,
        &tree,
        &points.path.to_string(),
        &["items".to_string(), "2".to_string()],
    )
    .unwrap();
    assert!(literal.data.is_none(), "a literal came from no read");
}

#[test]
fn data_read_answers_a_sheets_cells_or_the_nearest_names() {
    let files = deck();
    let grid = data_read(&files, "data/summary.csv", None, Some("A2:B3"), None).unwrap();
    assert_eq!(
        grid.rows,
        vec![
            vec![serde_json::json!("매출"), serde_json::json!(12.0)],
            vec![serde_json::json!("고객"), serde_json::json!(40.0)],
        ]
    );
    match data_read(&files, "data/summary.csv", Some("sumary"), None, None) {
        Err(QueryError::Data { nearest, .. }) => assert_eq!(nearest, ["summary"]),
        other => panic!("{other:?}"),
    }
}
