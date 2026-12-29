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

/// The marks of the paragraphs of the slides, and of the levels of the slide master's text styles.
fn marks(zip: &[u8]) -> Vec<Vec<String>> {
    let marks = |(name, xml): (String, String)| {
        let stated = match xml.split_once("<p:txStyles>") {
            Some((_, styles)) => styles.split("<a:lvl").skip(1).collect(),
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

/// Where the lines of the levels six to nine of the style `tag` of the part `name` begin, and the
/// size of their letters. PowerPoint leaves out an indent of nothing and the size of 18 points, which
/// are those of a level that states none.
fn deep_levels(zip: &[u8], name: &str, tag: &str) -> Vec<[String; 4]> {
    let xml = part(zip, name);
    let style = xml.split_once(&format!("<{tag}>")).expect("the style").1;
    let style = style.split(&format!("</{tag}>")).next().unwrap();
    let stated = |element: &str, attribute: &str, unstated: &str| {
        let value = element.split(&format!(" {attribute}=\"")).nth(1);
        let value = value.and_then(|value| value.split('"').next());
        value.unwrap_or(unstated).to_string()
    };
    (6..=9)
        .map(|n| {
            let level = start_tag(style, &format!("<a:lvl{n}pPr ")).expect("the level");
            let after = style.split_once(level).unwrap().1;
            let letters = start_tag(after, "<a:defRPr").expect("its letters");
            [
                stated(level, "marL", "0"),
                stated(level, "indent", "0"),
                stated(level, "algn", "l"),
                stated(letters, "sz", "1800"),
            ]
        })
        .collect()
}

#[test]
fn the_levels_the_older_format_has_none_for_are_those_powerpoint_writes() {
    let master = "ppt/slideMasters/slideMaster1.xml";
    let mut apart = Vec::new();
    // The first four carry the newer copy of their styles, the others none.
    for name in [
        "marks",
        "numbers",
        "number-fonts",
        "builds",
        "bullets",
        "headers_footers",
        "backgrounds",
    ] {
        let (ours, theirs) = conversions(name);
        for (of, tag) in [
            (master, "p:titleStyle"),
            (master, "p:bodyStyle"),
            (master, "p:otherStyle"),
            ("ppt/presentation.xml", "p:defaultTextStyle"),
        ] {
            let (ours, theirs) = (deep_levels(&ours, of, tag), deep_levels(&theirs, of, tag));
            if ours != theirs {
                apart.push(format!("{name}: {tag}: {ours:?} for {theirs:?}"));
            }
        }
    }
    assert!(apart.is_empty(), "{}", apart.join("\n"));
    let notes = "ppt/notesMasters/notesMaster1.xml";
    for name in ["marks", "headers_footers"] {
        let (ours, theirs) = conversions(name);
        assert_eq!(
            deep_levels(&ours, notes, "p:notesStyle"),
            deep_levels(&theirs, notes, "p:notesStyle"),
            "{name}"
        );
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

/// Of each text of the slide `xml`: its letters, how many paragraphs it has, and whether some of it is
/// of 14.5 points, which the newer copy beside the text holds and the older text rounds to 14.
fn halves(xml: &str) -> Vec<(String, usize, bool)> {
    let inside = |xml: &str, end: &str| xml.split(end).next().unwrap().to_string();
    xml.split("<p:txBody>")
        .skip(1)
        .map(|body| {
            let body = inside(body, "</p:txBody>");
            let letters = body.split("<a:t>").skip(1).map(|t| inside(t, "</a:t>"));
            (
                letters.collect(),
                paragraphs(&body).len(),
                body.contains("sz=\"1450\""),
            )
        })
        .collect()
}

#[test]
fn the_copy_of_a_text_is_taken_where_powerpoint_takes_it() {
    let (ours, theirs) = conversions("copies");
    let mut sized = [0, 0];
    for n in 1..=27 {
        let name = format!("ppt/slides/slide{n}.xml");
        let expected = halves(&part(&theirs, &name));
        assert_eq!(halves(&part(&ours, &name)), expected, "{name}");
        for (letters, _, taken) in expected {
            sized[usize::from(taken)] += usize::from(letters.contains("half a point"));
        }
    }
    // Both kinds are among them: the texts left as the older format holds them, and those taken.
    assert_eq!(sized, [8, 40]);
}
