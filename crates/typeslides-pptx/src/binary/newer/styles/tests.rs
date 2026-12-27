use super::*;
use crate::binary::body::style_levels;
use crate::binary::newer::tests::{MAIN, copy};
use crate::binary::record::kind;
use crate::binary::test_records::{Listed, atom};
use crate::binary::text::{Chars, MasterStyle, Para, TextColor};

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
