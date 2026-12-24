//! The convenience props of the frame elements, written as the schema props they stand for.

use super::preserved_and_geometry::with_box;
use super::*;

/// The XML of the package part `name`.
fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
    let mut xml = String::new();
    zip.by_name(name)
        .unwrap_or_else(|e| panic!("{name}: {e}"))
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

/// The XML of the slide that holds `marker`.
fn slide_with(bytes: &[u8], marker: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut xml = String::new();
        if !f.name_raw().starts_with(b"ppt/slides/slide") || f.read_to_string(&mut xml).is_err() {
            continue;
        }
        if xml.contains(marker) {
            return xml;
        }
    }
    panic!("no slide holds {marker}");
}

/// The quarterly deck with `shape` in place of the motion slide's box, which may use the
/// components the slide does not import.
fn sources_with(shape: &str) -> typecore_doc::Files {
    let mut sources = with_box(shape);
    let motion = sources.get_mut("slides/motion.tsx").unwrap();
    let text = String::from_utf8(motion.clone()).unwrap();
    assert!(text.contains("import {\n  Animate,"));
    *motion = text
        .replacen(
            "import {\n  Animate,",
            "import {\n  Animate,\n  Connector,\n  OleObject,\n  P,\n  SmartArt,",
            1,
        )
        .into_bytes();
    sources
}

/// The quarterly deck with `shape` in place of the motion slide's box, written.
fn export_with(shape: &str) -> Vec<u8> {
    export_pptx(&sources_with(shape), ENTRY, None).unwrap_or_else(|e| panic!("{e}"))
}

/// The `p:sp`, `p:pic`, `p:cxnSp` or `p:grpSp` element of `xml` that holds `marker`.
fn element_with<'x>(xml: &'x str, marker: &str) -> &'x str {
    let at = xml
        .find(marker)
        .unwrap_or_else(|| panic!("no {marker} in {xml}"));
    let (start, tag) = ["<p:sp>", "<p:pic>", "<p:cxnSp>", "<p:grpSp>"]
        .iter()
        .filter_map(|t| xml[..at].rfind(t).map(|i| (i, *t)))
        .max_by_key(|(i, _)| *i)
        .unwrap();
    let close = format!("</{}", &tag[1..]);
    let end = start + xml[start..].find(&close).unwrap();
    &xml[start..end]
}

const FRAME: &str = r#"frame={{ x: "19cm", y: "5cm", width: "4cm", height: "2cm" }}"#;

