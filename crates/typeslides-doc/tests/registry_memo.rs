//! The registry's memo equals the full build on every kind of edit, provenance included
//! (diagnostic sites, shape sites, plan keys), and builds again only what an edit reaches: the
//! slides an edit changes, the master it changes, and no slide whose node moved without
//! changing.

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
use typeslides_doc::{DeckModel, ENTRY, Memo, SlidesWork, build, read_folder};

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

/// `files` with `from` replaced by `to` in `path`, once.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

fn changed(paths: &[&str]) -> Changed {
    Changed::Files(
        paths
            .iter()
            .map(|p| (*p).to_string())
            .collect::<BTreeSet<_>>(),
    )
}

/// What one memoized build did in the registry.
#[derive(Debug, PartialEq, Eq)]
struct Did {
    built: u64,
    reused: u64,
    moved: u64,
    masters_built: u64,
    masters_reused: u64,
    /// Root grandchildren (slides, slide layouts) expanded, and taken.
    expanded: u64,
    expansions_reused: u64,
    /// Root grandchildren whose expansion was taken with its positions moved.
    expansions_moved: u64,
    /// Slides whose checks over the built deck, placeholders included, were taken.
    checks_reused: u64,
}

fn did((a, a_slides): (Work, SlidesWork), (b, b_slides): (Work, SlidesWork)) -> Did {
    Did {
        built: b.parts.parts_built - a.parts.parts_built,
        reused: b.parts.parts_reused - a.parts.parts_reused,
        moved: b.parts.parts_moved - a.parts.parts_moved,
        masters_built: b_slides.masters_built - a_slides.masters_built,
        masters_reused: b_slides.masters_reused - a_slides.masters_reused,
        expanded: b_slides.subtrees_expanded - a_slides.subtrees_expanded,
        expansions_reused: b_slides.subtrees_reused - a_slides.subtrees_reused,
        expansions_moved: b_slides.subtrees_moved - a_slides.subtrees_moved,
        checks_reused: b_slides.slide_checks_reused - a_slides.slide_checks_reused,
    }
}

/// Whether a memoized build and a full build of the same files are the same: the same deck,
/// layout, diagnostics, sites and plan, or the same findings.
fn same(a: &Result<Built, DocError>, b: &Result<Built, DocError>) -> bool {
    match (a, b) {
        (Ok(a), Ok(b)) => a == b,
        (Err(DocError::Model(a)), Err(DocError::Model(b))) => a == b,
        _ => false,
    }
}

/// Builds `files` through `memo`, checks the build equals the full build of the same files,
/// and answers what the registry did.
fn step(memo: &mut Memo, files: &Files, fonts: &Arc<AppFonts>, changed: &Changed) -> Did {
    let before = common::counts(memo);
    let kept = memo.build(files, ENTRY, Some(fonts), changed);
    let full = build(files, ENTRY, Some(fonts));
    assert!(
        same(&kept, &full),
        "the memoized build differs from the full build:\n{:#?}\n{:#?}",
        kept.as_ref()
            .map(|b| &b.diagnostics)
            .map_err(|e| e.to_string()),
        full.as_ref()
            .map(|b| &b.diagnostics)
            .map_err(|e| e.to_string()),
    );
    did(before, common::counts(memo))
}

/// A memo that has built `files` once.
fn first(files: &Files, fonts: &Arc<AppFonts>) -> (Memo, u64) {
    let mut memo = Memo::default();
    let did = step(&mut memo, files, fonts, &Changed::All);
    assert_eq!(did.reused, 0);
    (memo, did.built)
}

/// A slide module, `slides/extra.tsx`, whose slide has `key` and holds `body`.
fn extra_slide(key: &str, body: &str) -> Vec<u8> {
    format!(
        r#"import {{ Shape, Slide, SmartArt, Title }} from "@typeslides/components";

export default function Extra() {{
  return (
    <Slide layout="title-content" key="{key}">
      <Title>Extra</Title>{body}
    </Slide>
  );
}}
"#
    )
    .into_bytes()
}

/// The quarterly deck with a slide of its own module, `slides/extra.tsx`, holding `body`,
/// imported and called in `deck.tsx` before the element `before`.
fn with_slide(files: &Files, before: &str, body: &str) -> Files {
    let mut files = files.clone();
    files.insert("slides/extra.tsx".into(), extra_slide("extra", body));
    edit(
        &mut files,
        "deck.tsx",
        "import Summary from \"./slides/summary\";",
        "import Summary from \"./slides/summary\";\nimport Extra from \"./slides/extra\";",
    );
    edit(
        &mut files,
        "deck.tsx",
        before,
        &format!("<Extra />\n      {before}"),
    );
    files
}

/// The quarterly deck with the slides of its second section listed as values, as the
/// feature deck's sections list theirs: each slide's call is written once in `slides/list.tsx`
/// and the section holds the array `deck.tsx` names them in, so a slide put into the array
/// or moved in it changes no line or column any other slide was written or called at, and
/// only the indexes of the keyed slides after it.
fn listed() -> Files {
    let mut files = quarterly();
    files.insert(
        "slides/list.tsx".into(),
        br#"import Results from "./results";
import Charts from "./charts";
import Media from "./media";
import Plan from "./plan";
import Motion from "./motion";
import Summary from "./summary";

export const results = <Results />;
export const charts = <Charts />;
export const media = <Media />;
export const plan = <Plan />;
export const motion = <Motion />;
export const summary = <Summary />;
"#
        .to_vec(),
    );
    edit(
        &mut files,
        "deck.tsx",
        "import Summary from \"./slides/summary\";",
        "import { results, charts, media, plan, motion, summary } from \"./slides/list\";",
    );
    edit(
        &mut files,
        "deck.tsx",
        "      <Results />\n      <Charts />\n      <Media />\n      <Plan />\n      <Motion />\n      <Summary />\n",
        "      {[results, charts, media, plan, motion, summary]}\n",
    );
    files
}

