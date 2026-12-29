//! Kits applied to a deck (`docs/design/component-model.md`, 「키트」, 「실시간 편집 경로」):
//! installing the harbor kit checks its records and designs, the plan of applying it moves every
//! slide and swaps every call, and the one patch that applies it, or no kit, builds through the
//! memo exactly as a full build of the edited files does.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use typecore_color::SchemeColorKey;
use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_registry::steps::{block_on, until};
use typecore_registry::{Child, Node, Severity};
use typeslides_doc::{
    DeckModel, ENTRY, Memo, SlidesMemo, SlidesWork, SourceEdit, build, evaluate, read_folder,
};
use typeslides_lang::{
    InstalledKit, KitAnswers, KitCallChange, KitScope, KitTarget, KitsLeft, LiteralColor,
    beside_kit, install_kit, kit_apply_edits, kit_apply_plan, kit_cover, kit_design_edits,
    theme_color_edits,
};
use typeslides_registry::Registry;
use typeslides_registry::contract::{DeckComponents, SampleSpec};
use typeslides_registry::kits::KitReason;

use crate::common;
use common::applied;
use typeslides_registry::PRESENTATION_COMPONENTS;

const SUMMARY: &str = "slides/summary.tsx";

/// The work the presentation's own step of `memo` did so far.
fn slides_work(memo: &Memo) -> SlidesWork {
    memo.part_memo::<SlidesMemo>()
        .expect("the memo keeps the presentation's step")
        .work()
}

fn read(dir: &str) -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join(dir)).expect("the folder reads")
}

fn harbor() -> Files {
    read("../../testing/kits/harbor")
}

fn replaced(mut files: Files, file: &str, from: &str, to: &str) -> Files {
    let text = String::from_utf8(files[file].clone()).expect("UTF-8");
    assert!(text.contains(from), "{from} is not in {file}");
    files.insert(file.into(), text.replacen(from, to, 1).into_bytes());
    files
}

/// `files`, a kit folder, with `from` replaced by `to` in `file` and in its published copy of
/// version 1, so the kit still publishes the version it states.
fn republished(files: Files, file: &str, from: &str, to: &str) -> Files {
    let (stem, ext) = file.rsplit_once('.').expect("an extension");
    let files = replaced(files, file, from, to);
    replaced(files, &format!("{stem}.1.{ext}"), from, to)
}

fn fonts() -> Arc<AppFonts> {
    common::app_fonts()
}

fn installed(files: &Files) -> InstalledKit {
    install_kit(
        &Registry::new(&PRESENTATION_COMPONENTS),
        files,
        Some(&fonts()),
    )
}

/// The quarterly deck with a tile, a figure tile, a step chain written with its alias and a
/// band on the summary slide, and two text boxes laid out by a `Box` on the plan slide.
fn deck() -> Files {
    let files = read("../../testing/decks/quarterly");
    let files = replaced(
        files,
        "slides/plan.tsx",
        "import {",
        "import { Box, TextBox,",
    );
    let files = replaced(
        files,
        "slides/plan.tsx",
        "<Title>다음 분기 계획</Title>",
        "<Title>다음 분기 계획</Title>\n      <Box key=\"pair\" position=\"absolute\" inset=\"12cm auto auto 1cm\" width=\"20cm\" height=\"3cm\" display=\"flex\" gap=\"1cm\">\n        <TextBox key=\"left\" flexGrow={1}>왼쪽</TextBox>\n        <TextBox key=\"right\" flexGrow={1}>오른쪽</TextBox>\n      </Box>",
    );
    let files = replaced(
        files,
        SUMMARY,
        "import { BulletList,",
        "import { BulletList, ChevronSteps, KpiTile, TakeawayBand,",
    );
    replaced(
        files,
        SUMMARY,
        "      <DateTime key=\"date\" />",
        "      <KpiTile key=\"kpi\" design=\"basic\" position=\"absolute\" inset=\"13cm auto auto 2cm\" width=\"6cm\" label=\"매출\" value=\"412억\" delta=\"+18%\" upColor=\"#1B5E20\" />\n      <KpiTile key=\"head\" design=\"headline\" position=\"absolute\" inset=\"13cm auto auto 9cm\" width=\"6cm\" label=\"이익\" value=\"52억\" delta=\"+4%\" />\n      <ChevronSteps key=\"steps\" position=\"absolute\" inset=\"13cm auto auto 16cm\" width=\"16cm\" stepHeight=\"2cm\" items={[\"접수\", \"검토\", \"승인\"]} />\n      <TakeawayBand key=\"band\" frame={{ x: \"2cm\", y: \"16cm\", width: \"20cm\", height: \"1.5cm\" }}>신규 고객이 성장을 이끈다</TakeawayBand>\n      <DateTime key=\"date\" />",
    )
}

