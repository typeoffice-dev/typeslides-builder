//! A value written once in a `map` callback, outside its item, is drawn by every item the
//! callback ran for: its chip is shared by those items, whether the literal is written at the
//! element or at the call of a function component the element was built in, through a
//! binding or not. The index and the free function answer the same, and an item added to the
//! array is counted after the index is brought up to date. The answer carries the literal's
//! byte range.

use std::collections::BTreeSet;
use std::path::Path;
use typeslides_lang::SLIDES_LANG;

use typecore_doc::Changed;
use typecore_doc::{Files, ModuleText};
use typecore_lang::{Chip, SourceIndex, ValueSource, value_source};
use typecore_registry::{Child, Node};
use typeslides_author::literal_of;
use typeslides_doc::evaluate;
use typeslides_doc::{ENTRY, Memo, read_folder};

const SLIDE: &str = "slides/listed.tsx";

fn slide(items: &[&str]) -> String {
    let items: Vec<String> = items
        .iter()
        .map(|i| format!("{{ label: \"{i}\" }}"))
        .collect();
    format!(
        r##"import {{ Shape, Slide, TextBox, Title }} from "@typeslides/components";

const ITEMS = [{}];

function Tile({{ label, fill, x }}: {{ label: string; fill: string; x: string }}) {{
  return (
    <TextBox key={{`t-${{label}}`}} fill={{fill}} frame={{{{ x, y: "8cm", width: "2cm", height: "1cm" }}}}>
      {{label}}
    </TextBox>
  );
}}

export default function Listed() {{
  const tone = "rect";
  return (
    <Slide layout="title-content" key="listed">
      <Title>Listed</Title>
      {{ITEMS.map((it) => (
        <Shape key={{it.label}} name={{it.label}} fill="#AABBCC" geometry={{tone}} frame={{{{ x: "1cm", y: "12cm", width: "2cm", height: "1cm" }}}} />
      ))}}
      {{ITEMS.map((it) => (
        <Tile key={{it.label}} label={{it.label}} fill="#DDEEFF" x="5cm" />
      ))}}
      <Shape key="lone" fill="#112233" geometry="rect" frame={{{{ x: "20cm", y: "12cm", width: "2cm", height: "1cm" }}}} />
    </Slide>
  );
}}
"##,
        items.join(", ")
    )
}

fn deck(items: &[&str]) -> Files {
    let base =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let mut files: Files = base
        .into_iter()
        .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
        .collect();
    files.insert(SLIDE.into(), slide(items).into_bytes());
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

fn find<'t>(node: &'t Node, hit: &dyn Fn(&Node) -> bool) -> Option<&'t Node> {
    if hit(node) {
        return Some(node);
    }
    node.children.iter().find_map(|c| match c {
        Child::Node(n) => find(n, hit),
        Child::Text(_) => None,
    })
}

/// The shape the first `map` drew for `label`, the text box `Tile` drew for it, and the
/// shape drawn once.
fn elements(tree: &Node, label: &str) -> (String, String, String) {
    let keyed = |component: &'static str, key: String| {
        move |n: &Node| n.component == component && n.key.as_deref() == Some(key.as_str())
    };
    let shape = find(tree, &keyed("Shape", label.to_string())).expect("the item's shape");
    let tile = find(tree, &keyed("TextBox", format!("t-{label}"))).expect("the item's tile");
    let lone = find(tree, &keyed("Shape", "lone".to_string())).expect("the lone shape");
    (
        shape.path.to_string(),
        tile.path.to_string(),
        lone.path.to_string(),
    )
}

fn path(p: &[&str]) -> Vec<String> {
    p.iter().map(|s| (*s).to_string()).collect()
}

/// Every chip asked of `tree`, by the index and by the free function, which must agree.
fn chips(index: &mut SourceIndex, files: &Files, tree: &Node, label: &str) -> Vec<Chip> {
    let (shape, tile, lone) = elements(tree, label);
    let asked = [
        (&shape, path(&["fill"])),
        (&shape, path(&["geometry"])),
        (&shape, path(&["name"])),
        (&shape, path(&["frame", "x"])),
        (&tile, path(&["fill"])),
        (&tile, path(&["children", "0"])),
        (&lone, path(&["fill"])),
    ];
    asked
        .iter()
        .map(|(element, p)| {
            let by_index = index
                .value_source(files, tree, element, p)
                .expect("the value has a source");
            let free = value_source(&SLIDES_LANG, files, tree, element, p)
                .expect("the value has a source");
            assert_eq!(by_index, free, "{element} {p:?}");
            by_index.chip
        })
        .collect()
}

fn tree_of(memo: &mut Memo, files: &Files, changed: &Changed) -> Node {
    memo.build(files, ENTRY, None, changed)
        .expect("the deck builds");
    memo.evaluated()
        .expect("the build evaluated the deck")
        .root
        .clone()
}

