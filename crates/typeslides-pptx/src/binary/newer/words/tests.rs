use typeslides_model::read_part;
use typeslides_model::schema::p;

use super::*;
use crate::binary::body::text_body;
use crate::binary::escher::{Props, prop};
use crate::binary::record::{Record, kind};
use crate::binary::sheet::Shape;
use crate::binary::test_records::{Listed, record};
use crate::binary::text::{Para, Run};
use crate::binary::xml::Rels;

/// What a copy states of a run nobody changed, as PowerPoint writes it.
const PLAIN: &str = "<a:rPr kumimoji=\"0\" lang=\"en-US\" sz=\"1800\" b=\"0\" i=\"0\" u=\"none\" strike=\"noStrike\" kern=\"1200\" cap=\"none\" spc=\"0\" normalizeH=\"0\" baseline=\"0\" noProof=\"0\"><a:ln><a:noFill/></a:ln><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:effectLst/><a:uLnTx/><a:uFillTx/><a:latin typeface=\"+mn-lt\"/><a:ea typeface=\"+mn-ea\"/><a:cs typeface=\"+mn-cs\"/></a:rPr>";
const GLOWING: &str = "<a:rPr sz=\"1450\" u=\"wavy\" strike=\"sngStrike\" cap=\"small\" spc=\"600\" baseline=\"30500\"><a:ln w=\"12700\"><a:solidFill><a:srgbClr val=\"C00000\"/></a:solidFill></a:ln><a:gradFill><a:gsLst><a:gs pos=\"0\"><a:srgbClr val=\"C00000\"/></a:gs></a:gsLst></a:gradFill><a:effectLst><a:glow rad=\"101600\"><a:srgbClr val=\"FF8000\"/></a:glow></a:effectLst><a:highlight><a:srgbClr val=\"FFFF00\"/></a:highlight></a:rPr>";

/// The words of a copy whose text holds `paragraphs`.
fn words(paragraphs: &str) -> Option<Words> {
    framed("<a:bodyPr/>", paragraphs)
}

/// The words of a copy whose text holds `paragraphs` in `frame`.
fn framed(frame: &str, paragraphs: &str) -> Option<Words> {
    let xml = format!(
        "<p:sp xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"><p:nvSpPr><p:cNvPr id=\"2\" name=\"A\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/><p:txBody>{frame}{paragraphs}</p:txBody></p:sp>"
    );
    let shape: p::Shape = read_part(xml.as_bytes()).unwrap();
    Words::of(&shape.tx_body.unwrap(), Some)
}

fn run(properties: &str, blanks: &str) -> String {
    format!("<a:r>{properties}<a:t>{blanks}</a:t></a:r>")
}

fn sized(size: u16) -> Chars {
    Chars {
        size: Some(size),
        ..Chars::default()
    }
}

/// An older text whose runs are as long as `runs` says.
fn older(chars: &str, runs: &[(usize, Chars)]) -> Text {
    let runs = runs.iter().map(|(count, props)| Run {
        count: *count,
        props: props.clone(),
        level: 0,
    });
    Text {
        chars: chars.encode_utf16().collect(),
        runs: runs.collect(),
        ..Text::default()
    }
}

fn written(text: &Text, words: Option<&Words>) -> String {
    in_shape(&Shape::default(), text, words)
}

fn in_shape(shape: &Shape, text: &Text, words: Option<&Words>) -> String {
    let listed = Listed::default();
    let mut rels = Rels::default();
    let cx = listed.context(1 << 20);
    text_body(shape, text, words, &cx, &mut rels, false)
}

