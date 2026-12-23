//! Link integrity of shape references: an element that names a shape of its part (an
//! animation's target, a build entry, a connector's end) names a shape the part has. The
//! elements and attributes come from the component definitions (`typeslides-registry`
//! generates `generated.rs`).

mod generated;
mod slide_jumps;

use typecore_model::references::{Dangling, dangling_in};

pub use generated::SHAPE_REFERENCES;
pub use slide_jumps::{UnlinkedJump, unlinked_slide_jumps};

/// Every shape reference of a part's XML whose id no shape of the part has, in document order
/// ([`dangling_in`] with [`SHAPE_REFERENCES`]): a shape states its id in its `p:cNvPr`, a content
/// part in its `p14:cNvPr`.
pub fn dangling(xml: &str) -> Vec<Dangling> {
    let of_a_content_part = |id: &str| {
        let stated = format!("id=\"{id}\"");
        xml.split("<p14:cNvPr ").skip(1).any(|tag| {
            let tag = &tag[..tag.find('>').unwrap_or(tag.len())];
            tag.split_whitespace()
                .any(|attribute| attribute.trim_end_matches('/') == stated)
        })
    };
    dangling_in(xml, "<p:cNvPr ", SHAPE_REFERENCES)
        .into_iter()
        .filter(|reference| !of_a_content_part(&reference.id))
        .collect()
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
    fn a_reference_to_a_content_part_names_a_shape_of_the_part() {
        let xml = r#"<p:sld><p:cSld><p:spTree><p:contentPart r:id="rId2"><p14:nvContentPartPr><p14:cNvPr id="4" name="Ink"/></p14:nvContentPartPr></p:contentPart></p:spTree></p:cSld><p:timing><p:spTgt spid="4"/><p:spTgt spid="5"/></p:timing></p:sld>"#;
        let found: Vec<String> = dangling(xml).into_iter().map(|d| d.id).collect();
        assert_eq!(found, ["5"]);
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
