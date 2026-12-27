//! Kits in a deck's build (`docs/design/component-model.md`, 「키트」): a deck's copy of a kit
//! at `kits/<kit>/` draws the calls that name its designs `"<kit>/<design>"`, its master builds
//! as any master the deck imports, what the copy breaks is `kit-invalid`, and one edit of a
//! copy's file builds again only what reads it.

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_doc::Work;
use typecore_font::AppFonts;
use typecore_registry::{Code, Diagnostic, Severity};
use typeslides_doc::{DeckModel, ENTRY, Memo, build, read_folder};
use typeslides_registry::kits::Kit;

fn read(dir: &str) -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join(dir)).expect("the folder reads")
}

fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

fn put(files: &mut Files, path: &str, text: &str) {
    files.insert(path.into(), text.as_bytes().to_vec());
}

/// The harbor kit's version 1 as a deck copies it, at `kits/harbor/`.
fn harbor_copy() -> Files {
    let kit = read("../../testing/kits/harbor");
    Kit::of_paths(kit.iter().map(|(p, b)| (p.as_str(), b.as_slice())))
        .copy()
        .into_iter()
        .map(|(p, b)| (format!("kits/harbor/{p}"), b))
        .collect()
}

const FRAME: &str = r#"frame={{ x: "2cm", y: "5cm", width: "8cm", height: "3cm" }}"#;

/// The quarterly deck with the harbor kit applied beside its own master: the copy, the
/// config's `kits`, the kit's master after the deck's, a cover slide on the kit's title layout
/// and a slide, `slides/extra.tsx`, holding `body`.
fn kitted(body: &str) -> Files {
    let mut files = read("../../testing/decks/quarterly");
    files.extend(harbor_copy());
    edit(
        &mut files,
        ".typeslides/config.json",
        "{\n",
        "{\n  \"kits\": { \"harbor\": 1 },\n",
    );
    put(
        &mut files,
        "slides/opening.tsx",
        r#"import { Slide } from "@typeslides/components";
import { Cover } from "@typeslides/library";

export default function Opening() {
  return (
    <Slide layout="harbor-title" key="opening">
      <Cover design="harbor/plain" title="Harbor review" subtitle="Third quarter" />
    </Slide>
  );
}
"#,
    );
    put(
        &mut files,
        "slides/extra.tsx",
        &format!(
            r#"import {{ P, R, Shape, Slide, Title }} from "@typeslides/components";
import {{ KpiTile, ProcessSteps }} from "@typeslides/library";

export default function Extra() {{
  return (
    <Slide layout="harbor-content" key="extra">
      <Title>Extra</Title>{body}
    </Slide>
  );
}}
"#
        ),
    );
    edit(
        &mut files,
        "deck.tsx",
        "import Summary from \"./slides/summary\";",
        "import Summary from \"./slides/summary\";\nimport Opening from \"./slides/opening\";\nimport Extra from \"./slides/extra\";\nimport { HarborMaster } from \"./kits/harbor/master\";",
    );
    edit(
        &mut files,
        "deck.tsx",
        "<CorporateMaster />",
        "<CorporateMaster />\n    <HarborMaster />",
    );
    edit(
        &mut files,
        "deck.tsx",
        "<Summary />",
        "<Summary />\n      <Opening />\n      <Extra />",
    );
    files
}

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

fn errors(found: &[Diagnostic]) -> Vec<&Diagnostic> {
    found
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect()
}

fn of(code: Code, found: &[Diagnostic]) -> Vec<&Diagnostic> {
    found.iter().filter(|d| d.code == code).collect()
}

#[test]
fn a_kit_design_draws_its_calls_as_its_tree_draws() {
    let kit = kitted(&format!(
        "\n      <KpiTile key=\"k\" design=\"harbor/figure\" {FRAME} label=\"매출\" value=\"412억\" />"
    ));
    let written = kitted(&format!(
        "\n      <Shape key=\"k\" geometry=\"rect\" fill={{{{ scheme: \"accent2\" }}}} line=\"none\" {FRAME}>\n        <P align=\"ctr\"><R bold size=\"32pt\" color={{{{ scheme: \"bg1\" }}}}>412억</R></P>\n        <P align=\"ctr\"><R color={{{{ scheme: \"bg1\" }}}}>매출</R></P>\n      </Shape>"
    ));
    let found = findings(&kit);
    assert_eq!(errors(&found), Vec::<&Diagnostic>::new());
    assert_eq!(
        DeckModel::of(&built(&kit)).deck,
        DeckModel::of(&built(&written)).deck
    );
}

#[test]
fn a_kit_values_design_lays_its_values_under_the_call_over_the_library_design() {
    let call = |design: &str, extra: &str| {
        kitted(&format!(
            "\n      <KpiTile key=\"k\" design=\"{design}\" position=\"absolute\" inset=\"5cm auto auto 2cm\" width=\"6cm\" label=\"Revenue\" value=\"$41M\"{extra} />"
        ))
    };
    assert_eq!(
        DeckModel::of(&built(&call("harbor/tile", ""))).deck,
        DeckModel::of(&built(&call("basic", " valueSize=\"32pt\""))).deck
    );
}

