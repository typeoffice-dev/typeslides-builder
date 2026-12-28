//! A picture's corrections (`corrections`) are written as PowerPoint 16.114 writes them once
//! they are set in its format pane: the blip the corrected picture, an RGBA PNG computed from
//! `src`, and the blip's `a14:imgProps` the original as its layer under the hdphoto
//! relationship with the corrections in PowerPoint's order. A deck PowerPoint saved with
//! corrected pictures imports into the same setting, which writes its pictures again as it
//! saved them (TypeCORE's `testing/powerpoint-probes/picture-corrections`).

use std::collections::BTreeMap;
use std::fs;

use typecore_image::corrections::{Corrections, correct_file};
use typeslides_doc::{ImportForm, ImportOptions, import_pptx_with_options};

use super::preserved_and_geometry::with_box;
use super::*;

const FRAME: &str = r#"frame={{ x: "3in", y: "2.5in", width: "4in", height: "2.5in" }}"#;

const IMAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
const HD_PHOTO: &str = "http://schemas.microsoft.com/office/2007/relationships/hdphoto";

/// Every part of the package `bytes`, by name.
fn parts(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut f = zip.by_index(i).unwrap();
            let name = String::from_utf8_lossy(f.name_raw()).into_owned();
            let mut out = Vec::new();
            f.read_to_end(&mut out).unwrap();
            (name, out)
        })
        .collect()
}

