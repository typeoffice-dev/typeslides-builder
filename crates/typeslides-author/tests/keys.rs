//! Keys and translation units of deck modules indexed against the presentation.

use std::ops::Range;

use typecore_author::{
    ProvenanceKey, TranslationPart, ensure_keys, offset, parse_translation, provenance_key,
    resolve_key, text_units, translate_unit,
};
use typecore_registry::KeyRules;
use typeslides_author::index;

const RESULTS: &str = r#"import { Box, KpiTile, P, R, Slide, TextBox, Title } from "@typeslides/components";
import { balpyoil } from "../variables";

const body = { size: "18pt", fill: { lumMod: 75 } } as const;

export default function Results() {
  return (
    <Slide layout="obj" key="results">
      <Title>분기 핵심 지표</Title>
      <Box key="kpis" gap="0.4cm" frame={{ x: "2cm", y: "4cm", width: "20cm", height: "6cm" }}>
        <KpiTile value="412억" label="매출" />
        <KpiTile value="38%" label="이익률" items={["a", { text: "b" }]} />
      </Box>
      <TextBox key="summary">
        <P>매출은 <R bold>412억</R> 원으로 {balpyoil} 기준이다</P>
        <P>
          둘째 문단은
          두 줄로 썼다
        </P>
      </TextBox>
    </Slide>
  );
}
"#;

const MODULE: &str = "slides/results.tsx";

fn at(source: &str, needle: &str) -> Range<usize> {
    let start = source.find(needle).unwrap_or_else(|| panic!("{needle}"));
    start..start + needle.len()
}

fn key_of(source: &str, needle: &str) -> Option<String> {
    let index = index(MODULE, source).expect("parses");
    provenance_key(MODULE, &index, at(source, needle)).map(|k| k.to_string())
}

fn resolved(source: &str, key: &str) -> Option<String> {
    let index = index(MODULE, source).expect("parses");
    let key: ProvenanceKey = key.parse().expect("a key");
    resolve_key(&index, &key).map(|r| source[r].to_string())
}

#[test]
fn a_literal_is_named_by_its_declaration_element_path_and_value_path() {
    assert_eq!(
        key_of(RESULTS, "\"0.4cm\"").as_deref(),
        Some("slides/results.tsx#default/Slide[\"results\"]/Box[\"kpis\"]@gap")
    );
    assert_eq!(
        key_of(RESULTS, "\"20cm\"").as_deref(),
        Some("slides/results.tsx#default/Slide[\"results\"]/Box[\"kpis\"]@frame.width")
    );
    assert_eq!(
        key_of(
            RESULTS,
            "{ x: \"2cm\", y: \"4cm\", width: \"20cm\", height: \"6cm\" }"
        )
        .as_deref(),
        Some("slides/results.tsx#default/Slide[\"results\"]/Box[\"kpis\"]@frame")
    );
    assert_eq!(
        key_of(RESULTS, "\"38%\"").as_deref(),
        Some("slides/results.tsx#default/Slide[\"results\"]/Box[\"kpis\"]/KpiTile[1]@value")
    );
    assert_eq!(
        key_of(RESULTS, "{ text: \"b\" }").as_deref(),
        Some("slides/results.tsx#default/Slide[\"results\"]/Box[\"kpis\"]/KpiTile[1]@items[1]")
    );
    assert_eq!(
        key_of(RESULTS, "\"18pt\"").as_deref(),
        Some("slides/results.tsx#body@size")
    );
    assert_eq!(
        key_of(RESULTS, "75").as_deref(),
        Some("slides/results.tsx#body@fill.lumMod")
    );
    // Text names its paragraph, a run's text included.
    assert_eq!(
        key_of(RESULTS, "분기 핵심 지표").as_deref(),
        Some("slides/results.tsx#default/Slide[\"results\"]/Title[0]@$text")
    );
    assert_eq!(
        key_of(RESULTS, "412억</R>").map(|_| ()),
        None,
        "a range that is no literal"
    );
    assert_eq!(
        key_of(RESULTS, "\"412억\"").as_deref(),
        Some("slides/results.tsx#default/Slide[\"results\"]/Box[\"kpis\"]/KpiTile[0]@value"),
        "the first 412억 is the tile's value"
    );
    let source = RESULTS;
    let index = index(MODULE, source).unwrap();
    let run_text = source.find("412억</R>").unwrap();
    let key = provenance_key(MODULE, &index, run_text..run_text + "412억".len()).unwrap();
    assert_eq!(
        key.to_string(),
        "slides/results.tsx#default/Slide[\"results\"]/TextBox[\"summary\"]/P[0]@$text"
    );
    // A computed value has no key.
    assert_eq!(key_of(RESULTS, "balpyoil}"), None);
}