#[test]
fn what_the_older_format_cannot_state_comes_from_the_copy() {
    let paragraphs = format!("<a:p>{}{}</a:p>", run(PLAIN, "   "), run(GLOWING, "_____"));
    let words = words(&paragraphs).unwrap();
    let glows = Chars {
        size: Some(14),
        underline: Some(true),
        position: Some(30),
        ..Chars::default()
    };
    let text = older("It GLOWS", &[(8, glows)]);
    let plain_agrees = older(
        "It GLOWS",
        &[(3, Chars::default()), (5, text.runs[0].props.clone())],
    );
    // The first run of the copy says 18 points, not raised and not underlined.
    assert!(!words.agrees(&text));
    assert!(words.agrees(&plain_agrees));
    let xml = written(&plain_agrees, Some(&words));
    let (first, second) = xml.split_once("<a:t>It </a:t>").expect(&xml);
    for further in [
        "strike",
        "cap",
        "spc",
        "a:ln",
        "Fill",
        "a:effectLst",
        "a:latin",
    ] {
        assert!(!first.contains(further), "{further}: {first}");
    }
    for further in [
        " sz=\"1450\"",
        " u=\"wavy\"",
        " strike=\"sngStrike\"",
        " cap=\"small\"",
        " spc=\"600\"",
        " baseline=\"30500\"",
        "<a:ln w=\"12700\"><a:solidFill><a:srgbClr val=\"C00000\"/></a:solidFill></a:ln><a:gradFill>",
        "</a:gradFill><a:effectLst><a:glow rad=\"101600\"><a:srgbClr val=\"FF8000\"/></a:glow></a:effectLst><a:highlight><a:srgbClr val=\"FFFF00\"/></a:highlight>",
        "<a:t>glows</a:t>",
    ] {
        assert!(second.contains(further), "{further}: {second}");
    }
}

#[test]
fn one_older_run_is_as_many_as_the_copy_tells_apart() {
    let glow = "<a:rPr><a:effectLst><a:glow rad=\"5\"><a:srgbClr val=\"FF8000\"/></a:glow></a:effectLst></a:rPr>";
    let words = words(&format!(
        "<a:p>{}{}</a:p>",
        run("", "   "),
        run(glow, "_____")
    ))
    .unwrap();
    let text = older("It glows", &[(9, Chars::default())]);
    assert!(words.agrees(&text));
    let xml = written(&text, Some(&words));
    assert!(
        xml.contains("<a:t>It </a:t>") && xml.contains("<a:t>glows</a:t>"),
        "{xml}"
    );
    assert_eq!(xml.matches("<a:glow").count(), 1, "{xml}");
    assert!(written(&text, None).contains("<a:t>It glows</a:t>"));
}

#[test]
fn a_text_of_another_length_or_other_paragraphs_was_altered() {
    let two = format!(
        "<a:p>{}</a:p><a:p>{}</a:p>",
        run(PLAIN, "   "),
        run(PLAIN, "  ")
    );
    let words = words(&two).unwrap();
    let text = |chars: &str| older(chars, &[(7, Chars::default())]);
    assert!(words.agrees(&text("one\rtw")));
    assert!(!words.agrees(&text("one\rtw\r")));
    assert!(!words.agrees(&text("one\rtwo")));
    assert!(!words.agrees(&text("on\rtwo")));
    assert!(!words.agrees(&text("one tw")));
    assert!(!words.agrees(&text("")));
}

/// The copy of a text whose first paragraph is empty is taken, that of one with a later empty one is not.
#[test]
fn a_text_with_an_empty_paragraph_after_its_first_stands_by_itself() {
    let taken = |paragraphs: &[&str]| {
        let copied = paragraphs.iter().map(|text| match text.len() {
            0 => String::from("<a:p/>"),
            letters => format!("<a:p>{}</a:p>", run(PLAIN, &" ".repeat(letters))),
        });
        let chars = paragraphs.join("\r");
        let text = older(&chars, &[(chars.len() + 1, Chars::default())]);
        words(&copied.collect::<String>()).unwrap().agrees(&text)
    };
    assert!(taken(&["", "one"]));
    assert!(taken(&["one", " ", "two"]));
    for aside in [
        &["one", "", "two"][..],
        &["one", ""],
        &["one", "", ""],
        &["", "", "one"],
    ] {
        assert!(!taken(aside), "{aside:?}");
    }
}

/// A text that ends in the mark of a paragraph has an empty one after it.
#[test]
fn an_empty_last_paragraph_is_written() {
    for (chars, paragraphs) in [("one", 1), ("one\r", 2), ("one\r\r", 3), ("", 1), ("\r", 2)] {
        let text = older(chars, &[(chars.len() + 1, Chars::default())]);
        let xml = written(&text, None);
        assert_eq!(xml.matches("<a:p>").count(), paragraphs, "{chars:?}: {xml}");
    }
}

