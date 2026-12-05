//! Library components build into decks the model reads back with nothing found: each test
//! puts one slide of calls into the quarterly deck in place of its summary slide, exports
//! the deck and reads the package back.

use std::path::Path;

use typeslides_doc::{ENTRY, export_pptx, read_folder};

/// The quarterly deck with `slide` as its summary slide, exported and read back; the
/// slide's XML.
fn built(slide: &str) -> String {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .unwrap();
    files.insert("slides/summary.tsx".into(), slide.as_bytes().to_vec());
    let bytes = export_pptx(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let package = typeslides_pptx::read(&bytes).unwrap();
    assert!(package.findings.is_empty(), "{:?}", package.findings);
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let names: Vec<String> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
    let mut out = String::new();
    // Every slide and chart part, so a test can find what the summary slide wrote.
    for name in names {
        if name.starts_with("ppt/slides/slide") || name.starts_with("ppt/charts/chart") {
            use std::io::Read;
            let mut text = String::new();
            zip.by_name(&name)
                .unwrap()
                .read_to_string(&mut text)
                .unwrap();
            out.push_str(&format!("\n== {name}\n{text}"));
        }
    }
    out
}

#[test]
fn the_chart_kinds_and_their_residue_build() {
    let xml = built(
        r#"import { AreaChart, BarChart, RadarChart, ScatterChart, Slide, Title } from "@typeslides/components";

const frame = { x: "1cm", y: "4cm", width: "10cm", height: "6cm" };

export default function Summary() {
  return (
    <Slide layout="title-content" key="summary">
      <Title>Charts</Title>
      <AreaChart key="area" frame={frame} grouping="stacked" categories={["a", "b"]} series={[{ name: "A", values: [1, 2] }, { name: "B", values: [2, 1] }]} />
      <ScatterChart key="scatter" frame={frame} lines categories={[1, 2.5, 4]} series={[{ name: "S", values: [3, 1, 2] }]} />
      <RadarChart key="radar" frame={frame} filled categories={["x", "y", "z"]} series={[{ name: "R", values: [1, 2, 3] }]} />
      <BarChart key="bar" frame={frame} categories={["a"]} series={[{ name: "A", values: [1] }]} shape={{ chart: { legend: null, plotArea: { barChart: { gapWidth: { val: 40 } } } } }} />
    </Slide>
  );
}
"#,
    );
    for wanted in [
        "<c:areaChart>",
        "<c:grouping val=\"stacked\"/>",
        "<c:scatterChart>",
        "<c:scatterStyle val=\"lineMarker\"/>",
        "<c:xVal>",
        "<c:radarChart>",
        "<c:radarStyle val=\"filled\"/>",
        "<c:gapWidth val=\"40\"/>",
    ] {
        assert!(xml.contains(wanted), "{wanted} is missing");
    }
}

#[test]
fn placeholder_items_and_data_table_residue_build() {
    let xml = built(
        r#"import { DataTable, Placeholder, Slide, Title } from "@typeslides/components";

export default function Summary() {
  return (
    <Slide layout="title-content" key="summary">
      <Title>Items</Title>
      <Placeholder key="body" type="body" idx={1} items={["first", { text: "second", items: ["deeper"] }]} />
      <DataTable
        key="table"
        frame={{ x: "14.5cm", y: "4.45cm", width: "12cm", height: "3cm" }}
        columns={["6cm", "6cm"]}
        rows={[["a", { text: "b", props: { tcPr: { anchor: "ctr" } } }], ["c", "d"]]}
        rowHeights={["1cm", "2cm"]}
        cells={{ r2c1: { tcPr: { marL: "0.2in" } } }}
      />
    </Slide>
  );
}
"#,
    );
    assert!(
        xml.contains("<a:pPr lvl=\"1\"/>"),
        "the nested item states its level"
    );
    assert!(xml.contains("anchor=\"ctr\""));
    assert!(xml.contains("marL=\"182880\""));
    assert!(xml.contains("<a:tr h=\"720000\">"));
}

#[test]
fn the_content_library_builds() {
    let xml = built(
        r##"import { Box, Callout, KpiTile, NumberedBadge, QuoteBlock, R, Slide, SourceNote, Swatch, TakeawayBand, Title } from "@typeslides/components";

export default function Summary() {
  return (
    <Slide layout="title-content" key="summary">
      <Title>Content</Title>
      <Box key="row" position="absolute" inset="4cm auto auto 1cm" width="30cm" flexDirection="row" gap="0.5cm">
        <KpiTile key="kpi" width="6cm" label="Revenue" value="12.5억" delta="+12%" />
        <QuoteBlock key="quote" width="8cm" source="A customer">It just works.</QuoteBlock>
        <Swatch key="swatch" width="3cm" color="#1F4E79" label="Navy" />
        <NumberedBadge key="badge" number={1} />
      </Box>
      <TakeawayBand key="band" frame={{ x: "1cm", y: "12cm", width: "30cm", height: "2cm" }}>Growth comes from <R bold>new</R> customers</TakeawayBand>
      <Callout key="callout" frame={{ x: "20cm", y: "9cm", width: "6cm", height: "2cm" }} tailSide="left" tailOffset={0.25}>Look here</Callout>
      <SourceNote key="source" frame={{ x: "1cm", y: "17cm", width: "20cm", height: "1cm" }}>Source: internal data, 2026</SourceNote>
    </Slide>
  );
}
"##,
    );
    for wanted in [
        "<a:prstGeom prst=\"wedgeRectCallout\"><a:avLst><a:gd name=\"adj1\" fmla=\"val -75000\"/><a:gd name=\"adj2\" fmla=\"val -25000\"/>",
        "<a:prstGeom prst=\"ellipse\">",
        "<a:srgbClr val=\"2E7D32\"/>",
        "It just works.",
        "#1F4E79",
        "Source: internal data, 2026",
        "<a:bodyPr anchor=\"ctr\"/>",
    ] {
        assert!(xml.contains(wanted), "{wanted} is missing");
    }
}