fn tree(files: &Files) -> Node {
    evaluate(files, ENTRY).expect("the deck evaluates").root
}

fn path_of(node: &Node, component: &str, key: &str) -> String {
    fn find(node: &Node, component: &str, key: &str) -> Option<String> {
        if node.component == component && node.key.as_deref() == Some(key) {
            return Some(node.path.to_string());
        }
        node.children.iter().find_map(|c| match c {
            Child::Node(n) => find(n, component, key),
            Child::Text(_) => None,
        })
    }
    find(node, component, key).unwrap_or_else(|| panic!("no <{component} key={key:?}>"))
}

/// Applies `edits` to `files` through `memo`: the memoized build equals the full build of the
/// edited files; answers the slides written again.
fn through_memo(
    memo: &mut Memo,
    files: &mut Files,
    edits: &[SourceEdit],
    fonts: &Arc<AppFonts>,
) -> u64 {
    *files = applied(files, edits);
    let changed = Changed::Files(
        edits
            .iter()
            .map(|e| e.file.clone())
            .collect::<BTreeSet<_>>(),
    );
    let before = memo.work();
    let incremental = memo
        .build(files, ENTRY, Some(fonts), &changed)
        .expect("the edited deck builds");
    let full = build(files, ENTRY, Some(fonts)).expect("the edited deck builds in full");
    assert!(
        incremental == full,
        "the memoized build differs from the full one"
    );
    let errors: Vec<_> = full
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
    memo.work().parts.parts_built - before.parts.parts_built
}

#[test]
fn the_harbor_kit_installs_with_every_design_passing() {
    let kit = installed(&harbor());
    assert!(kit.check.installs(), "{:#?}", kit.check.findings);
    for d in &kit.check.designs {
        assert!(
            d.passes,
            "{}/{}: {:#?}",
            d.component, d.design, d.diagnostics
        );
    }
    assert_eq!(kit.check.designs.len(), 4);
    assert_eq!(kit.design_for("ProcessSteps", "chevron"), Some("flow"));
}

#[test]
fn a_design_that_fails_its_checks_stays_out_of_the_copy_and_the_plan() {
    let files = republished(
        harbor(),
        "components/KpiTile/designs/figure.tsx",
        "fill={{ scheme: \"accent2\" }}",
        "fill=\"#FF5A5F\"",
    );
    let kit = installed(&files);
    assert!(kit.check.installs(), "{:#?}", kit.check.findings);
    let figure = kit
        .check
        .designs
        .iter()
        .find(|d| d.design == "figure")
        .expect("the figure design");
    assert!(!figure.passes);
    assert!(
        figure
            .diagnostics
            .iter()
            .any(|d| d.actual.as_deref() == Some("design-color-literal")
                || d.message.contains("color")),
        "{:#?}",
        figure.diagnostics
    );
    assert!(
        !kit.copy().keys().any(|p| p.contains("figure")),
        "{:?}",
        kit.copy().keys().collect::<Vec<_>>()
    );
    // The headline tile then takes the kit's default design.
    assert_eq!(kit.design_for("KpiTile", "headline"), Some("tile"));
}

#[test]
fn a_master_module_that_breaks_the_kits_rules_refuses_the_kit() {
    let files = republished(
        harbor(),
        "master.tsx",
        "export function HarborMaster()",
        "export function PortMaster()",
    );
    let kit = installed(&files);
    let reasons: Vec<KitReason> = kit.check.findings.iter().map(|f| f.reason).collect();
    assert!(reasons.contains(&KitReason::MasterExport), "{reasons:?}");
    assert!(!kit.check.installs());
    // A binding, for its effect alone, and exported again.
    for import in [
        "import { corporateTheme } from",
        "import",
        "export { corporateTheme } from",
    ] {
        let files = republished(
            harbor(),
            "components/ProcessSteps/designs/flow.tsx",
            "import type { ProcessStepsContract } from \"@typeslides/library\";",
            &format!(
                "import type {{ ProcessStepsContract }} from \"@typeslides/library\";\n{import} \"../../../../theme\";"
            ),
        );
        let kit = installed(&files);
        assert!(
            kit.check
                .findings
                .iter()
                .any(|f| f.reason == KitReason::ImportScope),
            "{import}: {:#?}",
            kit.check.findings
        );
    }
}

