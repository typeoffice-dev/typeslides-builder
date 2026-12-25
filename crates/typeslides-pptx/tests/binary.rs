//! Binary presentations ([MS-PPT]) are read into the package PowerPoint saves them as: each deck
//! below gives the slides, the texts, the shapes and the pictures of PowerPoint 16.114's own
//! conversion (`testing/package-files/binary/powerpoint`), the paragraphs numbered and the
//! placeholders styled as that conversion numbers and styles them; what a deck holds that is not
//! read is named in the package's findings; an encrypted deck opens with its password; a deck
//! from before PowerPoint 97 and one whose current user names no edit are refused, as PowerPoint
//! refuses them.

use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use typecore_package::deferred::PackageOrigin;
use typecore_package::{CryptoError, Finding, ReadLimits, Unlocking};
use typeslides_pptx::{PptxError, disassemble, read, read_deferred, read_unlocked, unlock};

use crate::compound_file;

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/package-files/binary")
}

fn deck(name: &str) -> Vec<u8> {
    fs::read(dir().join(name)).expect("the deck")
}

/// `xml` without its date fields.
fn without_date_fields(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(at) = rest.find("<a:fld ") {
        out.push_str(&rest[..at]);
        let end = rest[at..]
            .find("</a:fld>")
            .map_or(rest.len(), |e| at + e + 8);
        if !rest[at..end].contains("type=\"datetime") {
            out.push_str(&rest[at..end]);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// One slide as compared: the text of its runs and fields but the date fields (which print the
/// day the file was written), its shape count, the pictures it relates and its background fill.
#[derive(Debug, PartialEq, Eq)]
struct SlideSummary {
    text: String,
    shapes: usize,
    pictures: usize,
    background: String,
}

/// The slides of the package `zip`, in slide order.
fn summary(zip: &[u8]) -> Vec<SlideSummary> {
    let mut z = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
    let names: Vec<String> = (0..z.len())
        .map(|i| z.by_index(i).unwrap().name().unwrap().to_string())
        .collect();
    let mut slides: Vec<&String> = names
        .iter()
        .filter(|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml"))
        .collect();
    slides.sort_by_key(|n| {
        n.trim_start_matches("ppt/slides/slide")
            .trim_end_matches(".xml")
            .parse::<u32>()
            .unwrap_or(0)
    });
    let mut text_of = |name: &str| {
        let mut s = String::new();
        if let Ok(mut f) = z.by_name(name) {
            f.read_to_string(&mut s).unwrap();
        }
        s
    };
    slides
        .into_iter()
        .map(|n| {
            let xml = without_date_fields(&text_of(n));
            let rels = text_of(
                &n.replace("slides/slide", "slides/_rels/slide")
                    .replace(".xml", ".xml.rels"),
            );
            let text: String = xml
                .split("<a:t>")
                .skip(1)
                .map(|t| t.split("</a:t>").next().unwrap())
                .collect();
            // The background's fill and, for a picture, how it is laid; for a shade, its path.
            let background = xml
                .split_once("<p:bgPr>")
                .map(|(_, bg)| {
                    let fill: String = bg[1..]
                        .chars()
                        .take_while(|c| c.is_alphanumeric() || *c == ':')
                        .collect();
                    let how = [
                        "<a:stretch>",
                        "<a:tile ",
                        "path=\"rect\"",
                        "path=\"shape\"",
                        "<a:lin ",
                    ]
                    .into_iter()
                    .find(|k| bg.split("</p:bgPr>").next().unwrap_or("").contains(k))
                    .unwrap_or("");
                    format!("{fill} {how}")
                })
                .unwrap_or_default();
            SlideSummary {
                text,
                shapes: xml.matches("<p:cNvPr ").count(),
                pictures: rels.matches("relationships/image\"").count(),
                background,
            }
        })
        .collect()
}

#[test]
fn each_deck_converts_to_the_slides_texts_shapes_and_pictures_powerpoint_converts_it_to() {
    for name in [
        "bullets",
        "headers_footers",
        "backgrounds",
        "54880_chinese",
        "text_shapes",
        "ppt_with_png",
        "slide_master",
        "numbers",
        "with_textbox",
        "Single_Coloured_Page_With_Fonts_and_Alignments",
    ] {
        let ours = unlock(&deck(&format!("{name}.ppt")), &Unlocking::default())
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .zip
            .into_owned();
        let theirs = fs::read(dir().join(format!("powerpoint/{name}.pptx"))).unwrap();
        assert_eq!(summary(&ours), summary(&theirs), "{name}");
        disassemble(&read(&deck(&format!("{name}.ppt"))).unwrap())
            .unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

/// Part `name` of the package `zip`, empty when it has none.
pub(crate) fn part(zip: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
    let mut s = String::new();
    if let Ok(mut f) = z.by_name(name) {
        f.read_to_string(&mut s).unwrap();
    }
    s
}

/// Our conversion of `name`.ppt and PowerPoint's.
pub(crate) fn conversions(name: &str) -> (Vec<u8>, Vec<u8>) {
    let ours = unlock(&deck(&format!("{name}.ppt")), &Unlocking::default())
        .unwrap_or_else(|e| panic!("{name}: {e}"))
        .zip
        .into_owned();
    let theirs = fs::read(dir().join(format!("powerpoint/{name}.pptx"))).unwrap();
    (ours, theirs)
}

/// The `<a:p>` elements of `xml`.
fn paragraphs(xml: &str) -> Vec<&str> {
    xml.split("<a:p>")
        .skip(1)
        .map(|p| p.split("</a:p>").next().unwrap())
        .collect()
}

/// The element of `xml` that starts with `start`, through the end of its start tag.
fn start_tag<'a>(xml: &'a str, start: &str) -> Option<&'a str> {
    let at = xml.find(start)?;
    let end = xml[at..].find('>')? + at + 1;
    Some(&xml[at..end])
}

#[test]
fn each_paragraph_is_numbered_by_the_entry_its_run_names_as_powerpoint_numbers_it() {
    for (name, slides) in [("numbers", 2), ("with_textbox", 1)] {
        let (ours, theirs) = conversions(name);
        for n in 1..=slides {
            let slide = format!("ppt/slides/slide{n}.xml");
            // Each numbered paragraph's scheme and start, and whether its number is in the
            // text's font.
            let numbered = |zip: &[u8]| -> Vec<(String, bool)> {
                paragraphs(&part(zip, &slide))
                    .into_iter()
                    .filter_map(|p| {
                        Some((
                            start_tag(p, "<a:buAutoNum ")?.to_string(),
                            p.contains("<a:buFontTx/>"),
                        ))
                    })
                    .collect()
            };
            let expected = numbered(&theirs);
            assert!(!expected.is_empty(), "{name} slide {n}");
            assert_eq!(numbered(&ours), expected, "{name} slide {n}");
        }
    }
    // A run that moves the left margin keeps the master's first-line position.
    let (ours, theirs) = conversions("numbers");
    let indents = |zip: &[u8]| -> Vec<String> {
        paragraphs(&part(zip, "ppt/slides/slide2.xml"))
            .into_iter()
            .filter(|p| p.contains("<a:buAutoNum "))
            .filter_map(|p| {
                let tag = start_tag(p, "<a:pPr")?;
                let indent = tag.split(" indent=\"").nth(1)?.split('"').next()?;
                Some(indent.to_string())
            })
            .collect()
    };
    assert_eq!(indents(&ours), indents(&theirs));
}

/// A layout's placeholders: each one's `p:ph`, body properties and list style.
type LayoutPlaceholders = Vec<(String, String, String)>;

/// The placeholders of each slide layout of the first master but the date, footer and slide
/// number, by layout type.
fn layout_styles(zip: &[u8]) -> Vec<(String, LayoutPlaceholders)> {
    (1..=11)
        .map(|n| {
            let xml = part(zip, &format!("ppt/slideLayouts/slideLayout{n}.xml"));
            let kind = start_tag(&xml, "<p:sldLayout ")
                .and_then(|t| t.split(" type=\"").nth(1))
                .and_then(|t| t.split('"').next())
                .unwrap_or_default()
                .to_string();
            let placeholders = xml
                .split("<p:sp>")
                .skip(1)
                .filter_map(|sp| {
                    let ph = start_tag(sp, "<p:ph")?;
                    if ["\"dt\"", "\"ftr\"", "\"sldNum\""]
                        .iter()
                        .any(|t| ph.contains(t))
                    {
                        return None;
                    }
                    let body = start_tag(sp, "<a:bodyPr")?;
                    let list = if sp.contains("<a:lstStyle/>") {
                        "<a:lstStyle/>"
                    } else {
                        let at = sp.find("<a:lstStyle>")?;
                        let end = sp.find("</a:lstStyle>")? + "</a:lstStyle>".len();
                        &sp[at..end]
                    };
                    Some((ph.to_string(), body.to_string(), list.to_string()))
                })
                .collect();
            (kind, placeholders)
        })
        .collect()
}

#[test]
fn the_standard_layouts_state_the_text_styles_powerpoint_gives_them() {
    let (ours, theirs) = conversions("bullets");
    let expected = layout_styles(&theirs);
    assert_eq!(expected.len(), 11);
    assert_eq!(layout_styles(&ours), expected);
}

#[test]
fn a_placeholder_states_what_its_layout_changes_at_the_value_the_binary_styles_give() {
    let (ours, theirs) = conversions("Single_Coloured_Page_With_Fonts_and_Alignments");
    // The centred title keeps its master's anchoring and the size its master style gives it
    // over the title layout's bottom anchoring and larger size.
    let title = |zip: &[u8]| -> (String, Vec<String>) {
        let xml = part(zip, "ppt/slides/slide1.xml");
        let sp = xml
            .split("<p:sp>")
            .find(|sp| sp.contains("type=\"ctrTitle\""))
            .unwrap()
            .to_string();
        let anchor = start_tag(&sp, "<a:bodyPr")
            .and_then(|t| t.split(" anchor=\"").nth(1))
            .and_then(|t| t.split('"').next())
            .unwrap_or_default()
            .to_string();
        let sizes = sp
            .split("<a:rPr ")
            .skip(1)
            .filter_map(|r| r.split(" sz=\"").nth(1)?.split('"').next())
            .map(str::to_string)
            .collect();
        (anchor, sizes)
    };
    let expected = title(&theirs);
    assert_eq!(expected.0, "ctr");
    assert_eq!(title(&ours), expected);
    // The subtitle's paragraphs carry no bullet, as the title layout's subtitle states.
    let xml = part(&ours, "ppt/slides/slide1.xml");
    let subtitle = xml
        .split("<p:sp>")
        .find(|sp| sp.contains("type=\"subTitle\""))
        .unwrap();
    assert!(!subtitle.contains("<a:buChar"), "{subtitle}");
}

/// What the import report says of the deck `name`, by part.
fn unread(name: &str) -> Vec<(String, String)> {
    let bytes = deck(name);
    let told = |findings: Vec<Finding>| -> Vec<(String, String)> {
        findings.into_iter().map(|f| (f.part, f.message)).collect()
    };
    let whole = read(&bytes).expect("the deck opens");
    let origin = PackageOrigin::Memory(bytes.into());
    let deferred = read_deferred(origin, &ReadLimits::default()).expect("the deck opens");
    let findings = told(whole.findings);
    assert_eq!(findings, told(deferred.package.findings), "{name}");
    findings
}

#[test]
fn what_a_deck_holds_that_is_not_read_is_named_for_the_part_it_belongs_to() {
    let presentation = "ppt/presentation.xml";
    let master = "ppt/slideMasters/slideMaster1.xml";
    let told = |findings: &[(&str, &[&str])]| -> Vec<(String, String)> {
        findings
            .iter()
            .map(|(part, what)| {
                let what = what.join("; ");
                let message = format!("not read from the binary file: {what}");
                (part.to_string(), message)
            })
            .collect()
    };
    assert_eq!(
        unread("backgrounds.ppt"),
        told(&[
            (
                presentation,
                &[
                    "the levels of the masters' sample text",
                    "the languages of the text",
                    "the defaults under the text styles",
                    "the masters' further colour schemes",
                    "the names of slides and designs",
                    "the black and white settings of shapes",
                    "the locks of shapes",
                    "the view settings",
                ]
            ),
            (master, &["5 texts with tab stops"]),
        ])
    );
    assert_eq!(
        unread("numbers.ppt"),
        told(&[
            (
                presentation,
                &[
                    "1 text with its own rules for breaking or aligning lines",
                    "the header and footer settings of masters and notes",
                    "the levels of the masters' sample text",
                    "the languages of the text",
                    "the defaults under the text styles",
                    "the masters' further colour schemes",
                    "the names of slides and designs",
                    "the print settings",
                    "the black and white settings of shapes",
                    "the locks of shapes",
                    "the view settings",
                    "the copies of themes, layouts and shapes for newer versions",
                    "records of the types 0x1773, 0x178C, 0x178D",
                ]
            ),
            (
                master,
                &[
                    "2 texts with tab stops",
                    "2 texts with their own rules for breaking or aligning lines",
                ]
            ),
        ])
    );
}

#[test]
fn an_encrypted_deck_opens_with_its_password_only() {
    for (name, password) in [
        ("Password_Protected-hello.ppt", "hello"),
        ("ppt_with_png_encrypted.ppt", "password"),
    ] {
        let bytes = deck(name);
        assert!(
            matches!(read(&bytes), Err(PptxError::Encrypted)),
            "{name} without a password"
        );
        assert!(
            matches!(
                read_unlocked(&bytes, &Default::default(), &Unlocking::password("nope")),
                Err(PptxError::Encryption(CryptoError::WrongPassword))
            ),
            "{name} with a wrong password"
        );
        let package = read_unlocked(&bytes, &Default::default(), &Unlocking::password(password))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(
            !disassemble(&package).unwrap().deck.slides.is_empty(),
            "{name}"
        );
    }
}

#[test]
fn a_deck_whose_current_user_names_no_edit_is_refused() {
    let error = read(&deck("57272_corrupted_usereditatom.ppt")).expect_err("refused");
    assert!(error.to_string().contains("user edit"), "{error}");
}

#[test]
fn a_deck_from_before_powerpoint_97_is_refused_as_an_old_format() {
    for stream in ["PP40", "PersistentStorage Directory"] {
        let bytes = compound_file::compound_file(9, &[(stream, vec![0; 600])]);
        assert!(
            matches!(read(&bytes), Err(PptxError::OldFormat)),
            "{stream}"
        );
    }
}

/// The `p:sp`, `p:pic` and `p:cxnSp` elements of `xml`, outermost first.
fn drawn_elements(xml: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for tag in ["p:sp", "p:pic", "p:cxnSp"] {
        let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
        let mut rest = xml;
        while let Some(at) = rest.find(&open) {
            let end = rest[at..]
                .find(&close)
                .map_or(rest.len(), |e| at + e + close.len());
            found.push(&rest[at..end]);
            rest = &rest[end..];
        }
    }
    found
}

/// PowerPoint 16.114 draws nothing for a shape or picture that states no geometry and asks to
/// repair a deck whose connector states none (`testing/powerpoint-probes/path-validity`,
/// `geometry-sp-none`, `geometry-pic-none`, `geometry-cxn-none`), so a conversion states one for
/// every element that is no placeholder; a placeholder draws the one its layout gives.
#[test]
fn every_shape_picture_and_connector_a_conversion_writes_states_a_geometry_unless_it_is_a_placeholder()
 {
    let mut checked = 0;
    for entry in fs::read_dir(dir()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "ppt") {
            continue;
        }
        // A deck that is refused (encrypted, corrupted) writes nothing.
        let Ok(package) = read(&fs::read(&path).unwrap()) else {
            continue;
        };
        let bytes = typeslides_pptx::write(&package).unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        for i in 0..zip.len() {
            let mut file = zip.by_index(i).unwrap();
            let name = file.name().unwrap().to_string();
            let is_drawing = [
                "ppt/slides/",
                "ppt/slideLayouts/",
                "ppt/slideMasters/",
                "ppt/notesSlides/",
            ]
            .iter()
            .any(|d| name.starts_with(d))
                && name.ends_with(".xml");
            if !is_drawing {
                continue;
            }
            let mut xml = String::new();
            file.read_to_string(&mut xml).unwrap();
            for element in drawn_elements(&xml) {
                if element.contains("<p:ph") {
                    continue;
                }
                checked += 1;
                assert!(
                    element.contains("<a:prstGeom") || element.contains("<a:custGeom"),
                    "{} {name}: {element}",
                    path.display()
                );
            }
        }
    }
    assert!(checked > 10, "{checked}");
}