#[test]
fn a_key_finds_its_literal_after_edits_that_keep_it_and_only_then() {
    let gap = "slides/results.tsx#default/Slide[\"results\"]/Box[\"kpis\"]@gap";
    let second_tile =
        "slides/results.tsx#default/Slide[\"results\"]/Box[\"kpis\"]/KpiTile[1]@value";
    let title = "slides/results.tsx#default/Slide[\"results\"]/Title[0]@$text";
    let size = "slides/results.tsx#body@size";
    assert_eq!(resolved(RESULTS, gap).as_deref(), Some("\"0.4cm\""));
    assert_eq!(resolved(RESULTS, second_tile).as_deref(), Some("\"38%\""));
    assert_eq!(resolved(RESULTS, title).as_deref(), Some("분기 핵심 지표"));
    assert_eq!(resolved(RESULTS, size).as_deref(), Some("\"18pt\""));

    // Lines added above and a sibling put after: every key still finds its literal.
    let above = RESULTS
        .replace(
            "const body",
            "// A comment line.\nconst other = 1;\nconst body",
        )
        .replace(
            "      </TextBox>",
            "      </TextBox>\n      <TextBox key=\"more\"><P>more</P></TextBox>",
        );
    assert_eq!(resolved(&above, gap).as_deref(), Some("\"0.4cm\""));
    assert_eq!(resolved(&above, second_tile).as_deref(), Some("\"38%\""));
    assert_eq!(resolved(&above, size).as_deref(), Some("\"18pt\""));

    // A sibling inserted before a keyed step leaves it; before a keyless step, moves it.
    let before_box = RESULTS.replace(
        "      <Box key=\"kpis\"",
        "      <TextBox key=\"lead\"><P>lead</P></TextBox>\n      <Box key=\"kpis\"",
    );
    assert_eq!(resolved(&before_box, gap).as_deref(), Some("\"0.4cm\""));
    assert_eq!(
        resolved(&before_box, title).as_deref(),
        Some("분기 핵심 지표")
    );
    let before_title = RESULTS.replace(
        "      <Title>",
        "      <TextBox key=\"lead\"><P>lead</P></TextBox>\n      <Title>",
    );
    assert_eq!(
        resolved(&before_title, title),
        None,
        "Title is now Title[1]"
    );
    let before_tile = RESULTS.replace(
        "        <KpiTile value=\"412억\"",
        "        <KpiTile value=\"1\" label=\"new\" />\n        <KpiTile value=\"412억\"",
    );
    assert_eq!(
        resolved(&before_tile, second_tile).as_deref(),
        Some("\"412억\""),
        "the index names the second tile, which is now another one"
    );

    // A key added to a keyless step changes the key.
    let keyed = RESULTS.replace("<Title>", "<Title key=\"title\">");
    assert_eq!(resolved(&keyed, title), None);
    assert_eq!(
        resolved(
            &keyed,
            "slides/results.tsx#default/Slide[\"results\"]/Title[\"title\"]@$text"
        )
        .as_deref(),
        Some("분기 핵심 지표")
    );

    // A literal changed into a computed value has no key.
    let computed = RESULTS.replace("gap=\"0.4cm\"", "gap={spacing}");
    assert_eq!(resolved(&computed, gap), None);
    // A tag renamed changes the key.
    let renamed = RESULTS
        .replace("<Box key=\"kpis\"", "<Group key=\"kpis\"")
        .replace("</Box>", "</Group>");
    assert_eq!(resolved(&renamed, gap), None);
}

#[test]
fn every_paragraph_is_a_unit_with_its_runs_numbered_and_its_whitespace_as_jsx_reads_it() {
    let index = index(MODULE, RESULTS).unwrap();
    let units = text_units(MODULE, &index, RESULTS);
    let texts: Vec<(String, &str)> = units
        .iter()
        .map(|u| (u.key.to_string(), u.text.as_str()))
        .collect();
    assert_eq!(
        texts,
        [
            (
                "slides/results.tsx#default/Slide[\"results\"]/Title[0]@$text".to_string(),
                "분기 핵심 지표"
            ),
            (
                "slides/results.tsx#default/Slide[\"results\"]/TextBox[\"summary\"]/P[0]@$text"
                    .to_string(),
                "매출은 <1>412억</1> 원으로 {balpyoil} 기준이다"
            ),
            (
                "slides/results.tsx#default/Slide[\"results\"]/TextBox[\"summary\"]/P[1]@$text"
                    .to_string(),
                "둘째 문단은 두 줄로 썼다"
            ),
        ]
    );
    for unit in &units {
        assert_eq!(resolve_key(&index, &unit.key), Some(unit.children.clone()));
    }
}

