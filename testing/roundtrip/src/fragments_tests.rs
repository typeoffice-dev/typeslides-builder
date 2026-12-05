//! The opaque fragments a deck keeps are counted by namespace, and those that are a child row of
//! the coverage table are the ones that fail a run.

use std::collections::BTreeSet;

use typeslides_pptx::{Content, Package, Part, Root};

use crate::fragments::{child_rows, count_by_namespace, in_rows, of_package};

const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

fn package_of(qname: &str, xml: &str) -> Package {
    let root = Root::read(qname, xml.as_bytes()).expect("a typed root").expect("a readable part");
    Package {
        parts: vec![Part { name: "ppt/part1.xml".into(), content: Content::Typed { prolog: String::new(), root } }],
        strict: false,
        findings: Vec::new(),
    }
}

fn tag_list(children: &str) -> Package {
    package_of("p:tagLst", &format!(r#"<p:tagLst xmlns:p="{P}">{children}</p:tagLst>"#))
}

fn rows(pairs: &[(&str, &str)]) -> BTreeSet<(String, String)> {
    pairs.iter().map(|(o, x)| ((*o).to_string(), (*x).to_string())).collect()
}

#[test]
fn a_child_no_type_declares_is_a_fragment_with_its_namespace_part_and_owner() {
    let found = of_package(&tag_list(r#"<p:tag name="a" val="b"/><p:bogus/>"#));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].namespace.as_str(), found[0].local.as_str()), ("p", "bogus"));
    assert_eq!((found[0].part.as_str(), found[0].owner), ("ppt/part1.xml", "p:CT_TagList"));
}

#[test]
fn a_fragment_that_is_a_row_of_the_table_is_one_the_model_does_not_read() {
    let found = of_package(&tag_list(r#"<p:bogus/><p:other/>"#));
    let table = rows(&[("p:CT_TagList", "p:bogus")]);
    let unread = in_rows(&found, &table);
    assert_eq!(unread.len(), 1);
    assert_eq!(unread[0].local, "bogus");
}

#[test]
fn a_fragment_at_a_position_no_schema_declares_is_counted_and_fails_nothing() {
    let found = of_package(&tag_list(r#"<p:bogus/><x:foreign xmlns:x="urn:x"/>"#));
    assert_eq!(count_by_namespace(&found).get("urn:x"), Some(&1), "{found:?}");
    // The same element name under another type, and the same type with another element, are no row.
    let table = rows(&[("p:CT_Other", "p:bogus"), ("p:CT_TagList", "p:tag")]);
    assert!(in_rows(&found, &table).is_empty());
}

#[test]
fn a_declared_child_is_no_fragment() {
    assert!(of_package(&tag_list(r#"<p:tag name="a" val="b"/>"#)).is_empty());
}

#[test]
fn fragments_are_counted_by_the_namespace_of_their_root_element() {
    let found = of_package(&tag_list(r#"<p:bogus/><x:foreign xmlns:x="urn:x"/><p:other/>"#));
    let counts = count_by_namespace(&found);
    assert_eq!(counts.get("p"), Some(&2), "{counts:?}");
    assert_eq!(counts.get("urn:x"), Some(&1), "{counts:?}");
}

#[test]
fn a_branch_markup_compatibility_does_not_select_is_kept_as_read_and_is_no_fragment() {
    let alternate = format!(
        r#"<mc:AlternateContent xmlns:mc="{MC}" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main">
             <mc:Choice Requires="p14"><p:tag name="a" val="b"/></mc:Choice>
             <mc:Fallback><p:tag name="c" val="d"/></mc:Fallback>
           </mc:AlternateContent>"#
    );
    assert!(of_package(&tag_list(&alternate)).is_empty());
}

#[test]
fn a_declared_simple_element_the_model_keeps_whole_is_a_row_of_the_committed_table() {
    // `a:tableStyleId` is a simple element the schema declares in `a:tblPr`; with an attribute it
    // is kept whole in place, so the model reads none of it.
    let xml = format!(
        r#"<p:sld xmlns:p="{P}" xmlns:a="{A}"><p:cSld><p:spTree>
             <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>
             <p:graphicFrame>
               <p:nvGraphicFramePr><p:cNvPr id="2" name="t"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>
               <p:xfrm><a:off x="0" y="0"/><a:ext cx="1" cy="1"/></p:xfrm>
               <a:graphic><a:graphicData uri="{A}/table">
                 <a:tbl><a:tblPr><a:tableStyleId extra="1">{{5C22544A}}</a:tableStyleId></a:tblPr><a:tblGrid/></a:tbl>
               </a:graphicData></a:graphic>
             </p:graphicFrame>
           </p:spTree></p:cSld></p:sld>"#
    );
    let found = of_package(&package_of("p:sld", &xml));
    assert_eq!(found.len(), 1, "{found:?}");
    let unread = in_rows(&found, &child_rows(include_str!("../../coverage/rows.json")));
    assert_eq!(unread.len(), 1, "{found:?}");
    assert_eq!((unread[0].owner, unread[0].namespace.as_str(), unread[0].local.as_str()), ("a:CT_TableProperties", "a", "tableStyleId"));
}

#[test]
fn the_child_rows_are_the_owner_and_name_of_the_rows_of_kind_child() {
    let json = r#"[
["a14:CT_CameraTool", "a14:extLst", "Child"],
["a14:CT_CameraTool", "spid", "Attribute"],
["p:ST_Direction", "horz", "Token"],
["c:CT_Chart", "c:\"odd\"", "Child"]
]"#;
    assert_eq!(child_rows(json), rows(&[("a14:CT_CameraTool", "a14:extLst"), ("c:CT_Chart", "c:\\\"odd\\\"")]));
}

#[test]
fn every_child_row_of_the_committed_table_names_a_prefix_the_model_knows() {
    let table = child_rows(include_str!("../../coverage/rows.json"));
    assert!(table.len() > 1000, "{}", table.len());
    let unknown: BTreeSet<_> = table
        .iter()
        .filter_map(|(_, xml)| xml.split_once(':').map_or(Some(xml.as_str()), |(prefix, _)| typecore_ooxml::uri_of(prefix).is_none().then_some(prefix)))
        .collect();
    assert!(unknown.is_empty(), "no namespace URI for {unknown:?}, so no fragment could match a row naming them");
}
