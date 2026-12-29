//! What stands in for a choice whose content the package lacks, and the parts the deck holds
//! without their relationships.

use typeslides_pptx::{disassemble, read};

use super::{Change, SHOWS, SLIDE, changed, dangling, deck, on_the_slide, text, written};
use crate::package_files::edited;

/// A choice that holds nothing but ink the package lacks.
const LOST_INK: &str = concat!(
    "<mc:Choice xmlns:p14=\"http://schemas.microsoft.com/office/powerpoint/2010/main\" Requires=\"p14\">",
    "<p:contentPart p14:bwMode=\"auto\" r:id=\"rIdInk\"><p14:nvContentPartPr>",
    "<p14:cNvPr id=\"95\" name=\"Lost ink\"/><p14:cNvContentPartPr/><p14:nvPr/></p14:nvContentPartPr>",
    "<p14:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"9\" cy=\"9\"/></p14:xfrm></p:contentPart></mc:Choice>",
);

const COMPATIBILITY: &str =
    "xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\"";

const STAND_IN: &str = concat!(
    "<p:sp><p:nvSpPr><p:cNvPr id=\"97\" name=\"Stands in\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>",
    "<p:spPr/></p:sp>",
);

/// Lost ink with `held` in its place for an application that cannot show it. What it holds takes
/// the prefix `x` for a namespace of its own.
fn ink_or(held: &str) -> String {
    format!(
        "<mc:AlternateContent {COMPATIBILITY}>{LOST_INK}<mc:Fallback xmlns=\"\" xmlns:x=\"urn:around\">{held}</mc:Fallback></mc:AlternateContent>"
    )
}

#[test]
fn what_stands_in_for_lost_content_reads_whatever_it_declares_and_names() {
    let declared = STAND_IN.replacen("<p:sp>", &format!("<p:sp {COMPATIBILITY}>"), 1);
    let mark = "<x:mark r:embed=\"rIdMark\" xmlns:x=\"urn:example\" of=\"1\"/>";
    for held in [
        STAND_IN.to_string(),
        declared,
        // Ink in the place of ink.
        ink_or(STAND_IN),
        // An element whose first attribute names what the package lacks as well.
        format!("{mark}{STAND_IN}"),
        ink_or(&format!("{mark}{STAND_IN}")),
    ] {
        let ends = format!("{}</p:spTree>", ink_or(&held));
        let back = changed(SHOWS, &[(SLIDE, "</p:spTree>", &ends)]);
        let names = on_the_slide(&back);
        assert!(
            names.contains(&"Stands in".to_string()),
            "{held}: {names:?}"
        );
        let package = written(&back);
        let xml = text(&package, SLIDE);
        assert!(!xml.contains("AlternateContent"), "{xml}");
        let marks: Vec<&str> = xml.split('<').filter(|t| t.starts_with("x:mark")).collect();
        assert_eq!(marks.len(), usize::from(held.contains(mark)), "{xml}");
        for mark in marks {
            assert!(
                !mark.contains("r:embed") && mark.contains("of=\"1\""),
                "{mark}"
            );
            assert!(mark.contains(" xmlns:x=\"urn:example\""), "{mark}");
            for name in [" xmlns=", " xmlns:x="] {
                assert_eq!(mark.matches(name).count(), 1, "{mark}");
            }
        }
        let mut left = dangling(&package);
        left.retain(|line| !line.contains(": a:hlink"));
        assert_eq!(left, [""; 0], "{held}");
    }
}

const STYLES: &str = "ppt/tableStyles.xml";
const STYLES_RELS: &str = "ppt/_rels/tableStyles.xml.rels";
const PICTURE: &str = "ppt/media/behind-the-table.png";

/// A table style with a picture behind the table.
const PICTURED: &str = concat!(
    "<a:tblStyle styleId=\"{11111111-2222-3333-4444-555555555555}\" styleName=\"Pictured\"><a:tblBg>",
    "<a:fill><a:blipFill xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">",
    "<a:blip r:embed=\"rId1\"/><a:stretch/></a:blipFill></a:fill></a:tblBg></a:tblStyle>",
);

/// The deck holds table styles without relationships: each they have is told, whether what it leads
/// to is in the package or not, and so is one they name and lack.
#[test]
fn a_picture_the_table_styles_name_is_told() {
    let image = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
    let related = format!("{STYLES}: a relationship of type {image} to {PICTURE}");
    let lacking = format!(
        "{STYLES}: r:embed of a:blip: it names the relationship \"rId1\", which the part lacks"
    );
    for (relationship, picture, line) in [
        (true, true, &related),
        (true, false, &related),
        (false, false, &lacking),
    ] {
        let bytes = edited(&deck(SHOWS), |files| {
            let styles = String::from_utf8(files[STYLES].clone()).unwrap();
            let end = "</a:tblStyleLst>";
            let styles = match styles.contains(end) {
                true => styles.replacen(end, &format!("{PICTURED}{end}"), 1),
                false => styles.replacen("/>", &format!(">{PICTURED}{end}"), 1),
            };
            files.insert(STYLES.into(), styles.into_bytes());
            if relationship {
                let rels = format!(
                    "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{image}\" Target=\"media/behind-the-table.png\"/></Relationships>"
                );
                files.insert(STYLES_RELS.into(), rels.into_bytes());
            }
            if picture {
                files.insert(PICTURE.into(), b"a picture".to_vec());
            }
        });
        let back = disassemble(&read(&bytes).unwrap()).unwrap();
        let of_styles: Vec<&String> = back
            .dropped
            .iter()
            .filter(|told| told.contains(STYLES) || told.contains(PICTURE))
            .collect();
        assert_eq!(of_styles, [line], "{relationship} {picture}");
    }
    let unchanged: [Change<'_>; 0] = [];
    assert_eq!(changed(SHOWS, &unchanged).dropped, [""; 0]);
}