#[test]
fn a_translation_is_written_back_with_its_runs_and_expressions() {
    let index = index(MODULE, RESULTS).unwrap();
    let units = text_units(MODULE, &index, RESULTS);
    let summary = &units[1];
    let out = translate_unit(
        &index,
        RESULTS,
        summary,
        "Revenue was <1>41.2B</1> KRW as of {balpyoil}",
        None,
        "__Run",
    )
    .unwrap();
    assert_eq!(
        out.children,
        "{\"Revenue was \"}<R bold>{\"41.2B\"}</R>{\" KRW as of \"}{balpyoil}"
    );
    assert!(!out.wraps);
    // With a language, the run takes it and the plain text is wrapped in a run with it.
    let out = translate_unit(
        &index,
        RESULTS,
        summary,
        "{balpyoil}: <1>41.2B</1>",
        Some("en-US"),
        "__Run",
    )
    .unwrap();
    assert_eq!(
        out.children,
        "{balpyoil}<__Run lang={\"en-US\"}>{\": \"}</__Run><R lang={\"en-US\"} bold>{\"41.2B\"}</R>"
    );
    assert!(out.wraps);
    for wrong in [
        "Revenue was 41.2B KRW as of {balpyoil}",
        "Revenue was <1>41.2B</1> <1>again</1> {balpyoil}",
        "Revenue was <2>41.2B</2> {balpyoil}",
        "Revenue was <1>41.2B</1> KRW",
        "Revenue was <1>41.2B</1> {balpyoil} {balpyoil}",
        "Revenue was <1>41.2B KRW {balpyoil}",
        "Revenue was </1> {balpyoil}",
    ] {
        assert!(
            translate_unit(&index, RESULTS, summary, wrong, None, "__Run").is_err(),
            "{wrong}"
        );
    }
    // A `<` that starts no marker is text.
    assert_eq!(
        parse_translation("a < b <1>c</1>").unwrap(),
        [
            TranslationPart::Text("a < b ".into()),
            TranslationPart::Run {
                n: 1,
                content: Some("c".into())
            }
        ]
    );
}

#[test]
fn the_keyless_steps_of_a_key_take_keys_as_an_import_gives_them() {
    let index = index(MODULE, RESULTS).unwrap();
    let key: ProvenanceKey =
        "slides/results.tsx#default/Slide[\"results\"]/Box[\"kpis\"]/KpiTile[1]@value"
            .parse()
            .unwrap();
    let edits = ensure_keys(MODULE, RESULTS, &index, &key, &KeyRules::default()).unwrap();
    assert_eq!(edits.len(), 1, "Slide and Box have keys");
    assert_eq!(edits[0].text, " key=\"kpi-tile-2\"");
    let title: ProvenanceKey = "slides/results.tsx#default/Slide[\"results\"]/Title[0]@$text"
        .parse()
        .unwrap();
    let edits = ensure_keys(MODULE, RESULTS, &index, &title, &KeyRules::default()).unwrap();
    assert_eq!(
        edits[0].text, " key=\"분기-핵심-지표\"",
        "the first words of its text"
    );
    // Written in, the key of the edited source names the same literal.
    let at = typecore_registry::SourceEdit::clone(&edits[0]);
    let offset = crate::keys::offset(RESULTS, at.line, at.column).unwrap();
    let edited = format!("{}{}{}", &RESULTS[..offset], at.text, &RESULTS[offset..]);
    assert_eq!(
        resolved(
            &edited,
            "slides/results.tsx#default/Slide[\"results\"]/Title[\"분기-핵심-지표\"]@$text"
        )
        .as_deref(),
        Some("분기 핵심 지표")
    );
    let missing: ProvenanceKey = "slides/results.tsx#default/Slide[\"other\"]@layout"
        .parse()
        .unwrap();
    assert_eq!(
        ensure_keys(MODULE, RESULTS, &index, &missing, &KeyRules::default()),
        None
    );
}