/// `listed` deck files with the slide of `slides/extra.tsx`, keyed `key`, put into the
/// section's array after the results slide, every line written where it was.
fn listed_with(files: &Files, key: &str) -> Files {
    let mut files = files.clone();
    files.insert("slides/extra.tsx".into(), extra_slide(key, ""));
    edit(
        &mut files,
        "slides/list.tsx",
        "import Results from \"./results\";",
        "import Results from \"./results\"; import Extra from \"./extra\";",
    );
    let list = String::from_utf8(files["slides/list.tsx"].clone()).unwrap();
    files.insert(
        "slides/list.tsx".into(),
        format!("{list}export const extra = <Extra />;\n").into_bytes(),
    );
    edit(
        &mut files,
        "deck.tsx",
        "{ results, charts",
        "{ results, extra, charts",
    );
    edit(
        &mut files,
        "deck.tsx",
        "[results, charts",
        "[results, extra, charts",
    );
    files
}

const LISTED: [&str; 3] = ["deck.tsx", "slides/list.tsx", "slides/extra.tsx"];

/// `slides/extra.tsx` importing `name` from the components as well.
fn edit_import(files: &mut Files, name: &str) {
    edit(
        files,
        "slides/extra.tsx",
        "import { Shape,",
        &format!("import {{ {name}, Shape,"),
    );
}

/// The quarterly deck's grandchildren of its root: the master's theme, shapes and slide
/// layout, and the slides of its sections.
const GRANDCHILDREN: u64 = 14;

const DECK: [&str; 2] = ["deck.tsx", "slides/extra.tsx"];

#[test]
fn a_slide_edit_builds_that_slide_alone() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let (mut memo, slides) = first(&files, &fonts);
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약 정리</Title>",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/summary.tsx"]));
    assert_eq!(
        did,
        Did {
            built: 1,
            reused: slides - 1,
            moved: 0,
            masters_built: 0,
            masters_reused: 1,
            expanded: 1,
            expansions_reused: GRANDCHILDREN - 1,
            expansions_moved: 0,
            checks_reused: slides - 1,
        }
    );
}

#[test]
fn a_line_added_above_the_calls_moves_every_slide_and_expansion_and_builds_none() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let (mut memo, slides) = first(&files, &fonts);
    edit(
        &mut files,
        "deck.tsx",
        "import Cover",
        "// The cover.\nimport Cover",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
    assert_eq!(
        did,
        Did {
            built: 0,
            reused: slides,
            moved: slides,
            masters_built: 0,
            masters_reused: 1,
            expanded: 0,
            expansions_reused: GRANDCHILDREN,
            expansions_moved: GRANDCHILDREN,
            checks_reused: slides,
        }
    );
}

#[test]
fn an_inserted_slide_is_the_one_slide_built_and_a_removed_one_builds_none() {
    let fonts = common::app_fonts();
    let original = quarterly();
    let (mut memo, slides) = first(&original, &fonts);
    // Before the charts slide: every slide after it moves to the next index.
    let files = with_slide(&original, "<Charts />", "");
    let did = step(&mut memo, &files, &fonts, &changed(&DECK));
    assert_eq!((did.built, did.reused, did.masters_built), (1, slides, 0));
    // Its import moves every call after it a line down: every other unit is taken where it
    // stands now, and the one put in is the one expanded.
    assert_eq!(
        (did.expanded, did.expansions_reused, did.expansions_moved),
        (1, GRANDCHILDREN, GRANDCHILDREN)
    );
    let did = step(&mut memo, &original, &fonts, &changed(&DECK));
    assert_eq!((did.built, did.reused, did.masters_built), (0, slides, 0));
    assert_eq!(
        (did.expanded, did.expansions_reused, did.expansions_moved),
        (0, GRANDCHILDREN, GRANDCHILDREN)
    );
}

#[test]
fn a_reorder_builds_no_slide() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let (mut memo, slides) = first(&files, &fonts);
    // The slides with chart parts, comments and tags change places with their neighbours.
    edit(
        &mut files,
        "deck.tsx",
        "      <Results />\n      <Charts />\n",
        "      <Charts />\n      <Results />\n",
    );
    edit(
        &mut files,
        "deck.tsx",
        "      <Plan />\n      <Motion />\n",
        "      <Motion />\n      <Plan />\n",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
    assert_eq!((did.built, did.reused), (0, slides));
}

/// A slide moved into another section stands at another element path, and the creation ids
/// of its elements are made from their paths below the slide: the slide taken from the build
/// before has the creation ids the full build gives it.
#[test]
fn a_slide_moved_into_another_section_keeps_the_creation_ids_of_the_full_build() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let (mut memo, slides) = first(&files, &fonts);
    edit(
        &mut files,
        "deck.tsx",
        "      <Cover />\n    </Section>\n    <Section name=\"실적\">\n      <Results />\n",
        "      <Cover />\n      <Results />\n    </Section>\n    <Section name=\"실적\">\n",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
    assert_eq!(did.built + did.reused, slides);
}

/// The slides of a deck listed in one list, wrapped in a new section by one edit that also
/// lists a section written in a new module, with a new slide of its own module: every slide
/// listed before stands at another element path, and the slides taken from the build before
/// have the creation ids the full build gives them.
#[test]
fn slides_wrapped_in_a_new_section_beside_one_from_a_new_module_build_as_the_full_build() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    edit(
        &mut files,
        "deck.tsx",
        "    <Section name=\"개요\">\n      <Cover />\n    </Section>\n    <Section name=\"실적\">\n",
        "      <Cover />\n",
    );
    edit(
        &mut files,
        "deck.tsx",
        "      <Summary />\n    </Section>\n",
        "      <Summary />\n",
    );
    let (mut memo, slides) = first(&files, &fonts);
    // One edit, as an editor writes it: the list wrapped, the new modules added.
    edit(
        &mut files,
        "deck.tsx",
        "import Summary from \"./slides/summary\";\n",
        "import Summary from \"./slides/summary\";\nimport { part } from \"./slides/part\";\n",
    );
    edit(
        &mut files,
        "deck.tsx",
        "    <CorporateMaster />\n      <Cover />\n",
        "    <CorporateMaster />\n    <Section name=\"앞\">\n      <Cover />\n",
    );
    edit(
        &mut files,
        "deck.tsx",
        "      <Summary />\n",
        "      <Summary />\n    </Section>\n    {part}\n",
    );
    files.insert(
        "slides/five.tsx".into(),
        b"import { Slide, Title } from \"@typeslides/components\";\n\nexport default function Five() {\n  return (\n    <Slide layout=\"title-content\" key=\"five\">\n      <Title>Five</Title>\n    </Slide>\n  );\n}\n"
            .to_vec(),
    );
    files.insert(
        "slides/part.tsx".into(),
        b"import { Section } from \"@typeslides/components\";\nimport Five from \"./five\";\n\nexport const part = (\n  <Section name=\"Back\">\n    <Five />\n  </Section>\n);\n"
            .to_vec(),
    );
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["deck.tsx", "slides/five.tsx", "slides/part.tsx"]),
    );
    // The new slide is built; the wrapped slides are taken from the build before.
    assert_eq!(did.built + did.reused, slides + 1, "{did:?}");
    assert!(did.reused > 0, "{did:?}");
}