#[test]
fn applying_the_kit_and_then_no_kit_builds_through_the_memo_as_in_full() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let fonts = fonts();
    let kit = installed(&harbor());
    let mut files = deck();
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the deck builds");
    let first_model = DeckModel::of(&first);
    let slides = first_model.deck.slides.len() as u64;

    // The kit: every slide takes the kit master's layout with its placeholder set, and every
    // call the design that replaces its own, else the kit's default.
    let root = tree(&files);
    let built = build(&files, ENTRY, Some(&fonts)).expect("the deck builds");
    let plan = kit_apply_plan(
        &registry,
        &files,
        &root,
        &built,
        KitTarget::Kit(&kit),
        &KitScope::Deck,
        Some(&fonts),
    )
    .expect("the plan");
    assert_eq!(plan.master, "harbor");
    assert_eq!(plan.slides.len() as u64, slides);
    assert!(
        plan.slides
            .iter()
            .all(|s| s.to == "harbor-content" && s.exact),
        "{:#?}",
        plan.slides
    );
    let call = |key: &str| {
        plan.calls
            .iter()
            .find(|c| c.element.ends_with(&format!("[\"{key}\"]")))
            .unwrap_or_else(|| panic!("no call {key}: {:#?}", plan.calls))
    };
    assert_eq!(call("kpi").to.as_deref(), Some("harbor/tile"));
    assert_eq!(call("head").to.as_deref(), Some("harbor/figure"));
    // The headline design hides the change already, so nothing more is hidden.
    assert!(call("head").hidden.is_empty(), "{:?}", call("head").hidden);
    assert_eq!(call("steps").to.as_deref(), Some("harbor/flow"));
    assert_eq!(call("band").change, KitCallChange::NoKitDesign);
    assert!(
        plan.colors
            .iter()
            .any(|c| c.color == "#1B5E20" && c.prop == "upColor"),
        "{:#?}",
        plan.colors
    );
    assert!(plan.removes.is_empty());
    let edits = kit_apply_edits(
        &registry,
        &files,
        &root,
        KitTarget::Kit(&kit),
        &plan,
        &KitAnswers::default(),
    )
    .expect("the edits");
    // One patch: the copy created, the entry module, the config and the slide modules written.
    assert!(
        edits
            .iter()
            .any(|e| e.create && e.file == "kits/harbor/kit.json")
    );
    assert_eq!(through_memo(&mut memo, &mut files, &edits, &fonts), slides);
    let summary = String::from_utf8_lossy(&files[SUMMARY]).to_string();
    assert!(
        summary.contains("<ProcessSteps design=\"harbor/flow\" key=\"steps\""),
        "{summary}"
    );
    // The alias the swap wrote out leaves its import.
    assert!(!summary.contains("ChevronSteps"), "{summary}");
    assert!(summary.contains("design=\"harbor/figure\""), "{summary}");
    let deck_module = String::from_utf8_lossy(&files[ENTRY]).to_string();
    assert!(deck_module.contains("import { HarborMaster } from \"./kits/harbor/master\";"));
    assert!(
        String::from_utf8_lossy(&files[".typeslides/config.json"])
            .contains("\"kits\": { \"harbor\": 1 }")
    );

    // No kit: every slide back on the deck's own master, every call on the library design its
    // kit design replaces first, and the copy taken out.
    let root = tree(&files);
    let built = build(&files, ENTRY, Some(&fonts)).expect("the kitted deck builds");
    let plan = kit_apply_plan(
        &registry,
        &files,
        &root,
        &built,
        KitTarget::None,
        &KitScope::Deck,
        Some(&fonts),
    )
    .expect("the plan");
    assert_eq!(plan.master, "corporate");
    // No kit lacks no design: only the calls of kit designs are in the plan.
    assert!(
        plan.calls.iter().all(|c| c.change == KitCallChange::Swap),
        "{:#?}",
        plan.calls
    );
    assert!(
        plan.slides.iter().all(|s| s.to == "title-content"),
        "{:#?}",
        plan.slides
    );
    assert_eq!(plan.removes, ["harbor"]);
    let call = |key: &str| {
        plan.calls
            .iter()
            .find(|c| c.element.ends_with(&format!("[\"{key}\"]")))
            .unwrap_or_else(|| panic!("no call {key}: {:#?}", plan.calls))
    };
    assert_eq!(call("kpi").to.as_deref(), Some("basic"));
    assert_eq!(call("head").to.as_deref(), Some("headline"));
    assert_eq!(call("steps").to.as_deref(), Some("chevron"));
    let edits = kit_apply_edits(
        &registry,
        &files,
        &root,
        KitTarget::None,
        &plan,
        &KitAnswers::default(),
    )
    .expect("the edits");
    assert!(
        edits
            .iter()
            .any(|e| e.delete && e.file == "kits/harbor/kit.json")
    );
    assert_eq!(through_memo(&mut memo, &mut files, &edits, &fonts), slides);
    assert!(!files.keys().any(|p| p.starts_with("kits/")));
    let deck_module = String::from_utf8_lossy(&files[ENTRY]).to_string();
    assert!(!deck_module.contains("HarborMaster"), "{deck_module}");
    assert_eq!(deck_module, String::from_utf8_lossy(&deck()[ENTRY]));
    assert!(!String::from_utf8_lossy(&files[".typeslides/config.json"]).contains("harbor"));
}

