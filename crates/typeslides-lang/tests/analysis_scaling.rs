//! The language server's analysis of one edit, with the layout report and the deck context
//! wanted, reads again only the slide the edit wrote: as many slides in a deck ten times larger.

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use typecore_doc::{Changed, Files};
use typecore_font::AppFonts;
use typecore_lang::Wants;
use typeslides_doc::{ENTRY, read_folder};
use typeslides_lang::{Analyser, analyse};

/// A deck of `count` slides on the quarterly deck's master, each in its own module.
fn synthetic(count: usize) -> Files {
    let base =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let mut files: Files = base
        .into_iter()
        .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
        .collect();
    let mut imports = String::new();
    let mut calls = String::new();
    for i in 0..count {
        imports.push_str(&format!("import Slide{i} from \"./slides/s{i}\";\n"));
        calls.push_str(&format!("    <Slide{i} />\n"));
        files.insert(format!("slides/s{i}.tsx"), slide(i, "text").into_bytes());
    }
    let deck = format!(
        "import {{ Presentation }} from \"@typeslides/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n{calls}  </Presentation>\n);\n"
    );
    files.insert(ENTRY.into(), deck.into_bytes());
    files
}

fn slide(i: usize, word: &str) -> String {
    format!(
        r#"import {{ P, Placeholder, R, Shape, Slide, Title }} from "@typeslides/components";

export default function Slide{i}() {{
  return (
    <Slide layout="title-content" key="s{i}">
      <Title>Slide {i}</Title>
      <Placeholder key="body" type="body" idx={{1}}>
        <P>First point of slide {i} with <R bold>{word}</R></P>
        <P level={{1}}>Second point</P>
      </Placeholder>
      <Shape key="a" geometry="rect" frame={{{{ x: "2cm", y: "12cm", width: "8cm", height: "3cm" }}}}>
        <P><R>Box A {i}</R></P>
      </Shape>
    </Slide>
  );
}}
"#
    )
}

const ALL: Wants = Wants {
    layout: true,
    context: true,
};

/// The time of each of `rounds` analyses of an edit of the middle slide of `count` slides.
fn edits(count: usize, rounds: usize, fonts: &Arc<AppFonts>) -> Vec<Duration> {
    let mut files = synthetic(count);
    let mut analyser = Analyser::default();
    analyser.analyse(&Changed::All, &files, ENTRY, Some(fonts), ALL);
    let path = format!("slides/s{}.tsx", count / 2);
    (0..rounds)
        .map(|round| {
            files.insert(
                path.clone(),
                slide(count / 2, &format!("edit{round}")).into_bytes(),
            );
            let changed = Changed::Files(BTreeSet::from([path.clone()]));
            let start = Instant::now();
            let analysis = analyser.analyse(&changed, &files, ENTRY, Some(fonts), ALL);
            let took = start.elapsed();
            assert!(analysis.layout.is_some() && analysis.context.is_some());
            took
        })
        .collect()
}

/// One analysed edit writes the slide it changed alone to read what the deck context counts
/// of its slides, at 50 slides and at 500, and answers what an analysis of the whole deck
/// answers.
#[test]
fn one_analysed_edit_writes_the_slide_it_changed_alone() {
    let fonts = common::app_fonts();
    for count in [50, 500] {
        let mut files = synthetic(count);
        let mut analyser = Analyser::default();
        analyser.analyse(&Changed::All, &files, ENTRY, Some(&fonts), ALL);
        let path = format!("slides/s{}.tsx", count / 2);
        for round in 0..3 {
            files.insert(
                path.clone(),
                slide(count / 2, &format!("edit{round}")).into_bytes(),
            );
            let before = analyser.slides_written();
            let changed = Changed::Files(BTreeSet::from([path.clone()]));
            let memoized = analyser.analyse(&changed, &files, ENTRY, Some(&fonts), ALL);
            assert_eq!(analyser.slides_written() - before, 1, "{count} slides");
            if round == 2 {
                let whole = analyse(&files, ENTRY, Some(&fonts), ALL);
                assert_eq!(memoized.layout, whole.layout, "{count} slides");
                assert_eq!(memoized.context, whole.context, "{count} slides");
            }
        }
    }
}

/// The time of one analysis of an edit at the slide counts `EDIT_COUNTS` names; run with
/// `--ignored`.
#[test]
#[ignore = "a measurement, printed"]
fn one_analysed_edit_takes() {
    let fonts = common::app_fonts();
    let rounds = std::env::var("EDIT_ROUNDS")
        .ok()
        .and_then(|r| r.parse().ok())
        .unwrap_or(10);
    let counts: Vec<usize> = std::env::var("EDIT_COUNTS")
        .ok()
        .map(|c| c.split(',').filter_map(|n| n.parse().ok()).collect())
        .unwrap_or(vec![20, 200, 400]);
    for count in counts {
        let times: Vec<String> = edits(count, rounds, &fonts)
            .iter()
            .map(|t| format!("{:.1}ms", t.as_secs_f64() * 1000.0))
            .collect();
        println!("{count} slides: {}", times.join(" "));
    }
}