#[test]
fn a_slide_put_before_keyed_siblings_expands_its_own_subtree_and_moves_no_sibling() {
    let fonts = common::app_fonts();
    let original = listed();
    let (mut memo, slides) = first(&original, &fonts);
    // Five keyed slides stand after the one put in, each one index further on.
    let files = listed_with(&original, "extra");
    let did = step(&mut memo, &files, &fonts, &changed(&LISTED));
    assert_eq!(
        did,
        Did {
            built: 1,
            reused: slides,
            moved: 0,
            masters_built: 0,
            masters_reused: 1,
            expanded: 1,
            expansions_reused: GRANDCHILDREN,
            expansions_moved: 0,
            checks_reused: slides,
        }
    );
    let did = step(&mut memo, &original, &fonts, &changed(&LISTED));
    assert_eq!(
        did,
        Did {
            built: 0,
            reused: slides,
            moved: 0,
            masters_built: 0,
            masters_reused: 1,
            expanded: 0,
            expansions_reused: GRANDCHILDREN,
            expansions_moved: 0,
            checks_reused: slides,
        }
    );
}

#[test]
fn keyed_siblings_put_in_another_order_expand_and_move_nothing() {
    let fonts = common::app_fonts();
    let mut files = listed();
    let (mut memo, slides) = first(&files, &fonts);
    edit(
        &mut files,
        "deck.tsx",
        "[results, charts, media, plan, motion, summary]",
        "[charts, results, media, motion, plan, summary]",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
    assert_eq!(
        did,
        Did {
            built: 0,
            reused: slides,
            moved: 0,
            masters_built: 0,
            masters_reused: 1,
            expanded: 0,
            expansions_reused: GRANDCHILDREN,
            expansions_moved: 0,
            checks_reused: slides,
        }
    );
}

#[test]
fn siblings_with_one_key_are_expanded_again() {
    let fonts = common::app_fonts();
    // The extra slide states the charts slide's key: the two stand at one path.
    let mut files = listed_with(&listed(), "charts");
    let Err(DocError::Model(findings)) = build(&files, ENTRY, Some(&fonts)) else {
        panic!("the deck with two slides keyed charts fails");
    };
    assert!(
        findings.iter().any(|d| d.code.as_str() == "key-duplicate"),
        "the shared key is reported: {findings:#?}"
    );
    let (mut memo, _) = first(&files, &fonts);
    // The two change places: each expands to its own tree, never the other's.
    edit(
        &mut files,
        "deck.tsx",
        "[results, extra, charts",
        "[results, charts, extra",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
    assert_eq!(
        (did.expanded, did.expansions_reused),
        (2, GRANDCHILDREN - 1)
    );
    edit(
        &mut files,
        "deck.tsx",
        "[results, charts, extra",
        "[results, extra, charts",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
    assert_eq!(
        (did.expanded, did.expansions_reused),
        (2, GRANDCHILDREN - 1)
    );
}

/// The quarterly deck with two layouts on one key, `alt`, with ids `alt-a` and `alt-b`. Each
/// is written once in `masters/alt.tsx` and the master holds the array they are in, so putting
/// them in the other order changes no position either was written at.
fn with_alt_layouts() -> Files {
    let mut files = quarterly();
    files.insert(
        "masters/alt.tsx".into(),
        br#"import { Layout } from "@typeslides/components";

export const altA = <Layout key="alt" id="alt-a" name="A" type="blank" />;
export const altB = <Layout key="alt" id="alt-b" name="B" type="blank" />;
"#
        .to_vec(),
    );
    edit(
        &mut files,
        "masters/corporate.tsx",
        "import { corporateTheme }",
        "import { altA, altB } from \"./alt\";\nimport { corporateTheme }",
    );
    edit(
        &mut files,
        "masters/corporate.tsx",
        "      </Layout>\n",
        "      </Layout>\n      {[altA, altB]}\n",
    );
    files
}

const ALT: [&str; 2] = ["masters/corporate.tsx", "masters/alt.tsx"];

/// The grandchildren of the root of `with_alt_layouts`: the quarterly deck's and the two
/// layouts.
const ALT_GRANDCHILDREN: u64 = GRANDCHILDREN + 2;

#[test]
fn layouts_on_one_key_are_reported_and_never_kept_by_the_expansion_memo() {
    let fonts = common::app_fonts();
    let mut files = with_alt_layouts();
    let Err(DocError::Model(findings)) = build(&files, ENTRY, Some(&fonts)) else {
        panic!("the deck with two layouts keyed alt fails");
    };
    let duplicates: Vec<_> = findings
        .iter()
        .filter(|d| d.code.as_str() == "key-duplicate")
        .collect();
    assert_eq!(duplicates.len(), 1, "{findings:#?}");
    let (mut memo, _) = first(&files, &fonts);
    // The two change places: each expands to its own tree, never the other's, whichever
    // of them the memo would hold.
    edit(
        &mut files,
        "masters/corporate.tsx",
        "{[altA, altB]}",
        "{[altB, altA]}",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&ALT));
    assert_eq!(
        (did.expanded, did.expansions_reused),
        (2, ALT_GRANDCHILDREN - 2)
    );
    edit(
        &mut files,
        "masters/corporate.tsx",
        "{[altB, altA]}",
        "{[altA, altB]}",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&ALT));
    assert_eq!(
        (did.expanded, did.expansions_reused),
        (2, ALT_GRANDCHILDREN - 2)
    );
    // An edit to either one: the memoized build equals the full build (`step` checks it),
    // and both expand again.
    for (from, to) in [
        (r#"name="A""#, r#"name="A2""#),
        (r#"name="B""#, r#"name="B2""#),
    ] {
        edit(&mut files, "masters/alt.tsx", from, to);
        let did = step(&mut memo, &files, &fonts, &changed(&["masters/alt.tsx"]));
        assert_eq!(
            (did.expanded, did.expansions_reused),
            (2, ALT_GRANDCHILDREN - 2)
        );
    }
    // A slide edit takes the master from the last build, with its finding.
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약 정리</Title>",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/summary.tsx"]));
    assert_eq!((did.masters_built, did.masters_reused), (0, 1));
    // Giving the second layout a key of its own builds the master again and the deck builds.
    edit(
        &mut files,
        "masters/alt.tsx",
        r#"key="alt" id="alt-b""#,
        r#"key="alt-b" id="alt-b""#,
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["masters/alt.tsx"]));
    assert_eq!((did.masters_built, did.masters_reused), (1, 0));
    assert!(build(&files, ENTRY, Some(&fonts)).is_ok());
}

