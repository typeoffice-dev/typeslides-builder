//! The list an element was drawn from, and how far writing the list reaches: a list written
//! around its `map` is the element's own, one given at a component's call is that call's, one
//! that is an item of another list is that item's, and one that several places draw is shared by
//! them. A read of the list's length draws nothing. The index answers the same after an edit as
//! one made anew.

use std::collections::BTreeSet;
use std::path::Path;

use typecore_doc::{Changed, Files, ModuleText};
use typecore_lang::{Chip, ListSource, QueryError, SourceIndex};
use typecore_registry::{Child, Node};
use typeslides_doc::{ENTRY, Memo, read_folder};
use typeslides_lang::SLIDES_LANG;

const SLIDE: &str = "slides/listed.tsx";
const LISTS: &str = "lists.ts";

/// A slide whose dots are drawn from lists written in every place one can be; `own` are the
/// items of the list read by one `map`.
fn slide(own: &[&str]) -> String {
    let own: Vec<String> = own.iter().map(|name| format!("\"{name}\"")).collect();
    format!(
        r#"import {{ Box, Shape, Slide, Title }} from "@typeslides/components";
import {{ EXPORTED }} from "../lists";

const OWN = [{}];
const TWICE = ["t1", "t2"];
const SOME = ["k1", "k2", "k3"];
const GROUPS = [{{ name: "g1", dots: ["x", "y"] }}, {{ name: "g2", dots: ["z"] }}];

function Dot({{ name }}: {{ name: string }}) {{
  return <Shape key={{name}} geometry="ellipse" width="1cm" height="1cm" />;
}}

function Row({{ name, dots }}: {{ name: string; dots: string[] }}) {{
  return (
    <Box key={{name}}>
      {{dots.map((dot) => (
        <Dot key={{dot}} name={{`${{name}}-${{dot}}`}} />
      ))}}
    </Box>
  );
}}

function Pair({{ name }}: {{ name: string }}) {{
  return (
    <Box key={{name}}>
      {{["p1", "p2"].map((dot) => (
        <Shape key={{`${{name}}-${{dot}}`}} geometry="ellipse" width="1cm" height="1cm" />
      ))}}
    </Box>
  );
}}

export default function Listed() {{
  return (
    <Slide layout="title-content" key="listed">
      <Title>{{OWN.length}}</Title>
      <Box key="own" position="absolute" inset="4cm auto auto 1cm">
        {{OWN.map((name) => (
          <Dot key={{name}} name={{name}} />
        ))}}
      </Box>
      <Box key="twice" position="absolute" inset="6cm auto auto 1cm">
        {{TWICE.map((name) => (
          <Dot key={{name}} name={{name}} />
        ))}}
        {{TWICE.map((name) => (
          <Dot key={{`${{name}}-again`}} name={{`${{name}}-again`}} />
        ))}}
        {{EXPORTED.map((name) => (
          <Dot key={{name}} name={{name}} />
        ))}}
      </Box>
      <Box key="rows" position="absolute" inset="8cm auto auto 1cm">
        <Row name="r1" dots={{["a", "b"]}} />
        <Row name="r2" dots={{["c", "d"]}} />
        <Pair name="p" />
        <Pair name="q" />
        {{GROUPS.map((group) => (
          <Row key={{group.name}} name={{group.name}} dots={{group.dots}} />
        ))}}
        {{GROUPS.map((group) => (
          <Row key={{`${{group.name}}-same`}} name={{`${{group.name}}-same`}} dots={{["s1", "s2"]}} />
        ))}}
        {{SOME.filter((name) => name !== "k2").map((name) => (
          <Dot key={{name}} name={{name}} />
        ))}}
      </Box>
    </Slide>
  );
}}
"#,
        own.join(", ")
    )
}

fn deck(own: &[&str]) -> Files {
    let base =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let mut files: Files = base
        .into_iter()
        .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
        .collect();
    files.insert(SLIDE.into(), slide(own).into_bytes());
    files.insert(
        LISTS.into(),
        b"export const EXPORTED = [\"e1\", \"e2\"];\nexport const COUNT = EXPORTED.length;\n"
            .to_vec(),
    );
    files.insert(
        ENTRY.into(),
        b"import { Presentation } from \"@typeslides/components\";\n\
          import { CorporateMaster } from \"./masters/corporate\";\n\
          import Listed from \"./slides/listed\";\n\n\
          export default (\n  <Presentation slideSize={{ width: \"33.867cm\", height: \"19.05cm\" }}>\n    <CorporateMaster />\n    <Listed />\n  </Presentation>\n);\n"
            .to_vec(),
    );
    files
}

fn tree_of(memo: &mut Memo, files: &Files, changed: &Changed) -> Node {
    memo.build(files, ENTRY, None, changed)
        .expect("the deck builds");
    memo.evaluated()
        .expect("the build evaluated the deck")
        .root
        .clone()
}

/// The path of the shape keyed `key`.
fn shape(tree: &Node, key: &str) -> String {
    fn find<'t>(node: &'t Node, key: &str) -> Option<&'t Node> {
        if node.component == "Shape" && node.key.as_deref() == Some(key) {
            return Some(node);
        }
        node.children.iter().find_map(|c| match c {
            Child::Node(n) => find(n, key),
            Child::Text(_) => None,
        })
    }
    find(tree, key).expect("the shape").path.to_string()
}

