//! A slide standing where it stood, written as it was, is taken from the build before without
//! being compared with it, and the memoized build still equals the full build when the deck
//! around it changes: a chart added before it renumbers its charts, a comment author added
//! before it renumbers its authors, slides inserted, removed and moved, keyed or not, in
//! sections or not, a build that fails and the fix after it.

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_doc::Work;
use typecore_font::AppFonts;
use typeslides_doc::{ENTRY, Memo, build, read_folder};

/// What a slide of the synthetic deck holds besides its title and body.
#[derive(Clone, Copy)]
enum Extra {
    Plain,
    Chart,
    Comment,
}

/// The module of slide `i`: keyed `s<i>` when `keyed`, holding `extra`, its body saying
/// `word`.
fn slide(i: usize, keyed: bool, extra: Extra, word: &str) -> String {
    let key = if keyed {
        format!(" key=\"s{i}\"")
    } else {
        String::new()
    };
    let extra = match extra {
        Extra::Plain => String::new(),
        Extra::Chart => format!(
            r#"
      <BarChart
        key="chart"
        frame={{{{ x: "2cm", y: "10cm", width: "10cm", height: "6cm" }}}}
        categories={{["a", "b"]}}
        series={{[{{ name: "s{i}", values: [{i}, 2] }}]}}
      />"#
        ),
        Extra::Comment => format!(
            r#"
      <Comment key="note" author="Author {i}" initials="A{i}" created="2026-10-01T09:00:00.000" pos={{{{ x: "20cm", y: "5cm" }}}}>
        Comment on slide {i}
      </Comment>"#
        ),
    };
    format!(
        r#"import {{ BarChart, Comment, P, Placeholder, Slide, Title }} from "@typeslides/components";

export default function Slide{i}() {{
  return (
    <Slide layout="title-content"{key}>
      <Title>Slide {i}</Title>
      <Placeholder key="body" type="body" idx={{1}}>
        <P>Point of slide {i}: {word}</P>
      </Placeholder>{extra}
    </Slide>
  );
}}
"#
    )
}

/// The extra of slide `i` in the deck as first written: charts and comments on some slides.
fn extra_of(i: usize) -> Extra {
    match i % 3 {
        1 => Extra::Chart,
        2 => Extra::Comment,
        _ => Extra::Plain,
    }
}

/// The deck entry calling the slides `order` (module indexes), in two sections when
/// `sections`.
fn entry(order: &[usize], sections: bool) -> Vec<u8> {
    let modules: BTreeSet<usize> = order.iter().copied().collect();
    let imports: String = modules
        .iter()
        .map(|i| format!("import Slide{i} from \"./slides/s{i}\";\n"))
        .collect();
    let half = order.len() / 2;
    let mut calls = String::new();
    for (n, i) in order.iter().enumerate() {
        if sections && n == 0 {
            calls.push_str("    <Section name=\"First\">\n");
        }
        if sections && n == half {
            calls.push_str("    </Section>\n    <Section name=\"Second\">\n");
        }
        calls.push_str(&format!("    <Slide{i} />\n"));
    }
    if sections && !order.is_empty() {
        calls.push_str("    </Section>\n");
    }
    format!(
        "import {{ Presentation, Section }} from \"@typeslides/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n{calls}  </Presentation>\n);\n"
    )
    .into_bytes()
}

/// A deck of `count` slide modules on the quarterly deck's master, called in order.
fn synthetic(count: usize, keyed: bool, sections: bool) -> Files {
    let base =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let mut files: Files = base
        .into_iter()
        .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
        .collect();
    for i in 0..count {
        files.insert(
            format!("slides/s{i}.tsx"),
            slide(i, keyed, extra_of(i), "first").into_bytes(),
        );
    }
    let order: Vec<usize> = (0..count).collect();
    files.insert(ENTRY.into(), entry(&order, sections));
    files
}

/// Whether a memoized build and a full build of the same files are the same.
fn same(a: &Result<Built, DocError>, b: &Result<Built, DocError>) -> bool {
    match (a, b) {
        (Ok(a), Ok(b)) => a == b,
        (Err(DocError::Model(a)), Err(DocError::Model(b))) => a == b,
        (Err(a), Err(b)) => a.to_string() == b.to_string(),
        _ => false,
    }
}

/// What one memoized build did: slides built, taken, and compared with the build before.
#[derive(Debug, PartialEq, Eq)]
struct Did {
    built: u64,
    reused: u64,
    compared: u64,
}

