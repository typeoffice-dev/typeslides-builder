//! Document components (`docs/design/component-model.md`, library components and document
//! components): a deck's `components/<component>/` evaluated as a component, a deck's designs
//! of a library component, what a call is told about them, and what one edit of a record or a
//! design builds again.

use crate::common;

use std::borrow::Borrow;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_doc::Work;
use typecore_font::AppFonts;
use typecore_registry::{Child, Code, Diagnostic, Node, Severity};
use typeslides_author::literal_of;
use typeslides_doc::deck_types;
use typeslides_doc::{DeckModel, ENTRY, Memo, build, evaluate, read_folder};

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

fn put(files: &mut Files, path: &str, text: &str) {
    files.insert(path.into(), text.as_bytes().to_vec());
}

fn changed(paths: &[&str]) -> Changed {
    Changed::Files(
        paths
            .iter()
            .map(|p| (*p).to_string())
            .collect::<BTreeSet<_>>(),
    )
}

const CARD_CONTRACT: &str = r#"{
  "id": "Card",
  "version": 1,
  "level": "block",
  "label": "카드",
  "summary": "A titled card with an optional note.",
  "gallery": "shape",
  "keywords": ["card"],
  "roles": [
    { "name": "title", "kind": "text", "required": true, "type": "string", "description": "The card's title." },
    { "name": "note", "kind": "text", "type": "string", "description": "A note under the title." }
  ],
  "settings": [
    { "name": "fill", "type": "Color", "description": "The card's fill." }
  ],
  "defaultDesign": "basic"
}
"#;

const CARD_BASIC: &str = r#"{
  "component": "Card",
  "id": "basic",
  "version": 1,
  "form": { "tree": "basic.tsx" },
  "requiresContract": 1,
  "renders": ["note"]
}
"#;

const CARD_BASIC_TSX: &str = r#"import { P, R, Shape } from "@typeslides/components";

export default function Basic({ title, note, fill, frame, name }) {
  return (
    <Shape geometry="rect" fill={fill} frame={frame} name={name}>
      <P><R>{title}</R></P>
      {note ? <P><R>{note}</R></P> : null}
    </Shape>
  );
}
"#;

const CARD_PLAIN: &str = r#"{
  "component": "Card",
  "id": "plain",
  "version": 1,
  "label": "제목만",
  "form": { "tree": "plain.tsx" },
  "requiresContract": 1
}
"#;

const CARD_PLAIN_TSX: &str = r#"import { P, R, Shape } from "@typeslides/components";

export default function Plain({ title, fill, frame, name }) {
  return (
    <Shape geometry="roundRect" fill={fill} frame={frame} name={name}>
      <P><R>{title}</R></P>
    </Shape>
  );
}
"#;

const CARD_ACCENT: &str = r#"{
  "component": "Card",
  "id": "accent",
  "version": 1,
  "form": { "values": { "base": "basic", "values": { "fill": { "scheme": "accent2" } } } },
  "requiresContract": 1
}
"#;

const INDEX: &str = "export const Card = \"Card\";\n";

/// A slide module, `slides/extra.tsx`, whose slide holds `body` and imports `imports`.
fn extra_slide(imports: &str, body: &str) -> String {
    format!(
        r#"import {{ P, R, Shape, Slide, Title }} from "@typeslides/components";
{imports}
export default function Extra() {{
  return (
    <Slide layout="title-content" key="extra">
      <Title>Extra</Title>{body}
    </Slide>
  );
}}
"#
    )
}

/// The quarterly deck with the deck component `Card` and a slide, `slides/extra.tsx`, holding
/// `body`.
fn with_card(body: &str) -> Files {
    let mut files = quarterly();
    put(&mut files, "components/index.ts", INDEX);
    put(&mut files, "components/Card/component.json", CARD_CONTRACT);
    put(&mut files, "components/Card/designs/basic.json", CARD_BASIC);
    put(
        &mut files,
        "components/Card/designs/basic.tsx",
        CARD_BASIC_TSX,
    );
    put(&mut files, "components/Card/designs/plain.json", CARD_PLAIN);
    put(
        &mut files,
        "components/Card/designs/plain.tsx",
        CARD_PLAIN_TSX,
    );
    put(
        &mut files,
        "components/Card/designs/accent.json",
        CARD_ACCENT,
    );
    put(
        &mut files,
        "slides/extra.tsx",
        &extra_slide("import { Card } from \"../components\";\n", body),
    );
    with_extra(files)
}