#[test]
fn morph_names_the_shape_with_two_exclamation_marks() {
    let bytes = export_with(&format!(
        r#"<Shape key="box" {FRAME} geometry="rect" morph="revenue" />"#
    ));
    let xml = slide_with(&bytes, "!!revenue");
    assert!(xml.contains(r#"name="!!revenue""#), "{xml}");
}

#[test]
fn morph_names_a_lifted_graphic_frame() {
    let bytes = export_with(&format!(
        r#"<SmartArt key="box" {FRAME} items={{["하나", "둘"]}} morph="steps" />"#
    ));
    let xml = slide_with(&bytes, "!!steps");
    let start = xml[..xml.find("!!steps").unwrap()].rfind('<').unwrap();
    assert!(xml[start..].starts_with("<p:cNvPr"), "{xml}");
    assert!(
        xml[..start].ends_with("<p:graphicFrame><p:nvGraphicFramePr>"),
        "{xml}"
    );
}

#[test]
fn morph_and_name_together_are_refused() {
    let sources = with_box(&format!(
        r#"<Shape key="box" {FRAME} geometry="rect" morph="revenue" name="Revenue" />"#
    ));
    let error = export_pptx(&sources, ENTRY, None).expect_err("two names");
    assert!(
        error
            .to_string()
            .contains("morph and name both write cNvPr/@name"),
        "{error}"
    );
}

#[test]
fn effects_none_writes_an_empty_effect_list_and_an_object_its_effects() {
    let bytes = export_with(&format!(
        r#"<Shape key="box" {FRAME} geometry="triangle" effects="none" /><Shape key="glow" frame={{{{ x: "19cm", y: "8cm", width: "4cm", height: "2cm" }}}} geometry="ellipse" effects={{{{ softEdge: {{ rad: "5pt" }} }}}} />"#
    ));
    let xml = slide_with(&bytes, "prst=\"ellipse\"");
    let plain = element_with(&xml, "prst=\"triangle\"");
    assert!(plain.contains("<a:effectLst/>"), "{plain}");
    let soft = element_with(&xml, "prst=\"ellipse\"");
    assert!(
        soft.contains(r#"<a:effectLst><a:softEdge rad="63500"/></a:effectLst>"#),
        "{soft}"
    );
}

#[test]
fn scene3d_and_shape3d_write_the_three_d_properties() {
    let bytes = export_with(&format!(
        r#"<Shape key="box" {FRAME} geometry="rect" scene3d={{{{ camera: {{ prst: "orthographicFront" }}, lightRig: {{ rig: "threePt", dir: "t" }} }}}} shape3d={{{{ extrusionH: "1pt" }}}} />"#
    ));
    let xml = slide_with(&bytes, "orthographicFront");
    let shape = element_with(&xml, "orthographicFront");
    assert!(
        shape.contains(r#"<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d extrusionH="12700"/>"#),
        "{shape}"
    );
}

#[test]
fn body_and_list_style_join_the_body_the_paragraphs_gather_into() {
    let bytes = export_with(&format!(
        r#"<Shape key="box" {FRAME} geometry="rect" body={{{{ anchor: "ctr", wrap: "none" }}}} listStyle={{{{ lvl1pPr: {{ algn: "ctr" }} }}}}><P>가운데</P></Shape>"#
    ));
    let xml = slide_with(&bytes, "가운데");
    let shape = element_with(&xml, "가운데");
    assert_eq!(shape.matches("<p:txBody>").count(), 1, "{shape}");
    assert!(
        shape.contains(r#"<p:txBody><a:bodyPr wrap="none" anchor="ctr"/><a:lstStyle><a:lvl1pPr algn="ctr"/></a:lstStyle><a:p>"#),
        "{shape}"
    );
}

#[test]
fn a_schema_text_body_without_paragraphs_joins_the_paragraph_children() {
    let bytes = export_with(&format!(
        r#"<Shape key="box" {FRAME} geometry="rect" txBody={{{{ bodyPr: {{ anchor: "b" }} }}}}><P>아래</P></Shape>"#
    ));
    let xml = slide_with(&bytes, "아래");
    let shape = element_with(&xml, "아래");
    assert!(
        shape.contains(r#"<p:txBody><a:bodyPr anchor="b"/><a:lstStyle/><a:p>"#),
        "{shape}"
    );
}

#[test]
fn a_schema_text_body_with_paragraphs_beside_paragraph_children_is_refused() {
    let sources = sources_with(&format!(
        r#"<Shape key="box" {FRAME} geometry="rect" txBody={{{{ bodyPr: true, p: [{{ r: [{{ t: "하나" }}] }}] }}}}><P>둘</P></Shape>"#
    ));
    let error = export_pptx(&sources, ENTRY, None).expect_err("two text bodies");
    assert!(
        error.to_string().contains("takes one txBody, given 2"),
        "{error}"
    );
}

#[test]
fn a_body_without_paragraphs_still_writes_one_paragraph_and_an_empty_list_style() {
    let bytes = export_with(&format!(
        r#"<Shape key="box" {FRAME} geometry="rect" body={{{{ anchor: "b" }}}} />"#
    ));
    let xml = slide_with(&bytes, r#"anchor="b""#);
    let shape = element_with(&xml, r#"anchor="b""#);
    assert!(
        shape.contains(r#"<p:txBody><a:bodyPr anchor="b"/><a:lstStyle/><a:p/></p:txBody>"#),
        "{shape}"
    );
}

#[test]
fn paragraphs_gathered_into_a_body_take_an_empty_list_style() {
    let bytes = export_with(&format!(
        r#"<Shape key="box" {FRAME} geometry="rect"><P>상자 글</P></Shape>"#
    ));
    let xml = slide_with(&bytes, "상자 글");
    let shape = element_with(&xml, "상자 글");
    assert!(
        shape.contains("<p:txBody><a:bodyPr/><a:lstStyle/><a:p>"),
        "{shape}"
    );
}

#[test]
fn hyperlink_and_text_box_write_the_shapes_non_visual_properties() {
    let bytes = export_with(&format!(
        r#"<Shape key="box" {FRAME} geometry="rect" hyperlink="https://example.com/" textBox><P>주소 연결</P></Shape>"#
    ));
    let xml = slide_with(&bytes, "주소 연결");
    let shape = element_with(&xml, "주소 연결");
    assert!(shape.contains(r#"<p:cNvSpPr txBox="1"/>"#), "{shape}");
    let id = shape
        .split(r#"<a:hlinkClick r:id=""#)
        .nth(1)
        .and_then(|r| r.split('"').next())
        .unwrap_or_else(|| panic!("no hyperlink in {shape}"));
    let rels = (1..20)
        .map(|n| format!("ppt/slides/_rels/slide{n}.xml.rels"))
        .filter_map(|name| {
            let mut zip = zip::ZipArchive::new(Cursor::new(bytes.clone())).unwrap();
            let mut xml = String::new();
            zip.by_name(&name).ok()?.read_to_string(&mut xml).ok()?;
            Some(xml)
        })
        .find(|r| r.contains("https://example.com/"))
        .expect("a relationship to the address");
    assert!(
        rels.contains(&format!(r#"Id="{id}""#)) && rels.contains(r#"TargetMode="External""#),
        "{rels}"
    );
}

#[test]
fn a_picture_fill_mode_of_tile_replaces_the_stretch() {
    let bytes = export_with(&format!(
        r#"<Picture key="box" {FRAME} src="img/logo.png" fillMode={{{{ tile: {{ scaleX: "50%", scaleY: "50%", align: "tl" }} }}}} effects="none" />"#
    ));
    let xml = slide_with(&bytes, "<a:tile");
    let picture = element_with(&xml, "<a:tile");
    assert!(
        picture.contains(r#"<a:tile sx="50000" sy="50000" algn="tl"/></p:blipFill>"#),
        "{picture}"
    );
    assert!(!picture.contains("<a:stretch>"), "{picture}");
    assert!(picture.contains("<a:effectLst/>"), "{picture}");
}

#[test]
fn a_group_takes_effects() {
    let bytes = export_with(&format!(
        r#"<Group key="box" {FRAME} effects={{{{ glow: {{ rad: "4pt", srgbClr: {{ val: "FF0000" }} }} }}}}><Shape key="g1" {FRAME} geometry="rect" /></Group>"#
    ));
    let xml = slide_with(&bytes, "<a:glow");
    let glow = xml.find("<a:glow").unwrap();
    let group = &xml[xml[..glow].rfind("<p:grpSpPr>").unwrap()..];
    let group = &group[..group.find("</p:grpSpPr>").unwrap()];
    assert!(
        group.contains(
            r#"<a:effectLst><a:glow rad="50800"><a:srgbClr val="FF0000"/></a:glow></a:effectLst>"#
        ),
        "{group}"
    );
}

#[test]
fn connector_ends_take_shape_keys_and_connection_sites() {
    let bytes = export_with(&format!(
        r#"<Shape key="box" {FRAME} geometry="rect" /><Connector key="link" frame={{{{ x: "9cm", y: "6cm", width: "1cm", height: "0cm" }}}} geometry="straightConnector1" from={{{{ shape: "plain", site: 3 }}}} to={{{{ shape: "filled", site: 1 }}}} />"#
    ));
    let xml = slide_with(&bytes, "straightConnector1");
    let connector = element_with(&xml, "straightConnector1");
    let end = |tag: &str| -> (String, String) {
        let rest = connector
            .split(&format!("<a:{tag} "))
            .nth(1)
            .unwrap_or_else(|| panic!("no {tag} in {connector}"));
        let attr = |name: &str| {
            rest.split(&format!("{name}=\""))
                .nth(1)
                .and_then(|r| r.split('"').next())
                .unwrap()
                .to_owned()
        };
        (attr("id"), attr("idx"))
    };
    let (from, from_site) = end("stCxn");
    let (to, to_site) = end("endCxn");
    assert_eq!((from_site.as_str(), to_site.as_str()), ("3", "1"));
    for (id, text) in [(from, "채우기 없음"), (to, "채우기 있음")] {
        let shape = element_with(&xml, &format!(r#"<p:cNvPr id="{id}""#));
        assert!(shape.contains(text), "shape {id}: {shape}");
    }
}

#[test]
fn a_connector_end_naming_no_shape_of_the_part_is_refused() {
    let sources = sources_with(&format!(
        r#"<Connector key="box" {FRAME} geometry="straightConnector1" from={{{{ shape: "nowhere", site: 0 }}}} />"#
    ));
    let error = export_pptx(&sources, ENTRY, None).expect_err("a dangling key");
    assert!(error.to_string().contains("nowhere"), "{error}");
}

#[test]
fn a_geometry_of_paths_is_written_as_a_custom_geometry() {
    let bytes = export_with(&format!(
        r#"<Shape key="box" {FRAME} geometry={{{{ paths: [{{ width: 100, height: 50, d: "M 0 50 L 50 0 Q 75 0 100 50 Z" }}] }}}} />"#
    ));
    let xml = slide_with(&bytes, "<a:custGeom>");
    let shape = element_with(&xml, "<a:custGeom>");
    // A connection site at every point a command ends on, each placed by two guides.
    let ends = [(0, 50), (50, 0), (100, 50)];
    let guides: String = (0..).zip(ends).map(|(i, (x, y))| {
        format!(r#"<a:gd name="csX{i}" fmla="*/ {x} w 100"/><a:gd name="csY{i}" fmla="*/ {y} h 50"/>"#)
    }).collect();
    let sites: String = (0..ends.len())
        .map(|i| format!(r#"<a:cxn ang="0"><a:pos x="csX{i}" y="csY{i}"/></a:cxn>"#))
        .collect();
    assert!(
        shape.contains(&format!(r#"<a:custGeom><a:avLst/><a:gdLst>{guides}</a:gdLst><a:ahLst/><a:cxnLst>{sites}</a:cxnLst><a:rect l="l" t="t" r="r" b="b"/><a:pathLst><a:path w="100" h="50"><a:moveTo><a:pt x="0" y="50"/></a:moveTo><a:lnTo><a:pt x="50" y="0"/></a:lnTo><a:quadBezTo><a:pt x="75" y="0"/><a:pt x="100" y="50"/></a:quadBezTo><a:close/></a:path></a:pathLst></a:custGeom>"#)),
        "{shape}"
    );
}

#[test]
fn a_path_command_the_geometry_does_not_know_is_refused() {
    let sources = with_box(&format!(
        r#"<Shape key="box" {FRAME} geometry={{{{ paths: [{{ width: 10, height: 10, d: "M 0 0 A 5 5 0 0 1 10 10" }}] }}}} />"#
    ));
    let error = export_pptx(&sources, ENTRY, None).expect_err("no arcs");
    assert!(
        error.to_string().contains("a path takes M, L, Q, C and Z"),
        "{error}"
    );
}

#[test]
fn a_string_font_sets_every_script() {
    let bytes = export_with(&format!(
        r#"<Shape key="box" {FRAME} geometry="rect"><P><R font="Pretendard">글꼴</R></P></Shape>"#
    ));
    let xml = slide_with(&bytes, "글꼴");
    assert!(
        xml.contains(r#"<a:latin typeface="Pretendard"/><a:ea typeface="Pretendard"/><a:cs typeface="Pretendard"/><a:sym typeface="Pretendard"/>"#),
        "{xml}"
    );
}

#[test]
fn header_footer_says_which_placeholders_a_masters_slides_show() {
    let mut sources = read_folder(&deck_folder()).unwrap();
    let master = sources.get_mut("masters/corporate.tsx").unwrap();
    let text = String::from_utf8(master.clone()).unwrap();
    let old = "<Master id=\"corporate\"";
    assert!(text.contains(old));
    *master = text
        .replacen(
            old,
            "<Master id=\"corporate\" headerFooter={{ footer: false, dateTime: false }}",
            1,
        )
        .into_bytes();
    let bytes = export_pptx(&sources, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let xml = part(&bytes, "ppt/slideMasters/slideMaster1.xml");
    assert!(xml.contains(r#"<p:hf ftr="0" dt="0"/>"#), "{xml}");
}

#[test]
fn an_ole_object_is_written_in_a_graphic_frame_with_its_package_and_preview() {
    let mut sources = sources_with(&format!(
        r#"<OleObject key="box" {FRAME} src="embeddings/sheet.xlsx" progId="Excel.Sheet.12" preview="img/logo.png" />"#
    ));
    sources.insert("embeddings/sheet.xlsx".into(), b"PK sheet".to_vec());
    let bytes = export_pptx(&sources, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    // Left for PowerPoint's open check.
    std::fs::write(
        Path::new(env!("CARGO_TARGET_TMPDIR")).join("ole-object.pptx"),
        &bytes,
    )
    .unwrap();
    let xml = slide_with(&bytes, "<p:oleObj");
    let start = xml.find("<p:graphicFrame>").unwrap();
    let frame = &xml[start..start + xml[start..].find("</p:graphicFrame>").unwrap()];
    assert!(
        frame.contains(r#"<a:graphicData uri="http://schemas.openxmlformats.org/presentationml/2006/ole"><p:oleObj r:id=""#),
        "{frame}"
    );
    assert!(
        frame.contains(r#"progId="Excel.Sheet.12"><p:embed/><p:pic>"#),
        "{frame}"
    );
    assert!(
        frame.contains(r#"<a:off x="6840000" y="1800000"/>"#),
        "{frame}"
    );
    let picture = &frame[frame.find("<p:pic>").unwrap()..];
    assert!(picture.contains("<a:blip r:embed="), "{picture}");
    assert!(picture.contains(r#"<a:prstGeom prst="rect">"#), "{picture}");
    let types = part(&bytes, "[Content_Types].xml");
    assert!(
        types.contains(r#"Extension="xlsx" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet""#)
            || types.contains("spreadsheetml.sheet\""),
        "{types}"
    );
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.clone())).unwrap();
    let names: Vec<String> = (0..zip.len())
        .map(|i| zip.by_index(i).unwrap().name().unwrap().into_owned())
        .collect();
    assert!(
        names
            .iter()
            .any(|n| n.starts_with("ppt/embeddings/") && n.ends_with(".xlsx")),
        "{names:?}"
    );
    let rels = names
        .iter()
        .filter(|n| n.starts_with("ppt/slides/_rels/"))
        .map(|n| part(&bytes, n))
        .find(|r| r.contains("embeddings/"))
        .expect("a relationship to the embedded file");
    assert!(rels.contains("relationships/package"), "{rels}");
}

#[test]
fn an_imported_shape_reference_naming_no_shape_of_its_part_is_reported() {
    let bytes = export_pptx(&read_folder(&deck_folder()).unwrap(), ENTRY, None)
        .unwrap_or_else(|e| panic!("{e}"));
    // The motion slide's first animation target, made to name no shape.
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut edited = false;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if name.starts_with("ppt/slides/slide") && !edited {
            let xml = String::from_utf8(data.clone()).unwrap();
            if let Some(at) = xml.find(r#"<p:spTgt spid=""#) {
                let start = at + r#"<p:spTgt spid=""#.len();
                let end = start + xml[start..].find('"').unwrap();
                data = format!("{}9999{}", &xml[..start], &xml[end..]).into_bytes();
                edited = true;
            }
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut out, &data).unwrap();
    }
    assert!(edited);
    let package = out.finish().unwrap().into_inner();
    let imported = import_pptx(&package).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        imported
            .findings
            .iter()
            .any(|f| f.ends_with("p:spTgt@spid 9999 names no shape of the part")),
        "{:?}",
        imported.findings
    );
}