/// Builds `files` through `memo` as told `changed`, checks the build equals the full build,
/// and answers what the registry did.
fn step(
    memo: &mut Memo,
    files: &Files,
    fonts: &Arc<AppFonts>,
    changed: &[String],
    label: &str,
) -> Did {
    let changed = Changed::Files(changed.iter().cloned().collect());
    let before: Work = memo.work();
    let kept = memo.build(files, ENTRY, Some(fonts), &changed);
    let full = build(files, ENTRY, Some(fonts));
    assert!(
        same(&kept, &full),
        "{label}: the memoized build differs from the full build:\n{:#?}\n{:#?}",
        kept.as_ref()
            .map(|b| &b.diagnostics)
            .map_err(|e| e.to_string()),
        full.as_ref()
            .map(|b| &b.diagnostics)
            .map_err(|e| e.to_string()),
    );
    let after = memo.work();
    Did {
        built: after.parts.parts_built - before.parts.parts_built,
        reused: after.parts.parts_reused - before.parts.parts_reused,
        compared: after.parts.parts_compared - before.parts.parts_compared,
    }
}

fn module(i: usize) -> String {
    format!("slides/s{i}.tsx")
}

/// Runs the edits on a deck of 8 slides, keyed or not, in sections or not, checking each
/// memoized build against the full build.
fn edits(keyed: bool, sections: bool) {
    let fonts = common::app_fonts();
    let count = 8;
    let mut files = synthetic(count, keyed, sections);
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the synthetic deck builds");
    let what = format!("keyed {keyed}, sections {sections}");

    // One slide's text: that slide alone is compared and built.
    files.insert(
        module(5),
        slide(5, keyed, extra_of(5), "second").into_bytes(),
    );
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &[module(5)],
        &format!("{what}, one slide's text"),
    );
    assert_eq!(
        did,
        Did {
            built: 1,
            reused: 7,
            compared: 1
        },
        "{what}"
    );

    // A chart added to the first slide moves the charts of every slide after it.
    files.insert(
        module(0),
        slide(0, keyed, Extra::Chart, "first").into_bytes(),
    );
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &[module(0)],
        &format!("{what}, a chart added first"),
    );
    assert_eq!(did.built + did.reused, count as u64, "{what}");

    // A comment author added to the first slide moves the authors of every slide after it.
    files.insert(
        module(0),
        slide(0, keyed, Extra::Comment, "first").into_bytes(),
    );
    step(
        &mut memo,
        &files,
        &fonts,
        &[module(0)],
        &format!("{what}, a comment author added first"),
    );

    // A slide inserted first, then one removed from the middle, then two swapped.
    files.insert(module(8), slide(8, keyed, Extra::Chart, "new").into_bytes());
    let mut order: Vec<usize> = std::iter::once(8).chain(0..count).collect();
    files.insert(ENTRY.into(), entry(&order, sections));
    step(
        &mut memo,
        &files,
        &fonts,
        &[module(8), ENTRY.into()],
        &format!("{what}, a slide inserted first"),
    );
    order.retain(|i| *i != 3);
    files.insert(ENTRY.into(), entry(&order, sections));
    step(
        &mut memo,
        &files,
        &fonts,
        &[ENTRY.into()],
        &format!("{what}, a slide removed"),
    );
    order.swap(1, 5);
    files.insert(ENTRY.into(), entry(&order, sections));
    step(
        &mut memo,
        &files,
        &fonts,
        &[ENTRY.into()],
        &format!("{what}, two slides swapped"),
    );

    // A slide naming no layout the master has fails the build; the fix builds again.
    let good = files[&module(6)].clone();
    let broken = String::from_utf8(good.clone())
        .unwrap()
        .replace("layout=\"title-content\"", "layout=\"no-such-layout\"");
    files.insert(module(6), broken.into_bytes());
    step(
        &mut memo,
        &files,
        &fonts,
        &[module(6)],
        &format!("{what}, a failing build"),
    );
    files.insert(module(6), good);
    step(
        &mut memo,
        &files,
        &fonts,
        &[module(6)],
        &format!("{what}, the fix"),
    );

    // Once nothing moves, an edit compares one slide again.
    files.insert(
        module(2),
        slide(2, keyed, extra_of(2), "third").into_bytes(),
    );
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &[module(2)],
        &format!("{what}, one slide's text again"),
    );
    assert_eq!((did.built, did.compared), (1, 1), "{what}");
}

#[test]
fn keyed_slides_in_one_list() {
    edits(true, false);
}

#[test]
fn keyed_slides_in_sections() {
    edits(true, true);
}

#[test]
fn slides_with_no_key_in_one_list() {
    edits(false, false);
}

#[test]
fn slides_with_no_key_in_sections() {
    edits(false, true);
}
