//! A value's source is found without copying the deck's files: over an owner's `Sources`
//! whose module holds a large text, `value_source` and `literal_of` allocate nothing near
//! that text's size.

use std::path::Path;
use typecore_alloc_count::{Counting, peak_bytes, reset_peak};
use typecore_doc::{Files, ModuleText, Sources};
use typecore_lang::{Chip, value_source};
use typecore_registry::{Child, Node};
use typeslides_author::literal_of;
use typeslides_doc::{ENTRY, evaluate, read_folder};
use typeslides_lang::SLIDES_LANG;

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const PLAN: &str = "slides/plan.tsx";
const PADDING: usize = 16 << 20;

const PLAN_SOURCE: &str = r##"import { Shape, Slide, Title } from "@typeslides/components";

export default function Plan() {
  return (
    <Slide layout="title-content" key="plan">
      <Title>Plan</Title>
      <Shape key="badge" name="Badge" fill="#C00000" geometry="rect" frame={{ x: "1cm", y: "12cm", width: "2cm", height: "1cm" }} />
    </Slide>
  );
}
"##;

fn deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    // A block comment after the code: the text is large and holds no syntax.
    let text = format!("{PLAN_SOURCE}/*{}*/\n", " ".repeat(PADDING));
    files.insert(PLAN.to_string(), text.into_bytes());
    files
}

fn find<'t>(node: &'t Node, key: &str) -> Option<&'t Node> {
    if node.key.as_deref() == Some(key) {
        return Some(node);
    }
    node.children.iter().find_map(|c| match c {
        Child::Node(n) => find(n, key),
        _ => None,
    })
}

#[test]
fn a_value_source_is_found_without_copying_the_files() {
    let files = deck();
    let tree = evaluate(&files, ENTRY).expect("the deck evaluates").root;
    let badge = find(&tree, "badge").expect("the badge");
    let element = badge.path.to_string();
    let sources = Sources::from_files(files);

    reset_peak();
    let before = peak_bytes();
    let found = value_source(
        &SLIDES_LANG,
        &sources,
        &tree,
        &element,
        &["fill".to_string()],
    )
    .expect("the source is found");
    let literal = literal_of(badge, "fill", |p| sources.text(p))
        .expect("the literal is found")
        .expect("the fill is a literal");
    let held = peak_bytes() - before;

    assert_eq!(found.chip, Chip::Set);
    assert_eq!(literal.file, PLAN);
    assert!(
        held < PADDING / 8,
        "the queries held {held} bytes at most over a module of {PADDING} bytes"
    );
}
