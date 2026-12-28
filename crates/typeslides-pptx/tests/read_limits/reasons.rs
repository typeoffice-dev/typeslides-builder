//! A part the package holds and the reading refuses is told with what is wrong with it, not as a
//! part the package lacks.

use typeslides_pptx::{DisassembleError, PptxError, ReadFailure, disassemble, read};

use crate::again::{SLIDE, deck};

const PRESENTATION: &str = "ppt/presentation.xml";
const MASTER: &str = "ppt/slideMasters/slideMaster1.xml";

/// `text` with `inside` first in its shape tree.
fn beginning(text: &str, inside: &str) -> String {
    let end = "</p:grpSpPr>";
    let properties = match text.find(end) {
        Some(at) => at + end.len(),
        None => text.find("<p:grpSpPr/>").expect("a shape tree") + "<p:grpSpPr/>".len(),
    };
    format!("{}{inside}{}", &text[..properties], &text[properties..])
}

/// Groups of shapes, `levels` of them one inside another.
fn groups(levels: usize) -> String {
    let open = r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="9" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"#;
    format!("{}{}", open.repeat(levels), "</p:grpSp>".repeat(levels))
}

/// `count` declarations of namespaces for the start tag of an element.
fn declarations(count: usize) -> String {
    (0..count)
        .map(|i| format!(r#" xmlns:n{i}="urn:n{i}""#))
        .collect()
}

/// Why the deck whose part `name` is `edit`ed is refused.
fn refusal(name: &str, edit: &dyn Fn(String) -> String) -> DisassembleError {
    let package = read(&deck(&[(name, edit)], &[])).expect("the package reads");
    disassemble(&package).expect_err("the deck is refused")
}

#[test]
fn a_part_that_is_not_read_is_told_with_its_reason() {
    for (name, edit, failure, said) in [
        (
            SLIDE,
            &(|t: String| beginning(&t, &groups(200))) as &dyn Fn(String) -> String,
            ReadFailure::TooDeep,
            "is nested deeper than can be read",
        ),
        (
            SLIDE,
            &|t| t.replacen("<p:cSld", &format!("<p:cSld{}", declarations(200)), 1),
            ReadFailure::TooLarge,
            "holds more than can be read",
        ),
        (
            SLIDE,
            &|t| beginning(&t, "<none:sp/>"),
            ReadFailure::Malformed,
            "cannot be read",
        ),
        // A part of another kind where the slide is to stand.
        (
            SLIDE,
            &|t| {
                t.replace("p:sld ", "p:cmLst ")
                    .replace("p:sld>", "p:cmLst>")
            },
            ReadFailure::Malformed,
            "cannot be read",
        ),
        (
            MASTER,
            &|t| beginning(&t, &groups(200)),
            ReadFailure::TooDeep,
            "is nested deeper than can be read",
        ),
        (
            PRESENTATION,
            &|t| t.replacen("<p:sldSz", "<none:a/><p:sldSz", 1),
            ReadFailure::Malformed,
            "cannot be read",
        ),
    ] {
        let refused = refusal(name, edit);
        let DisassembleError::UnreadPart { part, error } = &refused else {
            panic!("{name}, {said}: {refused}");
        };
        assert_eq!((part.as_str(), error.failure), (name, failure), "{refused}");
        assert!(
            refused.to_string().starts_with(&format!("{name} {said}: ")),
            "{refused}"
        );
    }
}

/// The package that lacks it is asked about before a deck is read out of it, and says why.
#[test]
fn a_slide_the_presentation_relates_nowhere_is_told_as_missing() {
    let elsewhere = |t: String| t.replace("slides/slide1.xml", "slides/slide9.xml");
    let package = deck(&[("ppt/_rels/presentation.xml.rels", &elsewhere)], &[]);
    let refused = read(&package).expect_err("the package lacks a slide");
    let PptxError::NeedsRepair(why) = &refused else {
        panic!("{refused}");
    };
    assert_eq!(why, &["the slide ppt/slides/slide9.xml is missing"]);
}
