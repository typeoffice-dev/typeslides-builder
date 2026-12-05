//! A deck written in TSX becomes a PPTX: its sources are transformed, evaluated and built
//! into parts, and the package reads back with nothing found and the same bytes every
//! time. The package is left in the test's temporary directory for the Open XML SDK
//! validator and PowerPoint.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use typecore_doc::DocError;
use typeslides_doc::{ENTRY, export_pptx, import_pptx, read_folder};
use typeslides_pptx::Content;

mod conveniences;
mod corrections;
mod links;
mod metadata;
mod preserved_and_geometry;
mod sketch;
mod transitions;
#[path = "../../../typeslides-model/tests/typecore/mod.rs"]
mod typecore;

/// A file of `testing/powerpoint-probes`, without its final newline.
fn probe(path: &str) -> String {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/powerpoint-probes")
            .join(path),
    )
    .unwrap();
    text.trim_end().to_owned()
}

/// A slide's timing with shape IDs written as the shape's place in its tree (`#1`, `#2`,
/// ...), so it compares with PowerPoint's save as text.
fn timing_by_place(slide: &str) -> String {
    let ids: Vec<&str> = slide
        .split(r#"<p:cNvPr id=""#)
        .skip(2)
        .filter_map(|rest| rest.split('"').next())
        .collect();
    let start = slide.find("<p:timing>").expect("the slide has a timing");
    let end = slide.find("</p:timing>").expect("the timing closes") + "</p:timing>".len();
    let mut timing = slide[start..end].to_string();
    for (i, id) in ids.iter().enumerate() {
        timing = timing.replace(
            &format!(r#"spid="{id}""#),
            &format!(r##"spid="#{}""##, i + 1),
        );
    }
    timing
}

fn deck_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly")
}

#[test]
fn a_tsx_deck_becomes_a_package_that_reads_back_clean() {
    let sources = read_folder(&deck_folder()).unwrap();
    assert!(
        sources.contains_key("slides/results.tsx"),
        "{:?}",
        sources.keys()
    );
    let bytes = match export_pptx(&sources, ENTRY, None) {
        Ok(b) => b,
        Err(e) => panic!("{e}"),
    };
    assert_eq!(
        bytes,
        export_pptx(&sources, ENTRY, None).unwrap(),
        "the same sources give the same bytes"
    );
    std::fs::write(
        Path::new(env!("CARGO_TARGET_TMPDIR")).join("quarterly.pptx"),
        &bytes,
    )
    .unwrap();

    let package = typeslides_pptx::read(&bytes).unwrap();
    assert!(package.findings.is_empty(), "{:?}", package.findings);

    // Imported as TSX, the package builds again into the same package: the same parts,
    // relationships to the same targets, the same values.
    let imported = import_pptx(&bytes).unwrap();
    assert!(imported.dropped.is_empty(), "{:?}", imported.dropped);
    assert!(imported.problems.is_empty(), "{:?}", imported.problems);
    let rebuilt = match export_pptx(&imported.files, ENTRY, None) {
        Ok(b) => b,
        Err(e) => panic!("the imported deck does not build: {e}"),
    };
    let diffs = typecore_ooxml_compare::diff_packages(&bytes, &rebuilt).unwrap();
    assert!(diffs.is_empty(), "{diffs:#?}");

    // The package comes back as the deck it was written from: writing that deck again
    // gives the same bytes, and nothing in the package is left out.
    let back = typeslides_pptx::disassemble(&package).unwrap();
    assert!(back.dropped.is_empty(), "{:?}", back.dropped);
    let again = typeslides_pptx::write(&typeslides_pptx::assemble(&back.deck).unwrap()).unwrap();
    if again != bytes {
        let parts = |b: &[u8]| -> BTreeMap<String, Vec<u8>> {
            let mut zip = zip::ZipArchive::new(Cursor::new(b.to_vec())).unwrap();
            (0..zip.len())
                .map(|i| {
                    let mut f = zip.by_index(i).unwrap();
                    let mut data = Vec::new();
                    f.read_to_end(&mut data).unwrap();
                    (f.name().unwrap().into_owned(), data)
                })
                .collect()
        };
        let (first, second) = (parts(&bytes), parts(&again));
        let differing: Vec<(&String, String)> = first
            .keys()
            .chain(second.keys())
            .filter(|k| first.get(*k) != second.get(*k))
            .map(|k| {
                let show = |m: &BTreeMap<String, Vec<u8>>| {
                    m.get(k).map(|b| {
                        String::from_utf8_lossy(b)
                            .chars()
                            .take(600)
                            .collect::<String>()
                    })
                };
                (k, format!("{:?}\n  vs\n{:?}", show(&first), show(&second)))
            })
            .collect();
        let order = |b: &[u8]| -> Vec<String> {
            let zip = zip::ZipArchive::new(Cursor::new(b.to_vec())).unwrap();
            zip.file_names().map(|n| n.unwrap().into_owned()).collect()
        };
        panic!(
            "the deck read back writes differently: {differing:#?}\nentry order {:?}\n  vs {:?}",
            order(&bytes),
            order(&again)
        );
    }
    let names: Vec<&str> = package.parts.iter().map(|p| p.name.as_str()).collect();
    for expected in [
        "ppt/slides/slide1.xml",
        "ppt/slides/slide2.xml",
        "ppt/notesSlides/notesSlide1.xml",
        "ppt/theme/theme1.xml",
    ] {
        assert!(
            names.contains(&expected),
            "{expected} missing from {names:?}"
        );
    }
    let xml = |name: &str| match &package
        .parts
        .iter()
        .find(|p| p.name == name)
        .unwrap()
        .content
    {
        Content::Typed { root, .. } => root.write(),
        _ => panic!("{name} is not typed"),
    };
    let results = xml("ppt/slides/slide2.xml");
    assert!(
        results.contains(r#"<a:r><a:t>매출 </a:t></a:r><a:r><a:rPr b="1"/><a:t>12%</a:t></a:r><a:r><a:t> 증가</a:t></a:r>"#),
        "{results}"
    );
    assert!(
        results.contains(r#"<p:ph type="body" idx="1"/>"#),
        "{results}"
    );
    assert!(xml("ppt/notesSlides/notesSlide1.xml").contains("전년 대비 수치를 먼저 말한다."));
    assert!(
        xml("ppt/slideMasters/slideMaster1.xml")
            .contains(r#"<a:defRPr sz="4000"><a:latin typeface="+mj-lt"/></a:defRPr>"#)
    );
    assert!(xml("ppt/presentation.xml").contains(r#"name="실적""#));

    // A picture, an external link and a link to another slide.
    let rels = match &package
        .parts
        .iter()
        .find(|p| p.name == "ppt/slides/_rels/slide4.xml.rels")
        .unwrap()
        .content
    {
        Content::Xml(b) => String::from_utf8(b.clone()).unwrap(),
        _ => panic!(),
    };
    assert!(
        rels.contains(r#"relationships/image" Target="../media/image1.png""#),
        "{rels}"
    );
    assert!(rels.contains(r#"relationships/hyperlink" Target="https://github.com/SlideGlance/slideglance2" TargetMode="External""#), "{rels}");
    assert!(
        rels.contains(r#"relationships/slide" Target="slide1.xml""#),
        "{rels}"
    );
    // Two charts, each with the workbook its references name.
    for n in [1, 2] {
        let chart = format!("ppt/charts/chart{n}.xml");
        assert!(names.contains(&chart.as_str()), "{names:?}");
    }
    let workbook = match &package
        .parts
        .iter()
        .find(|p| p.name == "ppt/embeddings/Microsoft_Excel_Worksheet1.xlsx")
        .unwrap()
        .content
    {
        Content::Binary(b) => b.clone(),
        _ => panic!(),
    };
    let mut zip = zip::ZipArchive::new(Cursor::new(workbook)).unwrap();
    let mut sheet = String::new();
    zip.by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(
        sheet.contains(r#"<c r="A3" t="inlineStr"><is><t>2분기</t></is></c><c r="B3"><v>15</v></c><c r="C3"><v>9.5</v></c>"#),
        "{sheet}"
    );
    assert!(
        xml("ppt/charts/chart1.xml")
            .contains(r#"<c:externalData r:id="rIdW1"><c:autoUpdate val="0"/></c:externalData>"#)
    );

    // Two SmartArt diagrams, each with its data model and the definitions it names.
    for n in [1, 2] {
        for kind in ["data", "layout", "quickStyle", "colors"] {
            let part = format!("ppt/diagrams/{kind}{n}.xml");
            assert!(
                names.contains(&part.as_str()),
                "{part} missing from {names:?}"
            );
        }
    }
    let data = xml("ppt/diagrams/data1.xml");
    assert!(data.contains("<a:t>제품 개선</a:t>"), "{data}");
    assert!(data.contains("<a:t>품질</a:t>"), "{data}");
    assert!(
        data.contains(r#"loTypeId="urn:typeslides.dev/smartart/layout/process""#),
        "{data}"
    );
    assert!(xml("ppt/diagrams/layout1.xml").contains(r#"<dgm:alg type="lin"/>"#));
    assert!(xml("ppt/diagrams/colors2.xml").contains(r#"<a:schemeClr val="accent2"/>"#));
    let plan = xml("ppt/slides/slide5.xml");
    assert!(
        plan.contains(r#"<a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/diagram"><dgm:relIds"#),
        "{plan}"
    );

    // A comment with a reply, anchored to its slide; its authors; a legacy comment.
    let rels_of = |name: &str| match &package
        .parts
        .iter()
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("{name} missing"))
        .content
    {
        Content::Xml(b) => String::from_utf8(b.clone()).unwrap(),
        _ => panic!("{name} is not XML"),
    };
    let slide_rels = rels_of("ppt/slides/_rels/slide2.xml.rels");
    let comments = names
        .iter()
        .find(|n| n.starts_with("ppt/comments/modernComment_257_"))
        .unwrap_or_else(|| panic!("no comments part for slide 257 in {names:?}"));
    assert!(
        slide_rels.contains(&format!(
            r#"Type="http://schemas.microsoft.com/office/2018/10/relationships/comments" Target="../{}""#,
            comments.trim_start_matches("ppt/")
        )),
        "{slide_rels}"
    );
    let comment = xml(comments);
    let creation = results
        .split(r#"<p14:creationId val=""#)
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_else(|| panic!("slide 2 has no creationId: {results}"));
    assert!(
        comment.contains(&format!(
            r#"<pc:sldMkLst><pc:docMk/><pc:sldMk cId="{creation}" sldId="257"/></pc:sldMkLst>"#
        )),
        "{comment}"
    );
    assert!(
        comment.contains("<a:t>12%는 잠정치인가요?</a:t>"),
        "{comment}"
    );
    assert!(comment.contains("<a:t>재무팀 확인 완료</a:t>"), "{comment}");
    assert!(
        results.contains(
            r#"<p:ext uri="{6950BFC3-D8DA-4A85-94F7-54DA5524770B}"><p188:commentRel r:id="#
        )
    );
    let authors = xml("ppt/authors.xml");
    assert!(
        authors.contains(r#"name="김지원" initials="JW""#),
        "{authors}"
    );
    assert!(authors.contains(r#"name="이도윤""#), "{authors}");
    assert!(
        xml("ppt/comments/comment1.xml")
            .contains("<p:text>주기 단계 이름을 확정해 주세요.</p:text>")
    );
    assert!(xml("ppt/commentAuthors.xml").contains(r#"name="박서연" initials="박" lastIdx="1""#));

    // Tags on a shape and on the presentation.
    assert!(
        results.contains(r#"<p:custDataLst><p:tags r:id="#),
        "{results}"
    );
    let tag_parts: Vec<String> = names
        .iter()
        .filter(|n| n.starts_with("ppt/tags/"))
        .map(|n| xml(n))
        .collect();
    assert!(
        tag_parts
            .iter()
            .any(|t| t
                .contains(r#"<p:tag name="QUARTER" val="3"/><p:tag name="SOURCE" val="erp"/>"#)),
        "{tag_parts:?}"
    );
    assert!(
        tag_parts
            .iter()
            .any(|t| t.contains(r#"<p:tag name="OWNER" val="finance"/>"#)),
        "{tag_parts:?}"
    );

    // A custom show names its slides by the presentation's own relationships to them.
    let presentation = xml("ppt/presentation.xml");
    let presentation_rels = rels_of("ppt/_rels/presentation.xml.rels");
    let slide_rel = |target: &str| {
        let at = presentation_rels
            .find(&format!(r#"Target="{target}""#))
            .unwrap_or_else(|| panic!("{target} in {presentation_rels}"));
        let id = presentation_rels[..at].rsplit("Id=\"").next().unwrap();
        id.split('"').next().unwrap().to_string()
    };
    assert_eq!(
        presentation_rels
            .matches(r#"Target="slides/slide1.xml""#)
            .count(),
        1
    );
    assert!(
        presentation.contains(&format!(
            r#"<p:custShow name="요약" id="0"><p:sldLst><p:sld r:id="{}"/><p:sld r:id="{}"/></p:sldLst></p:custShow>"#,
            slide_rel("slides/slide1.xml"),
            slide_rel("slides/slide2.xml")
        )),
        "{presentation}"
    );

    // The effects slide's timing equals PowerPoint's own save of it, with shape IDs
    // written as the shape's place in the tree.
    assert_eq!(
        timing_by_place(&xml("ppt/slides/slide6.xml")),
        probe("effects/expected-motion.xml")
    );

    // A video and an audio: each file linked from its picture and embedded through
    // p14:media, and played by a click sequence and a media node after the slide's own.
    let media_rels = rels_of("ppt/slides/_rels/slide4.xml.rels");
    for expected in [
        r#"relationships/video" Target="../media/clip.mp4""#,
        r#"office/2007/relationships/media" Target="../media/clip.mp4""#,
        r#"relationships/audio" Target="../media/tone.mp3""#,
        r#"office/2007/relationships/media" Target="../media/tone.mp3""#,
    ] {
        assert!(
            media_rels.contains(expected),
            "{expected} not in {media_rels}"
        );
    }
    let media = xml("ppt/slides/slide4.xml");
    for expected in [
        r#"<a:hlinkClick r:id="" action="ppaction://media"/>"#,
        r#"<p:ext uri="{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}"><p14:media r:embed="#,
    ] {
        assert!(media.contains(expected), "{expected} not in {media}");
    }
    // The media timing equals PowerPoint's save of the same deck.
    assert_eq!(timing_by_place(&media), probe("resave/expected-media.xml"));

    // Placeholders without text carry an empty body in the master and the layout, which
    // PowerPoint needs to apply the master's text styles to the slides.
    let empty_body = r#"<p:ph type="title"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p/></p:txBody>"#;
    assert!(xml("ppt/slideLayouts/slideLayout1.xml").contains(empty_body));
    assert!(
        xml("ppt/slideMasters/slideMaster1.xml")
            .contains(r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p/></p:txBody>"#)
    );

    // A bulleted list, a table with merged cells, and the slide's date, footer and number.
    let summary = xml("ppt/slides/slide7.xml");
    for expected in [
        r#"<a:pPr marL="685800" lvl="1" indent="-228600"><a:buFont typeface="Arial"/><a:buChar char="•"/></a:pPr><a:r><a:t>국내 40곳</a:t></a:r>"#,
        r#"<a:tc gridSpan="2"><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>상반기</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc><a:tc hMerge="1">"#,
        r#"<a:tc rowSpan="2"><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>제품 A</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc>"#,
        r#"<a:tc vMerge="1">"#,
        r#"<a16:colId val="20002"/>"#,
        r#"<a16:rowId val="10003"/>"#,
        r#"<p:ph type="sldNum" idx="12"/>"#,
        r#"type="slidenum"><a:t>‹#›</a:t></a:fld>"#,
        r#"type="datetime1"><a:t/></a:fld>"#,
        r#"<p:ph type="ftr" idx="11"/>"#,
        r#"<a:spLocks noGrp="1"/>"#,
        r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/>"#,
    ] {
        assert!(summary.contains(expected), "{expected} not in {summary}");
    }
    // The DataTable's table equals PowerPoint's save of the same deck.
    let start = summary
        .find("<a:tbl>")
        .expect("the summary slide has a table");
    let end = summary.find("</a:tbl>").unwrap() + "</a:tbl>".len();
    assert_eq!(&summary[start..end], probe("resave/expected-table.xml"));

    let image = package
        .parts
        .iter()
        .find(|p| p.name == "ppt/media/image1.png")
        .unwrap();
    assert_eq!(
        image.content,
        Content::Binary(std::fs::read(deck_folder().join("img/logo.png")).unwrap())
    );
}

#[test]
fn a_mistake_in_a_slide_is_reported_at_its_position() {
    let mut sources = read_folder(&deck_folder()).unwrap();
    let results = sources.get_mut("slides/results.tsx").unwrap();
    *results = String::from_utf8(results.clone())
        .unwrap()
        .replace("<P level={1}>", "<P level={1} indentLevel={2}>")
        .into_bytes();
    match export_pptx(&sources, ENTRY, None) {
        Err(DocError::Model(findings)) => {
            let f = findings
                .iter()
                .find(|f| f.message.contains("indentLevel"))
                .expect("a finding on the prop");
            let source = f.source.as_ref().expect("a position");
            assert_eq!(source.file, "slides/results.tsx");
            assert_eq!((source.line, source.column), (9, 9), "{f}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_table_whose_cells_overlap_is_refused() {
    let mut sources = read_folder(&deck_folder()).unwrap();
    let summary = sources.get_mut("slides/summary.tsx").unwrap();
    *summary = String::from_utf8(summary.clone())
        .unwrap()
        .replace(
            r#"[{ text: "제품 A", rowSpan: 2 }, "12", "15"]"#,
            r#"["제품 A", { text: "12", rowSpan: 2 }, "15"]"#,
        )
        .replace(r#"["18", "21"]"#, r#"[{ text: "18", colSpan: 2 }, "21"]"#)
        .into_bytes();
    let error = export_pptx(&sources, ENTRY, None).expect_err("overlapping cells");
    assert!(error.to_string().contains("overlaps another"), "{error}");
}
