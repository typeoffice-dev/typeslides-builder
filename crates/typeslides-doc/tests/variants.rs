//! Document variants (`docs/design/deck-inputs.md`, 「문서 변형」): a variant build equals the
//! build of the deck with its values and translations written in the source, keeps every
//! position the source's, keeps or drops each `Variant`'s children, fits the slides to a size
//! option, reports the variant codes, and, through the memo, builds again only the slides a
//! variant edit changes, as the full build does.

use crate::common;

use std::collections::BTreeSet;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::Files;
use typeslides_doc::{
    Code, DeckModel, ENTRY, Memo, VariantSelection, build, build_variant, variants_report,
};
use typeslides_model::deck::Deck;

const MASTER: &str = include_str!("../../../testing/eval/decks/new/master.tsx");
const THEME: &str = include_str!("../../../testing/eval/decks/new/theme.ts");

const DECK: &str = r#"import { Presentation, Section, Variant } from "@typeslides/components";
import { DefaultMaster } from "./master";
import Cover from "./slides/cover";
import Results from "./slides/results";
import Detail from "./slides/detail";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <DefaultMaster />
    <Section name="Default Section">
      <Cover />
      <Results />
      <Variant except={{ audience: ["exec"] }}>
        <Detail />
      </Variant>
    </Section>
  </Presentation>
);
"#;

const COVER: &str = r#"import { Box, CenteredTitle, Shape, Slide, Subtitle } from "@typeslides/components";

export default function Cover() {
  return (
    <Slide layout="title" key="cover">
      <CenteredTitle>분기 보고</CenteredTitle>
      <Subtitle>재무팀</Subtitle>
      <Box key="band" position="absolute" inset="16cm auto auto 2cm" width="10cm" height="1cm" flexDirection="row" gap="1cm">
        <Shape key="left" geometry="rect" flexGrow={1} />
        <Shape key="right" geometry="rect" flexGrow={1} />
      </Box>
    </Slide>
  );
}
"#;

const RESULTS: &str = r#"import { P, R, Shape, Slide, TextBox, Title } from "@typeslides/components";

const quarter = "3분기";

export default function Results() {
  return (
    <Slide layout="titleOnly" key="results">
      <Title>분기 핵심 지표</Title>
      <TextBox key="summary" frame={{ x: "2cm", y: "5cm", width: "20cm", height: "3cm" }}>
        <P>매출은 <R bold>412억</R> 원으로 {quarter} 기준이다</P>
      </TextBox>
      <Shape key="badge" geometry="ellipse" frame={{ x: "25cm", y: "5cm", width: "4cm", height: "4cm" }} />
    </Slide>
  );
}
"#;

const DETAIL: &str = r#"import { Slide, Title } from "@typeslides/components";

export default function Detail() {
  return (
    <Slide layout="titleOnly" key="detail">
      <Title>세부 내역</Title>
    </Slide>
  );
}
"#;

const CONFIG: &str = r#"{
  "variants": {
    "size": [{ "id": "a4", "label": "A4 유인물", "width": "29.7cm", "height": "21cm" }],
    "language": [{ "id": "en", "label": "English", "lang": "en-US" }],
    "audience": [{ "id": "exec", "label": "임원용" }]
  }
}
"#;

const TITLE: &str = "slides/results.tsx#default/Slide[\"results\"]/Title[0]@$text";
const SUMMARY: &str =
    "slides/results.tsx#default/Slide[\"results\"]/TextBox[\"summary\"]/P[0]@$text";
const BADGE_FRAME: &str = "slides/results.tsx#default/Slide[\"results\"]/Shape[\"badge\"]@frame";
const BADGE_GEOMETRY: &str =
    "slides/results.tsx#default/Slide[\"results\"]/Shape[\"badge\"]@geometry";

fn english() -> String {
    serde_json::json!({
        "texts": {
            TITLE: { "source": "분기 핵심 지표", "text": "Key metrics this quarter" },
            SUMMARY: {
                "source": "매출은 <1>412억</1> 원으로 {quarter} 기준이다",
                "text": "Revenue was <1>41.2B</1> KRW as of {quarter}"
            },
            "slides/cover.tsx#default/Slide[\"cover\"]/CenteredTitle[0]@$text":
                { "source": "분기 보고", "text": "Quarterly report" },
            "slides/cover.tsx#default/Slide[\"cover\"]/Subtitle[1]@$text":
                { "source": "재무팀", "text": "Finance" },
            "slides/detail.tsx#default/Slide[\"detail\"]/Title[0]@$text":
                { "source": "세부 내역", "text": "Details" }
        }
    })
    .to_string()
}

