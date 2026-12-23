//! The records of a deck's components on the incremental path (`docs/design/component-model.md`,
//! 「실시간 편집 경로」): one build reads the records its edit changed, an edit of a slide reads
//! none, and the memoized build equals the full build. This file holds one test, so the count
//! of the process-wide record cache is its own.

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;

use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::Files;
use typeslides_doc::{ENTRY, Memo, build, read_folder};
use typeslides_registry::contract::RecordCache;

const CONTRACT: &str = r#"{
  "id": "Card",
  "version": 1,
  "level": "block",
  "label": "Card",
  "summary": "A titled card.",
  "gallery": "shape",
  "keywords": ["card"],
  "roles": [
    { "name": "title", "kind": "text", "required": true, "type": "string", "description": "The card's title." }
  ],
  "defaultDesign": "basic"
}
"#;

const BASIC: &str = r#"{
  "component": "Card",
  "id": "basic",
  "version": 1,
  "form": { "tree": "basic.tsx" },
  "requiresContract": 1
}
"#;

const BASIC_TSX: &str = r#"import { P, R, Shape } from "@typeslides/components";

export default function Basic({ title, frame, name }) {
  return (
    <Shape geometry="rect" frame={frame} name={name}>
      <P><R>{title}</R></P>
    </Shape>
  );
}
"#;

const PLAIN: &str = r#"{
  "component": "Card",
  "id": "plain",
  "version": 1,
  "form": { "values": { "base": "basic", "values": {} } },
  "requiresContract": 1
}
"#;

const SLIDE: &str = r#"import { Slide, Title } from "@typeslides/components";
import { Card } from "../components";

export default function Extra() {
  return (
    <Slide layout="title-content" key="extra">
      <Title>Extra</Title>
      <Card key="c" frame={{ x: "2cm", y: "5cm", width: "8cm", height: "3cm" }} title="Revenue" />
    </Slide>
  );
}
"#;

fn put(files: &mut Files, path: &str, text: &str) {
    files.insert(path.into(), text.as_bytes().to_vec());
}

fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

fn deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    put(
        &mut files,
        "components/index.ts",
        "export const Card = \"Card\";\n",
    );
    put(&mut files, "components/Card/component.json", CONTRACT);
    put(&mut files, "components/Card/designs/basic.json", BASIC);
    put(&mut files, "components/Card/designs/basic.tsx", BASIC_TSX);
    put(&mut files, "components/Card/designs/plain.json", PLAIN);
    put(&mut files, "slides/extra.tsx", SLIDE);
    edit(
        &mut files,
        "deck.tsx",
        "import Summary from \"./slides/summary\";",
        "import Summary from \"./slides/summary\";\nimport Extra from \"./slides/extra\";",
    );
    edit(
        &mut files,
        "deck.tsx",
        "<Summary />",
        "<Extra />\n        <Summary />",
    );
    files
}

fn changed(path: &str) -> Changed {
    Changed::Files(BTreeSet::from([path.to_string()]))
}

/// A memoized build of `files` beside the full build: the record files the memoized build
/// read and parsed, and a check that the two builds are one.
fn step(memo: &mut Memo, files: &Files, changed: &Changed) -> usize {
    let fonts = common::app_fonts();
    let before = RecordCache::shared().parsed();
    let kept = memo.build(files, ENTRY, Some(&fonts), changed);
    let read = RecordCache::shared().parsed() - before;
    let full = build(files, ENTRY, Some(&fonts));
    match (&kept, &full) {
        (Ok(a), Ok(b)) => assert_eq!(a, b, "the memoized build differs from the full build"),
        (Err(DocError::Model(a)), Err(DocError::Model(b))) => assert_eq!(a, b),
        _ => panic!("the memoized and the full build disagree on whether the deck builds"),
    }
    read
}

#[test]
fn an_edit_reads_the_records_it_changed_and_a_slide_edit_reads_none() {
    let mut memo = Memo::default();
    let mut files = deck();
    // The contract and two design records.
    assert_eq!(step(&mut memo, &files, &Changed::All), 3);

    // A slide: no record is read.
    edit(
        &mut files,
        "slides/extra.tsx",
        "title=\"Revenue\"",
        "title=\"Sales\"",
    );
    assert_eq!(step(&mut memo, &files, &changed("slides/extra.tsx")), 0);

    // A design's module is no record.
    edit(
        &mut files,
        "components/Card/designs/basic.tsx",
        "\"rect\"",
        "\"ellipse\"",
    );
    let module = "components/Card/designs/basic.tsx";
    assert_eq!(step(&mut memo, &files, &changed(module)), 0);

    // One record: that record alone.
    edit(
        &mut files,
        "components/Card/designs/plain.json",
        "\"id\": \"plain\",",
        "\"id\": \"plain\",\n  \"label\": \"Plain\",",
    );
    let record = "components/Card/designs/plain.json";
    assert_eq!(step(&mut memo, &files, &changed(record)), 1);

    // The contract, which every design is checked against: its record alone is read.
    edit(
        &mut files,
        "components/Card/component.json",
        "A titled card.",
        "A card.",
    );
    let contract = "components/Card/component.json";
    assert_eq!(step(&mut memo, &files, &changed(contract)), 1);
}
