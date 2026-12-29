//! What stands in for a choice whose content the package lacks, and the pictures table styles name.

use typecore_model::relationship::RelTarget;
use typeslides_pptx::{disassemble, read};

use super::{Change, SHOWS, SLIDE, changed, dangling, deck, on_the_slide, text, written};
use crate::package_files::edited;

/// A choice that holds nothing but ink the package lacks.
pub(super) const LOST_INK: &str = concat!(
    "<mc:Choice xmlns:p14=\"http://schemas.microsoft.com/office/powerpoint/2010/main\" Requires=\"p14\">",
    "<p:contentPart p14:bwMode=\"auto\" r:id=\"rIdInk\"><p14:nvContentPartPr>",
    "<p14:cNvPr id=\"95\" name=\"Lost ink\"/><p14:cNvContentPartPr/><p14:nvPr/></p14:nvContentPartPr>",
    "<p14:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"9\" cy=\"9\"/></p14:xfrm></p:contentPart></mc:Choice>",
);

pub(super) const COMPATIBILITY: &str =
    "xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\"";

pub(super) const STAND_IN: &str = concat!(
    "<p:sp><p:nvSpPr><p:cNvPr id=\"97\" name=\"Stands in\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>",
    "<p:spPr/></p:sp>",
);

/// Lost ink with `held` in its place for an application that cannot show it. What it holds takes
/// the prefix `x` for a namespace of its own. The tags around it name what the package lacks too.
fn ink_or(held: &str) -> String {
    let names = "r:id=\"rIdNone\"";
    format!(
        "<mc:AlternateContent {COMPATIBILITY} {names}>{LOST_INK}<mc:Fallback xmlns=\"\" xmlns:x=\"urn:around\" {names}>{held}</mc:Fallback></mc:AlternateContent>"
    )
}