/// A slide laid out by a `Box`, which a build lays out again only when its layout is not kept.
const BOXED: &str = r#"import { Box, Shape, Slide, Title } from "@typeslides/components";

export default function Boxed() {
  return (
    <Slide layout="title-content" key="boxed">
      <Title>Boxed</Title>
      <Box position="absolute" inset="5cm auto auto 2cm" width="10cm" height="4cm" display="flex" gap="0.5cm">
        <Shape key="a" geometry="rect" flexGrow={1} />
        <Shape key="b" geometry="rect" flexGrow={1} />
      </Box>
    </Slide>
  );
}
"#;

/// `files` with `slides/extra.tsx`, and `slides/boxed.tsx` after it, called in `deck.tsx`
/// before the summary slide.
fn with_extra(mut files: Files) -> Files {
    put(&mut files, "slides/boxed.tsx", BOXED);
    edit(
        &mut files,
        "deck.tsx",
        "import Summary from \"./slides/summary\";",
        "import Summary from \"./slides/summary\";\nimport Extra from \"./slides/extra\";\nimport Boxed from \"./slides/boxed\";",
    );
    edit(
        &mut files,
        "deck.tsx",
        "<Summary />",
        "<Extra />\n        <Boxed />\n        <Summary />",
    );
    files
}

/// The quarterly deck with `slides/extra.tsx` holding `body` and no deck component.
fn written(body: &str) -> Files {
    let mut files = quarterly();
    put(&mut files, "slides/extra.tsx", &extra_slide("", body));
    with_extra(files)
}

const FRAME: &str = r#"frame={{ x: "2cm", y: "5cm", width: "8cm", height: "3cm" }}"#;

fn fonts() -> Arc<AppFonts> {
    common::app_fonts()
}

fn built(files: &Files) -> Built {
    match build(files, ENTRY, Some(&fonts())) {
        Ok(b) => b,
        Err(e) => panic!("the deck builds: {e}\n{:#?}", e.diagnostics()),
    }
}

fn findings(files: &Files) -> Vec<Diagnostic> {
    match build(files, ENTRY, Some(&fonts())) {
        Ok(b) => b.into_diagnostics(),
        Err(e) => e.diagnostics(),
    }
}

fn of<D: Borrow<Diagnostic>>(code: Code, found: &[D]) -> Vec<&Diagnostic> {
    let found = found.iter().map(Borrow::borrow);
    found.filter(|d: &&Diagnostic| d.code == code).collect()
}

#[test]
fn a_deck_component_builds_as_its_design_draws() {
    let card = with_card(&format!(
        "\n      <Card key=\"c\" {FRAME} name=\"Card 1\" title=\"Revenue\" note=\"Up 18%\" />"
    ));
    let plain = written(&format!(
        "\n      <Shape key=\"c\" geometry=\"rect\" {FRAME} name=\"Card 1\">\n        <P><R>Revenue</R></P>\n        <P><R>Up 18%</R></P>\n      </Shape>"
    ));
    assert_eq!(
        DeckModel::of(&built(&card)).deck,
        DeckModel::of(&built(&plain)).deck
    );
}

#[test]
fn a_values_design_lays_its_values_under_the_call() {
    let card = with_card(&format!(
        "\n      <Card key=\"c\" design=\"accent\" {FRAME} title=\"Revenue\" note=\"Up\" />"
    ));
    let plain = written(&format!(
        "\n      <Shape key=\"c\" geometry=\"rect\" fill={{{{ scheme: \"accent2\" }}}} {FRAME}>\n        <P><R>Revenue</R></P>\n        <P><R>Up</R></P>\n      </Shape>"
    ));
    assert_eq!(
        DeckModel::of(&built(&card)).deck,
        DeckModel::of(&built(&plain)).deck
    );
}

#[test]
fn a_design_the_component_lacks_is_design_unknown_with_its_designs() {
    let card = with_card(&format!(
        "\n      <Card key=\"c\" design=\"ring\" {FRAME} title=\"Revenue\" />"
    ));
    let found = findings(&card);
    let unknown = of(Code::DesignUnknown, &found);
    assert_eq!(unknown.len(), 1, "{found:#?}");
    assert_eq!(unknown[0].actual.as_deref(), Some("ring"));
    assert_eq!(unknown[0].expected, ["basic", "accent", "plain"]);
    assert_eq!(unknown[0].source.as_ref().unwrap().file, "slides/extra.tsx");
}

