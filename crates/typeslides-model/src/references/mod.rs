//! Link integrity of shape references: an element that names a shape of its part (an
//! animation's target, a build entry, a connector's end) names a shape the part has. The
//! elements and attributes come from the component definitions (`typeslides-registry`
//! generates `generated.rs`).

mod generated;
mod slide_jumps;

use std::collections::HashSet;

use typecore_model::references::{Dangling, dangling_in};

pub use generated::SHAPE_REFERENCES;
pub use slide_jumps::{UnlinkedJump, unlinked_slide_jumps};

/// Every shape reference of a part's XML whose id no shape of the part has, in document order
/// ([`dangling_in`] with [`SHAPE_REFERENCES`]): a shape states its id in its `p:cNvPr`, a content
/// part in its `p14:cNvPr`.
pub fn dangling(xml: &str) -> Vec<Dangling> {
    let mut left = dangling_in(xml, "<p:cNvPr ", SHAPE_REFERENCES);
    if !left.is_empty() {
        let content_parts = ids_of_content_parts(xml);
        left.retain(|reference| !content_parts.contains(reference.id.as_str()));
    }
    left
}

/// The ids the content parts of a part's XML state, read in one pass.
fn ids_of_content_parts(xml: &str) -> HashSet<&str> {
    xml.split("<p14:cNvPr ")
        .skip(1)
        .flat_map(|tag| {
            tag[..tag.find('>').unwrap_or(tag.len())]
                .split_whitespace()
                .filter_map(|attribute| {
                    attribute
                        .trim_end_matches('/')
                        .strip_prefix("id=\"")?
                        .strip_suffix('"')
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fmt::Write;
    use std::hint::black_box;
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn a_reference_to_an_id_the_part_lacks_is_dangling() {
        let xml = r#"<p:sld><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/></p:nvGrpSpPr><p:sp><p:nvSpPr><p:cNvPr id="2" name="a"/></p:nvSpPr></p:sp><p:cxnSp><p:nvCxnSpPr><p:cNvPr id="3" name=""/><p:cNvCxnSpPr><a:stCxn id="2" idx="1"/><a:endCxn id="9" idx="0"/></p:cNvCxnSpPr></p:nvCxnSpPr></p:cxnSp></p:spTree></p:cSld><p:timing><p:tnLst><p:par><p:spTgt spid="2"/><p:spTgt spid="7"/></p:par></p:tnLst><p:bldLst><p:bldP spid="2" grpId="0"/></p:bldLst></p:timing></p:sld>"#;
        let found = dangling(xml);
        assert_eq!(
            found
                .iter()
                .map(|d| (d.element, d.attribute, d.id.as_str()))
                .collect::<Vec<_>>(),
            [("a:endCxn", "id", "9"), ("p:spTgt", "spid", "7")]
        );
    }

    #[test]
    fn a_reference_to_a_vml_shape_names_no_shape_of_the_part_and_is_not_dangling() {
        let xml = r#"<p:sld><p:cSld><p:spTree><p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="3" name="Object"/></p:nvGraphicFramePr><a:graphic><a:graphicData><p:oleObj spid="_x0000_s1026" name="Object"/><p:oleObj spid="8" name="Object"/></a:graphicData></a:graphic></p:graphicFrame></p:spTree></p:cSld></p:sld>"#;
        let found = dangling(xml);
        assert_eq!(
            found
                .iter()
                .map(|d| (d.element, d.attribute, d.id.as_str()))
                .collect::<Vec<_>>(),
            [("p:oleObj", "spid", "8")]
        );
    }

    #[test]
    fn a_reference_to_a_content_part_names_a_shape_of_the_part() {
        let xml = r#"<p:sld><p:cSld><p:spTree><p:contentPart r:id="rId2"><p14:nvContentPartPr><p14:cNvPr id="4" name="Ink"/></p14:nvContentPartPr></p:contentPart></p:spTree></p:cSld><p:timing><p:spTgt spid="4"/><p:spTgt spid="5"/></p:timing></p:sld>"#;
        let found: Vec<String> = dangling(xml).into_iter().map(|d| d.id).collect();
        assert_eq!(found, ["5"]);
    }

    #[test]
    fn a_name_that_holds_an_id_is_no_id_of_a_content_part() {
        let xml = r#"<p:sld><p14:cNvPr id="4" name="Ink"/><p14:cNvPr id="" name="id=6"/><p:spTgt spid="4"/><p:spTgt spid="6"/><p:spTgt spid="Ink"/></p:sld>"#;
        let found: Vec<String> = dangling(xml).into_iter().map(|d| d.id).collect();
        assert_eq!(found, ["6", "Ink"]);
    }

    /// The shortest of three readings of a slide with `count` ink parts and twice as many
    /// references, every second of which names no shape.
    fn time_of_reading(count: u32) -> Duration {
        let mut xml = String::from("<p:sld>");
        for n in 0..count {
            write!(
                xml,
                r#"<p14:cNvPr id="{n}" name="Ink"/><p:spTgt spid="{n}"/><p:spTgt spid="{}"/>"#,
                count + n
            )
            .expect("a string takes what is written to it");
        }
        xml.push_str("</p:sld>");
        (0..3)
            .map(|_| {
                let at = Instant::now();
                assert_eq!(black_box(dangling(&xml)).len(), count as usize);
                at.elapsed()
            })
            .min()
            .unwrap_or_default()
    }

    #[test]
    fn references_that_name_no_shape_do_not_each_read_the_part_again() {
        // Three times as much takes three times as long, where a reading per reference takes nine.
        // The least of all rounds is compared: a busy machine only adds to a time.
        let mut least = [Duration::MAX; 2];
        for _ in 0..5 {
            least = [
                least[0].min(time_of_reading(1000)),
                least[1].min(time_of_reading(3000)),
            ];
            if least[1] < least[0] * 5 {
                return;
            }
        }
        panic!(
            "three times as many references took {:?} after {:?}",
            least[1], least[0]
        );
    }

    #[test]
    fn the_rules_name_every_element_that_names_a_shape() {
        for rule in [
            ("a:stCxn", "id"),
            ("a:endCxn", "id"),
            ("p:spTgt", "spid"),
            ("p:bldP", "spid"),
            ("p:subSp", "spid"),
            ("p:inkTgt", "spid"),
            ("p:control", "spid"),
            ("p:oleObj", "spid"),
            ("p14:bmkTgt", "spid"),
            ("a14:cameraTool", "spid"),
        ] {
            assert!(SHAPE_REFERENCES.contains(&rule), "{rule:?}");
        }
    }
}
