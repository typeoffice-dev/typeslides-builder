//! Preserved XML, preset geometry adjust values, source order and ink relationships.

use super::*;
use typecore_doc::Files;

/// The imported deck of a package holding XML no component declares (an `a:xfrm` inside a
/// picture's `a:blip`, which the schema does not allow).
fn imported_with_preserved_xml() -> Files {
    let bytes = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/consistency/decks/transform-effect.pptx"),
    )
    .unwrap();
    let imported = import_pptx(&bytes).unwrap();
    assert!(imported.files.contains_key("preserved/manifest.json"));
    assert!(imported.files.contains_key("preserved/1.xml"));
    imported.files
}

#[test]
fn preserved_xml_builds_only_as_it_was_read() {
    let files = imported_with_preserved_xml();
    assert!(
        export_pptx(&files, ENTRY, None).is_ok(),
        "the import builds as read"
    );

    // A preserved file changed after the import is refused.
    let mut changed = files.clone();
    changed.insert(
        "preserved/1.xml".into(),
        br#"<a:xfrm xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" sx="1"/>"#
            .to_vec(),
    );
    let error = export_pptx(&changed, ENTRY, None).expect_err("a changed preserved file");
    assert!(
        error
            .to_string()
            .contains("differs from what preserved/manifest.json records"),
        "{error}"
    );

    // So is a file, however listed, holding what the element's type declares.
    let typed = br#"<a:grayscl xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"/>"#;
    let mut declared = files.clone();
    declared.insert("preserved/1.xml".into(), typed.to_vec());
    let manifest = String::from_utf8(files["preserved/manifest.json"].clone()).unwrap();
    let old_hash = typeslides_registry::hex_sha256(&files["preserved/1.xml"]);
    declared.insert(
        "preserved/manifest.json".into(),
        manifest
            .replace(&old_hash, &typeslides_registry::hex_sha256(typed))
            .into_bytes(),
    );
    let error = export_pptx(&declared, ENTRY, None).expect_err("typed content kept as written");
    assert!(
        error.to_string().contains("Preserved holds a:grayscl"),
        "{error}"
    );

    // So is one the manifest does not list.
    let mut unlisted = files.clone();
    unlisted.insert(
        "preserved/manifest.json".into(),
        br#"{ "files": [] }"#.to_vec(),
    );
    let error = export_pptx(&unlisted, ENTRY, None).expect_err("an unlisted preserved file");
    assert!(
        error.to_string().contains("does not list as read"),
        "{error}"
    );
}

/// The quarterly deck with the motion slide's box shape written as `shape`.
pub(super) fn with_box(shape: &str) -> Files {
    let mut sources = read_folder(&deck_folder()).unwrap();
    let motion = sources.get_mut("slides/motion.tsx").unwrap();
    let text = String::from_utf8(motion.clone()).unwrap();
    let old = r#"<Shape key="box" frame={{ x: "19cm", y: "5cm", width: "4cm", height: "2cm" }} geometry="rect" fill={{ scheme: "accent2" }} descr="강조 상자" />"#;
    assert!(text.contains(old));
    *motion = text.replace(old, shape).into_bytes();
    sources
}

/// The `a:prstGeom` of the slide that holds `marker`, as written.
fn preset_geometry(bytes: &[u8], marker: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut xml = String::new();
        if !f.name_raw().starts_with(b"ppt/slides/slide") || f.read_to_string(&mut xml).is_err() {
            continue;
        }
        if let Some(at) = xml.find(marker) {
            let start = xml[..at].rfind("<a:prstGeom").unwrap();
            let end = start + xml[start..].find("</a:prstGeom>").unwrap();
            return xml[start..end].to_owned();
        }
    }
    panic!("no slide holds {marker}");
}