#[test]
fn a_kit_pattern_design_and_a_list_design_build_on_the_kits_master() {
    let files = kitted(
        "\n      <ProcessSteps key=\"steps\" design=\"harbor/flow\" position=\"absolute\" inset=\"5cm auto auto 2cm\" width=\"20cm\" items={[\"접수\", \"검토\", \"승인\"]} />",
    );
    let found = findings(&files);
    assert_eq!(errors(&found), Vec::<&Diagnostic>::new());
    let made = built(&files);
    let deck = &DeckModel::of(&made).deck;
    let text = format!(
        "{:?}",
        deck.slides.iter().map(|s| &s.slide).collect::<Vec<_>>()
    );
    for word in ["Harbor review", "Third quarter", "접수", "검토", "승인"] {
        assert!(text.contains(word), "no {word} drawn");
    }
    let harbor = deck
        .masters
        .iter()
        .position(|m| m.layouts.iter().any(|l| l.key == "harbor-title"))
        .expect("the kit's master");
    assert_eq!(harbor, 1, "the kit's master stands after the deck's own");
}

#[test]
fn a_kit_values_design_takes_its_base_from_its_own_kit_first() {
    let call = |design: &str| {
        let mut files = kitted(&format!(
            "\n      <KpiTile key=\"k\" design=\"{design}\" {FRAME} label=\"Revenue\" value=\"$41M\" />"
        ));
        put(
            &mut files,
            "kits/harbor/components/KpiTile/designs/loud.json",
            r#"{ "component": "KpiTile", "id": "loud", "version": 1, "form": { "values": { "base": "figure", "values": { "valueSize": "44pt" } } }, "requiresContract": 1 }
"#,
        );
        files
    };
    let loud = call("harbor/loud");
    let found = findings(&loud);
    assert_eq!(errors(&found), Vec::<&Diagnostic>::new());
    let mut figure = call("harbor/figure");
    edit(
        &mut figure,
        "slides/extra.tsx",
        "value=\"$41M\"",
        "value=\"$41M\" valueSize=\"44pt\"",
    );
    assert_eq!(
        DeckModel::of(&built(&loud)).deck,
        DeckModel::of(&built(&figure)).deck
    );
}

#[test]
fn a_kit_design_a_call_names_wrong_is_design_unknown_with_the_kits_designs() {
    let files = kitted(&format!(
        "\n      <KpiTile key=\"k\" design=\"harbor/ring\" {FRAME} label=\"Revenue\" value=\"$41M\" />"
    ));
    let found = findings(&files);
    let unknown = of(Code::DesignUnknown, &found);
    assert_eq!(unknown.len(), 1, "{found:#?}");
    for id in ["harbor/figure", "harbor/tile", "basic"] {
        assert!(
            unknown[0].expected.iter().any(|e| e == id),
            "{:?}",
            unknown[0].expected
        );
    }
}

#[test]
fn a_kit_design_that_needs_a_newer_contract_than_the_deck_pins_is_refused_at_its_call() {
    let mut files = kitted(&format!(
        "\n      <KpiTile key=\"k\" design=\"harbor/figure\" {FRAME} label=\"Revenue\" value=\"$41M\" />"
    ));
    put(
        &mut files,
        "kits/harbor/components/PieChart/designs/round.json",
        r#"{ "component": "PieChart", "id": "round", "version": 1, "form": { "values": { "base": "basic", "values": {} } }, "requiresContract": 2 }
"#,
    );
    edit(
        &mut files,
        "kits/harbor/kit.json",
        "\"Cover\": 1,",
        "\"Cover\": 1, \"PieChart\": 2,",
    );
    edit(
        &mut files,
        ".typeslides/config.json",
        "\"PieChart\": 3, ",
        "\"PieChart\": 1, ",
    );
    edit(
        &mut files,
        "slides/extra.tsx",
        "<KpiTile key=\"k\"",
        "<PieChart key=\"pie\" design=\"harbor/round\" frame={{ x: \"12cm\", y: \"5cm\", width: \"8cm\", height: \"6cm\" }} categories={[\"A\", \"B\"]} series={[{ name: \"S\", values: [1, 2] }]} />\n      <KpiTile key=\"k\"",
    );
    edit(
        &mut files,
        "slides/extra.tsx",
        "import { KpiTile, ProcessSteps }",
        "import { KpiTile, PieChart, ProcessSteps }",
    );
    let found = findings(&files);
    let needs: Vec<&Diagnostic> = of(Code::DesignNeedsContract, &found)
        .into_iter()
        .filter(|d| d.message.contains("harbor/round"))
        .collect();
    assert_eq!(needs.len(), 1, "{found:#?}");
    assert_eq!(needs[0].actual.as_deref(), Some("1"));
    assert_eq!(needs[0].expected, ["2"]);
}

