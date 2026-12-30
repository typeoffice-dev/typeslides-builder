//! Click links on every element that takes one, written by the `hyperlink` convenience and read
//! back by the import into the same convenience, so the imported source builds what was read.

use typecore_doc::Files;
use typeslides_doc::{ImportForm, ImportOptions, build, import_pptx_with_options};

use super::preserved_and_geometry::with_box;
use super::*;

const FRAME: &str = r#"frame={{ x: "19cm", y: "5cm", width: "4cm", height: "2cm" }}"#;

/// The quarterly deck with `element` in place of the motion slide's box, written, imported in
/// the restructured form, and the imported motion slide's source.
fn round_trip(element: &str) -> (typeslides_doc::Imported, String) {
    let mut sources = with_box(element);
    let motion = sources.get_mut("slides/motion.tsx").unwrap();
    let text = String::from_utf8(motion.clone()).unwrap();
    *motion = text
        .replacen(
            "import {\n  Animate,",
            "import {\n  Animate,\n  Connector,",
            1,
        )
        .into_bytes();
    let bytes = export_pptx(&sources, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let options = ImportOptions {
        form: ImportForm::Identity,
        ..ImportOptions::default()
    };
    let imported = import_pptx_with_options(&bytes, &options).unwrap_or_else(|e| panic!("{e}"));
    let slide = imported
        .files
        .iter()
        .filter(|(path, _)| path.starts_with("slides/") && path.ends_with(".tsx"))
        .map(|(_, bytes)| String::from_utf8_lossy(bytes).into_owned())
        .find(|text| text.contains("example.com/link"))
        .unwrap_or_else(|| panic!("no imported slide holds the link"));
    (imported, slide)
}

/// The imported deck builds, and its restructuring reverted nothing.
fn builds(imported: &typeslides_doc::Imported) {
    assert!(
        imported.report.reverted.is_empty(),
        "{:#?}",
        imported.report.reverted
    );
    if let Err(e) = build(&imported.files, ENTRY, None) {
        panic!("the imported deck does not build: {e}");
    }
}

/// A picture whose link its schema props state, as a package PowerPoint wrote arrives: the
/// import folds the link into the picture's convenience, and the folded source builds.
#[test]
fn an_imported_picture_link_folds_into_source_that_builds() {
    let (imported, slide) = round_trip(&format!(
        r#"<Picture key="box" {FRAME} src="img/logo.png" nvPicPr={{{{ cNvPr: {{ hlinkClick: {{ rId: "https://example.com/link" }} }} }}}} />"#
    ));
    builds(&imported);
    assert!(
        slide.contains(r#"hyperlink="https://example.com/link""#),
        "{slide}"
    );
}

/// A connector and a graphic frame whose links their schema props state fold the same way.
#[test]
fn imported_connector_and_graphic_frame_links_fold_into_source_that_builds() {
    let table = r#"graphic={{ graphicData: { tbl: [{ tblGrid: { gridCol: [{ w: "7.62cm" }] }, tr: [{ h: "1.905cm", tc: [{ txBody: { bodyPr: true, lstStyle: true, p: [{ r: [{ t: "칸" }] }] } }] }] }], uri: "http://schemas.openxmlformats.org/drawingml/2006/table" } }}"#;
    for element in [
        format!(
            r#"<Connector key="box" {FRAME} geometry="straightConnector1" nvCxnSpPr={{{{ cNvPr: {{ hlinkClick: {{ rId: "https://example.com/link" }} }} }}}} />"#
        ),
        format!(
            r#"<GraphicFrame key="box" {table} nvGraphicFramePr={{{{ cNvPr: {{ hlinkClick: {{ rId: "https://example.com/link" }} }} }}}} {FRAME} />"#
        ),
    ] {
        let (imported, slide) = round_trip(&element);
        builds(&imported);
        assert!(
            slide.contains(r#"hyperlink="https://example.com/link""#),
            "{element}: {slide}"
        );
    }
}

#[test]
fn a_picture_link_folds_into_the_pictures_hyperlink_and_builds() {
    let (imported, slide) = round_trip(&format!(
        r#"<Picture key="box" {FRAME} src="img/logo.png" hyperlink="https://example.com/link" />"#
    ));
    builds(&imported);
    assert!(
        slide.contains(r#"hyperlink="https://example.com/link""#),
        "{slide}"
    );
}

#[test]
fn a_connector_link_folds_into_the_connectors_hyperlink_and_builds() {
    let (imported, slide) = round_trip(&format!(
        r#"<Connector key="box" {FRAME} geometry="straightConnector1" hyperlink="https://example.com/link" />"#
    ));
    builds(&imported);
    assert!(
        slide.contains(r#"hyperlink="https://example.com/link""#),
        "{slide}"
    );
}

/// The XML of the slide that holds `marker` in the package `bytes`.
fn slide_xml(bytes: &[u8], marker: &str) -> String {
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

#[test]
fn a_move_through_the_show_and_a_custom_show_write_their_actions_and_fold_back() {
    let cases = [
        (
            r#"{ jump: "next", tooltip: "example.com/link" }"#,
            r#"<a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide" tooltip="example.com/link"/>"#,
            r#"jump: "next""#,
        ),
        (
            r#"{ show: 0, back: true, tooltip: "example.com/link" }"#,
            r#"<a:hlinkClick r:id="" action="ppaction://customshow?id=0&amp;return=true" tooltip="example.com/link"/>"#,
            "back: true",
        ),
        (
            r#"{ to: "https://example.com/link", tooltip: "화면 설명" }"#,
            r#"tooltip="화면 설명"/>"#,
            r#"to: "https://example.com/link""#,
        ),
    ];
    for (link, click, folded) in cases {
        let element = format!(
            r#"<Shape key="box" {FRAME} geometry="rect" hyperlink={{{link}}}><P>이동 단추</P></Shape>"#
        );
        let bytes = export_pptx(&with_box(&element), ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
        let xml = slide_xml(&bytes, "이동 단추");
        assert!(xml.contains(click), "{link}: {xml}");
        let (imported, slide) = round_trip(&element);
        builds(&imported);
        assert!(slide.contains(folded), "{link}: {slide}");
    }
}

/// 「실행 설정」 of PowerPoint: a click and the pointer coming onto the shape each follow a link of
/// their own and make a sound, one WAV file written once in the package.
#[test]
fn a_link_of_the_pointer_and_the_sounds_of_links_are_written_and_fold_back() {
    let element = format!(
        r#"<Shape key="box" {FRAME} geometry="rect" hyperlink={{{{ to: "https://example.com/link", sound: "media/chimes.wav", highlight: true }}}} hoverHyperlink={{{{ jump: "none", sound: "media/chimes.wav" }}}}><P>소리 단추</P></Shape>"#
    );
    let mut sources = with_box(&element);
    sources.insert(
        "media/chimes.wav".into(),
        b"RIFF....WAVEfmt chimes".to_vec(),
    );
    let bytes = export_pptx(&sources, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let xml = slide_xml(&bytes, "소리 단추");
    let click = xml.find("<a:hlinkClick ").expect("a click link");
    let hover = xml.find("<a:hlinkHover ").expect("a link of the pointer");
    assert!(click < hover, "{xml}");
    assert_eq!(xml.matches(r#"name="chimes.wav"/>"#).count(), 2, "{xml}");
    assert!(
        xml[hover..].starts_with(r#"<a:hlinkHover r:id="" action="ppaction://noaction">"#),
        "{xml}"
    );
    let (rels, names) = slide_rels(&bytes, "소리 단추");
    assert!(rels.contains("relationships/audio"), "{rels}");
    let sounds = names.iter().filter(|n| n.ends_with(".wav")).count();
    assert_eq!(sounds, 1, "{names:?}");

    let options = ImportOptions {
        form: ImportForm::Identity,
        ..ImportOptions::default()
    };
    let imported = import_pptx_with_options(&bytes, &options).unwrap_or_else(|e| panic!("{e}"));
    builds(&imported);
    let folded = imported
        .files
        .iter()
        .filter(|(path, _)| path.ends_with(".tsx"))
        .any(|(_, source)| String::from_utf8_lossy(source).contains("hoverHyperlink="));
    assert!(folded, "the link of the pointer folds into its prop");
}

/// The relationship part beside the slide that holds `marker` in the package `bytes`, and the
/// names of the package's entries.
fn slide_rels(bytes: &[u8], marker: &str) -> (String, Vec<String>) {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
    let names: Vec<String> = (0..zip.len())
        .map(|i| zip.by_index(i).unwrap().name().unwrap().into_owned())
        .collect();
    for name in &names {
        let Some(slide) = name
            .strip_prefix("ppt/slides/")
            .filter(|n| n.ends_with(".xml"))
        else {
            continue;
        };
        let mut xml = String::new();
        zip.by_name(name).unwrap().read_to_string(&mut xml).unwrap();
        if xml.contains(marker) {
            let mut rels = String::new();
            zip.by_name(&format!("ppt/slides/_rels/{slide}.rels"))
                .unwrap()
                .read_to_string(&mut rels)
                .unwrap();
            return (rels, names);
        }
    }
    panic!("no slide holds {marker}");
}

/// A link to a file of the deck names the file where it lies: an external relationship to its
/// path from the deck folder, written as the deck states it, and no part of the package holds the
/// file, whether it is in the deck folder or not, as PowerPoint 16.114 writes a link to a file
/// (`testing/powerpoint-probes/deck-file-links`: a link to a part holding the file made it ask to
/// repair the package).
#[test]
fn a_link_to_a_file_of_the_deck_relates_to_the_file_outside_the_package() {
    for (link, file) in [
        ("talks/other.pptx", Some("talks/other.pptx")),
        ("./other.pptx", Some("slides/other.pptx")),
        ("gone.pptx", None),
    ] {
        let mut sources = with_box(&format!(
            r#"<Shape key="box" {FRAME} geometry="rect" hyperlink="{link}"><P>파일 단추</P></Shape>"#
        ));
        if let Some(file) = file {
            sources.insert(file.to_owned(), b"a presentation".to_vec());
        }
        let bytes = export_pptx(&sources, ENTRY, None).unwrap_or_else(|e| panic!("{link}: {e}"));
        let (rels, names) = slide_rels(&bytes, "파일 단추");
        let target = file.unwrap_or(link);
        assert!(
            rels.contains(&format!(
                r#"Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="{target}" TargetMode="External"/>"#
            )),
            "{link}: {rels}"
        );
        assert!(
            !names.iter().any(|n| n.ends_with(".pptx")),
            "{link}: no part holds the file: {names:?}"
        );
    }
}

/// A deck file whose name holds a space, Korean, `%` or `#` is linked by the target PowerPoint
/// 16.114 writes for it (a space as `%20`, `%` as `%25`, `#` as `%23`, every other character
/// as it is), and the import reads the target back as the file's path.
#[test]
fn a_link_to_a_file_named_with_spaces_korean_or_signs_escapes_as_powerpoint_and_reads_back() {
    for (link, target) in [
        ("보고서 1.pptx", "보고서%201.pptx"),
        ("a b.pptx", "a%20b.pptx"),
        ("100%.pptx", "100%25.pptx"),
        ("a#b.pptx", "a%23b.pptx"),
        ("폴더 A/계획 2.pptx", "폴더%20A/계획%202.pptx"),
    ] {
        let sources = with_box(&format!(
            r#"<Shape key="box" {FRAME} geometry="rect" hyperlink="{link}"><P>파일 단추</P></Shape>"#
        ));
        let bytes = export_pptx(&sources, ENTRY, None).unwrap_or_else(|e| panic!("{link}: {e}"));
        let (rels, _) = slide_rels(&bytes, "파일 단추");
        assert!(
            rels.contains(&format!(r#"Target="{target}" TargetMode="External"/>"#)),
            "{link}: {rels}"
        );
        let options = ImportOptions {
            form: ImportForm::Identity,
            ..ImportOptions::default()
        };
        let imported =
            import_pptx_with_options(&bytes, &options).unwrap_or_else(|e| panic!("{link}: {e}"));
        let slide = imported
            .files
            .values()
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
            .find(|text| text.contains("파일 단추"))
            .unwrap_or_else(|| panic!("{link}: no imported slide holds the shape"));
        assert!(slide.contains(&format!("\"{link}\"")), "{link}: {slide}");
        assert!(!slide.contains(target) || target == link, "{link}: {slide}");
    }
}

#[test]
fn a_media_picture_takes_no_hyperlink() {
    let sources = with_box(&format!(
        r#"<Picture key="box" {FRAME} src="img/logo.png" video="media/clip.mp4" hyperlink="https://example.com/link" />"#
    ));
    let err = export_pptx(&sources, ENTRY, None)
        .expect_err("a media picture with a hyperlink is refused");
    // The media click and the link are the same `a:hlinkClick`: the two props conflict.
    assert!(err.to_string().contains("[prop-conflict]"), "{err}");
}

/// PowerPoint 16.114 asks to repair a deck whose link names a custom show it does not have
/// when it saves it; the quarterly deck has custom show 0 alone.
#[test]
fn a_link_to_a_custom_show_the_deck_lacks_is_refused() {
    let sources = with_box(&format!(
        r#"<Shape key="box" {FRAME} geometry="rect" hyperlink={{{{ show: 7 }}}}><P>쇼 단추</P></Shape>"#
    ));
    let err =
        export_pptx(&sources, ENTRY, None).expect_err("a link to a missing custom show is refused");
    let text = err.to_string();
    assert!(
        text.contains("custom show 7") && text.contains("[reference-dangling]"),
        "{text}"
    );
    let named = with_box(&format!(
        r#"<Shape key="box" {FRAME} geometry="rect" hyperlink={{{{ show: 0 }}}}><P>쇼 단추</P></Shape>"#
    ));
    export_pptx(&named, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
}

/// The quarterly deck with a link to the custom show `show` in one part of it, for each kind of
/// part: the part as a finding names it, the module that states the link, and the deck.
fn decks_with_a_show_link(show: i64) -> Vec<(&'static str, &'static str, Files)> {
    let shape = format!(
        r#"<Shape key="to-show" {FRAME} geometry="rect" hyperlink={{{{ show: {show} }}}}><P>쇼 단추</P></Shape>"#
    );
    let words = format!("<P><R href={{{{ show: {show} }}}}>요약 쇼</R></P>");
    let master = "masters/corporate.tsx";
    let results = "slides/results.tsx";
    [
        (
            "master:corporate",
            master,
            r#"<Layout id="title-content""#,
            format!(r#"{shape}<Layout id="title-content""#),
        ),
        (
            "layout:title-content",
            master,
            "</Layout>",
            format!("{shape}</Layout>"),
        ),
        (
            "notesMaster",
            ENTRY,
            r#"<Section name="개요">"#,
            format!(r#"<NotesMaster>{shape}</NotesMaster><Section name="개요">"#),
        ),
        (
            "handoutMaster",
            ENTRY,
            r#"<Section name="개요">"#,
            format!(r#"<HandoutMaster>{shape}</HandoutMaster><Section name="개요">"#),
        ),
        (
            "notes:results",
            results,
            "</Notes>",
            format!("{words}</Notes>"),
        ),
        (
            "comment:results:check",
            results,
            "12%는 잠정치인가요?",
            words.clone(),
        ),
    ]
    .into_iter()
    .map(|(part, path, from, to)| {
        let mut files = read_folder(&deck_folder()).unwrap();
        let text = String::from_utf8(files[path].clone()).unwrap();
        assert_eq!(text.matches(from).count(), 1, "{path}: {from}");
        let imported = match path {
            "masters/corporate.tsx" => ("{ Layout,", "{ Layout, P,"),
            ENTRY => (
                "{ CustomShow,",
                "{ CustomShow, HandoutMaster, NotesMaster, P, Shape,",
            ),
            _ => ("{ Comment,", "{ Comment,"),
        };
        let text = text.replace(from, &to).replace(imported.0, imported.1);
        files.insert(path.into(), text.into_bytes());
        (part, path, files)
    })
    .collect()
}

/// A link to a custom show the deck does not have is refused in whichever part states it, at the
/// element that states it. A module marked as imported keeps its link, and a link to a show the
/// deck has is written.
#[test]
fn a_link_to_a_custom_show_the_deck_lacks_is_refused_in_every_part() {
    for (part, path, mut files) in decks_with_a_show_link(7) {
        let found = match export_pptx(&files, ENTRY, None) {
            Err(DocError::Model(found)) => found,
            Err(e) => panic!("{part}: {e}"),
            Ok(_) => panic!("{part}: the link is written"),
        };
        let told: Vec<_> = found
            .iter()
            .map(|d| {
                (
                    d.code.as_str(),
                    d.message.as_str(),
                    d.source.as_ref().map(|s| s.file.to_string()),
                )
            })
            .collect();
        let message =
            format!("{part}: a link names the custom show 7, which the deck does not have");
        assert_eq!(
            told,
            [(
                "reference-dangling",
                message.as_str(),
                Some(path.to_string())
            )]
        );
        let line = found[0].source.as_ref().map(|s| s.line as usize);
        let text = String::from_utf8(files[path].clone()).unwrap();
        assert_eq!(
            line,
            text.lines()
                .position(|l| l.contains("show: 7"))
                .map(|at| at + 1),
            "{part}: the finding stands at the element that states the link"
        );
        let marked = format!("// typecore: imported\n{text}");
        files.insert(path.into(), marked.into_bytes());
        export_pptx(&files, ENTRY, None).unwrap_or_else(|e| panic!("{part}, imported: {e}"));
    }
    for (part, _, files) in decks_with_a_show_link(0) {
        export_pptx(&files, ENTRY, None).unwrap_or_else(|e| panic!("{part}: {e}"));
    }
}

/// `package` with every entry `edit` gives new text for replaced.
pub(super) fn rewrite(package: &[u8], edit: impl Fn(&str, &str) -> Option<String>) -> Vec<u8> {
    use std::io::Write;
    let mut archive = zip::ZipArchive::new(Cursor::new(package)).expect("a zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).expect("an entry");
        let name = entry.name().expect("a UTF-8 name").into_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).expect("reads");
        let bytes = match std::str::from_utf8(&bytes)
            .ok()
            .and_then(|t| edit(&name, t))
        {
            Some(text) => text.into_bytes(),
            None => bytes,
        };
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .expect("starts");
        out.write_all(&bytes).expect("writes");
    }
    out.finish().expect("finishes").into_inner()
}

/// PowerPoint 16.114 asks to repair a package whose link names a custom show it lacks, and leaves
/// the link without an action: the import makes it one that does nothing and tells it, and the
/// imported deck builds.
#[test]
fn an_imported_link_to_a_custom_show_the_deck_lacks_does_nothing_and_is_told() {
    let sources = with_box(&format!(
        r#"<Shape key="box" {FRAME} geometry="rect" hyperlink={{{{ show: 0 }}}}><P>쇼 단추</P></Shape>"#
    ));
    let bytes = export_pptx(&sources, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let package = rewrite(&bytes, |name, xml| {
        (name.starts_with("ppt/slides/slide") && xml.contains("customshow?id=0"))
            .then(|| xml.replace("customshow?id=0", "customshow?id=7"))
    });
    let options = ImportOptions {
        form: ImportForm::Identity,
        ..ImportOptions::default()
    };
    let imported = import_pptx_with_options(&package, &options).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        imported
            .warnings
            .iter()
            .any(|w| w.contains("links to a custom show") && w.ends_with("names the show 7")),
        "{:#?}",
        imported.warnings
    );
    builds(&imported);
    let slide = imported
        .files
        .values()
        .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
        .find(|text| text.contains("쇼 단추"))
        .expect("the slide with the button");
    assert!(!slide.contains("show:"), "{slide}");
    assert!(slide.contains(r#"jump: "none""#), "{slide}");
}

/// An action button as PowerPoint 16.114 saves it (measured on the buttons it draws: a move or
/// no action, each `highlightClick="1"`) arrives as schema props, folds into the `hyperlink`
/// convenience (its keys in the order the import writes them), and exports the same link bytes
/// again; the convenience written by hand exports them too.
#[test]
fn an_action_buttons_link_as_powerpoint_saves_it_folds_and_exports_the_same_bytes() {
    for (geometry, action, folded) in [
        (
            "actionButtonBackPrevious",
            "ppaction://hlinkshowjump?jump=previousslide",
            r#"hyperlink={{ highlight: true, jump: "previous" }}"#,
        ),
        (
            "actionButtonBlank",
            "ppaction://noaction",
            r#"hyperlink={{ highlight: true, jump: "none" }}"#,
        ),
    ] {
        let saved = format!(r#"<a:hlinkClick r:id="" action="{action}" highlightClick="1"/>"#);
        let schema = format!(
            r#"<Shape key="box" {FRAME} geometry="{geometry}" nvSpPr={{{{ cNvPr: {{ hlinkClick: {{ rId: "", action: "{action}", highlightClick: true }} }} }}}}><P>실행 단추</P></Shape>"#
        );
        let bytes = export_pptx(&with_box(&schema), ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
        assert!(
            slide_xml(&bytes, "실행 단추").contains(&saved),
            "{geometry}: the schema props write PowerPoint's bytes"
        );
        // Imported, the link folds into the convenience, and the folded deck writes the same.
        let options = ImportOptions {
            form: ImportForm::Identity,
            ..ImportOptions::default()
        };
        let imported = import_pptx_with_options(&bytes, &options).unwrap_or_else(|e| panic!("{e}"));
        builds(&imported);
        let slide = imported
            .files
            .values()
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
            .find(|text| text.contains("실행 단추"))
            .unwrap_or_else(|| panic!("{geometry}: no imported slide holds the button"));
        assert!(slide.contains(folded), "{geometry}: {slide}");
        let again = export_pptx(&imported.files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
        assert!(
            slide_xml(&again, "실행 단추").contains(&saved),
            "{geometry}: the folded deck writes the bytes it read"
        );
        // Written by hand, the convenience writes them as well.
        let written = with_box(&format!(
            r#"<Shape key="box" {FRAME} geometry="{geometry}" {folded}><P>실행 단추</P></Shape>"#
        ));
        let bytes = export_pptx(&written, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
        assert!(
            slide_xml(&bytes, "실행 단추").contains(&saved),
            "{geometry}"
        );
    }
}