#[test]
fn letters_shown_as_capitals_are_small_again_where_the_copy_marks_them() {
    let capitals = PLAIN.replace("cap=\"none\"", "cap=\"small\"");
    let copy = |blanks: &str| {
        let paragraph = format!("<a:p>{}{}</a:p>", run(PLAIN, "__ "), run(&capitals, blanks));
        words(&paragraph).unwrap()
    };
    let text = |chars: &str| older(chars, &[(chars.encode_utf16().count(), Chars::default())]);
    let given = text("no MIXED \u{c4}pfel \u{ac00}");
    // Letters that are no capitals where the copy marks small ones were typed since.
    assert!(!copy(" ____  ____  ").agrees(&given));
    let given = text("NO MIXED \u{c4}PFEL \u{ac00}");
    let marked = copy(" ____  ____  ");
    assert!(marked.agrees(&given));
    let xml = written(&given, Some(&marked));
    assert!(xml.contains(" cap=\"small\""), "{xml}");
    assert!(xml.contains("<a:t>NO </a:t>"), "{xml}");
    assert!(
        xml.contains("<a:t>Mixed \u{c4}pfel \u{ac00}</a:t>"),
        "{xml}"
    );
    // A sharp s has no capital of its own.
    assert!(!copy("______").agrees(&text("NO STRA\u{df}E")));
    assert!(copy("____ _").agrees(&text("NO STRA\u{df}E")));
}

#[test]
fn a_line_break_and_a_field_are_one_character_each() {
    let paragraph = format!(
        "<a:p>{}<a:br>{PLAIN}</a:br><a:fld id=\"{{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}}\" type=\"slidenum\">{PLAIN}<a:t>12</a:t></a:fld></a:p>",
        run(PLAIN, "  ")
    );
    let words = words(&paragraph).unwrap();
    assert!(words.agrees(&older("ab\u{b}*", &[(5, Chars::default())])));
}

#[test]
fn a_run_that_looks_otherwise_was_altered() {
    let says = |properties: &str, own: Chars| {
        let words = words(&format!("<a:p>{}</a:p>", run(properties, "  "))).unwrap();
        words.agrees(&older("ab", &[(3, own)]))
    };
    let plain = Chars::default;
    assert!(says(PLAIN, sized(18)) && !says(PLAIN, sized(20)));
    assert!(says(GLOWING, sized(14)) && says(GLOWING, sized(15)) && !says(GLOWING, sized(16)));
    let bold = |bold| Chars {
        bold: Some(bold),
        ..plain()
    };
    assert!(says(PLAIN, bold(false)) && !says(PLAIN, bold(true)));
    let underline = |line| Chars {
        underline: Some(line),
        ..plain()
    };
    assert!(says(GLOWING, underline(true)) && !says(GLOWING, underline(false)));
    let color = |color| Chars {
        color: Some(color),
        ..plain()
    };
    let (black, dark) = (TextColor::Rgb(0, 0, 0), TextColor::Rgb(1, 2, 0xAB));
    let fill = |color: &str| format!("<a:rPr><a:solidFill>{color}</a:solidFill></a:rPr>");
    let rgb = fill("<a:srgbClr val=\"0102ab\"/>");
    assert!(says(&rgb, color(dark)) && !says(&rgb, color(black)));
    assert!(!says(&rgb, color(TextColor::Scheme(1))));
    assert!(says(PLAIN, color(TextColor::Scheme(1))) && !says(PLAIN, color(TextColor::Scheme(4))));
    assert!(!says(PLAIN, color(black)));
    // The older format has two accents: the others stand there as their values.
    assert!(says(&fill("<a:schemeClr val=\"accent3\"/>"), color(dark)));
    let shade = fill("<a:schemeClr val=\"tx1\"><a:lumMod val=\"50000\"/></a:schemeClr>");
    assert!(says(&shade, color(dark)));
}

