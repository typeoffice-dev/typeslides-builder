//! A value that reached an evaluated node through a function component's props, a `map`
//! callback's item or a `const` binding is found at the literal it was written as, and an
//! edit there changes that value and nothing else.

use typecore_author::{Form, Literal, LiteralSite};
use typecore_doc::Files;
use typecore_registry::{Child, Node, Prop};
use typeslides_author::literal_of;
use typeslides_doc::evaluate;
use typeslides_doc::read_folder;

const CARD: &str = r##"import { R, Slide, Title } from "@typeslides/components";

export function Card({ id, title, layout = "check", textColor, children, ...rest }) {
  return (
    <Slide key={id} layout={layout} {...rest}>
      <Title name="Title">
        <R color={textColor}>{title}</R>
      </Title>
      {children}
    </Slide>
  );
}
"##;

const STYLE: &str = r##"export const FONT = { latin: "Calibri", ea: "Noto Sans CJK KR" };
const SIZES = ["12pt", "18pt"];
export { SIZES };
"##;

const DECK: &str = r##"import { P, Presentation, R, Shape, TextBox } from "@typeslides/components";
import { Card } from "./card";
import { FONT, SIZES } from "./style";

const SCRIPTS = [
  { lang: "en-US", text: "Glyphs" },
  { lang: "ko-KR", text: "글자" },
];
const COLUMNS = [
  { size: "12pt", x: "0.5in" },
  { size: "28pt", x: "7in" },
] as const;

function Row({ label, fill = "#123456" }) {
  return <Shape name={label} fill={fill} />;
}

const rows = [{ label: "first" }, { label: "second" }];

function tag({ text }) {
  return <Shape name={text} />;
}

function Tagged({ text, other }) {
  return tag({ text: other });
}

export default (
  <Presentation slideSize={{ width: "12192000emu", height: "6858000emu" }}>
    <Card id="intro" title="Hello" background="#F2F2F2" textColor="#FFFFFF">
      {COLUMNS.map((column) => (
        <TextBox key={column.size} name="Column" frame={{ x: column.x, y: "1in", width: "3in", height: "2in" }}>
          {SCRIPTS.map(({ lang, text }) => (
            <P key={lang}>
              <R lang={lang} font={FONT} size={column.size}>{text}</R>
            </P>
          ))}
        </TextBox>
      ))}
      {rows.map((row) => <Row key={row.label} label={row.label} />)}
      <Shape name="own" fill="#F2F2F2" />
      <Shape name={SIZES[1]} />
      <Shape name={`computed ${SIZES[0]}`} />
      <Shape name={rows.length > 1 ? "same" : "same"} />
      <Shape name={SCRIPTS.filter((s) => s.lang).map((s) => s.text)[0]} />
      <Tagged text="twice" other="twice" />
    </Card>
    <Card id="plain" title="Second" layout="wide" />
  </Presentation>
);
"##;

fn files(deck: &str) -> Files {
    [("deck.tsx", deck), ("card.tsx", CARD), ("style.ts", STYLE)]
        .into_iter()
        .map(|(p, s)| (p.to_string(), s.as_bytes().to_vec()))
        .collect()
}

fn nodes<'n>(node: &'n Node, out: &mut Vec<&'n Node>) {
    out.push(node);
    for c in &node.children {
        if let Child::Node(n) = c {
            nodes(n, out);
        }
    }
}

/// The nodes of `component` in tree order.
fn all<'n>(root: &'n Node, component: &str) -> Vec<&'n Node> {
    let mut out = Vec::new();
    nodes(root, &mut out);
    out.into_iter()
        .filter(|n| n.component == component)
        .collect()
}

fn site(files: &Files, node: &Node, path: &str) -> Option<LiteralSite> {
    literal_of(node, path, |p| {
        files.get(p).map(|b| String::from_utf8(b.clone()).unwrap())
    })
    .unwrap()
}

/// The file and the text a site's range holds.
fn written(files: &Files, found: &LiteralSite) -> (String, String) {
    let text = std::str::from_utf8(&files[&found.file]).unwrap();
    (found.file.clone(), text[found.range.clone()].to_string())
}

fn at(files: &Files, node: &Node, path: &str) -> Option<(String, String)> {
    site(files, node, path).map(|s| written(files, &s))
}

