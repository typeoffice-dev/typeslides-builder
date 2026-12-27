use super::*;
use crate::binary::body::style_levels;
use crate::binary::levels::further_levels;
use crate::binary::newer::tests::{MAIN, copy};
use crate::binary::record::kind;
use crate::binary::test_records::{Listed, atom};
use crate::binary::text::{Chars, MasterStyle, Para, TextColor};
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

/// The levels of an older style of two levels of 40 points in the colour of titles.
fn written(looks: &[Look]) -> String {
    let letters = Chars {
        size: Some(40),
        color: Some(TextColor::Scheme(3)),
        ..Chars::default()
    };
    let style = MasterStyle {
        levels: vec![(Para::default(), letters); 2],
    };
    let listed = Listed::default();
    style_levels(
        &style,
        looks,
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
    assert_eq!(written(styles.looks(4)), written(&[]));
    assert_eq!(written(styles.looks(7)), written(&[]));
}

#[test]
fn a_level_that_looks_otherwise_was_altered() {
    let styles = styles(&format!("sz=\"2800\">{SHADOW}"));
    assert_eq!(written(styles.looks(0)), written(&[]));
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
    };
    let listed = Listed::default();
    further_levels(
        &style,
        looks.looks(ty),
        looks.deeper(ty),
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
    let other = further(&none, 4);
    assert_eq!(places(&other)[7], ("3657600", ""));
    assert!(other.contains("sz=\"1800\""), "{other}");
    assert!(further(&none, 2).contains("sz=\"1200\""));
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