/// The value of `attr` in the first element `<tag ...>` of `xml` at or after `from`.
fn attribute<'x>(xml: &'x str, tag: &str, attr: &str, from: usize) -> Option<(&'x str, usize)> {
    let at = from + xml[from..].find(&format!("<{tag} "))?;
    let end = at + xml[at..].find('>')?;
    let element = &xml[at..end];
    let key = format!(r#"{attr}=""#);
    let start = element.find(&key)? + key.len();
    let len = element[start..].find('"')?;
    Some((&element[start..start + len], end))
}

/// A picture as the package writes it: its slide, the effects of its layer as written, the
/// relationship type and bytes of its blip and of its layer.
#[derive(Debug)]
struct Corrected {
    slide: String,
    effects: String,
    blip: (String, Vec<u8>),
    layer: (String, Vec<u8>),
}

/// Every picture of the package `bytes` whose blip holds a layer, slide by slide.
fn corrected(bytes: &[u8]) -> Vec<Corrected> {
    let parts = parts(bytes);
    let mut slides: Vec<(u32, &String)> = parts
        .keys()
        .filter_map(|name| {
            let n = name
                .strip_prefix("ppt/slides/slide")?
                .strip_suffix(".xml")?
                .parse()
                .ok()?;
            Some((n, name))
        })
        .collect();
    slides.sort();
    let mut out = Vec::new();
    for (_, name) in slides {
        let xml = String::from_utf8(parts[name].clone()).unwrap();
        let rels_name = name.replace("ppt/slides/", "ppt/slides/_rels/") + ".rels";
        let rels = String::from_utf8(parts[&rels_name].clone()).unwrap();
        let target = |id: &str| -> (String, Vec<u8>) {
            let at = rels.find(&format!(r#"Id="{id}""#)).unwrap();
            let start = rels[..at].rfind("<Relationship ").unwrap();
            let end = at + rels[at..].find("/>").unwrap();
            let rel = &rels[start..end];
            let field = |key: &str| {
                let key = format!(r#"{key}=""#);
                let s = rel.find(&key).unwrap() + key.len();
                rel[s..s + rel[s..].find('"').unwrap()].to_owned()
            };
            let file = format!("ppt/{}", field("Target").trim_start_matches("../"));
            (field("Type"), parts[&file].clone())
        };
        let mut from = 0;
        while let Some((blip, after)) = attribute(&xml, "a:blip", "r:embed", from) {
            from = after;
            let next_pic = xml[after..]
                .find("</p:pic>")
                .map_or(xml.len(), |e| after + e);
            let Some((layer, layer_end)) = attribute(&xml, "a14:imgLayer", "r:embed", after)
                .filter(|(_, end)| *end < next_pic)
            else {
                continue;
            };
            let effects_end = layer_end + xml[layer_end..].find("</a14:imgLayer>").unwrap();
            out.push(Corrected {
                slide: name.clone(),
                effects: xml[layer_end + 1..effects_end].to_owned(),
                blip: target(blip),
                layer: target(layer),
            });
        }
    }
    out
}

/// A picture stating its corrections and no corrected picture is written as PowerPoint
/// 16.114 writes one: the blip the RGBA PNG computed from `src`, the layer `src` itself under
/// the hdphoto relationship, the effects in PowerPoint's order (sharpness, temperature, saturation, then
/// brightness before contrast in one element). The package imports into the same `src` and
/// `corrections`, naming the corrected picture as written, and writes the same picture again.
#[test]
fn a_corrected_picture_is_written_as_powerpoint_writes_one_and_imports_back() {
    let picture = format!(
        r#"<Picture key="box" {FRAME} src="img/logo.png" corrections={{{{ sharpness: "-50%", brightness: "20%", contrast: "-40%", saturation: "150%", temperature: 5300 }}}} />"#
    );
    let sources = with_box(&picture);
    let bytes = export_pptx(&sources, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        bytes,
        export_pptx(&sources, ENTRY, None).unwrap(),
        "the same sources give the same bytes"
    );
    let written = corrected(&bytes);
    let [ours] = written.as_slice() else {
        panic!("{} corrected pictures written", written.len());
    };
    let original = &sources["img/logo.png"];
    let c = Corrections {
        sharpness: -50_000,
        brightness: 20_000,
        contrast: -40_000,
        saturation: 150_000,
        temperature: 5300,
    };
    assert_eq!(ours.blip.0, IMAGE);
    assert_eq!(ours.blip.1, correct_file(original, &c).unwrap());
    assert_eq!(ours.layer.0, HD_PHOTO);
    assert_eq!(&ours.layer.1, original);
    assert_eq!(
        ours.effects,
        concat!(
            r#"<a14:imgEffect><a14:sharpenSoften amount="-50000"/></a14:imgEffect>"#,
            r#"<a14:imgEffect><a14:colorTemperature colorTemp="5300"/></a14:imgEffect>"#,
            r#"<a14:imgEffect><a14:saturation sat="150000"/></a14:imgEffect>"#,
            r#"<a14:imgEffect><a14:brightnessContrast bright="20000" contrast="-40000"/></a14:imgEffect>"#,
        )
    );

    let imported = import_pptx_with_options(
        &bytes,
        &ImportOptions {
            form: ImportForm::Identity,
            ..ImportOptions::default()
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        imported.report.reverted.is_empty(),
        "{:#?}",
        imported.report.reverted
    );
    let source = imported
        .files
        .iter()
        .filter(|(path, _)| path.ends_with(".tsx"))
        .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
        .find(|s| s.contains("corrections="))
        .expect("a source states the corrections");
    for stated in [
        r#"sharpness: "-50%""#,
        r#"brightness: "20%""#,
        r#"contrast: "-40%""#,
        r#"saturation: "150%""#,
        "temperature: 5300",
        "picture: ",
    ] {
        assert!(source.contains(stated), "{stated}: {source}");
    }
    assert!(!source.contains("imgProps"), "{source}");
    let rebuilt = export_pptx(&imported.files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let again = corrected(&rebuilt);
    let [theirs] = again.as_slice() else {
        panic!("{} corrected pictures written again", again.len());
    };
    assert_eq!(theirs.effects, ours.effects);
    assert_eq!(theirs.blip, ours.blip);
    assert_eq!(theirs.layer, ours.layer);
}

/// A picture that states more than its file (a transparency, the extension PowerPoint writes with
/// nearly every picture) imports with the file as `src`, corrected or not, the rest beside it, and
/// writes the same blip again.
#[test]
fn a_picture_with_a_transparency_and_an_extension_imports_with_its_file_as_src() {
    let rest = r#"blipFill={{ blip: { alphaModFix: { amt: "60%" }, extLst: { ext: [{ uri: "{28A0092B-C50C-407E-A947-70E740481C1C}", useLocalDpi: { val: false } }] } } }}"#;
    for corrections in ["", r#"corrections={{ brightness: "20%" }}"#] {
        let picture =
            format!(r#"<Picture key="box" {FRAME} src="img/logo.png" {corrections} {rest} />"#);
        let bytes = export_pptx(&with_box(&picture), ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
        let blip = |bytes: &[u8]| -> String {
            let parts = parts(bytes);
            let slides = parts
                .iter()
                .filter(|(name, _)| name.starts_with("ppt/slides/slide"));
            let xml = slides
                .map(|(_, xml)| String::from_utf8_lossy(xml))
                .find(|xml| xml.contains("<a:alphaModFix"))
                .expect("a slide holds the picture");
            let at = xml.find("<a:blip ").unwrap();
            xml[at..at + xml[at..].find("</a:blip>").unwrap()].to_string()
        };
        let written = blip(&bytes);
        let dpi = written.find("<a14:useLocalDpi").expect("the extension");
        assert_eq!(
            written.contains("<a14:imgProps"),
            !corrections.is_empty(),
            "{written}"
        );
        assert!(
            written.find("<a14:imgProps").is_none_or(|at| at < dpi),
            "{written}"
        );

        let imported = import_pptx_with_options(
            &bytes,
            &ImportOptions {
                form: ImportForm::Identity,
                ..ImportOptions::default()
            },
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let reverted = &imported.report.reverted;
        assert!(reverted.is_empty(), "{reverted:#?}");
        // The deck's video and sound name their own files elsewhere.
        let source = imported
            .files
            .iter()
            .filter(|(path, _)| path.ends_with(".tsx"))
            .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
            .find(|s| s.contains("alphaModFix"))
            .expect("a source states the transparency");
        assert!(source.contains(" src=\"media/"), "{source}");
        assert!(!source.contains("rEmbed"), "{source}");
        let rebuilt = export_pptx(&imported.files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(blip(&rebuilt), written);
    }
}

/// Corrections that change nothing write the picture alone, and a picture whose corrections
/// are out of range, or that has no `src`, does not build, the build saying why.
#[test]
fn neutral_corrections_write_no_layer_and_wrong_ones_do_not_build() {
    let neutral = format!(
        r#"<Picture key="box" {FRAME} src="img/logo.png" corrections={{{{ brightness: "0%", saturation: "100%", temperature: 6500 }}}} />"#
    );
    let bytes = export_pptx(&with_box(&neutral), ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(corrected(&bytes).is_empty());
    assert!(
        !parts(&bytes)
            .values()
            .any(|p| String::from_utf8_lossy(p).contains("imgProps"))
    );
    for (picture, why) in [
        (
            format!(
                r#"<Picture key="box" {FRAME} src="img/logo.png" corrections={{{{ brightness: "120%" }}}} />"#
            ),
            "brightness 120%",
        ),
        (
            format!(
                r#"<Picture key="box" {FRAME} src="img/logo.png" corrections={{{{ temperature: 12000 }}}} />"#
            ),
            "temperature 12000",
        ),
        (
            format!(r#"<Picture key="box" {FRAME} corrections={{{{ brightness: "20%" }}}} />"#),
            "give src",
        ),
        (
            format!(
                r#"<Picture key="box" {FRAME} src="img/logo.png" corrections={{{{ brightness: "20%", picture: "img/logo.png" }}}} />"#
            ),
            "picture is src itself",
        ),
    ] {
        let error = export_pptx(&with_box(&picture), ENTRY, None).expect_err(why);
        assert!(error.to_string().contains(why), "{why}: {error}");
    }
}

/// A picture whose original is no picture the build can correct does not build, and the
/// build names it.
#[test]
fn a_picture_that_cannot_be_corrected_is_named() {
    let mut sources = with_box(&format!(
        r#"<Picture key="box" {FRAME} src="img/broken.png" corrections={{{{ brightness: "20%" }}}} />"#
    ));
    sources.insert("img/broken.png".into(), b"not a picture".to_vec());
    let error = export_pptx(&sources, ENTRY, None).expect_err("no picture");
    assert!(
        error
            .to_string()
            .contains("the corrected picture of img/broken.png cannot be made"),
        "{error}"
    );
}

/// The deck PowerPoint 16.114 saved with corrections set on screen in pairs (the VRT case
/// `picture-corrections`) imports every picture into `src` and `corrections`, the two holding a
/// sharpness too; the imported source writes every picture as PowerPoint saved it, its blip
/// PowerPoint's own picture.
#[test]
fn a_deck_powerpoint_saved_corrected_imports_into_corrections_that_write_it_again() {
    let bytes = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/vrt/cases/picture-corrections/deck.pptx"),
    )
    .unwrap();
    let imported = import_pptx_with_options(
        &bytes,
        &ImportOptions {
            form: ImportForm::Identity,
            ..ImportOptions::default()
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        imported.report.reverted.is_empty(),
        "{:#?}",
        imported.report.reverted
    );
    let sources: Vec<String> = imported
        .files
        .iter()
        .filter(|(path, _)| path.ends_with(".tsx") || path.ends_with(".ts"))
        .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
        .collect();
    let stating = |what: &str| {
        sources
            .iter()
            .map(|s| s.matches(what).count())
            .sum::<usize>()
    };
    // Two pictures share one setting (`styles.ts`): every picture folds, a sharpness too.
    assert!(stating("corrections") >= 6, "{sources:#?}");
    assert_eq!(stating("imgProps"), 0, "{sources:#?}");
    assert_eq!(stating("sharpness: "), 2, "{sources:#?}");
    let rebuilt = export_pptx(&imported.files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let read = corrected(&bytes);
    let written = corrected(&rebuilt);
    assert_eq!(read.len(), 7);
    assert_eq!(written.len(), read.len());
    for (theirs, ours) in read.iter().zip(&written) {
        assert_eq!(ours.effects, theirs.effects, "{}", theirs.slide);
        assert_eq!(ours.blip, theirs.blip, "{}", theirs.slide);
        assert_eq!(ours.layer, theirs.layer, "{}", theirs.slide);
    }
}

/// A picture PowerPoint saved keeps its own corrected picture; an edit that drops it has the
/// build compute the picture from the HD Photo layer PowerPoint kept, decoded, as PowerPoint
/// computes it again from that layer.
#[test]
fn a_picture_powerpoint_saved_is_computed_from_its_hd_photo_layer_once_edited() {
    let bytes = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/vrt/cases/picture-corrections/deck.pptx"),
    )
    .unwrap();
    let mut imported = import_pptx_with_options(
        &bytes,
        &ImportOptions {
            form: ImportForm::Identity,
            ..ImportOptions::default()
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let kept = r#"picture: "media/image2.png", "#;
    let (path, source) = imported
        .files
        .iter()
        .find_map(|(path, b)| {
            let text = String::from_utf8_lossy(b).into_owned();
            text.contains(kept).then(|| (path.clone(), text))
        })
        .expect("a source keeps PowerPoint's picture");
    assert!(source.contains(r#"src="media/hdphoto2.wdp""#), "{source}");
    imported
        .files
        .insert(path, source.replacen(kept, "", 1).into_bytes());
    let layer = imported.files["media/hdphoto2.wdp"].clone();
    let rebuilt = export_pptx(&imported.files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let written = corrected(&rebuilt);
    let c = Corrections {
        brightness: 40_000,
        saturation: 200_000,
        ..Corrections::NEUTRAL
    };
    let ours = correct_file(&layer, &c).unwrap();
    assert!(
        written
            .iter()
            .any(|p| p.blip.1 == ours && p.layer.1 == layer),
        "no picture computed from the layer"
    );
}

/// A picture with pixels neither opaque nor fully transparent is corrected as any picture is:
/// the deck writes the corrected picture this crate computes, and the original as its layer.
#[test]
fn a_partly_transparent_picture_is_corrected() {
    let mut sources = with_box(&format!(
        r#"<Picture key="box" {FRAME} src="img/alpha.png" corrections={{{{ brightness: "20%" }}}} />"#
    ));
    let alpha =
        crate::tsx_deck::typecore::read("powerpoint-probes/picture-corrections/saved/alpha.png");
    sources.insert("img/alpha.png".into(), alpha.clone());
    let bytes = export_pptx(&sources, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let c = Corrections {
        brightness: 20_000,
        ..Corrections::NEUTRAL
    };
    let ours = correct_file(&alpha, &c).unwrap();
    assert!(
        corrected(&bytes)
            .iter()
            .any(|p| p.blip.1 == ours && p.layer.1 == alpha),
        "no partly transparent picture corrected from its original"
    );
}
