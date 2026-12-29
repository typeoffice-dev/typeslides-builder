//! A library diagram chooses its text colors from the theme colors in force on its slide, so an
//! edit to a theme color writes again the slides holding a diagram and no other, and the memoized
//! build equals the full build. The slides are in a section, so each is one expansion the
//! registry keeps from the build before.

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use typecore_doc::{Built, Changed, Files};
use typecore_ooxml::write_fragment;
use typeslides_doc::{DeckModel, ENTRY, Memo, build, read_folder};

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

/// A color map with the two backgrounds and the two texts in each other's place.
const SWAPPED: &str = r#"{ bg1: "dk1", tx1: "lt1", bg2: "dk2", tx2: "lt2", accent1: "accent1", accent2: "accent2", accent3: "accent3", accent4: "accent4", accent5: "accent5", accent6: "accent6", hlink: "hlink", folHlink: "folHlink" }"#;

/// The names of the colors the words of `built`'s first slide state, in their order.
fn words(built: &Built) -> Vec<String> {
    let xml = write_fragment(&DeckModel::of(built).deck.slides[0].slide, "p:sld");
    let runs = xml.split("<a:rPr").skip(1);
    runs.filter_map(|run| {
        run.split("</a:rPr>")
            .next()?
            .split("<a:schemeClr val=\"")
            .nth(1)
    })
    .map(|named| named.split('"').next().unwrap_or_default().to_string())
    .collect()
}

/// [`deck`] with `props` on the diagram's slide and `held` in it.
fn deck_with(props: &str, held: &str) -> Files {
    let mut files = deck();
    edit(
        &mut files,
        "diagram.tsx",
        "import { Quadrant, Slide, Title }",
        "import { Quadrant, Slide, ThemeOverride, Title }",
    );
    let slide = format!("<Slide layout=\"obj\" key=\"diagram\" {props}>\n{held}");
    edit(
        &mut files,
        "diagram.tsx",
        "<Slide layout=\"obj\" key=\"diagram\">",
        &slide,
    );
    files
}

#[test]
fn a_diagram_takes_the_colors_in_force_on_its_slide() {
    let words_of = |files: &Files| words(&build(files, ENTRY, None).unwrap());
    let light = |name: &str| match name {
        "tx1" => "bg1".to_string(),
        _ => "tx1".to_string(),
    };
    // Dark words on the light fills and light ones on the dark, whichever name gives them.
    let plain = words_of(&deck());
    assert!(plain.contains(&"tx1".to_string()) && plain.contains(&"bg1".to_string()));
    let kept = r"clrMapOvr={{ masterClrMapping: true }}";
    assert_eq!(words_of(&deck_with(kept, "")), plain);
    let swapped = format!("clrMapOvr={{{{ overrideClrMapping: {SWAPPED} }}}}");
    let found = words_of(&deck_with(&swapped, ""));
    assert_eq!(found, plain.iter().map(|n| light(n)).collect::<Vec<_>>());

    // Every accent of the slide's own scheme is dark.
    let slots = [
        ("dk1", "000000"),
        ("lt1", "FFFFFF"),
        ("dk2", "000000"),
        ("lt2", "FFFFFF"),
    ];
    let accents = [
        "accent1", "accent2", "accent3", "accent4", "accent5", "accent6", "hlink", "folHlink",
    ];
    let colors = slots
        .into_iter()
        .chain(accents.map(|slot| (slot, "102030")));
    let colors = colors.map(|(slot, hex)| format!("{slot}: {{ srgbClr: {{ val: \"{hex}\" }} }}"));
    let own = format!(
        "<ThemeOverride clrScheme={{{{ name: \"Dark\", {} }}}} />",
        colors.collect::<Vec<_>>().join(", ")
    );
    let found = words_of(&deck_with("", &own));
    let filled = found.iter().filter(|name| *name == "bg1").count();
    assert_eq!(filled, 4, "{found:?}");
}

#[test]
fn an_edit_of_the_masters_color_map_writes_again_the_diagram_slide() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    const MASTER: &str = "_shared/master.tsx";
    let mapped = format!("<Master id=\"example\" clrMap={{{SWAPPED}}}");
    edit(&mut files, MASTER, "<Master id=\"example\"", &mapped);
    let second = memo
        .build(&files, ENTRY, Some(&fonts), &changed(MASTER))
        .unwrap();
    assert_ne!(words(&second), words(&first));
    let full = build(&files, ENTRY, Some(&fonts)).unwrap();
    assert_eq!(words(&second), words(&full));
    assert!(second == full, "the builds differ");
}
