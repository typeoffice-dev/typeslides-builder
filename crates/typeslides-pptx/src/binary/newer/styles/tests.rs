use super::*;
use crate::binary::body::{Kerned, stands_on_altered, style_levels};
use crate::binary::levels::further_levels;
use crate::binary::newer::tests::{MAIN, copy, with_copy};
use crate::binary::record::kind;
use crate::binary::sheet::Shape;
use crate::binary::test_records::{Listed, atom, container, record};
use crate::binary::text::{Chars, MasterStyle, Para, Run, Text, TextColor};
use crate::binary::xml::{Context, Rels, shape_numbers, write_shapes};
use typeslides_model::resolve::body_style_levels;

const SHADOW: &str = "<a:effectLst><a:outerShdw blurRad=\"38100\" dist=\"38100\" dir=\"2700000\"><a:srgbClr val=\"123456\"/></a:outerShdw></a:effectLst>";

/// The looks of a copy with the level `letters` in its title style and in the second level of its
/// body style.
fn styles(letters: &str) -> StyleLooks {
    let level =
        |n: u8| format!("<a:lvl{n}pPr marL=\"9\"><a:defRPr {letters}</a:defRPr></a:lvl{n}pPr>");
    let xml = format!(
        "<p:txStyles {MAIN}><p:titleStyle>{}</p:titleStyle><p:bodyStyle>{}</p:bodyStyle><p:otherStyle/></p:txStyles>",
        level(1),
        level(2)
    );
    read(&xml).expect("the styles")
}

fn read(xml: &str) -> Option<StyleLooks> {
    let data = atom(kind::TEXT_STYLES, &copy("slideMaster", xml, &[], &[]));
    Copies::default().styles(&Record::read(&data).unwrap().0, &mut Rels::default())
}

/// The levels of an older title style of two levels of 40 points in the colour of titles.
fn written(looks: &[Look]) -> String {
    let letters = Chars {
        size: Some(40),
        color: Some(TextColor::Scheme(3)),
        ..Chars::default()
    };
    let style = MasterStyle {
        levels: vec![(Para::default(), letters); 2],
        ..MasterStyle::default()
    };
    let listed = Listed::default();
    style_levels(
        &style,
        looks,
        Kerned::First,
        &listed.context(1 << 20),
        &mut Rels::default(),
    )
}

#[test]
fn the_letters_of_a_level_take_what_the_older_style_cannot_state() {
    let styles = styles(&format!(
        "sz=\"4000\">{SHADOW}<a:latin typeface=\"+mj-lt\"/>"
    ));
    let title = written(styles.looks(0));
    let (first, second) = title.split_once("</a:lvl1pPr>").unwrap();
    for (level, looks) in [(first, true), (second, false)] {
        assert!(level.contains("sz=\"4000\""), "{level}");
        assert!(level.contains("<a:schemeClr val=\"tx2\"/>"), "{level}");
        assert_eq!(
            level.contains("<a:srgbClr val=\"123456\"/>"),
            looks,
            "{level}"
        );
        assert_eq!(
            level.contains("<a:latin typeface=\"+mj-lt\"/>"),
            looks,
            "{level}"
        );
        assert!(!level.contains("marL"), "{level}");
    }
    let body = written(styles.looks(1));
    let (first, second) = body.split_once("</a:lvl1pPr>").unwrap();
    assert!(!first.contains("123456"), "{first}");
    assert!(second.contains("123456"), "{second}");
    assert_eq!(written(styles.looks(2)), body);
    // A copy that says nothing of the letters says that they are not kerned.
    let kerned = " kern=\"1200\"";
    let without = written(&[]);
    assert_eq!(without.matches(kerned).count(), 1, "{without}");
    let silent = read(&format!("<p:txStyles {MAIN}><p:titleStyle/></p:txStyles>")).unwrap();
    assert_eq!(written(silent.looks(0)), without.replace(kerned, ""));
    assert_eq!(written(styles.looks(7)), without);
}

#[test]
fn the_letters_of_a_level_are_kerned_as_the_copy_says() {
    for (copied, kerned) in [("", 0), (" kern=\"1200\"", 1), (" kern=\"0\"", 0)] {
        let title = written(styles(&format!("sz=\"4000\"{copied}>")).looks(0));
        assert_eq!(title.matches(" kern=\"1200\"").count(), kerned, "{title}");
        assert_eq!(title.contains(" kern=\"0\""), copied.contains("\"0\""));
    }
}

#[test]
fn a_level_that_looks_otherwise_was_altered() {
    let styles = styles(&format!("sz=\"2800\">{SHADOW}"));
    assert_eq!(written(styles.looks(0)), written(&[]));
}

/// A level of a style whose letters are of `size` hundredths of a point.
fn sized(n: u8, size: u16) -> String {
    format!("<a:lvl{n}pPr><a:defRPr sz=\"{size}\"/></a:lvl{n}pPr>")
}