#[test]
fn a_swap_names_what_the_kit_design_newly_hides_and_the_design_settings_it_takes_out() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let fonts = fonts();
    let files = republished(
        harbor(),
        "components/KpiTile/designs/figure.json",
        "\"replaces\": [\"headline\"]",
        "\"replaces\": [\"headline\", \"basic\"]",
    );
    let kit = installed(&files);
    assert!(kit.check.installs(), "{:#?}", kit.check.findings);
    let deck = deck();
    let root = tree(&deck);
    let built = build(&deck, ENTRY, Some(&fonts)).expect("the deck builds");
    let plan = kit_apply_plan(
        &registry,
        &deck,
        &root,
        &built,
        KitTarget::Kit(&kit),
        &KitScope::Deck,
        Some(&fonts),
    )
    .expect("the plan");
    let kpi = plan
        .calls
        .iter()
        .find(|c| c.element.ends_with("[\"kpi\"]"))
        .expect("the tile");
    assert_eq!(kpi.to.as_deref(), Some("harbor/figure"));
    assert_eq!(kpi.hidden, ["delta"]);
    assert_eq!(kpi.removed, ["upColor"]);
}

#[test]
fn a_plan_names_the_component_a_kit_design_draws_that_the_deck_builds_too_old() {
    // The kit's steps stand over a table of them with an alt text, which the table takes from
    // its second contract version on, as the kit states.
    let module = "components/ProcessSteps/designs/flow.tsx";
    let steps = [
        (
            "import type { LayoutItemProps }",
            "import { DataTable } from \"@typeslides/library\";\nimport type { LayoutItemProps }",
        ),
        (
            "    <Box {...place} flexDirection=\"row\" gap=\"0.3cm\">\n",
            "    <Box {...place} flexDirection=\"column\" gap=\"0.3cm\">\n    <DataTable rows={[items]} columns={items.map(() => \"3cm\")} descr={items.join(\", \")} />\n    <Box flexDirection=\"row\" gap=\"0.3cm\">\n",
        ),
        ("    </Box>\n", "    </Box>\n    </Box>\n"),
    ];
    let files = steps.iter().fold(harbor(), |files, (from, to)| {
        republished(files, module, from, to)
    });
    let unstated = installed(&files);
    let drawn = unstated.check.designs.iter().find(|d| d.design == "flow");
    assert!(!drawn.expect("the flow design").passes);
    let files = republished(
        files,
        "kit.json",
        "\"requires\": { \"Cover\": 1,",
        "\"requires\": { \"Cover\": 1, \"DataTable\": 2,",
    );
    let kit = installed(&files);
    let flow = kit.check.designs.iter().find(|d| d.design == "flow");
    let flow = flow.expect("the flow design");
    assert!(flow.passes, "{:#?}", flow.diagnostics);

    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let fonts = fonts();
    let steps = |files: &Files| {
        let root = tree(files);
        let built = build(files, ENTRY, Some(&fonts)).expect("the deck builds");
        let kit = KitTarget::Kit(&kit);
        let scope = KitScope::Deck;
        let plan = kit_apply_plan(&registry, files, &root, &built, kit, &scope, Some(&fonts));
        let calls = plan.expect("the plan").calls;
        let steps = calls
            .into_iter()
            .find(|c| c.element.ends_with("[\"steps\"]"));
        let steps = steps.expect("the steps");
        (steps.change, steps.to)
    };
    // The deck pins the table to the version that takes an alt text.
    let files = deck();
    let to = Some("harbor/flow".to_string());
    assert_eq!(steps(&files), (KitCallChange::Swap, to));
    let config = ".typeslides/config.json";
    let files = replaced(files, config, "\"DataTable\": 2", "\"DataTable\": 1");
    let files = replaced(
        files,
        SUMMARY,
        "        descr=\"분기별 제품 매출 표\"\n",
        "",
    );
    let needs = KitCallChange::NeedsContract {
        update: "DataTable".into(),
        version: 2,
    };
    assert_eq!(steps(&files), (needs, None));
}