fn exec() -> String {
    serde_json::json!({
        "values": {
            BADGE_FRAME: { "x": "24cm", "y": "4cm", "width": "6cm", "height": "6cm" },
            BADGE_GEOMETRY: "rect"
        },
        "texts": {
            TITLE: { "source": "분기 핵심 지표", "text": "핵심 지표 요약" }
        }
    })
    .to_string()
}

fn deck() -> Files {
    Files::from([
        ("deck.tsx".into(), DECK.into()),
        ("master.tsx".into(), MASTER.into()),
        ("theme.ts".into(), THEME.into()),
        ("slides/cover.tsx".into(), COVER.into()),
        ("slides/results.tsx".into(), RESULTS.into()),
        ("slides/detail.tsx".into(), DETAIL.into()),
        (".typeslides/config.json".into(), CONFIG.into()),
        ("variants/language/en.json".into(), english().into_bytes()),
        ("variants/audience/exec.json".into(), exec().into_bytes()),
    ])
}

fn selection(text: &str) -> VariantSelection {
    VariantSelection::parse(text).unwrap()
}

fn built(files: &Files, text: &str) -> Built {
    build_variant(files, ENTRY, None, &selection(text)).unwrap_or_else(|e| panic!("{e}"))
}

fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

fn slide_count(deck: &Deck) -> usize {
    deck.slides.len()
}

fn codes(built: &Built, code: Code) -> usize {
    built.diagnostics.iter().filter(|d| d.code == code).count()
}

/// The source of the deck with the `exec` option written in: what a variant build of it must
/// equal.
fn exec_written() -> Files {
    let mut files = deck();
    files.remove("variants/audience/exec.json");
    files.remove("variants/language/en.json");
    edit(
        &mut files,
        "slides/results.tsx",
        "frame={{ x: \"25cm\", y: \"5cm\", width: \"4cm\", height: \"4cm\" }}",
        "frame={{ x: \"24cm\", y: \"4cm\", width: \"6cm\", height: \"6cm\" }}",
    );
    edit(
        &mut files,
        "slides/results.tsx",
        "geometry=\"ellipse\"",
        "geometry=\"rect\"",
    );
    edit(
        &mut files,
        "slides/results.tsx",
        "분기 핵심 지표",
        "핵심 지표 요약",
    );
    edit(
        &mut files,
        "deck.tsx",
        "      <Variant except={{ audience: [\"exec\"] }}>\n        <Detail />\n      </Variant>\n",
        "",
    );
    files
}