#[test]
fn the_colour_and_the_fonts_of_the_theme_stand_where_the_older_run_states_its_own() {
    let accent = "<a:rPr><a:solidFill><a:schemeClr val=\"accent3\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/></a:rPr>";
    let words = words(&format!("<a:p>{}</a:p>", run(accent, "  "))).unwrap();
    let own = Chars {
        color: Some(TextColor::Rgb(1, 2, 3)),
        ..Chars::default()
    };
    let xml = written(&older("ab", &[(3, own)]), Some(&words));
    assert!(
        xml.contains("<a:solidFill><a:schemeClr val=\"accent3\"/></a:solidFill>"),
        "{xml}"
    );
    // A run that states neither has them from its style.
    let xml = written(&older("ab", &[(3, Chars::default())]), Some(&words));
    assert!(
        !xml.contains("a:solidFill") && !xml.contains("a:latin"),
        "{xml}"
    );
}

#[test]
fn a_frame_that_shrinks_its_text_does_so_to_the_sizes_and_spacings_of_the_copy() {
    let frame =
        "<a:bodyPr><a:normAutofit fontScale=\"62500\" lnSpcReduction=\"20000\"/></a:bodyPr>";
    let spaced = "<a:pPr><a:lnSpc><a:spcPct val=\"100000\"/></a:lnSpc><a:spcBef><a:spcPts val=\"600\"/></a:spcBef></a:pPr>";
    let whole = "<a:rPr sz=\"1800\"/>";
    let shrinks = framed(
        frame,
        &format!(
            "<a:p>{spaced}{}</a:p><a:p>{}</a:p>",
            run(whole, "  "),
            run("", " ")
        ),
    )
    .unwrap();
    let mut text = older("ab\rc", &[(5, sized(11))]);
    text.paras = vec![Run {
        count: 5,
        props: Para {
            line_spacing: Some(80),
            space_before: Some(-30),
            space_after: Some(-7),
            ..Para::default()
        },
        level: 0,
    }];
    assert!(shrinks.agrees(&text));
    assert!(!shrinks.agrees(&older("ab\rc", &[(5, sized(18))])));
    let xml = written(&text, Some(&shrinks));
    assert!(
        xml.contains("<a:normAutofit fontScale=\"62500\" lnSpcReduction=\"20000\"/></a:bodyPr>"),
        "{xml}"
    );
    let (first, second) = xml.split_once("</a:p>").unwrap();
    assert!(
        first.contains(" sz=\"1800\"") && !first.contains("1100"),
        "{first}"
    );
    assert!(
        first.contains("<a:lnSpc><a:spcPct val=\"100000\"/></a:lnSpc><a:spcBef><a:spcPts val=\"600\"/></a:spcBef>")
            && !first.contains("a:spcAft"),
        "{first}"
    );
    // A run that states no size has that of its style, not the one the frame left.
    assert!(
        !second.contains(" sz=") && !second.contains("a:lnSpc"),
        "{second}"
    );
    // A frame that grows with its text by the older format shrinks nothing.
    let mut table = prop::TEXT_BOOLEANS.to_le_bytes().to_vec();
    table.extend(0x0002_0002u32.to_le_bytes());
    let table = record(3, 1, kind::FOPT, &table);
    let grows = Shape {
        props: Props::read(&Record::read(&table).unwrap().0),
        ..Shape::default()
    };
    let xml = in_shape(&grows, &text, Some(&shrinks));
    assert!(
        xml.contains("<a:spAutoFit/>") && !xml.contains("a:normAutofit"),
        "{xml}"
    );
}

#[test]
fn a_frame_that_leaves_its_text_as_it_is_or_states_no_share_of_it_changes_nothing() {
    for frame in [
        "<a:bodyPr/>",
        "<a:bodyPr><a:normAutofit/></a:bodyPr>",
        "<a:bodyPr><a:spAutoFit/></a:bodyPr>",
        "<a:bodyPr><a:normAutofit fontScale=\"0\"/></a:bodyPr>",
        "<a:bodyPr><a:normAutofit fontScale=\"-9223372036854775808\"/></a:bodyPr>",
    ] {
        let paragraph = format!("<a:p>{}</a:p>", run("<a:rPr sz=\"1800\"/>", "  "));
        let words = framed(frame, &paragraph).unwrap();
        assert_eq!((words.fit(), words.spacings(0)), ("", None), "{frame}");
        assert!(words.agrees(&older("ab", &[(3, sized(18))])), "{frame}");
    }
}