/// The list the shape keyed `key` was drawn from at site `site`, which the index held and one
/// made now agree on.
fn asked(
    index: &mut SourceIndex,
    files: &Files,
    tree: &Node,
    key: &str,
    site: usize,
) -> Option<ListSource> {
    let element = shape(tree, key);
    let held = index
        .list_source(files, tree, &element, site)
        .expect("the element was drawn by a list");
    let anew = SourceIndex::new(&SLIDES_LANG)
        .list_source(files, tree, &element, site)
        .expect("the element was drawn by a list");
    assert_eq!(held, anew, "{key}");
    held
}

#[test]
fn a_list_says_how_far_writing_it_reaches() {
    let files = deck(&["o1", "o2", "o3"]);
    let mut memo = Memo::default();
    let tree = tree_of(&mut memo, &files, &Changed::All);
    let mut index = SourceIndex::new(&SLIDES_LANG);
    let shared = |uses| Chip::Shared { uses };
    // The dot, the site its list is read at, the chip, the item's place and the list's items.
    for (key, site, chip, place, items) in [
        ("o2", 1, Chip::Set, 1, vec!["\"o1\"", "\"o2\"", "\"o3\""]),
        ("t1", 1, shared(2), 0, vec!["\"t1\"", "\"t2\""]),
        ("e2", 1, Chip::Set, 1, vec!["\"e1\"", "\"e2\""]),
        ("r1-b", 1, Chip::ThisOnly, 1, vec!["\"a\"", "\"b\""]),
        ("p-p2", 0, shared(2), 1, vec!["\"p1\"", "\"p2\""]),
        ("g1-y", 1, Chip::ListItem, 1, vec!["\"x\"", "\"y\""]),
        ("g2-same-s1", 1, shared(2), 0, vec!["\"s1\"", "\"s2\""]),
    ] {
        let list = asked(&mut index, &files, &tree, key, site).expect("a list written as one");
        assert_eq!((list.chip, list.index), (chip, place), "{key}");
        let text = files.text(&list.file).expect("the list's module");
        let written: Vec<&str> = list.items.iter().map(|r| &text[r.clone()]).collect();
        assert_eq!(written, items, "{key}");
        assert!(text[list.range.clone()].starts_with('['), "{key}");
    }
}

#[test]
fn a_list_an_expression_computes_is_written_as_none() {
    let files = deck(&["o1", "o2", "o3"]);
    let mut memo = Memo::default();
    let tree = tree_of(&mut memo, &files, &Changed::All);
    let mut index = SourceIndex::new(&SLIDES_LANG);
    assert_eq!(asked(&mut index, &files, &tree, "k3", 1), None);
    // The dot itself is written in no callback: its component is called in one.
    let dot = shape(&tree, "o1");
    let error = index.list_source(&files, &tree, &dot, 0).unwrap_err();
    assert!(matches!(error, QueryError::Edit { .. }), "{error:?}");
    let error = index.list_source(&files, &tree, "Nowhere", 0).unwrap_err();
    assert!(matches!(error, QueryError::NoElement { .. }), "{error:?}");
}

#[test]
fn a_list_is_answered_after_an_edit_as_by_an_index_made_anew() {
    let mut files = deck(&["o1", "o2"]);
    let mut memo = Memo::default();
    let tree = tree_of(&mut memo, &files, &Changed::All);
    let mut index = SourceIndex::new(&SLIDES_LANG);
    let before = asked(&mut index, &files, &tree, "o2", 1).expect("a list");
    let exported = asked(&mut index, &files, &tree, "e1", 1).expect("a list");
    assert_eq!((before.items.len(), before.index), (2, 1));
    assert_eq!(exported.chip, Chip::Set);

    files.insert(SLIDE.into(), slide(&["o3", "o1", "o2"]).into_bytes());
    let set = BTreeSet::from([SLIDE.to_string()]);
    let tree = tree_of(&mut memo, &files, &Changed::Files(set.clone()));
    index.update(&files, &tree, Some(&set), None);
    let after = asked(&mut index, &files, &tree, "o2", 1).expect("a list");
    assert_eq!((after.items.len(), after.index), (3, 2));

    // A second module that draws the exported list shares it; one that counts it does not.
    for (text, chip) in [
        (
            "import { EXPORTED } from \"./lists\";\nexport const FIRST = EXPORTED[0];\n",
            Chip::Shared { uses: 2 },
        ),
        (
            "import { EXPORTED } from \"./lists\";\nexport const HOW_MANY = EXPORTED.length;\n",
            Chip::Set,
        ),
    ] {
        files.insert("other.ts".into(), text.as_bytes().to_vec());
        let set = BTreeSet::from(["other.ts".to_string()]);
        let tree = tree_of(&mut memo, &files, &Changed::Files(set.clone()));
        index.update(&files, &tree, Some(&set), None);
        let list = asked(&mut index, &files, &tree, "e1", 1).expect("a list");
        assert_eq!(list.chip, chip, "{text}");
    }
}
