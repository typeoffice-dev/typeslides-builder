//! The per-row record judges each row by what the model did with it.

use crate::instance::check;
use crate::rows::{Judged, Record};

const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";

fn presentation(attrs: &str, cy: &str) -> String {
    format!(r#"<p:presentation xmlns:p="{P}" {attrs}><p:notesSz cx="1" cy="{cy}"/></p:presentation>"#)
}

fn judged(record: &Record, owner: &str, xml: &str, kind: &'static str) -> Option<Judged> {
    record.rows.get(&(owner.to_string(), xml.to_string(), kind)).copied()
}

const BOTH: Judged = Judged { read: true, write: true };

#[test]
fn an_attribute_the_model_did_not_read_has_no_read() {
    // `firstSlideNum` is an `xsd:int`: the model keeps the value as read and reads no field.
    let xml = presentation(r#"firstSlideNum="first" rtl="1" conformance="strict""#, "2");
    let mut record = Record::default();
    let problems = check("p:presentation", xml.as_bytes(), xml.as_bytes(), &mut record);
    assert!(problems.iter().any(|p| p.contains("rejected @firstSlideNum")), "{problems:?}");
    assert_eq!(judged(&record, "p:CT_Presentation", "firstSlideNum", "Attribute"), Some(Judged { read: false, write: false }));
    assert_eq!(judged(&record, "p:CT_Presentation", "rtl", "Attribute"), Some(BOTH));
    assert_eq!(judged(&record, "p:CT_Presentation", "conformance", "Attribute"), Some(BOTH));
    assert_eq!(judged(&record, "p:ST_ConformanceClass", "strict", "Token"), Some(BOTH));
    assert_eq!(judged(&record, "p:CT_Presentation", "p:notesSz", "Child"), Some(BOTH));
    assert_eq!(judged(&record, "a:CT_PositiveSize2D", "cx", "Attribute"), Some(BOTH));
    assert_eq!(judged(&record, "p:CT_Presentation", "serverZoom", "Attribute"), None, "no instance held it");
}

#[test]
fn a_value_written_back_differently_has_a_read_and_no_write() {
    let xml = presentation("", "2");
    let expected = presentation("", "3");
    let mut record = Record::default();
    let problems = check("p:presentation", xml.as_bytes(), expected.as_bytes(), &mut record);
    assert!(problems.iter().any(|p| p.contains("differs at") && p.contains("@cy")), "{problems:?}");
    assert_eq!(judged(&record, "a:CT_PositiveSize2D", "cy", "Attribute"), Some(Judged { read: true, write: false }));
    assert_eq!(judged(&record, "a:CT_PositiveSize2D", "cx", "Attribute"), Some(BOTH));
}

#[test]
fn a_row_fails_in_one_instance_and_stays_failed() {
    let mut record = Record::default();
    let bad = presentation(r#"firstSlideNum="first""#, "2");
    let good = presentation(r#"firstSlideNum="3""#, "2");
    check("p:presentation", bad.as_bytes(), bad.as_bytes(), &mut record);
    check("p:presentation", good.as_bytes(), good.as_bytes(), &mut record);
    assert_eq!(judged(&record, "p:CT_Presentation", "firstSlideNum", "Attribute"), Some(Judged { read: false, write: false }));
}

#[test]
fn a_row_missing_from_the_written_xml_has_no_read() {
    use typecore_ooxml::Bound;
    // What a reader that drops `cy` would write: no undeclared or rejected report, and
    // no difference passed in, so only the written tree shows it.
    let a = "http://schemas.openxmlformats.org/drawingml/2006/main";
    let input = typecore_ooxml_compare::parse_exact(format!(r#"<a:ext xmlns:a="{a}" cx="1" cy="2"/>"#).as_bytes()).unwrap();
    let written = typecore_ooxml_compare::parse_exact(format!(r#"<a:ext xmlns:a="{a}" cx="1"/>"#).as_bytes()).unwrap();
    let mut record = Record::default();
    record.add(typecore_model::schema::a::PositiveSize2D::binding(), &input, &written, &[], &crate::rows::Unread::default());
    assert_eq!(judged(&record, "a:CT_PositiveSize2D", "cy", "Attribute"), Some(Judged { read: false, write: false }));
    assert_eq!(judged(&record, "a:CT_PositiveSize2D", "cx", "Attribute"), Some(BOTH));
}

/// A paragraph holding an `mc:AlternateContent` with the given branches.
fn paragraph_with_alternate(branches: &str) -> typecore_ooxml_compare::Element {
    let xml = format!(
        r#"<a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:zz="urn:unmodelled"><mc:AlternateContent>{branches}</mc:AlternateContent></a:p>"#
    );
    typecore_ooxml_compare::parse_exact(xml.as_bytes()).unwrap()
}

#[test]
fn the_selected_choice_of_an_alternate_holds_rows_of_the_parent() {
    use typecore_ooxml::Bound;
    let p = paragraph_with_alternate(r#"<mc:Choice Requires="a14"><a14:m/></mc:Choice><mc:Fallback><a:br/></mc:Fallback>"#);
    let mut record = Record::default();
    record.add(typecore_model::schema::a::TextParagraph::binding(), &p, &p, &[], &crate::rows::Unread::default());
    assert!(record.unresolved.is_empty(), "{:?}", record.unresolved);
    assert_eq!(judged(&record, "a:CT_TextParagraph", "a14:m", "Child"), Some(BOTH));
    assert_eq!(judged(&record, "a:CT_TextParagraph", "a:br", "Child"), None, "the fallback is not selected");
}

#[test]
fn a_choice_requiring_an_unmodelled_prefix_selects_the_fallback() {
    use typecore_ooxml::Bound;
    let p = paragraph_with_alternate(r#"<mc:Choice Requires="zz"><a14:m/></mc:Choice><mc:Fallback><a:br/></mc:Fallback>"#);
    let mut record = Record::default();
    record.add(typecore_model::schema::a::TextParagraph::binding(), &p, &p, &[], &crate::rows::Unread::default());
    assert!(record.unresolved.is_empty(), "{:?}", record.unresolved);
    assert_eq!(judged(&record, "a:CT_TextParagraph", "a:br", "Child"), Some(BOTH));
    assert_eq!(judged(&record, "a:CT_TextParagraph", "a14:m", "Child"), None);
}

#[test]
fn an_alternate_the_model_kept_whole_leaves_its_rows_unread() {
    // The selected choice holds an element `p:CT_Presentation` does not declare, so the
    // reader keeps the whole `mc:AlternateContent` as an opaque child: the `p:notesSz`
    // inside it is held, and not read into a field.
    let mc = "http://schemas.openxmlformats.org/markup-compatibility/2006";
    let p14 = "http://schemas.microsoft.com/office/powerpoint/2010/main";
    let xml = format!(
        r#"<p:presentation xmlns:p="{P}" xmlns:mc="{mc}" xmlns:p14="{p14}"><mc:AlternateContent><mc:Choice Requires="p14"><p:notesSz cx="1" cy="2"/><p:undeclared/></mc:Choice></mc:AlternateContent></p:presentation>"#
    );
    let mut record = Record::default();
    let problems = check("p:presentation", xml.as_bytes(), xml.as_bytes(), &mut record);
    assert!(problems.iter().any(|p| p.contains("opaque") && p.contains("AlternateContent")), "{problems:?}");
    assert_eq!(judged(&record, "p:CT_Presentation", "p:notesSz", "Child"), Some(Judged { read: false, write: false }));
    assert_eq!(judged(&record, "a:CT_PositiveSize2D", "cx", "Attribute"), None, "an opaque child's own rows are not walked");
}

const DGM: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";

#[test]
fn a_union_value_holds_the_token_rows_of_every_member_listing_it() {
    let xml = format!(
        r#"<dgm:layoutDef xmlns:dgm="{DGM}"><dgm:layoutNode><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/></dgm:alg><dgm:choose><dgm:if func="var" arg="dir" op="equ" val="norm"/></dgm:choose></dgm:layoutNode></dgm:layoutDef>"#
    );
    let mut record = Record::default();
    let problems = check("dgm:layoutDef", xml.as_bytes(), xml.as_bytes(), &mut record);
    assert!(problems.is_empty(), "{problems:?}");
    // `fromT` is a token of three members of `dgm:ST_ParameterVal`.
    assert_eq!(judged(&record, "dgm:ST_LinearDirection", "fromT", "Token"), Some(BOTH));
    assert_eq!(judged(&record, "dgm:ST_SecondaryLinearDirection", "fromT", "Token"), Some(BOTH));
    assert_eq!(judged(&record, "dgm:ST_TextDirection", "fromT", "Token"), Some(BOTH));
    assert_eq!(judged(&record, "dgm:ST_VariableType", "dir", "Token"), Some(BOTH));
    assert_eq!(judged(&record, "dgm:ST_Direction", "norm", "Token"), Some(BOTH));
    assert_eq!(judged(&record, "dgm:ST_ArrowheadStyle", "fromT", "Token"), None, "not a token of that member");
}

#[test]
fn a_list_value_holds_the_token_row_of_each_item() {
    let xml = format!(
        r#"<dgm:layoutDef xmlns:dgm="{DGM}"><dgm:layoutNode><dgm:forEach axis="ch des" ptType="node"/></dgm:layoutNode></dgm:layoutDef>"#
    );
    let mut record = Record::default();
    let problems = check("dgm:layoutDef", xml.as_bytes(), xml.as_bytes(), &mut record);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(judged(&record, "dgm:ST_AxisType", "ch", "Token"), Some(BOTH));
    assert_eq!(judged(&record, "dgm:ST_AxisType", "des", "Token"), Some(BOTH));
    assert_eq!(judged(&record, "dgm:ST_AxisType", "ch des", "Token"), None);
}

const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// A slide whose shape tree holds `items` after its required properties.
fn slide(items: &str) -> String {
    format!(
        r#"<p:sld xmlns:p="{P}" xmlns:a="{A}" xmlns:r="{R}"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{items}</p:spTree></p:cSld></p:sld>"#
    )
}

#[test]
fn a_3d_model_in_graphic_data_is_read_into_a_field() {
    let am3d = "http://schemas.microsoft.com/office/drawing/2017/model3d";
    let frame = format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="m"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="0" y="0"/><a:ext cx="1" cy="1"/></p:xfrm><a:graphic><a:graphicData uri="{am3d}"><am3d:model3d xmlns:am3d="{am3d}" r:embed="rId1"/></a:graphicData></a:graphic></p:graphicFrame>"#
    );
    let xml = slide(&frame);
    let mut record = Record::default();
    let problems = check("p:sld", xml.as_bytes(), xml.as_bytes(), &mut record);
    assert!(!problems.iter().any(|p| p.contains("opaque")), "{problems:?}");
    assert_eq!(judged(&record, "am3d:CT_Model3D", "r:embed", "Attribute"), Some(BOTH));
}

#[test]
fn a_content_part_holds_the_row_the_xsd_declares() {
    let xml = slide(r#"<p:contentPart r:id="rId2"/>"#);
    let mut record = Record::default();
    let problems = check("p:sld", xml.as_bytes(), xml.as_bytes(), &mut record);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(judged(&record, "p:CT_Rel", "r:id", "Attribute"), Some(BOTH));
}

#[test]
fn a_right_to_left_run_property_holds_the_row_the_xsd_declares() {
    let sp = r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="t"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:p><a:r><a:rPr><a:rtl val="1"/></a:rPr><a:t>x</a:t></a:r></a:p></p:txBody></p:sp>"#;
    let xml = slide(sp);
    let mut record = Record::default();
    let problems = check("p:sld", xml.as_bytes(), xml.as_bytes(), &mut record);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(judged(&record, "a:CT_Boolean", "val", "Attribute"), Some(BOTH));
}

#[test]
fn a_comment_extension_keeps_its_uri() {
    let p188 = "http://schemas.microsoft.com/office/powerpoint/2018/8/main";
    let xml = format!(
        r#"<p188:cmLst xmlns:p188="{p188}" xmlns:p="{P}" xmlns:a="{A}"><p188:cm id="{{00000000-0000-0000-0000-000000000001}}" authorId="{{00000000-0000-0000-0000-000000000002}}" created="2020-01-01T00:00:00Z"><p188:txBody><a:bodyPr/><a:p/></p188:txBody><p188:extLst><p:ext uri="urn:x"/></p188:extLst></p188:cm></p188:cmLst>"#
    );
    let mut record = Record::default();
    let problems = check("p188:cmLst", xml.as_bytes(), xml.as_bytes(), &mut record);
    assert!(!problems.iter().any(|p| p.contains("@uri")), "{problems:?}");
}

#[test]
fn math_settings_hold_the_rows_the_xsd_declares() {
    let m = "http://schemas.openxmlformats.org/officeDocument/2006/math";
    let xml = format!(r#"<m:mathPr xmlns:m="{m}"><m:mathFont m:val="Cambria Math"/><m:lMargin m:val="1in"/></m:mathPr>"#);
    let expected = format!(r#"<m:mathPr xmlns:m="{m}"><m:mathFont m:val="Cambria Math"/><m:lMargin m:val="1440"/></m:mathPr>"#);
    let mut record = Record::default();
    let problems = check("m:mathPr", xml.as_bytes(), expected.as_bytes(), &mut record);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(judged(&record, "m:CT_String", "m:val", "Attribute"), Some(BOTH));
    assert_eq!(judged(&record, "m:CT_TwipsMeasure", "m:val", "Attribute"), Some(BOTH));
}

#[test]
fn an_element_name_three_types_share_holds_the_rows_of_the_type_its_child_names() {
    let c = "http://schemas.openxmlformats.org/drawingml/2006/chart";
    let c16 = "http://schemas.microsoft.com/office/drawing/2014/chart";
    let sp = format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="t"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/><p:extLst><p:ext uri="urn:x"><c16:filteredLitCache xmlns:c="{c}" xmlns:c16="{c16}"><c16:numCache><c:ptCount val="0"/></c16:numCache></c16:filteredLitCache></p:ext><p:ext uri="urn:y"><c16:filteredLitCache xmlns:c="{c}" xmlns:c16="{c16}"><c16:strCache><c:ptCount val="0"/></c16:strCache></c16:filteredLitCache></p:ext></p:extLst></p:sp>"#
    );
    let xml = slide(&sp);
    let mut record = Record::default();
    let problems = check("p:sld", xml.as_bytes(), xml.as_bytes(), &mut record);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(judged(&record, "c16:CT_NumFilteredLiteralCache", "c16:numCache", "Child"), Some(BOTH));
    assert_eq!(judged(&record, "c16:CT_StrFilteredLiteralCache", "c16:strCache", "Child"), Some(BOTH));
    assert_eq!(judged(&record, "c16:CT_MultiLvlStrFilteredLiteralCache", "c16:multiLvlStrCache", "Child"), None);
}