#[test]
fn the_end_of_a_paragraph_looks_as_the_copy_says() {
    let end = "<a:endParaRPr sz=\"1450\" kern=\"0\"/>";
    let words = words(&format!("<a:p>{end}</a:p><a:p>{}{end}</a:p>", run("", " "))).unwrap();
    let text = older("\ra", &[(3, sized(14))]);
    assert!(words.agrees(&text));
    let xml = written(&text, Some(&words));
    let ends: Vec<_> = xml.split("<a:endParaRPr").skip(1).collect();
    assert_eq!(ends.len(), 2, "{xml}");
    for end in ends {
        assert!(
            end.contains(" sz=\"1450\"") && end.contains(" kern=\"0\""),
            "{end}"
        );
    }
}

#[test]
fn a_relationship_that_leads_nowhere_leaves_the_older_text() {
    let picture = "<a:rPr><a:blipFill><a:blip r:embed=\"rId9\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"/></a:blipFill></a:rPr>";
    let xml = format!("<a:p>{}</a:p>", run(picture, "  "));
    assert!(words(&xml).is_some());
    let text = format!(
        "<p:sp xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"><p:nvSpPr><p:cNvPr id=\"2\" name=\"A\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/>{xml}</p:txBody></p:sp>"
    );
    let shape: p::Shape = read_part(text.as_bytes()).unwrap();
    let nowhere = |xml: String| (!xml.contains("r:embed")).then_some(xml);
    assert_eq!(Words::of(&shape.tx_body.unwrap(), nowhere), None);
}

#[test]
fn a_value_the_schema_does_not_list_is_not_written() {
    let odd =
        "<a:rPr u=\"wavy&quot; x=&quot;1\" strike=\"&lt;struck&gt;\" cap=\"loud\" spc=\"300\"/>";
    let words = words(&format!("<a:p>{}</a:p>", run(odd, "__"))).unwrap();
    let look = words.look(0).unwrap();
    assert_eq!(look.attributes, " spc=\"300\"");
    assert_eq!(look.underline, None);
    let underlined = Chars {
        underline: Some(true),
        ..Chars::default()
    };
    let xml = written(&older("ab", &[(2, underlined)]), Some(&words));
    assert!(
        xml.contains(" u=\"sng\"") && !xml.contains("struck"),
        "{xml}"
    );
}

/// A run filled with a gradient of `count` colours.
fn shaded(count: usize) -> String {
    let stop = "<a:gs pos=\"0\"><a:srgbClr val=\"C00000\"/></a:gs>";
    format!(
        "<a:rPr><a:gradFill><a:gsLst>{}</a:gsLst></a:gradFill></a:rPr>",
        stop.repeat(count)
    )
}

#[test]
fn a_look_longer_than_any_a_person_makes_leaves_the_older_text() {
    let read = |count| words(&format!("<a:p>{}</a:p>", run(&shaded(count), "_")));
    assert!(read(100).is_some());
    assert!(read(LOOK / 40).is_none());
}

#[test]
fn a_look_every_piece_of_a_text_states_again_stops_at_what_the_part_may_hold() {
    let lines = 20_000;
    let of_line = format!("{}<a:br>{}</a:br>", run(&shaded(500), "_"), shaded(500));
    let words = words(&format!("<a:p>{}</a:p>", of_line.repeat(4))).unwrap();
    let text = older(&"a\u{b}".repeat(lines), &[(2 * lines, Chars::default())]);
    let listed = Listed::default();
    let cx = listed.context(1 << 20);
    let body = text_body(
        &Shape::default(),
        &text,
        Some(&words),
        &cx,
        &mut Rels::default(),
        false,
    );
    assert!(body.len() < (1 << 20) + 4 * LOOK, "{}", body.len());
    assert!(cx.exceeded.get());
}