#[test]
fn a_role_the_design_does_not_draw_stays_hidden_content() {
    let card = with_card(&format!(
        "\n      <Card key=\"c\" design=\"plain\" {FRAME} title=\"Revenue\" note=\"Up 18%\" />"
    ));
    let b = built(&card);
    let hidden = of(Code::DesignContentHidden, &b.diagnostics);
    assert_eq!(hidden.len(), 1, "{:#?}", b.diagnostics);
    assert_eq!(hidden[0].severity, Severity::Info);
    assert_eq!(hidden[0].expected, ["note"]);
}

#[test]
fn a_prop_the_contract_lacks_is_prop_unknown() {
    let card = with_card(&format!(
        "\n      <Card key=\"c\" {FRAME} title=\"Revenue\" subtitle=\"x\" />"
    ));
    let found = findings(&card);
    assert_eq!(of(Code::PropUnknown, &found).len(), 1, "{found:#?}");
}

#[test]
fn a_record_that_breaks_the_format_is_library_invalid_with_its_check() {
    let mut card = with_card(&format!(
        "\n      <Card key=\"c\" {FRAME} title=\"Revenue\" />"
    ));
    edit(
        &mut card,
        "components/Card/designs/plain.json",
        "\"requiresContract\": 1",
        "\"requiresContract\": 1,\n  \"renders\": [\"title\"]",
    );
    let found = findings(&card);
    let invalid = of(Code::LibraryInvalid, &found);
    assert_eq!(invalid.len(), 1, "{found:#?}");
    assert_eq!(invalid[0].actual.as_deref(), Some("design-invalid"));
    assert_eq!(
        invalid[0].source.as_ref().unwrap().file,
        "components/Card/designs/plain.json"
    );
}

/// A design of the library's `KpiTile` the deck makes: a tree design of its own and values
/// over the library's `basic` design.
fn with_kpi_designs(body: &str) -> Files {
    let mut files = quarterly();
    put(
        &mut files,
        "components/KpiTile/designs/boxed.json",
        r#"{ "component": "KpiTile", "id": "boxed", "version": 1, "label": "상자", "form": { "tree": "boxed.tsx" }, "requiresContract": 1 }
"#,
    );
    put(
        &mut files,
        "components/KpiTile/designs/boxed.tsx",
        r#"import { P, R, Shape } from "@typeslides/components";

export default function Boxed({ label, value, frame }) {
  return (
    <Shape geometry="rect" frame={frame}>
      <P><R>{label}</R></P>
      <P><R>{value}</R></P>
    </Shape>
  );
}
"#,
    );
    put(
        &mut files,
        "components/KpiTile/designs/loud.json",
        r##"{ "component": "KpiTile", "id": "loud", "version": 1, "form": { "values": { "base": "basic", "values": { "upColor": "#00AA00" } } }, "requiresContract": 1 }
"##,
    );
    put(
        &mut files,
        "slides/extra.tsx",
        &extra_slide("import { KpiTile } from \"@typeslides/library\";\n", body),
    );
    with_extra(files)
}

#[test]
fn a_deck_design_of_a_library_component_draws_its_calls() {
    let boxed = with_kpi_designs(&format!(
        "\n      <KpiTile key=\"k\" design=\"boxed\" {FRAME} label=\"Revenue\" value=\"$41M\" />"
    ));
    let plain = written(&format!(
        "\n      <Shape key=\"k\" geometry=\"rect\" {FRAME}>\n        <P><R>Revenue</R></P>\n        <P><R>$41M</R></P>\n      </Shape>"
    ));
    assert_eq!(
        DeckModel::of(&built(&boxed)).deck,
        DeckModel::of(&built(&plain)).deck
    );
}

#[test]
fn a_deck_values_design_of_a_library_component_expands_through_the_library() {
    let call = |design: &str, extra: &str| {
        with_kpi_designs(&format!(
            "\n      <KpiTile key=\"k\" design=\"{design}\" position=\"absolute\" inset=\"5cm auto auto 2cm\" width=\"6cm\" label=\"Revenue\" value=\"$41M\" delta=\"+18%\"{extra} />"
        ))
    };
    assert_eq!(
        DeckModel::of(&built(&call("loud", ""))).deck,
        DeckModel::of(&built(&call("basic", " upColor=\"#00AA00\""))).deck
    );
}