/// The quarterly deck with a second master, both on one JSX key, `main`, and each with a slide
/// layout and a theme at one path under it. The two are written once in `masters/two.tsx` and
/// the deck holds the array they are in, so putting them in the other order changes no
/// position either was written at.
fn with_two_masters() -> Files {
    let mut files = quarterly();
    edit(
        &mut files,
        "masters/corporate.tsx",
        "<Master id=\"corporate\"",
        "<Master key=\"main\" id=\"corporate\"",
    );
    edit(
        &mut files,
        "masters/corporate.tsx",
        "<Layout id=\"title-content\"",
        "<Layout key=\"content\" id=\"title-content\"",
    );
    files.insert(
        "masters/two.tsx".into(),
        br#"import { Layout, Master, Theme } from "@typeslides/components";
import { CorporateMaster } from "./corporate";
import { corporateTheme } from "../theme";

export const first = <CorporateMaster />;
export const second = (
  <Master key="main" id="second">
    <Theme {...corporateTheme} />
    <Layout key="content" id="second-content" name="B" type="blank" />
  </Master>
);
"#
        .to_vec(),
    );
    edit(
        &mut files,
        "deck.tsx",
        "import { CorporateMaster } from \"./masters/corporate\";",
        "import { first, second } from \"./masters/two\";",
    );
    edit(
        &mut files,
        "deck.tsx",
        "    <CorporateMaster />\n",
        "    {[first, second]}\n",
    );
    files
}

const TWO: [&str; 2] = ["deck.tsx", "masters/two.tsx"];

/// The grandchildren of the root of `with_two_masters`: the quarterly deck's and the second
/// master's theme and slide layout.
const TWO_GRANDCHILDREN: u64 = GRANDCHILDREN + 2;

/// The findings of `files` among the key duplicates, which the build must refuse.
fn key_duplicates(files: &Files, fonts: &Arc<AppFonts>) -> Vec<String> {
    let Err(DocError::Model(findings)) = build(files, ENTRY, Some(fonts)) else {
        panic!("the deck with two masters keyed main fails");
    };
    findings
        .iter()
        .filter(|d| d.code.as_str() == "key-duplicate")
        .map(|d| format!("{d:?}"))
        .collect()
}

#[test]
fn masters_on_one_key_are_reported_and_never_kept_by_the_expansion_memo() {
    let fonts = common::app_fonts();
    let mut files = with_two_masters();
    assert_eq!(key_duplicates(&files, &fonts).len(), 1);
    let (mut memo, _) = first(&files, &fonts);
    // The two change places: the theme and the slide layout under each stand at one path,
    // and each expands to its own tree, never the other's, whichever of them the memo would
    // hold.
    edit(
        &mut files,
        "deck.tsx",
        "{[first, second]}",
        "{[second, first]}",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&TWO));
    assert_eq!(
        (did.expanded, did.expansions_reused),
        (4, TWO_GRANDCHILDREN - 4)
    );
    edit(
        &mut files,
        "deck.tsx",
        "{[second, first]}",
        "{[first, second]}",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&TWO));
    assert_eq!(
        (did.expanded, did.expansions_reused),
        (4, TWO_GRANDCHILDREN - 4)
    );
    // An edit to either one's slide layout: the memoized build equals the full build (`step`
    // checks it), and both layouts expand again.
    for (from, to) in [
        (r#"name="제목 및 내용""#, r#"name="제목 및 내용 2""#),
        (r#"name="B""#, r#"name="B2""#),
    ] {
        let path = if from.contains('B') {
            "masters/two.tsx"
        } else {
            "masters/corporate.tsx"
        };
        edit(&mut files, path, from, to);
        let did = step(&mut memo, &files, &fonts, &changed(&[path]));
        assert_eq!(
            (did.expanded, did.expansions_reused),
            (4, TWO_GRANDCHILDREN - 4)
        );
    }
    // A slide edit takes both masters from the last build, with the finding.
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약 정리</Title>",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/summary.tsx"]));
    assert_eq!((did.masters_built, did.masters_reused), (0, 2));
}

#[test]
fn a_master_key_is_checked_again_whichever_master_the_memo_takes() {
    let fonts = common::app_fonts();
    let mut files = with_two_masters();
    let (mut memo, _) = first(&files, &fonts);
    // The first master takes a key of its own: the second, unchanged and taken from the
    // memo, is no longer a duplicate, and the deck builds.
    edit(
        &mut files,
        "masters/corporate.tsx",
        "<Master key=\"main\"",
        "<Master key=\"alone\"",
    );
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["masters/corporate.tsx"]),
    );
    assert_eq!((did.masters_built, did.masters_reused), (1, 1));
    assert!(build(&files, ENTRY, Some(&fonts)).is_ok());
    // It takes the second's key again: the second is taken from the memo, as the build that
    // found nothing built it, and is reported.
    edit(
        &mut files,
        "masters/corporate.tsx",
        "<Master key=\"alone\"",
        "<Master key=\"main\"",
    );
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["masters/corporate.tsx"]),
    );
    assert_eq!((did.masters_built, did.masters_reused), (1, 1));
    assert_eq!(key_duplicates(&files, &fonts).len(), 1);
    // The second takes a key of its own: the first is taken from the memo and no one is
    // reported.
    edit(
        &mut files,
        "masters/two.tsx",
        "<Master key=\"main\"",
        "<Master key=\"other\"",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["masters/two.tsx"]));
    assert_eq!((did.masters_built, did.masters_reused), (1, 1));
    assert!(build(&files, ENTRY, Some(&fonts)).is_ok());
}