#[test]
fn a_geometry_naming_some_adjust_values_states_the_rest_at_their_defaults_in_order() {
    let sources = with_box(
        r#"<Shape key="box" frame={{ x: "19cm", y: "5cm", width: "4cm", height: "2cm" }} geometry={{ preset: "star5", adjust: { vf: 100000, adj: 25000 } }} />"#,
    );
    let bytes = export_pptx(&sources, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let geometry = preset_geometry(&bytes, "prst=\"star5\"");
    assert!(
        geometry.ends_with(
            r#"<a:avLst><a:gd name="adj" fmla="val 25000"/><a:gd name="hf" fmla="val 105146"/><a:gd name="vf" fmla="val 100000"/></a:avLst>"#
        ),
        "{geometry}"
    );
}

#[test]
fn a_geometry_naming_an_adjust_value_its_preset_does_not_take_is_refused() {
    let sources = with_box(
        r#"<Shape key="box" frame={{ x: "19cm", y: "5cm", width: "4cm", height: "2cm" }} geometry={{ preset: "upArrow", adjust: { adj3: 1 } }} />"#,
    );
    let error = export_pptx(&sources, ENTRY, None).expect_err("no adj3 on upArrow");
    assert!(
        error
            .to_string()
            .contains("upArrow takes no adjust value adj3; it takes adj1, adj2"),
        "{error}"
    );
}

#[test]
fn a_preset_whose_adjust_list_powerpoint_repairs_is_refused_at_its_position() {
    let xfrm = r#"xfrm: { off: { x: "19cm", y: "5cm" }, ext: { cx: "4cm", cy: "2cm" } }"#;
    for (gd, opens) in [
        (r#"[{ name: "adj2", fmla: "val 30000" }]"#, false),
        (
            r#"[{ name: "adj2", fmla: "val 1" }, { name: "adj1", fmla: "val 1" }]"#,
            false,
        ),
        (
            r#"[{ name: "adj1", fmla: "val 1" }, { name: "adj2", fmla: "val 900000" }]"#,
            true,
        ),
        ("[]", true),
    ] {
        let sources = with_box(&format!(
            r#"<Shape key="box" spPr={{{{ {xfrm}, prstGeom: {{ prst: "upArrow", avLst: {{ gd: {gd} }} }} }}}} />"#
        ));
        match (export_pptx(&sources, ENTRY, None), opens) {
            (Ok(_), true) => {}
            (Err(DocError::Model(findings)), false) => {
                let f = findings
                    .iter()
                    .find(|f| f.message.contains("a:prstGeom upArrow"))
                    .unwrap_or_else(|| panic!("{gd}: {findings:?}"));
                assert!(f.message.contains("(adj1, adj2)"), "{f}");
                let source = f.source.as_ref().expect("a position");
                assert_eq!(source.file, "slides/motion.tsx", "{f}");
            }
            (other, _) => panic!("{gd}: {other:?}"),
        }
    }
}

/// `math.pptx` (written by SlideGlance 1's probe script, not by PowerPoint) holds a matrix's
/// `m:mPr` children out of the schema's order (`m:mcs` before `m:cGpRule`). The model keeps
/// that order and writes it back; imported as TSX, the deck is written in schema order, as an
/// edited node is, and differs from the deck read back in nothing else.
#[test]
fn children_a_source_orders_outside_the_schema_come_back_from_tsx_in_schema_order() {
    let bytes = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/corpus/decks/first-product/math.pptx"),
    )
    .unwrap();
    let back = typeslides_pptx::disassemble(&typeslides_pptx::read(&bytes).unwrap()).unwrap();
    let read_back =
        typeslides_pptx::write(&typeslides_pptx::assemble(&back.deck).unwrap()).unwrap();
    let imported = import_pptx(&bytes).unwrap();
    let rebuilt = export_pptx(&imported.files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));

    let slide = |package: &[u8]| {
        let mut zip = zip::ZipArchive::new(Cursor::new(package.to_vec())).unwrap();
        let mut xml = String::new();
        zip.by_name("ppt/slides/slide4.xml")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        xml
    };
    // The positions of `m:mcs` and `m:cGpRule` in the `m:mPr` that holds the rule.
    let order = |xml: &str| {
        let rule = xml.find("<m:cGpRule").unwrap();
        let start = xml[..rule].rfind("<m:mPr>").unwrap();
        let end = start + xml[start..].find("</m:mPr>").unwrap();
        (start + xml[start..end].find("<m:mcs>").unwrap(), rule)
    };
    let (mcs, rule) = order(&slide(&read_back));
    assert!(mcs < rule, "the deck read back keeps the source's order");
    let (mcs, rule) = order(&slide(&rebuilt));
    assert!(rule < mcs, "the TSX deck writes schema order");

    let diffs = typecore_ooxml_compare::diff_packages(&read_back, &rebuilt).unwrap();
    assert!(!diffs.is_empty());
    assert!(
        diffs.iter().all(|d| d.detail.contains("/mPr[")),
        "{diffs:#?}"
    );
    let rest = typecore_ooxml_compare::diff_packages_in_name_order(&read_back, &rebuilt).unwrap();
    assert!(rest.is_empty(), "{rest:#?}");
}

/// A content part related to its InkML file by the `inkXml` relationship type, which
/// PowerPoint draws as nothing, is imported as `inkXml:` before the file's path and built
/// back with the same relationship type; a deck relating its ink as custom XML keeps that.
#[test]
fn an_ink_xml_relationship_comes_back_from_tsx_as_it_was() {
    let corpus =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/decks/first-product");
    for (deck, written, printed) in [
        (
            "ink-inkxml-rel.pptx",
            "http://schemas.microsoft.com/office/2011/relationships/inkXml",
            true,
        ),
        (
            "ink-bare.pptx",
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml",
            false,
        ),
    ] {
        let imported = import_pptx(&std::fs::read(corpus.join(deck)).unwrap()).unwrap();
        let tsx = imported
            .files
            .iter()
            .filter(|(path, _)| path.starts_with("slides/"))
            .map(|(_, bytes)| String::from_utf8_lossy(bytes).into_owned())
            .collect::<String>();
        assert_eq!(tsx.contains("\"inkXml:"), printed, "{deck}: {tsx}");
        let rebuilt = export_pptx(&imported.files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
        let mut zip = zip::ZipArchive::new(Cursor::new(rebuilt)).unwrap();
        let mut rels = String::new();
        zip.by_name("ppt/slides/_rels/slide1.xml.rels")
            .unwrap()
            .read_to_string(&mut rels)
            .unwrap();
        assert!(
            rels.contains(&format!(r#"Type="{written}""#)) && rels.contains("../ink/ink1.xml"),
            "{deck}: {rels}"
        );
    }
}
