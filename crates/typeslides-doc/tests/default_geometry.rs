//! A shape or picture an authored module states without geometry is written with a rectangle:
//! PowerPoint 16.114 draws nothing for one without (`testing/powerpoint-probes/path-validity`,
//! the decks `geometry-pic-none`, `geometry-pic-empty-sppr` and `geometry-sp-none`). A placeholder
//! of a slide or a slide layout draws the geometry it inherits and keeps none of its own, and a
//! placeholder of a slide master is written with a rectangle, as PowerPoint 16.114 writes the
//! masters it makes. A picture that plays a media file has none as PowerPoint writes it, and a
//! module marked imported writes the package's elements as they are. A connector without one is a
//! line, since PowerPoint asks to repair a deck holding one (`geometry-cxn-none`), and a package
//! whose shapes state no geometry is written back as it is.

use std::io::{Cursor, Read, Write};
use std::path::Path;

use typecore_doc::Files;
use typeslides_doc::{ENTRY, export_pptx, import_pptx, read_folder};

const RECT: &str = r#"<a:prstGeom prst="rect">"#;
const MOTION: &str = "slides/motion.tsx";
/// The logo picture of `slides/motion.tsx`, which states no geometry; the other logo pictures of the
/// deck state one.
const LOGO: &str = r#"descr="SlideGlance 로고""#;
const LOGO_AT: &str = r#"<a:off x="360000" y="3240000"/>"#;
const CLIP: &str = r#"descr="분기 소개 영상""#;
const MASTER: &str = "masters/corporate.tsx";
/// The title placeholder of the master in `masters/corporate.tsx`, the first the module states.
const MASTER_TITLE: &str = r#"<Shape key="title" placeholder={{ type: "title" }}"#;
const MASTER_NUMBER: &str = r#"placeholder={{ type: "sldNum", idx: 12 }}"#;
const MASTER_PARTS: &str = "ppt/slideMasters/slideMaster";
const LAYOUT_PARTS: &str = "ppt/slideLayouts/slideLayout";

fn deck() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .unwrap()
}

/// The slide parts the deck in `files` exports, as text.
fn slides(files: &Files) -> Vec<String> {
    parts(
        &export_pptx(files, ENTRY, None).unwrap(),
        "ppt/slides/slide",
    )
}

/// The parts of the package `bytes` whose names start with `prefix`, as text.
fn parts(bytes: &[u8], prefix: &str) -> Vec<String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        if name.starts_with(prefix) && name.ends_with(".xml") {
            let mut xml = String::new();
            f.read_to_string(&mut xml).unwrap();
            out.push(xml);
        }
    }
    out
}

/// The placeholder shapes of `parts`.
fn placeholders(parts: &[String]) -> Vec<&str> {
    parts
        .iter()
        .flat_map(|p| elements(p))
        .filter(|e| e.contains("<p:ph") && e.contains("<p:sp>"))
        .collect()
}

/// The deck with `change` applied to the source of its master.
fn with_master(change: impl Fn(&str) -> String) -> Files {
    with_module(MASTER, change)
}

/// The `p:sp` and `p:pic` elements of `xml` (none of them nests another).
fn elements(xml: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for tag in ["p:sp", "p:pic"] {
        let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
        let mut rest = xml;
        while let Some(at) = rest.find(&open) {
            let end = rest[at..].find(&close).unwrap() + close.len();
            out.push(&rest[at..at + end]);
            rest = &rest[at + end..];
        }
    }
    out
}

fn holding<'a>(slides: &'a [String], needle: &str) -> &'a str {
    slides
        .iter()
        .flat_map(|s| elements(s))
        .find(|e| e.contains(needle) && (needle != LOGO || e.contains(LOGO_AT)))
        .unwrap_or_else(|| panic!("no element holds {needle}"))
}