#[test]
fn a_library_component_lists_the_decks_designs_where_its_design_is_unknown() {
    let files = with_kpi_designs(&format!(
        "\n      <KpiTile key=\"k\" design=\"ring\" {FRAME} label=\"Revenue\" value=\"$41M\" />"
    ));
    let found = findings(&files);
    let unknown = of(Code::DesignUnknown, &found);
    assert_eq!(unknown.len(), 1, "{found:#?}");
    assert!(
        unknown[0].expected.contains(&"boxed".to_string()),
        "{:?}",
        unknown[0].expected
    );
    assert!(
        unknown[0].expected.contains(&"loud".to_string()),
        "{:?}",
        unknown[0].expected
    );
}

/// What one memoized build did.
#[derive(Debug, PartialEq, Eq)]
struct Did {
    builds: u64,
    built: u64,
    reused: u64,
    /// Modules evaluated again, and evaluations on a new engine.
    rerun: u64,
    full: u64,
    laid_out: u64,
}

fn did(a: Work, b: Work) -> Did {
    Did {
        builds: b.builds - a.builds,
        built: b.parts.parts_built - a.parts.parts_built,
        reused: b.parts.parts_reused - a.parts.parts_reused,
        rerun: b.modules_rerun - a.modules_rerun,
        full: b.full_evaluations - a.full_evaluations,
        laid_out: b.parts.parts_laid_out - a.parts.parts_laid_out,
    }
}

fn same(a: &Result<Built, DocError>, b: &Result<Built, DocError>) -> bool {
    match (a, b) {
        (Ok(a), Ok(b)) => a == b,
        (Err(DocError::Model(a)), Err(DocError::Model(b))) => a == b,
        _ => false,
    }
}

fn step(memo: &mut Memo, files: &Files, fonts: &Arc<AppFonts>, changed: &Changed) -> Did {
    let before = memo.work();
    let kept = memo.build(files, ENTRY, Some(fonts), changed);
    let full = build(files, ENTRY, Some(fonts));
    assert!(
        same(&kept, &full),
        "the memoized build differs from the full build:\n{:#?}\n{:#?}",
        kept.as_ref()
            .map(|b| &b.diagnostics)
            .map_err(|e| e.diagnostics()),
        full.as_ref()
            .map(|b| &b.diagnostics)
            .map_err(|e| e.diagnostics()),
    );
    did(before, memo.work())
}

#[test]
fn an_edit_of_a_deck_design_builds_the_slides_that_call_it_alone() {
    let fonts = fonts();
    let base = with_card(&format!(
        "\n      <Card key=\"c\" {FRAME} title=\"Revenue\" note=\"Up 18%\" />"
    ));
    let mut memo = Memo::default();
    let first = step(&mut memo, &base, &fonts, &Changed::All);
    let slides = first.built;
    // The tree design's module.
    let mut files = base.clone();
    edit(
        &mut files,
        "components/Card/designs/basic.tsx",
        "geometry=\"rect\"",
        "geometry=\"ellipse\"",
    );
    let d = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["components/Card/designs/basic.tsx"]),
    );
    assert!(memo.kept().is_some(), "the edited deck builds");
    assert_eq!((d.builds, d.built, d.reused), (1, 1, slides - 1));
    // The design's module, its component's host module, the slide module that calls it and
    // the entry run again, on the engine kept; no other slide is laid out again.
    assert_eq!((d.rerun, d.full), (4, 0));
    assert!(d.laid_out <= 1, "{d:?}");
    // A values design's record the call names.
    edit(
        &mut files,
        "slides/extra.tsx",
        "<Card key=\"c\"",
        "<Card key=\"c\" design=\"accent\"",
    );
    step(&mut memo, &files, &fonts, &changed(&["slides/extra.tsx"]));
    edit(
        &mut files,
        "components/Card/designs/accent.json",
        "accent2",
        "accent4",
    );
    let d = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["components/Card/designs/accent.json"]),
    );
    assert_eq!((d.builds, d.built, d.reused), (1, 1, slides - 1));
    // A record is an input of the evaluation: the other slides keep their layouts.
    assert!(d.laid_out <= 1, "{d:?}");
    // A label, which no drawing reads: the build is the one kept, and its slides with it.
    edit(
        &mut files,
        "components/Card/component.json",
        "\"카드\"",
        "\"새 카드\"",
    );
    let d = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["components/Card/component.json"]),
    );
    assert_eq!((d.built, d.reused, d.laid_out), (0, slides, 0));
    // The component's text, which no build reads.
    put(
        &mut files,
        "components/Card/strings/en.ftl",
        "component = Card\n    .description = A card.\n",
    );
    let d = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["components/Card/strings/en.ftl"]),
    );
    assert_eq!((d.builds, d.built, d.reused, d.rerun), (0, 0, 0, 0));
}