#[test]
fn one_kit_design_put_in_copies_the_kit_and_builds_its_slide_alone() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let fonts = fonts();
    let kit = installed(&harbor());
    let mut files = deck();
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the deck builds");
    let laid_first = memo.work().parts.parts_laid_out;
    assert!(laid_first > 1, "{laid_first} slides laid out");
    let root = tree(&files);
    let edits = kit_design_edits(
        &registry,
        &files,
        &root,
        &kit,
        &path_of(&root, "KpiTile", "head"),
        "figure",
    )
    .expect("the edits");
    assert!(
        !edits.iter().any(|e| e.file == ENTRY),
        "the deck's master stays"
    );
    let before = memo.work();
    let slides_before = slides_work(&memo);
    assert_eq!(through_memo(&mut memo, &mut files, &edits, &fonts), 1);
    // The config's new `kits` member reaches the build as a record: the other slides keep
    // their layouts.
    let laid_out = memo.work().parts.parts_laid_out - before.parts.parts_laid_out;
    let kept = slides_work(&memo).slides_layout_reused - slides_before.slides_layout_reused;
    assert_eq!((laid_out, kept), (1, laid_first - 1));
    assert!(String::from_utf8_lossy(&files[SUMMARY]).contains("design=\"harbor/figure\""));
}

#[test]
fn a_kit_laid_beside_a_deck_offers_its_designs_and_names_the_files_an_edit_writes() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let kit = installed(&harbor());
    let files = deck();
    let beside = beside_kit(&files, &kit).expect("the kit beside the deck");
    let held = DeckComponents::of_files(&registry, &beside);
    let designs = held.design_ids(&registry, "KpiTile");
    assert!(
        designs.iter().any(|id| id == "harbor/figure"),
        "{designs:?}"
    );
    let own = DeckComponents::of_files(&registry, &files);
    assert!(own.kit("harbor").is_none(), "the deck itself holds no kit");
    let copy = DeckComponents::of_files(&registry, &kit.copy());
    let with = own.with_kits(&copy);
    assert!(with.kit("harbor").is_some());
    assert_eq!(with.design_ids(&registry, "KpiTile"), designs);

    // The files in front are those the edit that puts one design in writes beside the call.
    let root = tree(&files);
    let head = path_of(&root, "KpiTile", "head");
    let edits = kit_design_edits(&registry, &files, &root, &kit, &head, "figure");
    let written: Files = applied(&files, &edits.expect("the edits"))
        .into_iter()
        .filter(|(path, bytes)| path != SUMMARY && files.get(path) != Some(bytes))
        .collect();
    assert_eq!(*beside.own(), written);
}

#[test]
fn a_kit_whose_layout_id_the_deck_has_is_refused_with_the_build_error() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let files = republished(
        harbor(),
        "master.tsx",
        "<Layout id=\"harbor-content\" key=\"harbor-content\"",
        "<Layout id=\"title-content\" key=\"title-content\"",
    );
    let kit = installed(&files);
    assert!(kit.check.installs(), "{:#?}", kit.check.findings);
    let deck = deck();
    let root = tree(&deck);
    let built = build(&deck, ENTRY, Some(&fonts())).expect("the deck builds");
    let refused = kit_apply_plan(
        &registry,
        &deck,
        &root,
        &built,
        KitTarget::Kit(&kit),
        &KitScope::Deck,
        Some(&fonts()),
    )
    .unwrap_err();
    assert!(refused.to_string().contains("does not build"), "{refused}");
}