#[test]
fn a_master_or_layout_edit_builds_the_master_and_checks_the_slides_whose_layout_changed() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let (mut memo, slides) = first(&files, &fonts);
    // The master's own shape: the slides take their parts, and their checks, since no
    // slide's layout changed.
    edit(
        &mut files,
        "masters/corporate.tsx",
        r#"<Shape key="date" placeholder={{ type: "dt", idx: 10 }}
             frame={{ x: "1.27cm""#,
        r#"<Shape key="date" placeholder={{ type: "dt", idx: 10 }}
             frame={{ x: "1.5cm""#,
    );
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["masters/corporate.tsx"]),
    );
    assert_eq!(
        did,
        Did {
            built: 0,
            reused: slides,
            moved: 0,
            masters_built: 1,
            masters_reused: 0,
            expanded: 1,
            expansions_reused: GRANDCHILDREN - 1,
            expansions_moved: 0,
            checks_reused: slides,
        }
    );
    // The layout loses the date placeholder the summary slide's DateTime pairs with: a slide's
    // placeholders take their indexes from the layout's, so every slide on it is built again.
    edit(
        &mut files,
        "masters/corporate.tsx",
        "        <Shape key=\"date\" placeholder={{ type: \"dt\", idx: 10 }} />\n",
        "",
    );
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["masters/corporate.tsx"]),
    );
    assert_eq!(
        (did.built, did.masters_built, did.checks_reused),
        (slides, 1, 0)
    );
    // The layout's slide-root container props: every slide on it is built again.
    edit(
        &mut files,
        "masters/corporate.tsx",
        r#"<Layout id="title-content" name="제목 및 내용" type="obj">"#,
        r#"<Layout id="title-content" name="제목 및 내용" type="obj" padding="1cm">"#,
    );
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["masters/corporate.tsx"]),
    );
    assert_eq!((did.built, did.masters_built), (slides, 1));
}

/// The links of a part taken from the last build are checked against the custom shows the deck has
/// now: a show taken away is told at each link that names it, in a master, a layout, a slide and
/// its notes, though none of them is built again.
#[test]
fn a_custom_show_taken_away_is_told_at_the_links_of_the_kept_parts() {
    let fonts = common::app_fonts();
    let mut files = with_slide(
        &quarterly(),
        "<Summary />",
        r#"
      <Shape key="to-show" geometry="rect" hyperlink={{ show: 0 }}
             frame={{ x: "2cm", y: "5cm", width: "4cm", height: "2cm" }} />"#,
    );
    let corner = r#"geometry="rect" hyperlink={{ show: 0 }}
             frame={{ x: "0cm", y: "0cm", width: "1cm", height: "1cm" }} />"#;
    for (from, to) in [
        (
            "      <Layout id=\"title-content\"",
            format!("      <Shape key=\"to-show\" {corner}\n      <Layout id=\"title-content\""),
        ),
        (
            "      </Layout>\n",
            format!("        <Shape key=\"layout-to-show\" {corner}\n      </Layout>\n"),
        ),
    ] {
        edit(&mut files, "masters/corporate.tsx", from, &to);
    }
    edit(
        &mut files,
        "slides/results.tsx",
        "      </Notes>",
        "        <P><R href={{ show: 0 }}>요약 쇼</R></P>\n      </Notes>",
    );
    let (mut memo, _) = first(&files, &fonts);
    assert!(memo.kept().is_some(), "the deck with the show builds");
    let mut without = files.clone();
    edit(
        &mut without,
        "deck.tsx",
        "    <CustomShow name=\"요약\" slides={[\"cover\", \"results\"]} />\n",
        "",
    );
    let Err(DocError::Model(findings)) = build(&without, ENTRY, Some(&fonts)) else {
        panic!("a deck that links to a custom show it lacks is refused");
    };
    let told: Vec<_> = findings
        .iter()
        .filter(|d| d.code.as_str() == "reference-dangling")
        .map(|d| d.message.split(": a link").next().unwrap_or_default())
        .collect();
    assert_eq!(
        told,
        [
            "layout:title-content",
            "master:corporate",
            "notes:results",
            "slide:extra"
        ],
        "{findings:#?}"
    );
    // `step` checks that the memoized build refuses the deck with the same findings.
    for files in [&without, &files] {
        let did = step(&mut memo, files, &fonts, &changed(&["deck.tsx"]));
        assert_eq!((did.built, did.masters_built), (0, 0));
    }
    assert!(memo.kept().is_some(), "the deck with the show builds again");
}

#[test]
fn a_config_change_builds_the_slides_of_the_modules_whose_profile_changed() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let (mut memo, slides) = first(&files, &fonts);
    files.insert(
        ".typeslides/config.json".into(),
        br#"{ "profiles": { "imported": ["slides/summary.tsx"] } }"#.to_vec(),
    );
    common::pin(&mut files);
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&[".typeslides/config.json"]),
    );
    assert_eq!(
        (did.built, did.reused, did.masters_built),
        (1, slides - 1, 0)
    );
}

#[test]
fn a_moved_slide_keeps_its_findings_where_its_elements_now_stand() {
    let fonts = common::app_fonts();
    // A picture placeholder the layout does not have: a warning at the shape stating it.
    let base = with_slide(
        &quarterly(),
        "<Summary />",
        r#"
      <Shape key="pic" placeholder={{ type: "pic", idx: 7 }} geometry="rect" />"#,
    );
    let (mut memo, slides) = first(&base, &fonts);
    let kept = memo.kept().expect("the deck builds");
    let warning = kept
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == "placeholder-unpaired")
        .expect("the unpaired placeholder is reported");
    let line = warning.source.as_ref().map(|s| s.line);
    let mut files = base.clone();
    edit(
        &mut files,
        "slides/extra.tsx",
        "export default",
        "// The extra slide.\n\nexport default",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/extra.tsx"]));
    assert_eq!((did.built, did.moved, did.checks_reused), (0, 1, slides));
    let moved = memo
        .kept()
        .unwrap()
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == "placeholder-unpaired")
        .and_then(|d| d.source.as_ref().map(|s| s.line));
    assert_eq!(
        moved,
        line.map(|l| l + 2),
        "the warning moved with its shape"
    );
}

