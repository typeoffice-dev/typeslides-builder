//! A library diagram chooses its text colors from the theme of its slide's master, so an edit
//! to a theme color writes again the slides holding a diagram and no other, and the memoized
//! build equals the full build. The slides are in a section, so each is one expansion the
//! registry keeps from the build before.

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use typecore_doc::Changed;
use typecore_doc::Files;
use typeslides_doc::{ENTRY, Memo, build, read_folder};

fn catalog() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/components/catalog")
}

const DECK: &str = r#"import { Presentation, Section } from "@typeslides/components";
import { ExampleMaster } from "./_shared/master";
import Diagram from "./diagram";
import Plain from "./plain";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Section name="all">
      <Diagram />
      <Plain />
    </Section>
  </Presentation>
);
"#;

const DIAGRAM: &str = r#"import { Quadrant, Slide, Title } from "@typeslides/components";

export default function Diagram() {
  return (
    <Slide layout="obj" key="diagram">
      <Title>Options</Title>
      <Quadrant
        key="options"
        position="absolute"
        inset="4.5cm auto auto 6cm"
        width="20cm"
        height="12cm"
        items={["Quick wins", "Big bets", "Fill-ins", "Money pits"]}
      />
    </Slide>
  );
}
"#;

const PLAIN: &str = r#"import { Slide, Title } from "@typeslides/components";

export default function Plain() {
  return (
    <Slide layout="titleOnly" key="plain">
      <Title>Notes</Title>
    </Slide>
  );
}
"#;

/// The catalog's shared master with a diagram slide and a slide with none.
fn deck() -> Files {
    let shared = read_folder(&catalog().join("examples/_shared")).expect("the shared files read");
    let mut files: Files = shared
        .into_iter()
        .map(|(path, bytes)| (format!("_shared/{path}"), bytes))
        .collect();
    files.insert(ENTRY.into(), DECK.as_bytes().to_vec());
    files.insert("diagram.tsx".into(), DIAGRAM.as_bytes().to_vec());
    files.insert("plain.tsx".into(), PLAIN.as_bytes().to_vec());
    files
}

fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

fn changed(path: &str) -> Changed {
    Changed::Files(BTreeSet::from([path.to_string()]))
}

#[test]
fn a_theme_color_edit_writes_again_the_diagram_slide_and_no_other() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    assert!(first == build(&files, ENTRY, Some(&fonts)).unwrap());
    // Every grandchild of the root (the theme, the master's shapes and layouts, the slides)
    // is one expansion kept for the next build.
    let units = common::slides_work(&memo).subtrees_expanded;

    // accent2 turns dark: its quadrant cell takes light text, which no node of the slide
    // states.
    edit(&mut files, "_shared/theme.ts", "ED7D31", "7F3B08");
    let before = memo.work();
    let slides_before = common::slides_work(&memo);
    let second = memo
        .build(&files, ENTRY, Some(&fonts), &changed("_shared/theme.ts"))
        .unwrap();
    let full = build(&files, ENTRY, Some(&fonts)).unwrap();
    assert!(second == full, "the builds differ");
    assert!(second != first, "the edit changes the deck");
    let work = memo.work();
    let slides_work = common::slides_work(&memo);
    assert_eq!(
        (
            work.parts.parts_built - before.parts.parts_built,
            work.parts.parts_reused - before.parts.parts_reused
        ),
        (1, 1),
        "the diagram's slide is written again and the plain slide is taken"
    );
    // The expansions: the theme and the diagram's slide are expanded again (the slide
    // read the palette), the layout and the plain slide are taken.
    assert_eq!(
        (
            slides_work.subtrees_expanded - slides_before.subtrees_expanded,
            slides_work.subtrees_reused - slides_before.subtrees_reused
        ),
        (2, units - 2),
        "a theme edit expands again the theme and the slide that read the palette"
    );
}

#[test]
fn an_edit_that_leaves_the_theme_colors_takes_every_expansion() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    let units = common::slides_work(&memo).subtrees_expanded;
    edit(&mut files, "plain.tsx", "Notes", "Remarks");
    let before = memo.work();
    let slides_before = common::slides_work(&memo);
    let second = memo
        .build(&files, ENTRY, Some(&fonts), &changed("plain.tsx"))
        .unwrap();
    assert!(second == build(&files, ENTRY, Some(&fonts)).unwrap());
    let work = memo.work();
    let slides_work = common::slides_work(&memo);
    assert_eq!(
        (
            work.parts.parts_built - before.parts.parts_built,
            work.parts.parts_reused - before.parts.parts_reused
        ),
        (1, 1),
        "the plain slide is written again and the diagram's slide is taken"
    );
    assert_eq!(
        (
            slides_work.subtrees_expanded - slides_before.subtrees_expanded,
            slides_work.subtrees_reused - slides_before.subtrees_reused
        ),
        (1, units - 1),
        "only the edited slide is expanded again, the theme leaving the palette as it was"
    );
}