fn pair(file: &str, text: &str) -> Option<(String, String)> {
    Some((file.to_string(), text.to_string()))
}

#[test]
fn a_function_components_props_are_found_at_its_call() {
    let files = files(DECK);
    let root = evaluate(&files, "deck.tsx").unwrap().root;
    let slides = all(&root, "Slide");
    let rs = all(&root, "R");
    // The title reaches the text of `<R>` through `title`, written at the call.
    let title = rs.first().unwrap();
    assert_eq!(
        at(&files, title, "children.0"),
        pair("deck.tsx", "\"Hello\"")
    );
    assert_eq!(
        site(&files, title, "children.0").unwrap().form,
        Form::JsxAttribute
    );
    assert_eq!(at(&files, title, "color"), pair("deck.tsx", "\"#FFFFFF\""));
    // `background` reaches the slide through the rest of the props and a spread.
    assert_eq!(
        at(&files, slides[0], "background"),
        pair("deck.tsx", "\"#F2F2F2\"")
    );
    // A prop the call does not give takes the parameter's default where it is written.
    assert_eq!(
        at(&files, slides[0], "layout"),
        pair("card.tsx", "\"check\"")
    );
    assert_eq!(
        at(&files, slides[1], "layout"),
        pair("deck.tsx", "\"wide\"")
    );
    let second = rs.last().unwrap();
    assert_eq!(*second.children, [Child::Text("Second".into())]);
    assert_eq!(
        at(&files, second, "children.0"),
        pair("deck.tsx", "\"Second\"")
    );
}

#[test]
fn a_map_item_is_found_in_the_array_at_the_index_its_callback_ran_with() {
    let files = files(DECK);
    let root = evaluate(&files, "deck.tsx").unwrap().root;
    let rs: Vec<&Node> = all(&root, "R")
        .into_iter()
        .filter(|r| r.props.contains_key("lang"))
        .collect();
    assert_eq!(rs.len(), 4);
    let text = |i: usize| at(&files, rs[i], "children.0");
    // Inner callback over SCRIPTS (destructured item), outer over COLUMNS: rs[1] is
    // column 0 and script 1, rs[2] column 1 and script 0.
    assert_eq!(text(0), pair("deck.tsx", "\"Glyphs\""));
    assert_eq!(
        site(&files, rs[0], "children.0").unwrap().form,
        Form::Quoted
    );
    assert_eq!(text(1), pair("deck.tsx", "\"글자\""));
    assert_eq!(text(2), pair("deck.tsx", "\"Glyphs\""));
    let lang = site(&files, rs[1], "lang").unwrap();
    assert_eq!(written(&files, &lang).1, "\"ko-KR\"");
    assert_eq!(at(&files, rs[1], "size"), pair("deck.tsx", "\"12pt\""));
    assert_eq!(at(&files, rs[2], "size"), pair("deck.tsx", "\"28pt\""));
    let boxes = all(&root, "TextBox");
    assert_eq!(at(&files, boxes[1], "frame.x"), pair("deck.tsx", "\"7in\""));
    assert_eq!(at(&files, boxes[1], "frame.y"), pair("deck.tsx", "\"1in\""));
    // An item handed to a component as a prop: the callback is around the call.
    let shapes = all(&root, "Shape");
    assert_eq!(
        at(&files, shapes[1], "name"),
        pair("deck.tsx", "\"second\"")
    );
    assert_eq!(
        at(&files, shapes[1], "fill"),
        pair("deck.tsx", "\"#123456\"")
    );
}

#[test]
fn a_const_binding_is_found_where_it_is_written_in_any_module() {
    let files = files(DECK);
    let root = evaluate(&files, "deck.tsx").unwrap().root;
    let r = all(&root, "R")
        .into_iter()
        .find(|r| r.props.contains_key("lang"))
        .unwrap();
    assert_eq!(
        at(&files, r, "font.ea"),
        pair("style.ts", "\"Noto Sans CJK KR\"")
    );
    let shapes = all(&root, "Shape");
    let named = |name: &str| {
        *shapes
            .iter()
            .find(|s| s.props.get("name") == Some(&Prop::String(name.into())))
            .unwrap()
    };
    // `export { SIZES }` of a local const, read by index.
    assert_eq!(
        at(&files, named("18pt"), "name"),
        pair("style.ts", "\"18pt\"")
    );
}