#[test]
fn an_authored_picture_without_geometry_is_a_rectangle() {
    let slides = slides(&deck());
    let logo = holding(&slides, LOGO);
    assert!(logo.contains("<p:pic>") && logo.contains(RECT), "{logo}");
}

#[test]
fn every_authored_shape_and_picture_that_is_no_placeholder_or_media_has_a_geometry() {
    let slides = slides(&deck());
    let mut checked = 0;
    for element in slides.iter().flat_map(|s| elements(s)) {
        if element.contains("<p:ph")
            || element.contains("videoFile")
            || element.contains("audioFile")
        {
            continue;
        }
        checked += 1;
        assert!(
            element.contains("<a:prstGeom") || element.contains("<a:custGeom"),
            "{element}"
        );
    }
    assert!(checked > 5, "{checked}");
}

#[test]
fn a_placeholder_keeps_no_geometry_of_its_own() {
    let slides = slides(&deck());
    let placeholders: Vec<&str> = slides
        .iter()
        .flat_map(|s| elements(s))
        .filter(|e| e.contains("<p:ph") && e.contains("<p:sp>"))
        .collect();
    assert!(!placeholders.is_empty());
    assert!(placeholders.iter().any(|e| !e.contains("<a:prstGeom")));
}

#[test]
fn a_picture_that_plays_a_media_file_keeps_none() {
    let slides = slides(&deck());
    let clip = holding(&slides, CLIP);
    assert!(
        clip.contains("videoFile") && !clip.contains("prstGeom"),
        "{clip}"
    );
}

#[test]
fn a_module_marked_imported_writes_the_picture_as_stated() {
    let mut files = deck();
    let source = String::from_utf8(files[MOTION].clone()).unwrap();
    assert!(source.contains(LOGO));
    files.insert(
        MOTION.to_string(),
        format!("// typecore: imported\n{source}").into_bytes(),
    );
    let slides = slides(&files);
    let logo = holding(&slides, LOGO);
    assert!(
        logo.contains("<p:pic>") && !logo.contains("prstGeom"),
        "{logo}"
    );
}

const GROUP: &str = r#"<Group key="pair""#;
const CONNECTOR: &str = r#"<Connector key="rule" frame={{ x: "1cm", y: "15cm", width: "6cm", height: "0cm" }} line={{ color: { scheme: "accent1" }, width: "2pt" }} />
      "#;

/// The motion slide's source with `change` applied.
fn with_motion(change: impl Fn(&str) -> String) -> Files {
    with_module(MOTION, change)
}

/// The deck with `change` applied to the source of its module `name`.
fn with_module(name: &str, change: impl Fn(&str) -> String) -> Files {
    let mut files = deck();
    let source = String::from_utf8(files[name].clone()).unwrap();
    let changed = change(&source);
    assert_ne!(source, changed);
    files.insert(name.to_string(), changed.into_bytes());
    files
}

#[test]
fn an_authored_masters_placeholders_are_rectangles_and_its_layouts_keep_none() {
    let bytes = export_pptx(&deck(), ENTRY, None).unwrap();
    let masters = parts(&bytes, MASTER_PARTS);
    let of_master = placeholders(&masters);
    assert_eq!(of_master.len(), 5);
    for placeholder in &of_master {
        assert_eq!(placeholder.matches(RECT).count(), 1, "{placeholder}");
    }
    let layouts = parts(&bytes, LAYOUT_PARTS);
    let of_layouts = placeholders(&layouts);
    assert_eq!(of_layouts.len(), 5);
    for placeholder in &of_layouts {
        assert!(!placeholder.contains("prstGeom"), "{placeholder}");
    }
}

#[test]
fn a_master_marked_imported_writes_its_placeholders_as_stated() {
    let files = with_master(|s| format!("// typecore: imported\n{s}"));
    let masters = parts(&export_pptx(&files, ENTRY, None).unwrap(), MASTER_PARTS);
    let of_master = placeholders(&masters);
    assert_eq!(of_master.len(), 5);
    for placeholder in &of_master {
        assert!(!placeholder.contains("prstGeom"), "{placeholder}");
    }
}