/// [`deck`] with a second master of the deck's own, `second`, whose one layout the cover slide
/// follows.
fn two_master_deck() -> Files {
    let mut files = deck();
    let corporate = String::from_utf8(files["masters/corporate.tsx"].clone()).expect("UTF-8");
    let second = corporate
        .replace("CorporateMaster", "SecondMaster")
        .replace("id=\"corporate\"", "id=\"second\"")
        .replace("id=\"title-content\"", "id=\"second-content\"");
    assert!(second.contains("second-content"), "{second}");
    files.insert("masters/second.tsx".into(), second.into_bytes());
    let files = replaced(
        files,
        ENTRY,
        "import { CorporateMaster } from \"./masters/corporate\";",
        "import { CorporateMaster } from \"./masters/corporate\";\nimport { SecondMaster } from \"./masters/second\";",
    );
    let files = replaced(
        files,
        ENTRY,
        "<CorporateMaster />",
        "<CorporateMaster />\n    <SecondMaster />",
    );
    replaced(
        files,
        "slides/cover.tsx",
        "layout=\"title-content\"",
        "layout=\"second-content\"",
    )
}

#[test]
fn a_kit_applied_to_one_master_keeps_the_slides_outside_it() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let fonts = fonts();
    let kit = installed(&harbor());
    let mut files = two_master_deck();
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the deck builds");
    let first_model = DeckModel::of(&first);
    let slides = first_model.deck.slides.len() as u64;
    let root = tree(&files);
    let built = build(&files, ENTRY, Some(&fonts)).expect("the deck builds");
    let plan = kit_apply_plan(
        &registry,
        &files,
        &root,
        &built,
        KitTarget::Kit(&kit),
        &KitScope::Master {
            master: "corporate".into(),
        },
        Some(&fonts),
    )
    .expect("the plan");
    assert_eq!(plan.slides.len() as u64, slides - 1, "{:#?}", plan.slides);
    assert!(
        !plan.slides.iter().any(|s| s.slide.contains("\"cover\"")),
        "{:#?}",
        plan.slides
    );
    let edits = kit_apply_edits(
        &registry,
        &files,
        &root,
        KitTarget::Kit(&kit),
        &plan,
        &KitAnswers::default(),
    )
    .expect("the edits");
    let before = memo.work();
    // Incremental equals full (checked by the helper); the cover on the other master is reused.
    assert_eq!(
        through_memo(&mut memo, &mut files, &edits, &fonts),
        slides - 1
    );
    assert_eq!(
        memo.work().parts.parts_reused - before.parts.parts_reused,
        1
    );
    let cover = String::from_utf8_lossy(&files["slides/cover.tsx"]).to_string();
    assert!(cover.contains("layout=\"second-content\""), "{cover}");
}

/// The literal colors a plan lists are written as the theme color answered, in the same patch;
/// without an answer they stay.
#[test]
fn literal_colors_become_the_theme_color_answered_in_the_same_patch() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let fonts = fonts();
    let kit = installed(&harbor());
    let files = deck();
    let root = tree(&files);
    let built = build(&files, ENTRY, Some(&fonts)).expect("the deck builds");
    let target = KitTarget::Kit(&kit);
    let plan = kit_apply_plan(
        &registry,
        &files,
        &root,
        &built,
        target,
        &KitScope::Deck,
        Some(&fonts),
    )
    .expect("the plan");
    let summary = |answers: &KitAnswers| {
        let edits =
            kit_apply_edits(&registry, &files, &root, target, &plan, answers).expect("the edits");
        let after = applied(&files, &edits);
        build(&after, ENTRY, Some(&fonts)).expect("the deck with the kit builds");
        String::from_utf8(after[SUMMARY].clone()).expect("UTF-8")
    };
    assert!(summary(&KitAnswers::default()).contains("upColor=\"#1B5E20\""));
    let recolored = summary(&KitAnswers {
        colors: Some(SchemeColorKey::Accent1),
        ..KitAnswers::default()
    });
    assert!(!recolored.contains("#1B5E20"), "{recolored}");
    assert!(
        recolored.contains("upColor={{ scheme: \"accent1\" }}"),
        "{recolored}"
    );
}

