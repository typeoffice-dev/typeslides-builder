use super::*;
use crate::disassemble;
use typeslides_model::deck::{
    Master, SLIDE_RELATIONSHIP, SMART_TAGS_RELATIONSHIP, TAGS_RELATIONSHIP,
};
use typeslides_model::names::{c_nv_pr, c_nv_pr_mut};
use typeslides_model::page_master::{default_handout_master_of, default_notes_master_of};

#[test]
fn relationship_parts_sit_beside_their_source() {
    assert_eq!(
        rels_name("ppt/slides/slide1.xml"),
        "ppt/slides/_rels/slide1.xml.rels"
    );
    assert_eq!(
        rels_name("ppt/presentation.xml"),
        "ppt/_rels/presentation.xml.rels"
    );
}

#[test]
fn a_product_kind_writes_the_relationship_type_it_holds() {
    assert_eq!(
        rel_type(RelKind::Product("http://example.com/relationships/x")),
        "http://example.com/relationships/x"
    );
    assert_eq!(rel_type(SLIDE_RELATIONSHIP), rel::SLIDE);
    assert_eq!(rel_type(TAGS_RELATIONSHIP), rel::TAGS);
    assert_eq!(rel_type(SMART_TAGS_RELATIONSHIP), rel::SMART_TAGS);
}

#[test]
fn every_picture_format_layout_sizes_has_a_content_type() {
    for ext in [
        "png", "jpg", "jpeg", "gif", "bmp", "tif", "tiff", "svg", "emf", "wmf", "webp",
    ] {
        assert!(file_content_type(ext).is_some(), "{ext}");
    }
    assert_eq!(file_content_type("webp"), Some("image/webp"));
}

#[test]
fn targets_are_relative_to_the_source_part() {
    assert_eq!(
        relative("ppt/slides/slide1.xml", "ppt/media/image1.png"),
        "../media/image1.png"
    );
    assert_eq!(
        relative("ppt/presentation.xml", "ppt/slides/slide2.xml"),
        "slides/slide2.xml"
    );
    assert_eq!(
        relative("ppt/slides/slide1.xml", "ppt/slides/slide2.xml"),
        "slide2.xml"
    );
}

#[test]
fn an_element_of_a_page_master_without_a_name_is_named_as_powerpoint_names_one() {
    /// Takes the names of the elements of `c_sld` out.
    fn unname(c_sld: &mut Option<Box<p::CommonSlideData>>) {
        let tree = c_sld.as_deref_mut().and_then(|c| c.sp_tree.as_deref_mut());
        for child in &mut tree.expect("a shape tree").choice {
            c_nv_pr_mut(child).expect("its properties").name = None;
        }
    }
    fn names(c_sld: Option<&p::CommonSlideData>) -> Vec<String> {
        let tree = c_sld.and_then(|c| c.sp_tree.as_deref());
        tree.expect("a shape tree")
            .choice
            .iter()
            .map(|child| {
                c_nv_pr(child)
                    .and_then(|c| c.name.clone())
                    .unwrap_or_default()
            })
            .collect()
    }

    let mut deck = Deck {
        masters: vec![Master::default()],
        ..Deck::default()
    };
    let mut notes = default_notes_master_of(&deck).expect("a notes master");
    let mut handout = default_handout_master_of(&deck).expect("a handout master");
    unname(&mut notes.master.c_sld);
    unname(&mut handout.master.c_sld);
    deck.notes_master = Some(notes);
    deck.handout_master = Some(handout);
    let back = disassemble(&assemble(&deck).expect("the package"))
        .expect("the deck")
        .deck;
    let notes = back.notes_master.expect("a notes master").master;
    assert_eq!(
        names(notes.c_sld.as_deref()),
        [
            "Header Placeholder 1",
            "Date Placeholder 2",
            "Slide Image Placeholder 3",
            "Notes Placeholder 4",
            "Footer Placeholder 5",
            "Slide Number Placeholder 6",
        ]
    );
    let handout = back.handout_master.expect("a handout master").master;
    assert_eq!(
        names(handout.c_sld.as_deref()),
        [
            "Header Placeholder 1",
            "Date Placeholder 2",
            "Footer Placeholder 3",
            "Slide Number Placeholder 4",
        ]
    );
}
