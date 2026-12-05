//! Link integrity of shape references: an element that names a shape of its part (an
//! animation's target, a build entry, a connector's end) names a shape the part has. The
//! elements and attributes come from the component definitions (`typeslides-registry`
//! generates `generated.rs`).

mod generated;
mod slide_jumps;

use typecore_model::references::{Dangling, dangling_in};

pub use generated::SHAPE_REFERENCES;
pub use slide_jumps::{UnlinkedJump, unlinked_slide_jumps};

/// Every shape reference of a part's XML whose id no `p:cNvPr` of the part has, in
/// document order ([`dangling_in`] with [`SHAPE_REFERENCES`]).
pub fn dangling(xml: &str) -> Vec<Dangling> {
    dangling_in(xml, "<p:cNvPr ", SHAPE_REFERENCES)
}

#[cfg(test)]
mod tests {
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
