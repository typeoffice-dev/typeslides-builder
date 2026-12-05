use super::*;
use typeslides_model::deck::{SLIDE_RELATIONSHIP, SMART_TAGS_RELATIONSHIP, TAGS_RELATIONSHIP};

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
