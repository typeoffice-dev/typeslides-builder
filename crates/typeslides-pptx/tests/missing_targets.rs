//! A relationship to a part the package lacks is dropped, and the attribute that names it
//! goes with it: the written part names no relationship it does not have.

use std::path::Path;

use typeslides_pptx::{disassemble, read};

/// A Zenodo deck relates a slide's SVG picture to `ppt/slides/NULL`, which the package does
/// not hold, and names that relationship in an `asvg:svgBlip`.
#[test]
fn an_attribute_naming_a_relationship_to_a_missing_part_is_left_out() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/zenodo/5535654-OEGlobal-Public.pptx");
    let read_back = disassemble(&read(&std::fs::read(path).unwrap()).unwrap()).unwrap();
    assert_eq!(
        read_back.dropped,
        vec!["ppt/slides/slide19.xml: a relationship to ppt/slides/NULL, which the package lacks"]
    );
    let slide = read_back
        .deck
        .slides
        .iter()
        .find(|s| s.key == "slide19")
        .expect("slide19");
    let xml = typecore_ooxml::write_fragment(&slide.slide, "p:sld");
    assert!(xml.contains("<asvg:svgBlip"), "{xml}");
    for id in xml
        .split(" r:")
        .skip(1)
        .filter_map(|t| t.split("=\"").nth(1)?.split('"').next())
        // `r:id=""`, as a click action that jumps within the show writes it, names nothing.
        .filter(|id| !id.is_empty())
    {
        assert!(
            slide.rels.iter().any(|r| r.id == id),
            "{id} names no relationship of the slide"
        );
    }
}
