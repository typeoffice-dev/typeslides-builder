//! The quarterly deck with slides that each name one family, shared by the tests of the faces a
//! build reads beside the deck's own.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_doc::Work;
use typecore_font::AppFonts;
use typeslides_doc::{DeckModel, ENTRY, InstalledUse, Memo, SlidesWork, build, read_folder};

/// The quarterly deck with three slides a `Box` lays out, each naming one family:
/// `named-a` (index 7) the fixture `Typecore Test`, `named-b` (8) `Typecore Test Pair`,
/// `named-c` (9) a family no face carries. The plan slide holds the deck's two diagrams.
pub fn deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the deck reads");
    let mut imports = String::new();
    let mut slides = String::new();
    for (key, name, family) in [
        ("named-a", "NamedA", "Typecore Test"),
        ("named-b", "NamedB", "Typecore Test Pair"),
        ("named-c", "NamedC", "Nonesuch Display"),
    ] {
        files.insert(format!("slides/{key}.tsx"), slide(key, family));
        imports.push_str(&format!("import {name} from \"./slides/{key}\";\n"));
        slides.push_str(&format!("      <{name} />\n"));
    }
    let text = String::from_utf8(files["deck.tsx"].clone()).expect("text");
    let text = text
        .replacen(
            "import Summary from \"./slides/summary\";\n",
            &format!("import Summary from \"./slides/summary\";\n{imports}"),
            1,
        )
        .replacen(
            "      <Summary />\n",
            &format!("      <Summary />\n{slides}"),
            1,
        );
    files.insert("deck.tsx".into(), text.into_bytes());
    files
}

fn slide(key: &str, family: &str) -> Vec<u8> {
    format!(
        r#"// typecore: imported
import {{ Box, Shape, Slide }} from "@typeslides/components";

export default function Named() {{
  return (
    <Slide layout="title-content" key="{key}">
      <Box display="flex" padding="1cm">
        <Shape key="words" geometry="rect" flexGrow={{1}}
               txBody={{{{ bodyPr: {{ wrap: "square" }}, p: [{{ r: [{{ rPr: {{ latin: {{ typeface: "{family}" }}, sz: 2000 }}, t: "Abxyz zyx Abxyz" }}] }}] }}}} />
      </Box>
    </Slide>
  );
}}
"#
    )
    .into_bytes()
}

/// Slides laid out, slide layouts taken, drawings made, drawings taken.
#[derive(Debug, PartialEq, Eq)]
pub struct Did(pub u64, pub u64, pub u64, pub u64);

pub fn did((a, a_slides): &(Work, SlidesWork), (b, b_slides): &(Work, SlidesWork)) -> Did {
    Did(
        b.parts.parts_laid_out - a.parts.parts_laid_out,
        b_slides.slides_layout_reused - a_slides.slides_layout_reused,
        b_slides.diagrams_drawn - a_slides.diagrams_drawn,
        b_slides.diagrams_reused - a_slides.diagrams_reused,
    )
}

/// Builds `files` through `memo` with nothing changed in them, checks the build equals the
/// full build with the same faces, and answers what it laid out and what it reports.
pub fn step(memo: &mut Memo, files: &Files, fonts: &Arc<AppFonts>) -> (Did, Vec<InstalledUse>) {
    let before = super::counts(memo);
    let kept = memo
        .build(files, ENTRY, Some(fonts), &Changed::Files(BTreeSet::new()))
        .unwrap_or_else(|e| panic!("{e}"));
    let full = build(files, ENTRY, Some(fonts)).unwrap_or_else(|e| panic!("{e}"));
    let full_model = DeckModel::of(&full);
    let kept_model = DeckModel::of(&kept);
    assert!(
        kept_model.layout == full_model.layout,
        "the layouts differ:\n{:#?}\n{:#?}",
        kept_model.layout.installed,
        full_model.layout.installed
    );
    assert!(kept == full, "the builds differ");
    (
        did(&before, &super::counts(memo)),
        kept_model.layout.installed.clone(),
    )
}

pub fn uses(family: &str, file: [u8; 32], slides: &[usize]) -> InstalledUse {
    InstalledUse {
        family: family.to_string(),
        face: family.to_string(),
        file,
        slides: slides.to_vec(),
    }
}