#[test]
fn a_moved_slide_whose_build_read_a_position_is_built_again() {
    let fonts = common::app_fonts();
    // A SmartArt with no key takes its identity from where it was written.
    let base = with_slide(
        &quarterly(),
        "<Summary />",
        r#"
      <SmartArt frame={{ x: "2cm", y: "5cm", width: "10cm", height: "5cm" }} layout="process" items={["a", "b"]} />"#,
    );
    let (mut memo, _) = first(&base, &fonts);
    let mut files = base.clone();
    edit(
        &mut files,
        "slides/extra.tsx",
        "export default",
        "// The extra slide.\nexport default",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/extra.tsx"]));
    assert_eq!((did.built, did.moved), (1, 0));
}

#[test]
fn a_moved_slide_with_a_fix_is_built_again() {
    let fonts = common::app_fonts();
    // A paragraph where a slide takes none: an error with fixes wrapping it, whose edits
    // name the columns of the element as written.
    let base = with_slide(
        &quarterly(),
        "<Summary />",
        r#"
      <P>Stray</P>"#,
    );
    let mut base = base;
    edit_import(&mut base, "P");
    let Err(DocError::Model(findings)) = build(&base, ENTRY, Some(&fonts)) else {
        panic!("the deck with the misplaced paragraph fails");
    };
    assert!(
        findings.iter().any(|d| !d.fixes.is_empty()),
        "a finding carries a fix: {findings:#?}"
    );
    let (mut memo, _) = first(&base, &fonts);
    let mut files = base.clone();
    edit(
        &mut files,
        "slides/extra.tsx",
        "export default",
        "// The extra slide.\nexport default",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/extra.tsx"]));
    assert_eq!((did.built, did.moved), (1, 0));
}

#[test]
fn a_number_stated_at_a_shared_source_on_another_slide_builds_the_slide_that_asked() {
    let fonts = common::app_fonts();
    // One JSX element written in a shared module and called on two slides, as a table on the
    // summary slide and as a shape on the extra slide. The table's `shape` residue states the
    // bare number 360000 in the graphic frame it expands to, which stands at the element's
    // source; the unit rule reads a bare number there as authored when any element written at
    // that source states it, so the summary slide's findings depend on what the extra slide
    // states.
    let mut base = quarterly();
    base.insert(
        "slides/cell.tsx".into(),
        br#"import { DataTable, Shape } from "@typeslides/components";

export function Cell({ table, x }: { table: boolean; x: number }) {
  const C: any = table ? DataTable : Shape;
  const props = table
    ? {
        columns: ["6cm"],
        rows: [["a"]],
        frame: { x: "1cm", y: "14cm", width: "6cm", height: "2cm" },
        shape: { xfrm: { off: { x: 360000, y: 5040000 }, ext: { cx: 2160000, cy: 720000 } } },
      }
    : { geometry: "rect", frame: { x, y: "14cm", width: "1cm", height: "1cm" } };
  return <C key="cell" {...props} />;
}
"#
        .to_vec(),
    );
    edit(
        &mut base,
        "slides/summary.tsx",
        "import { BulletList",
        "import { Cell } from \"./cell\";\nimport { BulletList",
    );
    edit(
        &mut base,
        "slides/summary.tsx",
        "      <SlideNumber key=\"number\" />",
        "      <SlideNumber key=\"number\" />\n      <Cell table x={0} />",
    );
    let mut files = with_slide(&base, "<Summary />", "");
    edit(
        &mut files,
        "slides/extra.tsx",
        "import { Shape",
        "import { Cell } from \"./cell\";\nimport { Shape",
    );
    edit(
        &mut files,
        "slides/extra.tsx",
        "<Title>Extra</Title>",
        "<Title>Extra</Title>\n      <Cell table={false} x={360000} />",
    );
    // What the writer reports on the summary slide's graphic frame.
    let at_summary = |files: &Files| {
        let Err(DocError::Model(findings)) = build(files, ENTRY, Some(&fonts)) else {
            panic!("the bare numbers fail the build");
        };
        findings
            .iter()
            .filter(|d| {
                d.code.as_str() == "unit-missing"
                    && d.element
                        .as_ref()
                        .is_some_and(|e| e.path.to_string().contains("summary"))
            })
            .count()
    };
    let before = at_summary(&files);
    let (mut memo, _) = first(&files, &fonts);
    // The extra slide states another number: the summary slide asked whether 360000 is
    // stated at the shared source, and the answer changed.
    edit(&mut files, "slides/extra.tsx", "x={360000}", "x={360001}");
    assert_ne!(
        at_summary(&files),
        before,
        "the summary slide's findings change"
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/extra.tsx"]));
    assert_eq!(did.built, 2, "the extra slide and the summary slide");
}

#[test]
fn a_kept_slide_reports_the_children_its_containers_do_not_take() {
    let fonts = common::app_fonts();
    // Text in a box, which takes none: the child check over the tree reports it before any
    // expansion, and the slide's kept expansion keeps the finding.
    let mut files = with_slide(
        &quarterly(),
        "<Summary />",
        r#"
      <Box display="flex">stray</Box>"#,
    );
    edit_import(&mut files, "Box");
    let Err(DocError::Model(findings)) = build(&files, ENTRY, Some(&fonts)) else {
        panic!("the deck with text in a box fails");
    };
    assert!(
        findings
            .iter()
            .any(|d| d.code.as_str() == "text-not-allowed"),
        "the text in the box is reported: {findings:#?}"
    );
    let (mut memo, slides) = first(&files, &fonts);
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약 정리</Title>",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/summary.tsx"]));
    assert_eq!((did.built, did.reused), (1, slides - 1));
    assert_eq!(did.expanded, 1, "the summary slide alone is expanded again");
}