#[test]
fn the_literal_written_at_the_element_comes_first() {
    let files = files(DECK);
    let root = evaluate(&files, "deck.tsx").unwrap().root;
    let own = all(&root, "Shape")
        .into_iter()
        .find(|s| s.props.get("name") == Some(&Prop::String("own".into())))
        .unwrap();
    // The call also gives "#F2F2F2" (`background`); the shape's own literal answers.
    let found = site(&files, own, "fill").unwrap();
    let text = std::str::from_utf8(&files["deck.tsx"]).unwrap();
    assert_eq!(
        found.range.start,
        text.find("fill=\"#F2F2F2\"").unwrap() + "fill=".len()
    );
    assert_eq!(found.value, Literal::String("#F2F2F2".into()));
}

#[test]
fn a_computed_or_ambiguous_value_answers_none() {
    let files = files(DECK);
    let root = evaluate(&files, "deck.tsx").unwrap().root;
    let shapes = all(&root, "Shape");
    let named = |name: &str| {
        *shapes
            .iter()
            .find(|s| s.props.get("name") == Some(&Prop::String(name.into())))
            .unwrap()
    };
    assert_eq!(at(&files, named("computed 12pt"), "name"), None);
    assert_eq!(
        at(&files, named("same"), "name"),
        None,
        "both branches give it"
    );
    // `filter` makes a new array: the item's array is not written anywhere.
    assert_eq!(at(&files, named("Glyphs"), "name"), None);
    assert_eq!(at(&files, named("Glyphs"), "nothing"), None);
    // A parameter of a plain function is not a prop of the component call around it,
    // although that call gives a prop of the same name and value.
    assert_eq!(at(&files, named("twice"), "name"), None);
    assert_eq!(
        at(&files, named("second"), "name"),
        pair("deck.tsx", "\"second\"")
    );
}

#[test]
fn a_const_changed_after_it_is_written_answers_none() {
    let deck = DECK.replace(
        "const rows = [{ label: \"first\" }, { label: \"second\" }];",
        "const rows = [{ label: \"first\" }, { label: \"second\" }];\nrows[1].label = \"changed\";",
    );
    let files = files(&deck);
    let root = evaluate(&files, "deck.tsx").unwrap().root;
    let shape = all(&root, "Shape")
        .into_iter()
        .find(|s| s.props.get("name") == Some(&Prop::String("changed".into())))
        .unwrap();
    assert_eq!(at(&files, shape, "name"), None);
    let first = all(&root, "Shape")
        .into_iter()
        .find(|s| s.props.get("name") == Some(&Prop::String("first".into())))
        .unwrap();
    assert_eq!(at(&files, first, "name"), pair("deck.tsx", "\"first\""));
}

#[test]
fn an_edit_at_the_found_literal_changes_the_value() {
    let mut files = files(DECK);
    let root = evaluate(&files, "deck.tsx").unwrap().root;
    let rs: Vec<&Node> = all(&root, "R")
        .into_iter()
        .filter(|r| r.props.contains_key("lang"))
        .collect();
    let found = site(&files, rs[3], "children.0").unwrap();
    let mut text = String::from_utf8(files["deck.tsx"].clone()).unwrap();
    text.replace_range(found.range.clone(), "\"문자\"");
    files.insert("deck.tsx".into(), text.into_bytes());
    let after = evaluate(&files, "deck.tsx").unwrap().root;
    let texts: Vec<Vec<Child>> = all(&after, "R")
        .into_iter()
        .filter(|r| r.props.contains_key("lang"))
        .map(|r| r.children.to_vec())
        .collect();
    let t = |s: &str| vec![Child::Text(s.into())];
    // The item is shared by both columns, so both change; nothing else does.
    assert_eq!(texts, [t("Glyphs"), t("문자"), t("Glyphs"), t("문자")]);
}