#[test]
fn a_copy_the_config_does_not_record_is_kit_invalid() {
    let mut files = kitted("");
    edit(
        &mut files,
        ".typeslides/config.json",
        "\"kits\": { \"harbor\": 1 },",
        "\"kits\": { \"harbor\": 2 },",
    );
    let found = findings(&files);
    let invalid = of(Code::KitInvalid, &found);
    assert_eq!(invalid.len(), 1, "{found:#?}");
    assert_eq!(invalid[0].actual.as_deref(), Some("version-mismatch"));
    assert_eq!(
        invalid[0].source.as_ref().map(|s| s.file.as_str()),
        Some("kits/harbor/kit.json")
    );
}

fn changed(paths: &[&str]) -> Changed {
    Changed::Files(
        paths
            .iter()
            .map(|p| (*p).to_string())
            .collect::<BTreeSet<_>>(),
    )
}

/// What one memoized build did: builds, slides written, slides kept.
fn step(memo: &mut Memo, files: &Files, fonts: &Arc<AppFonts>, paths: &[&str]) -> (u64, u64, u64) {
    let before: Work = memo.work();
    let kept = memo.build(
        files,
        ENTRY,
        Some(fonts),
        &if paths.is_empty() {
            Changed::All
        } else {
            changed(paths)
        },
    );
    let full = build(files, ENTRY, Some(fonts));
    match (&kept, &full) {
        (Ok(a), Ok(b)) => assert!(a == b, "the memoized build differs from the full build"),
        _ => panic!("the deck builds"),
    }
    let after = memo.work();
    (
        after.builds - before.builds,
        after.parts.parts_built - before.parts.parts_built,
        after.parts.parts_reused - before.parts.parts_reused,
    )
}

#[test]
fn an_edit_of_a_copys_file_builds_again_only_what_reads_it() {
    let fonts = fonts();
    let mut files = kitted(&format!(
        "\n      <KpiTile key=\"k\" design=\"harbor/figure\" {FRAME} label=\"매출\" value=\"412억\" />\n      <KpiTile key=\"t\" design=\"harbor/tile\" position=\"absolute\" inset=\"10cm auto auto 2cm\" width=\"6cm\" label=\"이익\" value=\"52억\" />"
    ));
    let mut memo = Memo::default();
    let (_, slides, _) = step(&mut memo, &files, &fonts, &[]);
    // A kit design's module: the one slide that calls it.
    let figure = "kits/harbor/components/KpiTile/designs/figure.tsx";
    edit(
        &mut files,
        figure,
        "geometry=\"rect\"",
        "geometry=\"roundRect\"",
    );
    assert_eq!(
        step(&mut memo, &files, &fonts, &[figure]),
        (1, 1, slides - 1)
    );
    // A kit values design's record the call reads through: the same slide.
    let tile = "kits/harbor/components/KpiTile/designs/tile.json";
    edit(&mut files, tile, "\"32pt\"", "\"30pt\"");
    assert_eq!(step(&mut memo, &files, &fonts, &[tile]), (1, 1, slides - 1));
    // A label, which no drawing reads: every slide kept.
    let figure_record = "kits/harbor/components/KpiTile/designs/figure.json";
    edit(
        &mut files,
        figure_record,
        "\"version\": 1,",
        "\"version\": 1, \"label\": \"Figure\",",
    );
    assert_eq!(
        step(&mut memo, &files, &fonts, &[figure_record]),
        (1, 0, slides)
    );
    // The copy's record, which no drawing reads: every slide kept.
    let record = "kits/harbor/kit.json";
    edit(
        &mut files,
        record,
        "\"weights\": [400, 700]",
        "\"weights\": [400]",
    );
    assert_eq!(step(&mut memo, &files, &fonts, &[record]), (1, 0, slides));
    // The copy's text, which no build reads.
    let strings = "kits/harbor/strings/en.ftl";
    edit(&mut files, strings, "kit = Harbor", "kit = Harbour");
    assert_eq!(step(&mut memo, &files, &fonts, &[strings]), (0, 0, 0));
    // The kit's master: every slide on it, and no slide of the deck's own master.
    let master = "kits/harbor/master.tsx";
    edit(&mut files, master, "\"36pt\"", "\"34pt\"");
    let before = memo.work();
    let slides_before = common::slides_work(&memo);
    let (builds, built, kept) = step(&mut memo, &files, &fonts, &[master]);
    // The slides' parts read no master's content: the master is built again, no slide's part
    // is written again, and only slides on the kit's master are laid out again.
    assert_eq!((builds, built, kept), (1, 0, slides));
    let after = memo.work();
    let slides_after = common::slides_work(&memo);
    assert_eq!(slides_after.masters_built - slides_before.masters_built, 1);
    let laid_out = after.parts.parts_laid_out - before.parts.parts_laid_out;
    assert!(
        (1..=2).contains(&laid_out),
        "{laid_out} slides laid out again; the kit's master holds the opening and extra slides"
    );
}