#[test]
fn a_moved_expansion_keeps_its_child_findings_where_its_elements_now_stand() {
    let fonts = common::app_fonts();
    // Text in a box, which takes none: the child check reports it at the box, under the call
    // of the extra slide in `deck.tsx`.
    let mut base = with_slide(
        &quarterly(),
        "<Summary />",
        r#"
      <Box display="flex">stray</Box>"#,
    );
    edit_import(&mut base, "Box");
    let call_lines = |files: &Files| {
        let Err(DocError::Model(findings)) = build(files, ENTRY, Some(&fonts)) else {
            panic!("the deck with text in a box fails");
        };
        findings
            .iter()
            .filter(|d| d.code.as_str() == "text-not-allowed")
            .map(|d| d.call_stack.iter().map(|s| s.line).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    };
    let (mut memo, slides) = first(&base, &fonts);
    let mut files = base.clone();
    edit(
        &mut files,
        "deck.tsx",
        "import Cover",
        "// The cover.\nimport Cover",
    );
    let lines = call_lines(&base);
    assert!(!lines.is_empty(), "the text in the box is reported");
    assert_eq!(
        call_lines(&files),
        lines
            .iter()
            .map(|stack| stack.iter().map(|l| l + 1).collect::<Vec<_>>())
            .collect::<Vec<_>>(),
        "the findings' calls stand a line down"
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
    assert_eq!(
        (did.built, did.moved, did.expanded, did.expansions_moved),
        (0, slides, 0, GRANDCHILDREN + 1)
    );
}

/// How many times a repeated edit is made.
const K: usize = 20;

#[test]
fn inserting_and_removing_a_slide_k_times_keeps_the_memo_flat() {
    let fonts = common::app_fonts();
    let original = quarterly();
    let inserted = with_slide(&original, "<Results />", "");
    let (mut memo, slides) = first(&original, &fonts);
    let held = memo.held_slides();
    assert_eq!(held as u64, slides);
    let registry = memo.held_registry();
    assert_eq!(registry, (1, GRANDCHILDREN as usize));
    for i in 0..K {
        let (files, built, now) = if i % 2 == 0 {
            (&inserted, 1, held + 1)
        } else {
            (&original, 0, held)
        };
        let did = step(&mut memo, files, &fonts, &changed(&DECK));
        assert_eq!((did.built, did.reused), (built, slides), "round {i}");
        assert_eq!(memo.held_slides(), now, "round {i}");
        assert_eq!(
            memo.held_registry(),
            (registry.0, registry.1 + now - held),
            "round {i}"
        );
    }
}

/// The quarterly deck with an extra slide holding a figure tile in its `basic` design, with
/// a design setting of that design, and a takeaway band written as its alias tag.
fn with_designs() -> Files {
    let mut files = with_slide(
        &quarterly(),
        "<Summary />",
        r##"
      <KpiTile key="kpi" design="basic" position="absolute" inset="5cm auto auto 2cm" width="6cm" label="Revenue" value="$41M" delta="+18%" upColor="#1B5E20" />
      <TakeawayBand key="band" frame={{ x: "2cm", y: "12cm", width: "20cm", height: "2cm" }}>Growth comes from new customers</TakeawayBand>"##,
    );
    edit_import(&mut files, "KpiTile, TakeawayBand");
    files
}

#[test]
fn a_design_swap_builds_and_expands_the_slide_of_its_call_alone() {
    let fonts = common::app_fonts();
    let base = with_designs();
    let (mut memo, slides) = first(&base, &fonts);
    // The swap the design names: the `design` prop and the design setting `headline` does
    // not take, in one patch of one slide module.
    let mut files = base.clone();
    edit(
        &mut files,
        "slides/extra.tsx",
        r##"design="basic""##,
        r##"design="headline""##,
    );
    edit(
        &mut files,
        "slides/extra.tsx",
        r##" upColor="#1B5E20""##,
        "",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/extra.tsx"]));
    assert_eq!(
        (did.built, did.reused, did.masters_built, did.expanded),
        (1, slides - 1, 0, 1)
    );
    assert_eq!(did.expansions_reused, GRANDCHILDREN);
    // The alias swapped for its component and design: the slide's call is expanded again,
    // to the tree the alias expanded to, so the slide's build is the one kept.
    let mut aliased = files.clone();
    edit(
        &mut aliased,
        "slides/extra.tsx",
        "<TakeawayBand key=\"band\"",
        "<KeyMessage key=\"band\" design=\"band\"",
    );
    edit(
        &mut aliased,
        "slides/extra.tsx",
        "</TakeawayBand>",
        "</KeyMessage>",
    );
    edit(
        &mut aliased,
        "slides/extra.tsx",
        "import { KpiTile,",
        "import { KeyMessage, KpiTile,",
    );
    let did = step(&mut memo, &aliased, &fonts, &changed(&["slides/extra.tsx"]));
    assert_eq!(
        (did.built, did.reused, did.masters_built, did.expanded),
        (0, slides, 0, 1)
    );
    let deck = |f: &Files| {
        Arc::clone(&DeckModel::of(&build(f, ENTRY, Some(&fonts)).expect("builds")).deck)
    };
    assert_eq!(
        deck(&files),
        deck(&aliased),
        "the alias draws what its component draws"
    );
}

/// The quarterly deck with an extra slide holding a number badge in its native `circle`
/// design.
fn with_badge() -> Files {
    let mut files = with_slide(
        &quarterly(),
        "<Summary />",
        r##"
      <NumberBadge key="badge" design="circle" number="7" frame={{ x: "2cm", y: "5cm", width: "2cm", height: "2cm" }} />"##,
    );
    edit_import(&mut files, "NumberBadge");
    files
}

#[test]
fn a_swap_to_a_tree_design_and_an_edit_of_its_call_build_the_slide_of_the_call_alone() {
    let fonts = common::app_fonts();
    let base = with_badge();
    let (mut memo, slides) = first(&base, &fonts);
    // To the tree design: the runtime draws the call's children, the slide is built again.
    let mut ring = base.clone();
    edit(
        &mut ring,
        "slides/extra.tsx",
        r##"design="circle""##,
        r##"design="ring""##,
    );
    let did = step(&mut memo, &ring, &fonts, &changed(&["slides/extra.tsx"]));
    assert_eq!(
        (did.built, did.reused, did.masters_built),
        (1, slides - 1, 0)
    );
    // A role value the call states, drawn by the tree design.
    let mut eight = ring.clone();
    edit(
        &mut eight,
        "slides/extra.tsx",
        r##"number="7""##,
        r##"number="8""##,
    );
    let did = step(&mut memo, &eight, &fonts, &changed(&["slides/extra.tsx"]));
    assert_eq!(
        (did.built, did.reused, did.masters_built),
        (1, slides - 1, 0)
    );
}

/// The quarterly deck with an extra slide holding the figure row pattern in its `tiles`
/// design.
fn with_pattern() -> Files {
    let mut files = with_slide(
        &quarterly(),
        "<Summary />",
        r##"
      <KpiRow design="tiles" metrics={[{ label: "Revenue", value: "$12.5M", delta: "+12%" }, { label: "Margin", value: "31%" }]} />"##,
    );
    // The pattern draws the title itself.
    edit(&mut files, "slides/extra.tsx", "<Title>Extra</Title>", "");
    edit(
        &mut files,
        "slides/extra.tsx",
        "<KpiRow design=\"tiles\"",
        "<KpiRow design=\"tiles\" title=\"The quarter\"",
    );
    edit(
        &mut files,
        "slides/extra.tsx",
        "import { Shape,",
        "import { KpiRow } from \"@typeslides/library\";\nimport { Shape,",
    );
    files
}

#[test]
fn a_pattern_design_swap_and_an_edit_of_its_content_build_the_slide_of_the_call_alone() {
    let fonts = common::app_fonts();
    let base = with_pattern();
    let (mut memo, slides) = first(&base, &fonts);
    let mut column = base.clone();
    edit(
        &mut column,
        "slides/extra.tsx",
        r##"design="tiles""##,
        r##"design="column""##,
    );
    let did = step(&mut memo, &column, &fonts, &changed(&["slides/extra.tsx"]));
    assert_eq!(
        (did.built, did.reused, did.masters_built),
        (1, slides - 1, 0)
    );
    // The edited slide alone is expanded again: what the design drew stands in it.
    assert_eq!((did.expanded, did.expansions_reused), (1, GRANDCHILDREN));
    let mut value = column.clone();
    edit(&mut value, "slides/extra.tsx", "\"31%\"", "\"33%\"");
    let did = step(&mut memo, &value, &fonts, &changed(&["slides/extra.tsx"]));
    assert_eq!(
        (did.built, did.reused, did.masters_built),
        (1, slides - 1, 0)
    );
    // A design setting of the tree design.
    let mut spaced = value.clone();
    edit(
        &mut spaced,
        "slides/extra.tsx",
        r##"design="column""##,
        r##"design="column" spacing="1cm""##,
    );
    let did = step(&mut memo, &spaced, &fonts, &changed(&["slides/extra.tsx"]));
    assert_eq!(
        (did.built, did.reused, did.masters_built),
        (1, slides - 1, 0)
    );
}

/// The quarterly deck with a second master, `masters/second.tsx` (its own theme and the slide
/// layouts `second-content` and `second-blank`), after the first, and a slide on each of its
/// layouts, `slides/extra.tsx` and `slides/other.tsx`, after the summary.
fn with_second_master() -> Files {
    let mut files = with_slide(&quarterly(), "    </Section>\n    <CustomShow", "");
    edit(
        &mut files,
        "slides/extra.tsx",
        "layout=\"title-content\"",
        "layout=\"second-content\"",
    );
    files.insert(
        "slides/other.tsx".into(),
        br#"import { Slide } from "@typeslides/components";

export default function Other() {
  return <Slide layout="second-blank" key="other" />;
}
"#
        .to_vec(),
    );
    edit(
        &mut files,
        "deck.tsx",
        "import Extra from \"./slides/extra\";",
        "import Extra from \"./slides/extra\";\nimport Other from \"./slides/other\";",
    );
    edit(
        &mut files,
        "deck.tsx",
        "<Extra />",
        "<Extra />\n      <Other />",
    );
    files.insert(
        "masters/second.tsx".into(),
        br#"import { Layout, Master, Shape, Theme } from "@typeslides/components";
import { corporateTheme } from "../theme";

export function SecondMaster() {
  return (
    <Master id="second">
      <Theme {...corporateTheme} />
      <Shape key="logo" frame={{ x: "1cm", y: "1cm", width: "2cm", height: "1cm" }} />
      <Layout id="second-content" name="B" type="titleOnly">
        <Shape key="title" placeholder={{ type: "title" }} />
      </Layout>
      <Layout id="second-blank" name="C" type="blank" />
    </Master>
  );
}
"#
        .to_vec(),
    );
    edit(
        &mut files,
        "deck.tsx",
        "import { CorporateMaster } from \"./masters/corporate\";",
        "import { CorporateMaster } from \"./masters/corporate\";\nimport { SecondMaster } from \"./masters/second\";",
    );
    edit(
        &mut files,
        "deck.tsx",
        "    <CorporateMaster />\n",
        "    <CorporateMaster />\n    <SecondMaster />\n",
    );
    files
}

#[test]
fn a_layout_or_master_edit_checks_again_only_the_slides_on_that_layout_or_master() {
    let fonts = common::app_fonts();
    let mut files = with_second_master();
    let (mut memo, slides) = first(&files, &fonts);
    // The quarterly deck's seven slides on the first master's layout, one on each of the
    // second master's layouts.
    assert_eq!(slides, 9);
    // One layout of the second master: its slide alone is checked again.
    edit(
        &mut files,
        "masters/second.tsx",
        r#"<Layout id="second-content" name="B" type="titleOnly">"#,
        r#"<Layout id="second-content" name="B2" type="titleOnly">"#,
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["masters/second.tsx"]));
    assert_eq!((did.masters_built, did.checks_reused), (1, 8));
    // The second master's own shape: no slide's layout changed, every slide keeps its checks.
    edit(
        &mut files,
        "masters/second.tsx",
        r#"x: "1cm""#,
        r#"x: "2cm""#,
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["masters/second.tsx"]));
    assert_eq!((did.masters_built, did.checks_reused), (1, 9));
    // The first master's own placeholder: its layout is written as before, every slide keeps
    // its checks.
    edit(
        &mut files,
        "masters/corporate.tsx",
        r#"<Shape key="date" placeholder={{ type: "dt", idx: 10 }}
             frame={{ x: "1.27cm""#,
        r#"<Shape key="date" placeholder={{ type: "dt", idx: 10 }}
             frame={{ x: "1.5cm""#,
    );
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["masters/corporate.tsx"]),
    );
    assert_eq!((did.masters_built, did.checks_reused), (1, 9));
    // The first master's layout loses a placeholder: the slides on it are checked again.
    edit(
        &mut files,
        "masters/corporate.tsx",
        "        <Shape key=\"date\" placeholder={{ type: \"dt\", idx: 10 }} />\n",
        "",
    );
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["masters/corporate.tsx"]),
    );
    assert_eq!((did.masters_built, did.checks_reused), (1, 2));
    // A layout id the slides could name is added: every slide is checked again.
    edit(
        &mut files,
        "masters/second.tsx",
        r#"<Layout id="second-blank" name="C" type="blank" />"#,
        r#"<Layout id="second-blank" name="C" type="blank" />
      <Layout id="third" name="D" type="blank" />"#,
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["masters/second.tsx"]));
    assert_eq!((did.masters_built, did.checks_reused), (1, 0));
}