#[test]
fn a_component_taken_out_of_the_deck_leaves_its_calls_unknown() {
    let fonts = fonts();
    let base = with_card(&format!(
        "\n      <Card key=\"c\" {FRAME} title=\"Revenue\" />"
    ));
    let mut memo = Memo::default();
    step(&mut memo, &base, &fonts, &Changed::All);
    let mut files = base.clone();
    for path in [
        "components/Card/component.json",
        "components/Card/designs/basic.json",
        "components/Card/designs/basic.tsx",
        "components/Card/designs/plain.json",
        "components/Card/designs/plain.tsx",
        "components/Card/designs/accent.json",
    ] {
        files.remove(path);
    }
    let all: Vec<&str> = vec![
        "components/Card/component.json",
        "components/Card/designs/basic.json",
        "components/Card/designs/basic.tsx",
        "components/Card/designs/plain.json",
        "components/Card/designs/plain.tsx",
        "components/Card/designs/accent.json",
    ];
    step(&mut memo, &files, &fonts, &changed(&all));
    let found = findings(&files);
    assert_eq!(of(Code::ComponentUnknown, &found).len(), 1, "{found:#?}");
}

fn nodes<'n>(node: &'n Node, out: &mut Vec<&'n Node>) {
    out.push(node);
    for c in &node.children {
        if let Child::Node(n) = c {
            nodes(n, out);
        }
    }
}

/// Where the value at `path` of `node` was written, and the text written there.
fn written_at(files: &Files, node: &Node, path: &str) -> Option<(String, String)> {
    let site = literal_of(node, path, |p| {
        files.get(p).map(|b| String::from_utf8(b.clone()).unwrap())
    })
    .unwrap()?;
    let text = std::str::from_utf8(&files[&site.file]).unwrap();
    Some((site.file.clone(), text[site.range.clone()].to_string()))
}

#[test]
fn a_role_value_a_deck_design_draws_is_found_at_the_call() {
    let card = with_card(&format!(
        "\n      <Card key=\"c\" design=\"accent\" {FRAME} title=\"Revenue\" note=\"Up 18%\" />"
    ));
    let root = evaluate(&card, ENTRY).unwrap().root;
    let mut all = Vec::new();
    nodes(&root, &mut all);
    let call = all
        .iter()
        .find(|n| n.component == "Card")
        .expect("the call stays in the tree");
    let rs: Vec<&&Node> = all
        .iter()
        .filter(|n| {
            n.component == "R"
                && n.source
                    .as_ref()
                    .is_some_and(|s| s.file.starts_with("components/"))
        })
        .collect();
    assert_eq!(rs.len(), 2, "the design's runs");
    assert!(
        rs.iter().all(|r| r.path.0.starts_with(&call.path.0)),
        "drawn under the call"
    );
    assert_eq!(
        written_at(&card, rs[0], "children.0"),
        Some(("slides/extra.tsx".to_string(), "\"Revenue\"".to_string()))
    );
    // A value a values design lays under the call is no literal of the deck's modules.
    let shape = all
        .iter()
        .find(|n| n.component == "Shape" && n.path.0.starts_with(&call.path.0))
        .unwrap();
    assert_eq!(written_at(&card, shape, "fill"), None);
    // A library component's deck design: through the design its `design` names.
    let boxed = with_kpi_designs(&format!(
        "\n      <KpiTile key=\"k\" design=\"boxed\" {FRAME} label=\"Revenue\" value=\"$41M\" />"
    ));
    let root = evaluate(&boxed, ENTRY).unwrap().root;
    let mut all = Vec::new();
    nodes(&root, &mut all);
    let r = all
        .iter()
        .find(|n| {
            n.component == "R"
                && n.source
                    .as_ref()
                    .is_some_and(|s| s.file.starts_with("components/"))
        })
        .unwrap();
    assert_eq!(
        written_at(&boxed, r, "children.0"),
        Some(("slides/extra.tsx".to_string(), "\"Revenue\"".to_string()))
    );
}

