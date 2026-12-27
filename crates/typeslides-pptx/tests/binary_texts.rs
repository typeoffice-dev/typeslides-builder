//! How the texts of a binary presentation look beyond their characters (the marks before their
//! paragraphs), compared with the package PowerPoint 16.114 makes of the same file.

use crate::binary::{conversions, paragraphs, part, start_tag};
use crate::binary_contents::resolved;

/// The parts of `zip` with texts: the first slide master and `slides` slides.
fn pages(zip: &[u8], slides: usize) -> Vec<(String, String)> {
    let slides = (1..=slides).map(|n| format!("ppt/slides/slide{n}.xml"));
    ["ppt/slideMasters/slideMaster1.xml".to_string()]
        .into_iter()
        .chain(slides)
        .map(|name| {
            let xml = part(zip, &name);
            (name, xml)
        })
        .collect()
}

/// The mark that `paragraph` of the part `name` states: a number, a picture by its size, or a
/// character; empty where it states none or that it has none.
fn mark(zip: &[u8], name: &str, paragraph: &str) -> String {
    if let Some((_, rest)) = paragraph.split_once("<a:buBlip>") {
        let picture = rest.split("</a:buBlip>").next().unwrap();
        return resolved(zip, name, start_tag(picture, "<a:blip ").unwrap());
    }
    ["<a:buAutoNum ", "<a:buChar "]
        .iter()
        .find_map(|tag| start_tag(paragraph, tag))
        .unwrap_or_default()
        .to_string()
}

/// The marks of the paragraphs of the slides, and of the five levels the older format has of the
/// slide master's body style.
fn marks(zip: &[u8]) -> Vec<Vec<String>> {
    let marks = |(name, xml): (String, String)| {
        let stated = match xml.split_once("<p:bodyStyle>") {
            Some((_, styles)) => styles.split("<a:lvl").skip(1).take(5).collect(),
            None => paragraphs(&xml),
        };
        stated.into_iter().map(|of| mark(zip, &name, of)).collect()
    };
    pages(zip, 4).into_iter().map(marks).collect()
}

#[test]
fn the_marks_of_paragraphs_are_those_powerpoint_reads_at_the_shapes_and_in_the_outline() {
    for name in ["marks", "marks-in-outline"] {
        let (ours, theirs) = conversions(name);
        let expected = marks(&theirs);
        let all = || expected.iter().flatten();
        for kind in ["<a:buAutoNum ", "<a:blip ", "<a:buChar "] {
            assert!(all().any(|mark| mark.starts_with(kind)), "{name}: {kind}");
        }
        assert_eq!(marks(&ours), expected, "{name}");
    }
}

/// The font of each number on the four slides of `zip`: its typeface, or none for the text's.
fn number_fonts(zip: &[u8]) -> Vec<Option<String>> {
    let typeface = |paragraph: &str| {
        let font = start_tag(paragraph, "<a:buFont ")?;
        let name = font.split(" typeface=\"").nth(1)?.split('"').next()?;
        Some(name.to_string())
    };
    pages(zip, 4)
        .iter()
        .skip(1)
        .flat_map(|(_, xml)| paragraphs(xml))
        .filter(|paragraph| paragraph.contains("<a:buAutoNum "))
        .map(typeface)
        .collect()
}

#[test]
fn a_number_is_in_the_font_its_bullet_takes() {
    // The font the level names for bullets it leaves in the text's font is that of a number in a
    // text box, and none in a placeholder.
    let (ours, theirs) = conversions("number-fonts");
    let expected = number_fonts(&theirs);
    for font in [Some("Calibri"), Some("Arial"), Some("Calibri Light"), None] {
        let holds = expected.iter().any(|of| of.as_deref() == font);
        assert!(holds, "{font:?}: {expected:?}");
    }
    assert_eq!(number_fonts(&ours), expected);
}