#[test]
fn a_variant_build_is_the_build_of_its_values_written_in_the_source() {
    let files = deck();
    let exec = built(&files, "audience=exec");
    let written = build(&exec_written(), ENTRY, None).unwrap();
    let exec_model = DeckModel::of(&exec);
    let written_model = DeckModel::of(&written);
    assert_eq!(exec_model.deck, written_model.deck);
    assert_eq!(
        slide_count(&exec_model.deck),
        2,
        "the Variant left Detail out"
    );
    assert_eq!(slide_count(&DeckModel::of(&built(&files, "")).deck), 3);

    // The language option: the translations with the option's language on every run.
    let en = built(&files, "language=en");
    let mut written = deck();
    written.remove("variants/language/en.json");
    written.remove("variants/audience/exec.json");
    let wrap = |t: &str| format!("<R lang=\"en-US\">{{{t:?}}}</R>");
    edit(
        &mut written,
        "slides/results.tsx",
        "<Title>분기 핵심 지표</Title>",
        &format!("<Title>{}</Title>", wrap("Key metrics this quarter")),
    );
    edit(
        &mut written,
        "slides/results.tsx",
        "<P>매출은 <R bold>412억</R> 원으로 {quarter} 기준이다</P>",
        &format!(
            "<P>{}<R lang=\"en-US\" bold>{{\"41.2B\"}}</R>{}{{quarter}}</P>",
            wrap("Revenue was "),
            wrap(" KRW as of ")
        ),
    );
    edit(
        &mut written,
        "slides/cover.tsx",
        "<CenteredTitle>분기 보고</CenteredTitle>",
        &format!(
            "<CenteredTitle>{}</CenteredTitle>",
            wrap("Quarterly report")
        ),
    );
    edit(
        &mut written,
        "slides/cover.tsx",
        "<Subtitle>재무팀</Subtitle>",
        &format!("<Subtitle>{}</Subtitle>", wrap("Finance")),
    );
    edit(
        &mut written,
        "slides/detail.tsx",
        "<Title>세부 내역</Title>",
        &format!("<Title>{}</Title>", wrap("Details")),
    );
    let written = build(&written, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let written_model = DeckModel::of(&written);
    let en_model = DeckModel::of(&en);
    assert_eq!(en_model.deck, written_model.deck);
    assert_eq!(codes(&en, Code::TranslationMissing), 0);
}

#[test]
fn a_variant_build_reports_and_identifies_by_the_source_as_written() {
    let files = deck();
    let plain = built(&files, "");
    let en = built(&files, "language=en");
    // The sites name the elements where the source writes them, in every variant.
    assert_eq!(plain.sites, en.sites);
    let exec = built(&files, "audience=exec");
    let badge = |b: &Built| {
        b.sites
            .shapes
            .iter()
            .find(|s| {
                s.site
                    .element
                    .as_ref()
                    .is_some_and(|e| e.key.as_deref() == Some("badge"))
            })
            .and_then(|s| s.site.source.clone())
    };
    assert!(badge(&plain).is_some());
    assert_eq!(badge(&plain), badge(&exec));
}

#[test]
fn a_size_option_fits_the_slides_to_its_size() {
    let files = deck();
    let a4 = built(&files, "size=a4");
    let a4_model = DeckModel::of(&a4);
    let size = a4_model
        .deck
        .presentation
        .sld_sz
        .as_ref()
        .expect("a slide size");
    assert_eq!(
        (size.cx.map(|e| e.0), size.cy.map(|e| e.0)),
        (Some(10_692_000), Some(7_560_000))
    );
    let plain = built(&files, "");
    let plain_model = DeckModel::of(&plain);
    assert_ne!(
        a4_model.deck.slides, plain_model.deck.slides,
        "every frame is scaled"
    );
}

#[test]
fn the_variant_codes_are_reported_where_their_cause_is_written() {
    // A paragraph with no translation.
    let mut files = deck();
    edit(
        &mut files,
        "variants/language/en.json",
        "\"slides/detail.tsx#default/Slide[\\\"detail\\\"]/Title[0]@$text\":{\"source\":\"세부 내역\",\"text\":\"Details\"}",
        "\"slides/detail.tsx#default/Slide[\\\"detail\\\"]/Title[1]@$text\":{\"source\":\"세부 내역\",\"text\":\"Details\"}",
    );
    let en = built(&files, "language=en");
    assert_eq!(codes(&en, Code::TranslationMissing), 1);
    assert_eq!(codes(&en, Code::OverrideUnresolved), 1);
    let missing = en
        .diagnostics
        .iter()
        .find(|d| d.code == Code::TranslationMissing)
        .unwrap();
    assert_eq!(missing.source.as_ref().unwrap().file, "slides/detail.tsx");
    let unresolved = en
        .diagnostics
        .iter()
        .find(|d| d.code == Code::OverrideUnresolved)
        .unwrap();
    assert_eq!(
        unresolved.source.as_ref().unwrap().file,
        "variants/language/en.json"
    );
    // Not reported outside a language option.
    assert_eq!(codes(&built(&files, ""), Code::TranslationMissing), 0);

    // A source text changed since it was translated.
    let mut files = deck();
    edit(&mut files, "slides/detail.tsx", "세부 내역", "세부 내역 표");
    let en = built(&files, "language=en");
    assert_eq!(codes(&en, Code::TranslationStale), 1);

    // A value of another kind than its literal, a translation without its run, an option the
    // settings lack, and a broken settings entry.
    for (path, from, to) in [
        ("variants/audience/exec.json", "\"rect\"", "12"),
        ("variants/language/en.json", "<1>41.2B</1>", "41.2B"),
        (
            ".typeslides/config.json",
            "\"id\": \"exec\"",
            "\"id\": \"board\"",
        ),
        (
            ".typeslides/config.json",
            "\"label\": \"English\"",
            "\"name\": \"English\"",
        ),
    ] {
        let mut files = deck();
        let text = String::from_utf8(files[path].clone()).unwrap();
        if !text.contains(from) {
            continue;
        }
        edit(&mut files, path, from, to);
        let selection = if path.contains("language") {
            "language=en"
        } else {
            "audience=exec"
        };
        match build_variant(
            &files,
            ENTRY,
            None,
            &VariantSelection::parse(selection).unwrap(),
        ) {
            Err(DocError::Model(found)) => assert!(
                found.iter().any(|d| d.code == Code::VariantInvalid),
                "{path} {to}: {found:?}"
            ),
            other => panic!("{path} {to}: {:?}", other.map(|b| b.diagnostics)),
        }
    }
    // A Variant naming an option the axis lacks.
    let mut files = deck();
    edit(
        &mut files,
        "deck.tsx",
        "audience: [\"exec\"]",
        "audience: [\"board\"]",
    );
    match build(&files, ENTRY, None) {
        Err(DocError::Model(found)) => {
            let d = found
                .iter()
                .find(|d| d.code == Code::VariantInvalid)
                .expect("variant-invalid");
            assert_eq!(d.source.as_ref().unwrap().file, "deck.tsx");
        }
        other => panic!("{:?}", other.map(|b| b.diagnostics)),
    }
}

#[test]
fn the_report_lists_each_option_with_its_files_state() {
    let mut files = deck();
    edit(&mut files, "slides/detail.tsx", "세부 내역", "세부 내역 표");
    let report = variants_report(&files);
    let axes: Vec<&str> = report.axes.iter().map(|a| a.axis.as_str()).collect();
    assert_eq!(axes, ["size", "language", "audience"]);
    let en = &report.axes[1].options[0];
    assert_eq!((en.id.as_str(), en.texts), ("en", 5));
    assert_eq!(en.stale.len(), 1);
    assert_eq!(en.stale[0].translated_from, "세부 내역");
    assert!(en.missing.is_empty());
    let exec = &report.axes[2].options[0];
    assert_eq!((exec.values, exec.texts), (2, 1));
}

fn same(a: &Result<Built, DocError>, b: &Result<Built, DocError>) -> bool {
    match (a, b) {
        (Ok(a), Ok(b)) => a == b,
        (Err(DocError::Model(a)), Err(DocError::Model(b))) => a == b,
        _ => false,
    }
}

#[test]
fn a_variant_edit_builds_again_only_the_slides_it_changes_as_the_full_build_does() {
    let mut files = deck();
    let mut memo = Memo::default();
    let exec = selection("audience=exec");
    let step = |memo: &mut Memo, files: &Files, changed: &Changed, s: &VariantSelection| {
        let before = memo.work();
        let slides_before = common::slides_work(memo);
        let incremental = memo.build_variant(files, ENTRY, None, changed, s);
        let full = build_variant(files, ENTRY, None, s);
        assert!(
            same(&incremental, &full),
            "the memo's build is the full build"
        );
        let after = memo.work();
        let slides_after = common::slides_work(memo);
        (
            after.parts.parts_built - before.parts.parts_built,
            after.parts.parts_reused - before.parts.parts_reused,
            slides_after.slides_layout_reused - slides_before.slides_layout_reused,
            after.transforms - before.transforms,
        )
    };
    let changed = |paths: &[&str]| {
        Changed::Files(
            paths
                .iter()
                .map(|p| (*p).to_string())
                .collect::<BTreeSet<_>>(),
        )
    };
    let first = step(&mut memo, &files, &Changed::All, &exec);
    assert_eq!(first.0, 2);

    // One translation of the exec file changed: the results slide alone is built again, and
    // only its module's copy is transformed.
    edit(
        &mut files,
        "variants/audience/exec.json",
        "핵심 지표 요약",
        "핵심 지표 한눈에",
    );
    let (built, reused, layouts_reused, transforms) = step(
        &mut memo,
        &files,
        &changed(&["variants/audience/exec.json"]),
        &exec,
    );
    assert_eq!((built, reused), (1, 1));
    assert_eq!(layouts_reused, 1, "the cover's layout is taken");
    assert_eq!(transforms, 1);

    // The translation's source text alone changed: the same tree, a new finding, no slide
    // built again.
    edit(
        &mut files,
        "variants/audience/exec.json",
        "\"source\":\"분기 핵심 지표\"",
        "\"source\":\"분기 지표\"",
    );
    let (built, ..) = step(
        &mut memo,
        &files,
        &changed(&["variants/audience/exec.json"]),
        &exec,
    );
    assert_eq!(built, 0);
    let kept = memo.kept().expect("a build");
    assert_eq!(codes(kept, Code::TranslationStale), 1);

    // A source edit to the cover under the variant: the cover alone.
    edit(&mut files, "slides/cover.tsx", "재무팀", "재무기획팀");
    let (built, reused, ..) = step(&mut memo, &files, &changed(&["slides/cover.tsx"]), &exec);
    assert_eq!((built, reused), (1, 1));

    // Another selection: the slides it changes.
    let (built, ..) = step(
        &mut memo,
        &files,
        &changed(&[]),
        &VariantSelection::default(),
    );
    assert_eq!(
        built, 2,
        "the results slide and the detail slide the Variant keeps"
    );
    // A size: the master's placeholders and every slide that writes a frame of its own.
    let masters = common::slides_work(&memo).masters_built;
    let (built, ..) = step(&mut memo, &files, &changed(&[]), &selection("size=a4"));
    assert_eq!(built, 2, "the slides that write frames or a placed Box");
    assert_eq!(common::slides_work(&memo).masters_built - masters, 1);
}