#[test]
fn editing_a_deck_design_k_times_keeps_the_memo_flat() {
    let fonts = fonts();
    let base = with_card(&format!(
        "\n      <Card key=\"c\" {FRAME} title=\"Revenue\" />"
    ));
    let mut memo = Memo::default();
    step(&mut memo, &base, &fonts, &Changed::All);
    let mut edited = base.clone();
    edit(
        &mut edited,
        "components/Card/designs/basic.tsx",
        "geometry=\"rect\"",
        "geometry=\"ellipse\"",
    );
    let path = ["components/Card/designs/basic.tsx"];
    step(&mut memo, &edited, &fonts, &changed(&path));
    let held = (memo.held(), memo.held_registry(), memo.held_slides());
    for round in 0..6 {
        step(&mut memo, &base, &fonts, &changed(&path));
        let d = step(&mut memo, &edited, &fonts, &changed(&path));
        assert!(memo.kept().is_some(), "round {round} builds");
        assert_eq!(d.built, 1, "round {round}");
        assert_eq!(
            (memo.held(), memo.held_registry(), memo.held_slides()),
            held,
            "round {round}"
        );
    }
}

#[test]
fn a_record_edit_no_drawing_shows_still_reaches_what_the_build_reports() {
    let fonts = fonts();
    // `plain` draws no note, so the call's note is hidden content.
    let base = with_card(&format!(
        "\n      <Card key=\"c\" design=\"plain\" {FRAME} title=\"Revenue\" note=\"Up\" />"
    ));
    let mut memo = Memo::default();
    step(&mut memo, &base, &fonts, &Changed::All);
    // Its record now says it draws the note: the drawing is the same, the note is no longer
    // hidden, and the slide is expanded again to say so.
    let mut files = base.clone();
    edit(
        &mut files,
        "components/Card/designs/plain.json",
        "\"requiresContract\": 1",
        "\"requiresContract\": 1,\n  \"renders\": [\"note\"]",
    );
    step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["components/Card/designs/plain.json"]),
    );
    let kept = memo.kept().expect("builds");
    assert!(of(Code::DesignContentHidden, &kept.diagnostics).is_empty());
    // A record no call reads that breaks the format: the build reports it, though nothing it
    // evaluates changed.
    edit(
        &mut files,
        "components/Card/designs/basic.json",
        "\"renders\": [\"note\"]",
        "\"renders\": [\"title\"]",
    );
    step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["components/Card/designs/basic.json"]),
    );
}

#[test]
fn the_deck_types_declare_its_components_and_designs() {
    let mut files = with_card(&format!(
        "\n      <Card key=\"c\" {FRAME} title=\"Revenue\" />"
    ));
    put(
        &mut files,
        "components/KpiTile/designs/boxed.json",
        r#"{ "component": "KpiTile", "id": "boxed", "version": 1, "form": { "tree": "boxed.tsx" }, "requiresContract": 1 }
"#,
    );
    put(
        &mut files,
        "components/KpiTile/designs/boxed.tsx",
        "import { Shape } from \"@typeslides/components\";\n\nexport default function Boxed() {\n  return <Shape geometry=\"rect\" />;\n}\n",
    );
    let text = deck_types(&files, ENTRY).unwrap_or_else(|e| panic!("{e}"));
    for wanted in [
        "import type { KpiTileContract } from \"@typeslides/library\";",
        "interface KpiTileDeckDesigns {",
        "\"boxed\": KpiTileContract & {",
        "declare module \"@typeslides/components/jsx-runtime\" {",
        "Card: CardProps;",
        "interface CardContract {",
        "  title: string;",
        "  note?: string;",
        "  fill?: S.Color;",
        "design?: \"basic\";",
        "design: \"plain\";",
    ] {
        assert!(text.contains(wanted), "{wanted:?} in\n{text}");
    }
}