#[test]
fn what_stands_in_for_lost_content_reads_whatever_it_declares_and_names() {
    let declared = STAND_IN.replacen("<p:sp>", &format!("<p:sp {COMPATIBILITY}>"), 1);
    let mark = "<x:mark r:embed=\"rIdMark\" xmlns:x=\"urn:example\" of=\"1\"/>";
    let commented = mark.replace("/>", "><!-- <x:in r:id=\"rIdNone\"/> --></x:mark>");
    for held in [
        STAND_IN.to_string(),
        declared,
        // Ink in the place of ink.
        ink_or(STAND_IN),
        // An element whose first attribute names what the package lacks as well.
        format!("{mark}{STAND_IN}"),
        // A comment that reads like such an element.
        format!("{commented}{STAND_IN}"),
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
        assert_eq!(marks.len(), usize::from(held.contains("<x:mark ")), "{xml}");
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

/// A branch of an `mc:AlternateContent`: whether it is a choice, or the fallback, and whether the
/// package lacks what it holds.
type Branch = (bool, bool);

const BRANCHES: [Branch; 4] = [(true, false), (true, true), (false, false), (false, true)];

/// The branches `order` one after another, each with a shape named `name` and its place, or with
/// lost ink.
fn alternate(name: &str, order: &[Branch]) -> String {
    let requires =
        "xmlns:p14=\"http://schemas.microsoft.com/office/powerpoint/2010/main\" Requires=\"p14\"";
    let branch = |(at, (is_choice, is_lost)): (usize, &Branch)| {
        let shape = STAND_IN.replacen("Stands in", &format!("{name} {at}"), 1);
        match (is_choice, is_lost) {
            (true, true) => LOST_INK.to_string(),
            (true, false) => format!("<mc:Choice {requires}>{shape}</mc:Choice>"),
            (false, true) => LOST_INK
                .replace("mc:Choice", "mc:Fallback")
                .replace(" Requires=\"p14\"", ""),
            (false, false) => format!("<mc:Fallback>{shape}</mc:Fallback>"),
        }
    };
    let held: String = order.iter().enumerate().map(branch).collect();
    format!("<mc:AlternateContent {COMPATIBILITY}>{held}</mc:AlternateContent>")
}

/// What is lost goes with its branch, and what the fallback holds stands in where no choice is
/// left. Branches in another order than the standard's (ECMA-376 Part 3: the choices, then the
/// fallback) read as well, whatever stays of them.
#[test]
fn what_is_left_of_the_branches_reads_in_whatever_order_they_stand() {
    let longer = |orders: &[Vec<Branch>]| -> Vec<Vec<Branch>> {
        let with = |order: &Vec<Branch>| BRANCHES.map(|branch| [&order[..], &[branch]].concat());
        orders.iter().flat_map(with).collect()
    };
    let one = longer(&[Vec::new()]);
    let two = longer(&one);
    let three = longer(&two);
    let is_standard = |order: &Vec<Branch>| {
        let choices = order.iter().take_while(|(is_choice, _)| *is_choice);
        let choices = choices.count();
        choices > 0 && order.len() <= choices + 1
    };
    let orders = [one, two, three].concat();
    let (standard, others): (Vec<_>, Vec<_>) = orders.into_iter().partition(is_standard);
    assert_eq!((standard.len(), others.len()), (26, 58));

    // Each stands on the slide, and once more in a fallback that stands in itself.
    let slide = |orders: &[Vec<Branch>]| {
        let named = orders.iter().enumerate();
        let held = named.map(|(i, order)| alternate(&format!("Shape {i}"), order));
        let held: String = held.collect();
        let within = ink_or(&held.replace("Shape ", "Within "));
        let ends = format!("{held}{within}</p:spTree>");
        let back = changed(SHOWS, &[(SLIDE, "</p:spTree>", &ends)]);
        let package = written(&back);
        let mut left = dangling(&package);
        left.retain(|line| !line.contains(": a:hlink"));
        assert_eq!(left, [""; 0]);
        (on_the_slide(&back), text(&package, SLIDE))
    };
    let (names, xml) = slide(&standard);
    for of in ["Shape", "Within"] {
        for (i, order) in standard.iter().enumerate() {
            let of = format!("{of} {i} ");
            let left: Vec<&String> = names.iter().filter(|name| name.starts_with(&of)).collect();
            let stay = (0..order.len()).filter(|at| !order[*at].1);
            let stay: Vec<String> = stay.map(|at| format!("{of}{at}")).collect();
            assert_eq!(left, Vec::from_iter(&stay), "{order:?}");
        }
    }
    let with_choice = |order: &&Vec<Branch>| order.contains(&(true, false));
    let alternates = 2 * standard.iter().filter(with_choice).count();
    assert_eq!(xml.matches("<mc:AlternateContent").count(), alternates);
    slide(&others);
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

/// The pictures of the table styles are read and written with them. A fill whose picture or whose
/// relationship the package lacks stays and names nothing, as PowerPoint 16.114 leaves it.
#[test]
fn the_pictures_of_the_table_styles_stay_and_a_lost_one_is_told() {
    let image = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
    let lost = format!("{STYLES}: a relationship to {PICTURE}, which the package lacks");
    let lacking = format!(
        "{STYLES}: r:embed of a:blip: it names the relationship \"rId1\", which the part lacks"
    );
    for (relationship, picture, told) in [
        (true, true, None),
        (true, false, Some(&lost)),
        (false, false, Some(&lacking)),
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
        assert_eq!(Vec::from_iter(&back.dropped), Vec::from_iter(told));
        let held = back.deck.table_styles_rels.iter().map(|rel| {
            let RelTarget::Asset(path) = &rel.target else {
                panic!("a file of the deck: {rel:?}");
            };
            back.deck.assets.load(path).unwrap().to_vec()
        });
        let pictures: Vec<Vec<u8>> = held.collect();
        assert_eq!(
            pictures,
            Vec::from_iter(picture.then(|| b"a picture".to_vec()))
        );

        let package = written(&back);
        let styles = text(&package, STYLES);
        assert!(styles.contains("styleName=\"Pictured\""), "{styles}");
        assert_eq!(
            styles.contains("<a:blip r:embed=\"rId1\"/>"),
            picture,
            "{styles}"
        );
        let again = disassemble(&package).unwrap();
        assert_eq!(again.dropped, [""; 0]);
        assert_eq!(again.deck.table_styles, back.deck.table_styles);
        assert_eq!(again.deck.table_styles_rels.len(), pictures.len());
    }
    let unchanged: [Change<'_>; 0] = [];
    assert_eq!(changed(SHOWS, &unchanged).dropped, [""; 0]);
}