/// A master whose copy states titles of 40 points and bodies of 28 and 24, merged with a slide layout
/// of titles of 60 points and bodies of 32.
fn merged() -> Vec<u8> {
    let styles = format!(
        "<p:txStyles {MAIN}><p:titleStyle>{}</p:titleStyle><p:bodyStyle>{}{}</p:bodyStyle></p:txStyles>",
        sized(1, 4000),
        sized(1, 2800),
        sized(2, 2400)
    );
    let placeholder = |kind: &str, size: u16| {
        format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"\"/><p:cNvSpPr/><p:nvPr><p:ph type=\"{kind}\"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle>{}</a:lstStyle><a:p/></p:txBody></p:sp>",
            sized(1, size)
        )
    };
    let layout = format!(
        "<p:sldLayout {MAIN}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{}{}</p:spTree></p:cSld></p:sldLayout>",
        placeholder("ctrTitle", 6000),
        placeholder("subTitle", 3200)
    );
    container(
        kind::MAIN_MASTER,
        &[
            atom(kind::TEXT_STYLES, &copy("slideMaster", &styles, &[], &[])),
            record(
                0,
                0,
                kind::CONTENT_MASTER_INFO,
                &copy("slideLayout", &layout, &[], &[]),
            ),
        ],
    )
}

/// The older styles of the titles, the bodies and the notes, of levels of the sizes `title`, `body`
/// and 12 points, with the levels marked that the copies of [`merged`] were not made of.
fn marked(with_layout: bool, title: u16, body: [u16; 2]) -> Styles {
    let style = |sizes: &[u16]| {
        let level = |size: &u16| {
            let letters = Chars {
                size: Some(*size),
                ..Chars::default()
            };
            (Para::default(), letters)
        };
        Arc::new(MasterStyle {
            levels: sizes.iter().map(level).collect(),
            ..MasterStyle::default()
        })
    };
    let mut styles = vec![(0, style(&[title])), (1, style(&body)), (2, style(&[12]))];
    let bytes = merged();
    let page = Record::read(&bytes).unwrap().0;
    let copies = Copies::default();
    let layouts = copies.layouts(&page).0;
    copies.mark_altered(&page, layouts.first().filter(|_| with_layout), &mut styles);
    styles
}

#[test]
fn a_level_neither_the_copy_nor_the_layout_states_is_marked() {
    for (with_layout, title, body, expected) in [
        (false, 40, [28, 24], [0, 0, 0]),
        (false, 30, [28, 20], [1, 2, 0]),
        (false, 60, [32, 24], [1, 1, 0]),
        (true, 60, [32, 24], [0, 0, 0]),
        (true, 40, [28, 24], [0, 0, 0]),
        (true, 30, [32, 20], [1, 2, 0]),
    ] {
        let marks: Vec<u16> = (marked(with_layout, title, body).iter())
            .map(|(_, style)| style.altered)
            .collect();
        assert_eq!(marks, expected, "{with_layout} {title} {body:?}");
    }
}

#[test]
fn a_text_stands_on_an_altered_level_by_any_of_its_paragraphs() {
    let styles = marked(false, 30, [28, 20]);
    let listed = Listed::default();
    let cx = Context {
        styles: &styles,
        ..listed.context(1 << 20)
    };
    let stands = |text_type: u32, levels: &[u16]| {
        let paragraph = |level: &u16| Run {
            count: 4,
            level: *level,
            props: Para::default(),
        };
        let text = Text {
            text_type,
            chars: vec![0x61; 3],
            paras: levels.iter().map(paragraph).collect(),
            ..Text::default()
        };
        stands_on_altered(&text, &cx)
    };
    // A title, and a centre title over the same level.
    assert!(stands(0, &[0]) && stands(6, &[0]) && stands(0, &[]));
    // A body and a half one, whose second level is the altered one.
    assert!(!stands(1, &[0]) && !stands(1, &[]) && !stands(1, &[2]));
    assert!(stands(1, &[0, 1]) && stands(7, &[1]));
    // Notes, and a level no style has.
    assert!(!stands(2, &[0]) && !stands(0, &[40]));
}

#[test]
fn a_text_whose_style_was_altered_takes_nothing_from_its_copy() {
    let xml = format!(
        "<p:sp {MAIN}><p:nvSpPr><p:cNvPr id=\"7\" name=\"\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:p><a:r><a:rPr spc=\"300\"/><a:t>     </a:t></a:r></a:p></p:txBody></p:sp>"
    );
    let shapes = [Shape {
        spid: 7,
        shape_type: 202,
        rect: [1, 2, 3, 4],
        props: with_copy(&copy("shapeXml", &xml, &[], &[])),
        text: Some(Arc::new(Text {
            text_type: 4,
            chars: "older".encode_utf16().collect(),
            ..Text::default()
        })),
        ..Shape::default()
    }];
    let written = |altered: u16| {
        let style = MasterStyle {
            levels: vec![(Para::default(), Chars::default())],
            altered,
        };
        let styles = [(4, Arc::new(style))];
        let listed = Listed::default();
        let cx = Context {
            styles: &styles,
            ..listed.context(1 << 20)
        };
        let mut out = String::new();
        let mut numbers = shape_numbers(&shapes);
        write_shapes(&mut out, &shapes, &cx, &mut Rels::default(), &mut numbers);
        out
    };
    let (taken, left) = (written(0), written(1));
    assert!(
        taken.contains("older") && taken.contains(" spc=\"300\""),
        "{taken}"
    );
    assert!(left.contains("older") && !left.contains(" spc="), "{left}");
}