#[test]
fn a_masters_placeholder_stating_a_geometry_keeps_it() {
    let files = with_master(|s| {
        s.replacen(
            MASTER_TITLE,
            &format!(r#"{MASTER_TITLE} geometry="ellipse""#),
            1,
        )
    });
    let masters = parts(&export_pptx(&files, ENTRY, None).unwrap(), MASTER_PARTS);
    let of_master = placeholders(&masters);
    let title = of_master
        .iter()
        .find(|e| e.contains(r#"type="title""#))
        .unwrap();
    assert!(
        title.contains(r#"<a:prstGeom prst="ellipse">"#) && !title.contains(RECT),
        "{title}"
    );
    assert_eq!(of_master.iter().filter(|e| e.contains(RECT)).count(), 4);
}

#[test]
fn a_masters_placeholder_stated_among_its_non_visual_properties_is_a_rectangle() {
    let files = with_master(|s| {
        s.replacen(
            MASTER_NUMBER,
            r#"nvSpPr={{ nvPr: { ph: { type: "sldNum", idx: 12 } } }}"#,
            1,
        )
    });
    let masters = parts(&export_pptx(&files, ENTRY, None).unwrap(), MASTER_PARTS);
    let of_master = placeholders(&masters);
    assert_eq!(of_master.len(), 5);
    assert!(of_master.iter().all(|e| e.contains(RECT)));
}

#[test]
fn a_masters_placeholder_a_library_component_writes_is_a_rectangle() {
    let files = with_master(|s| {
        s.replacen("Shape, Theme", "Shape, Theme, Title", 1)
            .replacen(MASTER_TITLE, r#"<Title key="title""#, 1)
    });
    let masters = parts(&export_pptx(&files, ENTRY, None).unwrap(), MASTER_PARTS);
    let of_master = placeholders(&masters);
    assert_eq!(of_master.len(), 5);
    assert!(of_master.iter().all(|e| e.contains(RECT)));
}

#[test]
fn an_exported_masters_placeholders_read_back_and_write_the_same() {
    let first = export_pptx(&deck(), ENTRY, None).unwrap();
    let imported = import_pptx(&first).unwrap();
    let second = export_pptx(&imported.files, ENTRY, None).unwrap();
    let (before, after) = (parts(&first, MASTER_PARTS), parts(&second, MASTER_PARTS));
    assert_eq!(placeholders(&before), placeholders(&after));
    let (before, after) = (parts(&first, LAYOUT_PARTS), parts(&second, LAYOUT_PARTS));
    assert_eq!(placeholders(&before), placeholders(&after));
}

#[test]
fn an_authored_connector_without_geometry_is_a_line() {
    let files = with_motion(|s| s.replacen(GROUP, &format!("{CONNECTOR}{GROUP}"), 1));
    let slides = slides(&files);
    let connector = slides
        .iter()
        .flat_map(|s| {
            let mut found = Vec::new();
            let mut rest = s.as_str();
            while let Some(at) = rest.find("<p:cxnSp>") {
                let end = rest[at..].find("</p:cxnSp>").unwrap();
                found.push(&rest[at..at + end]);
                rest = &rest[at + end..];
            }
            found
        })
        .next()
        .expect("a connector");
    assert!(
        connector.contains(r#"<a:prstGeom prst="line">"#),
        "{connector}"
    );
}

#[test]
fn a_module_marked_imported_writes_a_connector_as_stated() {
    let mut files = with_motion(|s| s.replacen(GROUP, &format!("{CONNECTOR}{GROUP}"), 1));
    let source = String::from_utf8(files[MOTION].clone()).unwrap();
    files.insert(
        MOTION.to_string(),
        format!("// typecore: imported\n{source}").into_bytes(),
    );
    let xml = slides(&files).concat();
    let at = xml.find("<p:cxnSp>").expect("a connector");
    let end = at + xml[at..].find("</p:cxnSp>").unwrap();
    assert!(!xml[at..end].contains("prstGeom"), "{}", &xml[at..end]);
}

/// `element` without its `a:prstGeom` elements.
fn remove_geometry(mut element: String) -> String {
    while let Some(from) = element.find("<a:prstGeom") {
        let open_end = from + element[from..].find('>').unwrap();
        let to = if element[..open_end].ends_with('/') {
            open_end + 1
        } else {
            open_end + element[open_end..].find("</a:prstGeom>").unwrap() + "</a:prstGeom>".len()
        };
        element.replace_range(from..to, "");
    }
    element
}

/// `xml` without the geometry of every shape, picture and connector that is no placeholder.
fn without_geometry(xml: &str) -> String {
    let mut out = String::new();
    let mut rest = xml;
    loop {
        let next = ["<p:sp>", "<p:pic>", "<p:cxnSp>"]
            .iter()
            .filter_map(|t| rest.find(t).map(|at| (at, *t)))
            .min();
        let Some((at, open)) = next else {
            out.push_str(rest);
            return out;
        };
        let close = open.replacen('<', "</", 1);
        let end = at + rest[at..].find(&close).unwrap() + close.len();
        out.push_str(&rest[..at]);
        let element = rest[at..end].to_string();
        out.push_str(&if element.contains("<p:ph") {
            element
        } else {
            remove_geometry(element)
        });
        rest = &rest[end..];
    }
}

#[test]
fn a_package_whose_shapes_state_no_geometry_is_written_back_as_it_is() {
    let original = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/corpus/decks/python-pptx/test_slides.pptx"),
    )
    .unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(original)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if name == "ppt/slides/slide1.xml" {
            data = without_geometry(&String::from_utf8(data).unwrap()).into_bytes();
        }
        out.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&data).unwrap();
    }
    let crafted = out.finish().unwrap().into_inner();
    let read = |bytes: &[u8]| typeslides_pptx::read(bytes).unwrap();
    let deck = typeslides_pptx::disassemble(&read(&crafted)).unwrap().deck;
    let first = typeslides_pptx::write(&typeslides_pptx::assemble(&deck).unwrap()).unwrap();
    let imported = import_pptx(&first).unwrap();
    let exported = export_pptx(&imported.files, ENTRY, None).unwrap();
    let slide = |bytes: &[u8]| -> String {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut xml = String::new();
        zip.by_name("ppt/slides/slide1.xml")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        xml
    };
    // The TSX export numbers the relationships of the slide again.
    let same_relationships = |xml: String| {
        let mut out = String::new();
        let mut rest = xml.as_str();
        while let Some(at) = rest.find(r#"r:embed=""#) {
            let value = at + r#"r:embed=""#.len();
            out.push_str(&rest[..value]);
            rest = &rest[value + rest[value..].find('"').unwrap()..];
        }
        out.push_str(rest);
        out
    };
    let before = same_relationships(slide(&first));
    let after = same_relationships(slide(&exported));
    assert_eq!(
        before.matches("<a:prstGeom").count(),
        after.matches("<a:prstGeom").count(),
        "geometry was added"
    );
    // The crafted slide holds a shape, a picture and a connector that state none.
    assert!(
        before.contains("<p:sp>") && before.contains("<p:pic>") && before.contains("<p:cxnSp>")
    );
    assert_eq!(
        without_geometry(&before),
        before,
        "the slide states geometry"
    );
    if before != after {
        let at = before
            .bytes()
            .zip(after.bytes())
            .position(|(a, b)| a != b)
            .unwrap_or(0);
        panic!(
            "before: {}\nafter:  {}",
            &before[at.saturating_sub(150)..(at + 250).min(before.len())],
            &after[at.saturating_sub(150)..(at + 250).min(after.len())]
        );
    }
}
