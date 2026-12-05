//! Source edit operations and queries over the quarterly deck with a slide of function
//! component calls, a `map` and a binding: each edit is a minimal patch of the files, and the
//! memoized build of the edited deck equals the full build, provenance included.

use std::collections::BTreeSet;
use std::path::Path;
use typeslides_lang::SLIDES_LANG;

use typecore_author::offset;
use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_lang::ast::{AstEdit, Target, lower};
use typecore_registry::{Child, Node, Prop};
use typeslides_doc::{ENTRY, Memo, SourceEdit, build, evaluate, read_folder};
use typeslides_lang::run;

pub(crate) const PLAN: &str = "slides/plan.tsx";
pub(crate) const KPI: &str = "slides/kpi.tsx";
pub(crate) const BRAND: &str = "slides/brand.ts";

pub(crate) const PLAN_SOURCE: &str = r##"import { Box, Shape, Slide, Title } from "@typeslides/components";
import { Kpi } from "./kpi";
import { brand } from "./brand";

const ITEMS = [
  { label: "Sales", value: "1,280" },
  { label: "Profit", value: "320" },
];

export default function Plan() {
  return (
    <Slide layout="title-content" key="plan">
      <Title>Plan</Title>
      <Shape key="badge" name="Badge" fill={brand} geometry="rect" frame={{ x: "1cm", y: "12cm", width: "2cm", height: "1cm" }} />
      <Shape key="bar" name="Bar" fill={brand} geometry="rect" frame={{ x: "4cm", y: "12cm", width: "2cm", height: "1cm" }} />
      <Kpi label="Single" x="1cm" />
      {ITEMS.map((it, i) => (
        <Kpi key={it.label} label={it.label} value={it.value} x={`${8 + i * 7}cm`} />
      ))}
      <Box key="row" position="absolute" inset="15cm auto auto 1cm" width="20cm" height="1cm" flexDirection="row" gap="1cm">
        <Shape key="left" geometry="rect" flexGrow={1} />
        <Shape key="right" geometry="rect" flexGrow={1} />
      </Box>
    </Slide>
  );
}
"##;

pub(crate) const KPI_SOURCE: &str = r##"import { TextBox } from "@typeslides/components";

export function Kpi({ label, value = "0", x }: { label: string; value?: string; x: string }) {
  return (
    <TextBox key={label} name={label} fill="#F1F5F9" frame={{ x, y: "5cm", width: "6cm", height: "3cm" }}>
      {value}
    </TextBox>
  );
}
"##;

pub(crate) const BRAND_SOURCE: &str = "export const brand = \"#1F4E79\";\n";

pub(crate) fn deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    for (path, text) in [
        (PLAN, PLAN_SOURCE),
        (KPI, KPI_SOURCE),
        (BRAND, BRAND_SOURCE),
    ] {
        files.insert(path.to_string(), text.as_bytes().to_vec());
    }
    files
}

pub(crate) fn tree(files: &Files) -> Node {
    run(files, ENTRY, None).tree.expect("the deck evaluates")
}

pub(crate) fn find<'t>(node: &'t Node, key: &str) -> Option<&'t Node> {
    if node.key.as_deref() == Some(key) {
        return Some(node);
    }
    node.children.iter().find_map(|c| match c {
        Child::Node(n) => find(n, key),
        _ => None,
    })
}

pub(crate) fn node<'t>(tree: &'t Node, key: &str) -> &'t Node {
    find(tree, key).unwrap_or_else(|| panic!("no node keyed {key}"))
}

pub(crate) fn path(tree: &Node, key: &str) -> Target {
    Target::Path {
        element: node(tree, key).path.to_string(),
    }
}

pub(crate) fn text(files: &Files, file: &str) -> String {
    String::from_utf8(files[file].clone()).expect("UTF-8")
}

/// `files` with `edits` applied, and the files they change. An operation names a file the deck
/// lacks only with an edit that creates it, and creates no file the deck has.
pub(crate) fn applied(files: &Files, edits: &[SourceEdit]) -> (Files, BTreeSet<String>) {
    for e in edits {
        assert_eq!(
            e.create,
            !files.contains_key(&e.file),
            "{}: the edit creates the file exactly when the deck lacks it",
            e.file
        );
    }
    let mut out = files.clone();
    let mut changed = BTreeSet::new();
    let by_file: BTreeSet<&str> = edits.iter().map(|e| e.file.as_str()).collect();
    for file in by_file {
        let before = files
            .get(file)
            .map(|b| String::from_utf8(b.clone()).expect("UTF-8"))
            .unwrap_or_default();
        let mut ranges: Vec<(usize, usize, &str)> = edits
            .iter()
            .filter(|e| e.file == file)
            .map(|e| {
                let at = |l, c| offset(&before, l, c).expect("in the file");
                (
                    at(e.line, e.column),
                    at(e.end_line, e.end_column),
                    e.text.as_str(),
                )
            })
            .collect();
        ranges.sort();
        for w in ranges.windows(2) {
            assert!(w[1].0 >= w[0].1, "edits overlap in {file}");
        }
        let mut text = before.clone();
        for (s, e, t) in ranges.into_iter().rev() {
            text.replace_range(s..e, t);
        }
        out.insert(file.to_string(), text.into_bytes());
        changed.insert(file.to_string());
    }
    (out, changed)
}

/// Applies `edit` to `files`, checks that the memoized build of the edited deck after the
/// deck as it was equals the full build (evaluation with provenance, and the built deck), and
/// answers the edited files.
pub(crate) fn edited(files: &Files, edit: AstEdit) -> Files {
    let before = tree(files);
    let edits = lower(&SLIDES_LANG, files, Some(&before), &[edit]).expect("the edit lowers");
    let (after, changed) = applied(files, &edits);
    let mut memo = Memo::default();
    memo.build(files, ENTRY, None, &Changed::All)
        .expect("the deck builds");
    let kept = memo
        .build(&after, ENTRY, None, &Changed::Files(changed))
        .expect("the edited deck builds");
    let full = evaluate(&after, ENTRY).expect("the edited deck evaluates");
    assert!(
        memo.evaluated() == Some(&full),
        "the memoized evaluation is the full one, provenance included"
    );
    assert!(
        kept == build(&after, ENTRY, None).expect("the edited deck builds"),
        "the memoized build is the full one"
    );
    after
}

/// The node's props without what says where it was written.
pub(crate) fn props(n: &Node) -> &std::collections::BTreeMap<String, Prop> {
    &n.props
}

mod borrowed;
mod edits;
mod queries;