#[test]
fn a_copy_that_holds_no_text_styles_is_not_read() {
    assert!(read("<p:txStyles").is_none());
    let lost = format!(
        "<p:txStyles {MAIN}><p:titleStyle><a:lvl1pPr><a:defRPr><a:blipFill><a:blip r:embed=\"rId7\"/></a:blipFill></a:defRPr></a:lvl1pPr></p:titleStyle></p:txStyles>"
    );
    assert!(read(&lost).is_none());
}

/// The levels behind the one level of an older style whose lines begin 100 units in, their first 40.
fn further(looks: &StyleLooks, ty: u16) -> String {
    let para = Para {
        left_margin: Some(100),
        indent: Some(40),
        ..Para::default()
    };
    let style = MasterStyle {
        levels: vec![(para, Chars::default())],
        ..MasterStyle::default()
    };
    let listed = Listed::default();
    further_levels(
        &style,
        looks.looks(ty),
        looks.deeper(ty),
        Kerned::of(ty),
        &listed.context(1 << 20),
        &mut Rels::default(),
    )
}

/// The left margin and the indent of each level of `xml`.
fn places(xml: &str) -> Vec<(&str, &str)> {
    xml.split("<a:lvl")
        .skip(1)
        .map(|level| {
            let stated = |name: &str| {
                let at = level.find(name).map(|at| &level[at + name.len()..]);
                at.and_then(|rest| rest.split('"').next()).unwrap_or("")
            };
            (stated(" marL=\""), stated(" indent=\""))
        })
        .collect()
}

#[test]
fn the_levels_six_to_nine_are_those_of_the_copy() {
    let level = |n: u8| format!("<a:lvl{n}pPr marL=\"{n}\"><a:defRPr sz=\"{n}00\"/></a:lvl{n}pPr>");
    let xml = format!(
        "<p:txStyles {MAIN}><p:bodyStyle>{}{}{}</p:bodyStyle></p:txStyles>",
        level(1),
        level(6),
        level(8)
    );
    let body = further(&read(&xml).unwrap(), 1);
    let own = ("158750", "-95250");
    let expected = [
        own,
        own,
        own,
        own,
        ("6", ""),
        ("1073150", "-95250"),
        ("8", ""),
        ("1987550", "-95250"),
    ];
    assert_eq!(places(&body), expected, "{body}");
    assert!(body.contains("sz=\"600\""), "{body}");
}

#[test]
fn a_master_without_a_copy_has_the_further_levels_of_a_new_presentation() {
    let none = StyleLooks::default();
    let body = further(&none, 1);
    assert_eq!(places(&body)[4..], places(&body_style_levels())[5..]);
    let title = further(&none, 0);
    assert_eq!(places(&title)[3], ("158750", "-95250"));
    assert_eq!(places(&title)[7], ("1987550", "-95250"));
    let other = none.other();
    assert_eq!(places(&other).len(), 9);
    assert_eq!(places(&other)[0], ("0", ""));
    assert_eq!(places(&other)[8], ("3657600", ""));
    assert!(other.contains("sz=\"1800\""), "{other}");
    assert!(further(&none, 2).contains("sz=\"1200\""));
}

/// The texts that are no title and no body take the copy's style as it stands.
#[test]
fn the_style_of_the_other_texts_is_the_copys_alone() {
    let level = |n: u8| format!("<a:lvl{n}pPr algn=\"ctr\"><a:defRPr sz=\"{n}00\"/></a:lvl{n}pPr>");
    let read = |levels: &str| {
        read(&format!(
            "<p:txStyles {MAIN}><p:otherStyle><a:defPPr/>{levels}</p:otherStyle></p:txStyles>"
        ))
        .unwrap()
        .other()
    };
    let two = level(1) + &level(9);
    assert_eq!(read(&two), two);
    assert_eq!(read(""), "");
}

#[test]
fn a_further_level_longer_than_a_look_or_with_a_lost_picture_leaves_the_older_styles() {
    let styles = |level: &str| {
        read(&format!(
            "<p:txStyles {MAIN}><p:bodyStyle><a:lvl6pPr>{level}</a:lvl6pPr></p:bodyStyle></p:txStyles>"
        ))
    };
    let tabs = |n: usize| {
        format!(
            "<a:tabLst>{}</a:tabLst>",
            "<a:tab pos=\"914400\"/>".repeat(n)
        )
    };
    assert!(styles(&tabs(32)).is_some());
    assert!(styles(&tabs(LOOK / 16)).is_none());
    assert!(styles("<a:buBlip><a:blip r:embed=\"rId7\"/></a:buBlip>").is_none());
}
