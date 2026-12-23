//! A build after an edit shares every slide the edit left alone with the build before it: one
//! edit of one slide copies that slide and no other, in a deck of 10 slides and of 200, laid
//! out by a `Box` so the layout's reuse is the path taken; edits repeated keep what the memo
//! and the builds hold flat; and every build equals the full build of the same files.

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::Files;
use typeslides_doc::{DeckModel, ENTRY, Memo, build, read_folder};

/// How many times an edit is repeated.
const K: usize = 6;

/// The quarterly deck's master with `n` slides, each laid out by a `Box` holding one shape
/// whose words name the slide.
fn deck(n: usize) -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    files.retain(|path, _| !path.starts_with("slides/"));
    let mut imports = String::new();
    let mut slides = String::new();
    for i in 0..n {
        files.insert(format!("slides/s{i}.tsx"), slide(i, "상자 안의 글자"));
        imports.push_str(&format!("import S{i} from \"./slides/s{i}\";\n"));
        slides.push_str(&format!("    <S{i} />\n"));
    }
    let deck = format!(
        r#"import {{ Presentation }} from "@typeslides/components";
import {{ CorporateMaster }} from "./masters/corporate";
{imports}
export default (
  <Presentation slideSize={{{{ width: "33.867cm", height: "19.05cm" }}}}>
    <CorporateMaster />
{slides}  </Presentation>
);
"#
    );
    files.insert("deck.tsx".into(), deck.into_bytes());
    files
}

/// Slide `i`, its shape saying `words`.
fn slide(i: usize, words: &str) -> Vec<u8> {
    format!(
        r#"import {{ Box, Shape, Slide }} from "@typeslides/components";

export default function S{i}() {{
  return (
    <Slide layout="title-content" key="s{i}">
      <Box display="flex" gap="8pt" padding="1cm">
        <Shape key="words" geometry="rect" flexGrow={{1}}
               txBody={{{{ bodyPr: {{ wrap: "square" }}, p: [{{ r: [{{ t: "{i} {words}" }}] }}] }}}} />
      </Box>
    </Slide>
  );
}}
"#
    )
    .into_bytes()
}

/// The slides of `after` that are not the very slides of `before` at the same place.
fn copied(before: &Built, after: &Built) -> Vec<usize> {
    let after_model = DeckModel::of(after);
    let before_model = DeckModel::of(before);
    (0..after_model.deck.slides.len())
        .filter(|&s| {
            before_model
                .deck
                .slides
                .get(s)
                .is_none_or(|b| !Arc::ptr_eq(b, &after_model.deck.slides[s]))
        })
        .collect()
}

fn changed(path: &str) -> Changed {
    Changed::Files(BTreeSet::from([path.to_string()]))
}

/// One edit of slide `n / 2`, `K` times over: each build copies that slide alone, equals the
/// full build, and leaves the memo and the slides it shares holding as much as the edit before.
fn one_edit_copies_one_slide(n: usize) {
    let fonts = common::app_fonts();
    let mut files = deck(n);
    let mut memo = Memo::default();
    let mut before = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap_or_else(|e| panic!("{e}"));
    let before_model = DeckModel::of(&before);
    assert_eq!(before_model.deck.slides.len(), n);
    let k = n / 2;
    let path = format!("slides/s{k}.tsx");
    let mut held = None;
    for round in 0..K {
        let words = format!("고친 글자 {round}");
        files.insert(path.clone(), slide(k, &words));
        let after = memo
            .build(&files, ENTRY, Some(&fonts), &changed(&path))
            .unwrap_or_else(|e| panic!("{e}"));
        let after_model = DeckModel::of(&after);
        assert_eq!(copied(&before, &after), vec![k], "round {round}");
        assert!(
            after == build(&files, ENTRY, Some(&fonts)).unwrap(),
            "round {round}: the memoized build differs from the full build"
        );
        drop(before);
        // What stays held between edits: the memo's slides, and how many holders an untouched
        // slide has (the memo's registry and layout, and this build).
        let now = (
            memo.held_slides(),
            Arc::strong_count(&after_model.deck.slides[0]),
        );
        match held {
            None => held = Some(now),
            Some(was) => assert_eq!(now, was, "round {round}"),
        }
        before = after;
    }
}

#[test]
fn one_edit_copies_one_slide_of_ten() {
    one_edit_copies_one_slide(10);
}

#[test]
fn one_edit_copies_one_slide_of_two_hundred() {
    one_edit_copies_one_slide(200);
}