#[test]
fn a_value_written_once_in_a_map_callback_is_shared_by_its_items() {
    let mut files = deck(&["a", "b", "c"]);
    let mut memo = Memo::default();
    let tree = tree_of(&mut memo, &files, &Changed::All);
    let mut index = SourceIndex::new(&SLIDES_LANG);
    let shared = |uses| Chip::Shared { uses };
    let want = |n| {
        vec![
            shared(n),
            shared(n),
            Chip::ListItem,
            shared(n),
            shared(n),
            Chip::ListItem,
            Chip::Set,
        ]
    };
    assert_eq!(chips(&mut index, &files, &tree, "b"), want(3));

    // An item added to the array: one more drawn, once the index is brought up to date.
    files.insert(SLIDE.into(), slide(&["a", "b", "c", "d"]).into_bytes());
    let set = BTreeSet::from([SLIDE.to_string()]);
    let tree = tree_of(&mut memo, &files, &Changed::Files(set.clone()));
    index.update(&files, &tree, Some(&set), None);
    assert_eq!(chips(&mut index, &files, &tree, "d"), want(4));

    // An array of one item draws the value once: the chip is the element's own.
    files.insert(SLIDE.into(), slide(&["a"]).into_bytes());
    let tree = tree_of(&mut memo, &files, &Changed::Files(set.clone()));
    index.update(&files, &tree, Some(&set), None);
    assert_eq!(
        chips(&mut index, &files, &tree, "a"),
        vec![
            Chip::Set,
            Chip::Set,
            Chip::ListItem,
            Chip::Set,
            Chip::ThisOnly,
            Chip::ListItem,
            Chip::Set,
        ]
    );
}

#[test]
fn the_answer_carries_the_literal_s_byte_range() {
    let files = deck(&["a", "b"]);
    let tree = evaluate(&files, ENTRY).expect("the deck evaluates").root;
    let text = files.text(SLIDE).expect("the slide's module").into_owned();
    let (shape, tile, lone) = elements(&tree, "a");
    for (element, p, written) in [
        (&shape, "fill", "\"#AABBCC\""),
        (&shape, "geometry", "\"rect\""),
        (&tile, "fill", "\"#DDEEFF\""),
        (&lone, "fill", "\"#112233\""),
    ] {
        let found: ValueSource = value_source(&SLIDES_LANG, &files, &tree, element, &path(&[p]))
            .expect("the value has a source");
        let range = found.range.clone().expect("the literal's range");
        assert_eq!(&text[range.clone()], written, "{element} {p}");
        let node = find(&tree, &|n: &Node| n.path.to_string() == *element).expect("the node");
        let site = literal_of(node, p, |f: &str| files.text(f))
            .expect("the literal reads")
            .expect("the literal is found");
        assert_eq!(range, site.range, "{element} {p}");
    }
    // A value not written has no range.
    let line = value_source(&SLIDES_LANG, &files, &tree, &shape, &path(&["line"])).unwrap();
    assert_eq!((line.chip, line.range), (Chip::Default, None));
}

/// A slide calling `Dots`, whose definition maps two shapes, `calls` times.
fn dots_slide(calls: usize) -> String {
    let called: String = (0..calls)
        .map(|i| format!("      <Dots name=\"g{i}\" y=\"{}cm\" />\n", 2 + 3 * i))
        .collect();
    format!(
        r##"import {{ Group, Shape, Slide, Title }} from "@typeslides/components";

function Dots({{ name, y }}: {{ name: string; y: string }}) {{
  return (
    <Group key={{name}} frame={{{{ x: "20cm", y: "2cm", width: "6cm", height: "2cm" }}}}>
      {{["d1", "d2"].map((n) => (
        <Shape key={{`${{name}}-${{n}}`}} geometry="ellipse" frame={{{{ x: "1cm", y, width: "1cm", height: "1cm" }}}} />
      ))}}
    </Group>
  );
}}

export default function Listed() {{
  return (
    <Slide layout="title-content" key="listed">
      <Title>Dots</Title>
{called}    </Slide>
  );
}}
"##
    )
}

/// The chips of the first `d1`'s `frame.x` (written in the map inside the definition) and
/// `frame.y` (given at the call), by the index and by the free function, which must agree.
fn dots_chips(index: &mut SourceIndex, files: &Files, tree: &Node) -> (Chip, Chip) {
    let d1 = find(tree, &|n: &Node| {
        n.component == "Shape" && n.key.as_deref() == Some("g0-d1")
    })
    .expect("a d1")
    .path
    .to_string();
    let mut asked = |p: &[&str]| {
        let by_index = index
            .value_source(files, tree, &d1, &path(p))
            .expect("the value has a source");
        let free =
            value_source(&SLIDES_LANG, files, tree, &d1, &path(p)).expect("the value has a source");
        assert_eq!(by_index, free, "{p:?}");
        by_index.chip
    };
    (asked(&["frame", "x"]), asked(&["frame", "y"]))
}

#[test]
fn a_literal_a_map_inside_a_definition_draws_is_shared_by_every_item_of_every_run() {
    let mut files = deck(&["a"]);
    files.insert(SLIDE.into(), dots_slide(1).into_bytes());
    let mut memo = Memo::default();
    let tree = tree_of(&mut memo, &files, &Changed::All);
    let mut index = SourceIndex::new(&SLIDES_LANG);
    // Called once: the two items draw the literal; the call's value is this block's.
    assert_eq!(
        dots_chips(&mut index, &files, &tree),
        (Chip::Shared { uses: 2 }, Chip::ThisOnly)
    );
    // Called twice: four items draw it, once the index is brought up to date.
    files.insert(SLIDE.into(), dots_slide(2).into_bytes());
    let set = BTreeSet::from([SLIDE.to_string()]);
    let tree = tree_of(&mut memo, &files, &Changed::Files(set.clone()));
    index.update(&files, &tree, Some(&set), None);
    assert_eq!(
        dots_chips(&mut index, &files, &tree),
        (Chip::Shared { uses: 4 }, Chip::ThisOnly)
    );
}