/// What a kit leaves on the slides of its master is what its plan named: the calls it has no
/// design of and the literal colors. An edit has the slide it changed read again alone.
#[test]
fn what_a_kit_leaves_is_read_again_of_the_slide_an_edit_changed_alone() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let fonts = fonts();
    let kit = installed(&harbor());
    let mut files = deck();
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the deck builds");
    let mut left = KitsLeft::default();
    let mut read = |memo: &Memo, files: &Files| {
        let tree = &memo.evaluated().expect("evaluated").root;
        let built = memo.kept().expect("built");
        let found = left.read(&registry, files, tree, built);
        (found, left.slides_read())
    };
    assert_eq!(read(&memo, &files), (Vec::new(), 0), "no kit is applied");

    let root = tree(&files);
    let built = build(&files, ENTRY, Some(&fonts)).expect("the deck builds");
    let target = KitTarget::Kit(&kit);
    let plan = kit_apply_plan(
        &registry,
        &files,
        &root,
        &built,
        target,
        &KitScope::Deck,
        Some(&fonts),
    )
    .expect("the plan");
    let answers = KitAnswers::default();
    let edits =
        kit_apply_edits(&registry, &files, &root, target, &plan, &answers).expect("the edits");
    through_memo(&mut memo, &mut files, &edits, &fonts);
    let (found, slides) = read(&memo, &files);
    let [of] = found.as_slice() else {
        panic!("one kit: {found:#?}")
    };
    assert_eq!((of.kit.as_str(), of.version), ("harbor", plan.version));
    assert_eq!(of.slides.len(), plan.slides.len());
    assert_eq!(slides, plan.slides.len());
    let named: Vec<(String, &str)> = plan
        .calls
        .iter()
        .filter(|c| c.change == KitCallChange::NoKitDesign)
        .map(|c| (c.element.clone(), c.component.as_str()))
        .collect();
    let calls: Vec<(String, &str)> = of
        .calls
        .iter()
        .map(|c| (c.element.to_string(), c.component.as_str()))
        .collect();
    assert_eq!(calls, named);
    let colors: Vec<LiteralColor> = of.colors.iter().map(|c| c.color.clone()).collect();
    assert_eq!(colors, plan.colors);

    // The colors of one slide written as a color of the theme.
    let green = of.colors.iter().find(|c| c.color.color == "#1B5E20");
    let slide = green.expect("the color of the tile").slide;
    let of_slide = of.colors.iter().filter(|c| c.slide == slide);
    let edits = theme_color_edits(
        &files,
        &memo.evaluated().expect("evaluated").root,
        of_slide.map(|c| &c.color),
        SchemeColorKey::Accent1,
    );
    through_memo(&mut memo, &mut files, &edits, &fonts);
    let (after, slides_after) = read(&memo, &files);
    assert_eq!(slides_after, slides + 1, "the slide changed alone");
    assert_eq!(after[0].calls, of.calls);
    let others = of.colors.iter().filter(|c| c.slide != slide);
    assert!(after[0].colors.iter().eq(others), "{after:#?}");

    // A reading let go after its first slide keeps that slide for the next.
    let tree = &memo.evaluated().expect("evaluated").root;
    let built = memo.kept().expect("built");
    let mut steps = 0;
    let mut stepped = KitsLeft::default();
    let reading = stepped.read_stepping(&registry, &files, tree, built);
    let let_go = block_on(until(reading, || {
        steps += 1;
        steps > 1
    }));
    assert_eq!(let_go, None);
    assert_eq!(stepped.slides_read(), 1);
    assert_eq!(stepped.read(&registry, &files, tree, built), after);
    assert_eq!(stepped.slides_read(), slides);
}

/// A kit is shown by its cover, a slide on its own master, and by the first block it draws.
#[test]
fn a_kit_is_shown_by_its_cover_and_by_a_block_in_its_look() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let kit = installed(&harbor());
    let asked = RefCell::new(Vec::new());
    let shown = kit_cover(
        &registry,
        &kit,
        Some(&fonts()),
        &|_, component, design| {
            asked
                .borrow_mut()
                .push((component.to_owned(), design.to_owned()));
            Ok(SampleSpec::default())
        },
        &mut |built| Arc::clone(&DeckModel::of(built).deck),
    )
    .expect("the kit draws");
    let named = |component: &str, design: &str| (component.to_owned(), design.to_owned());
    assert_eq!(
        asked.into_inner(),
        [
            named("Cover", "harbor/plain"),
            named("KpiTile", "harbor/tile")
        ]
    );
    assert_eq!(shown.len(), 2);
    for deck in &shown {
        assert_eq!(deck.slides.len(), 1);
        assert_eq!(deck.masters.len(), 1);
    }
}