#[test]
fn the_feature_decks_titles_and_script_items_are_found_where_they_are_written() {
    let root_dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/feature-deck/deck");
    let files = read_folder(&root_dir).unwrap();
    let root = evaluate(&files, "deck.tsx").unwrap().root;
    let mut titles = 0;
    for title in all(&root, "Title") {
        let Some(Child::Node(r)) = title.children.first() else {
            continue;
        };
        let Child::Text(text) = &r.children[0] else {
            panic!("{:?}", r.children);
        };
        let found = site(&files, r, "children.0").unwrap_or_else(|| panic!("{text}"));
        assert!(found.file.starts_with("sections/"), "{}", found.file);
        assert_eq!(found.value, Literal::String(text.clone()));
        titles += 1;
    }
    assert_eq!(titles, all(&root, "Slide").len());
    // text/scripts: each run's text is an item of SCRIPTS and its size an item of COLUMNS.
    let runs: Vec<&Node> = all(&root, "R")
        .into_iter()
        .filter(|r| {
            r.source
                .as_ref()
                .is_some_and(|s| s.file == "sections/text/scripts.tsx")
                && r.props.contains_key("size")
        })
        .collect();
    assert_eq!(runs.len(), 20);
    // Column 2, script 1: the two callbacks ran with different indexes.
    let written = |r: &Node, path: &str| at(&files, r, path).map(|(_, t)| t);
    assert_eq!(
        written(runs[11], "children.0").as_deref(),
        Some("\"글자를 나란히 놓습니다\"")
    );
    assert_eq!(written(runs[11], "size").as_deref(), Some("\"28pt\""));
    assert_eq!(written(runs[11], "lang").as_deref(), Some("\"ko-KR\""));
    assert_eq!(
        written(runs[11], "font.ea").as_deref(),
        Some("\"Noto Sans CJK KR\"")
    );
}

const TEXTS: &str = r##"import { P, Presentation, R, Slide, TextBox } from "@typeslides/components";

function Note({ children }) {
  return <R>{children}</R>;
}

export default (
  <Presentation slideSize={{ width: "12192000emu", height: "6858000emu" }}>
    <Slide key="s" layout="a">
      <TextBox name="Q &amp; A" frame={{ x: 0, y: 0, width: 914400, height: 914400 }}>
        <P>
          <R>Hello world</R>
          <R>
            Two lines
              of text{"  "}
          </R>
          <R>Fish &amp; chips &#x263A;</R>
          <Note>Some text</Note>
          <R>{12}</R>
        </P>
      </TextBox>
    </Slide>
  </Presentation>
);
"##;

#[test]
fn jsx_text_is_found_as_the_transform_hands_it_on() {
    let files: Files = [("deck.tsx".to_string(), TEXTS.as_bytes().to_vec())].into();
    let root = evaluate(&files, "deck.tsx").unwrap().root;
    let rs = all(&root, "R");
    let text = |r: &Node| match r.children.first() {
        Some(Child::Text(t)) => t.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        rs.iter().map(|r| text(r)).collect::<Vec<_>>(),
        [
            "Hello world",
            "Two lines of text",
            "Fish & chips \u{263A}",
            "Some text",
            "12"
        ]
    );
    let hello = site(&files, rs[0], "children.0").unwrap();
    assert_eq!(
        (written(&files, &hello).1.as_str(), hello.form),
        ("Hello world", Form::JsxText)
    );
    // Lines trimmed where they meet a break; the literal is the text as written.
    let lines = site(&files, rs[1], "children.0").unwrap();
    assert!(
        written(&files, &lines)
            .1
            .contains("Two lines\n              of text")
    );
    assert_eq!(lines.value, Literal::String("Two lines of text".into()));
    assert_eq!(
        rs[1].children.len(),
        2,
        "the spaces in braces are a second child"
    );
    assert_eq!(at(&files, rs[1], "children.1"), pair("deck.tsx", "\"  \""));
    let fish = site(&files, rs[2], "children.0").unwrap();
    assert_eq!(written(&files, &fish).1, "Fish &amp; chips &#x263A;");
    // Through a component's children, to the text at its call.
    assert_eq!(
        at(&files, rs[3], "children.0"),
        pair("deck.tsx", "Some text")
    );
    let twelve = site(&files, rs[4], "children.0").unwrap();
    assert_eq!(
        (twelve.value, twelve.form),
        (Literal::Number(12.0), Form::Plain)
    );
    let boxed = site(&files, all(&root, "TextBox")[0], "name").unwrap();
    assert_eq!(
        (written(&files, &boxed).1.as_str(), boxed.form),
        ("\"Q &amp; A\"", Form::JsxAttribute)
    );
}
