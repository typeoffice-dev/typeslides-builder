//! How elements a type holds in more than one form are read into components and written
//! back: two variants of one type in a shape tree, alternate content among the shapes it
//! sits between, a simple element carrying an attribute, and one element name several
//! types share.

use std::collections::BTreeMap;

use typecore_registry::{Child, Code, Node, Prop};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::Registry;

const NS: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#;

const TREE_PROPS: &str =
    r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"#;

fn ink_rels() -> BTreeMap<String, Prop> {
    BTreeMap::from([("rId1".to_string(), Prop::String("ink/a.xml".into()))])
}

fn components(node: &Node) -> Vec<&str> {
    node.children
        .iter()
        .filter_map(|c| match c {
            Child::Node(n) => Some(n.component.as_str()),
            Child::Text(_) => None,
        })
        .collect()
}

/// Where each of `names` first occurs in `xml`, in the order given.
fn positions(xml: &str, names: &[&str]) -> Vec<usize> {
    names
        .iter()
        .map(|n| {
            xml.find(n)
                .unwrap_or_else(|| panic!("{n} missing from {xml}"))
        })
        .collect()
}

#[test]
fn a_content_part_child_writes_the_shape_trees_own_element() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let tree = Node::new("Group")
        .child(Node::new("ContentPart").prop("rId", Prop::String("ink/a.xml".into())));
    let (xml, _) = registry
        .xml_from_node("p:CT_GroupShape", "p:spTree", &tree)
        .unwrap();
    assert!(xml.contains("<p:contentPart "), "{xml}");
    assert!(!xml.contains("<p14:contentPart"), "{xml}");
}

#[test]
fn a_p14_content_part_comes_back_as_its_variant_prop() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let xml = format!(r#"<p:spTree {NS}>{TREE_PROPS}<p14:contentPart r:id="rId1"/></p:spTree>"#);
    let (node, problems) = registry
        .node_from_xml("p:CT_GroupShape", &xml, &ink_rels())
        .unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    assert!(node.props.contains_key("contentPart14"), "{node:?}");
    assert!(!components(&node).contains(&"ContentPart"), "{node:?}");
    let (written, _) = registry
        .xml_from_node("p:CT_GroupShape", "p:spTree", &node)
        .unwrap();
    assert!(written.contains("<p14:contentPart "), "{written}");
    assert!(!written.contains("<p:contentPart"), "{written}");
}

#[test]
fn alternate_content_keeps_its_place_among_shapes() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let shape = |id: u32, name: &str| {
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp>"#
        )
    };
    let xml = format!(
        r#"<p:spTree {NS}>{TREE_PROPS}{}<mc:AlternateContent><mc:Choice Requires="p14"><p:contentPart r:id="rId1"/></mc:Choice><mc:Fallback/></mc:AlternateContent>{}</p:spTree>"#,
        shape(2, "Before"),
        shape(3, "After")
    );
    let (node, problems) = registry
        .node_from_xml("p:CT_GroupShape", &xml, &ink_rels())
        .unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(
        components(&node),
        ["Shape", "AlternateContent", "Shape"],
        "{node:?}"
    );
    let (written, _) = registry
        .xml_from_node("p:CT_GroupShape", "p:spTree", &node)
        .unwrap();
    let at = positions(&written, &["Before", "<mc:AlternateContent", "After"]);
    assert!(at[0] < at[1] && at[1] < at[2], "{written}");
}

/// `cx:binCount`, `cx:binSize` and `cx:axisId` hold their value in a `val` attribute in what
/// PowerPoint writes and opens (`testing/powerpoint-probes/chartex-simple-forms`): either form
/// reads into the prop, and the prop is written in the `val` form.
#[test]
fn a_simple_element_holding_its_value_in_val_reads_either_form_and_writes_val() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let cx = r#"xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex""#;
    for (form, xml, prop, value, written) in [
        (
            "val",
            r#"<cx:binCount val="5"/>"#,
            "binCount",
            5.0,
            r#"<cx:binCount val="5"/>"#,
        ),
        (
            "text",
            r#"<cx:binCount>5</cx:binCount>"#,
            "binCount",
            5.0,
            r#"<cx:binCount val="5"/>"#,
        ),
        (
            "val",
            r#"<cx:binSize val="2.5"/>"#,
            "binSize",
            2.5,
            r#"<cx:binSize val="2.5"/>"#,
        ),
        (
            "text",
            r#"<cx:binSize>10</cx:binSize>"#,
            "binSize",
            10.0,
            r#"<cx:binSize val="10"/>"#,
        ),
    ] {
        let binning = format!(r#"<cx:binning {cx}>{xml}</cx:binning>"#);
        let read = registry
            .node_from_xml_preserving("cx:CT_Binning", &binning, &BTreeMap::new(), 1)
            .unwrap();
        assert_eq!(
            read.node.props.get(prop),
            Some(&Prop::Number(value)),
            "{form}: {:?}",
            read.node
        );
        assert!(read.preserved.is_empty(), "{form}: {:?}", read.preserved);
        let (out, _) = registry
            .xml_from_node("cx:CT_Binning", "cx:binning", &read.node)
            .unwrap();
        assert!(out.contains(written), "{form}: {out}");
    }

    let series = format!(
        r#"<cx:series {cx} layoutId="paretoLine"><cx:axisId val="2"/><cx:axisId>3</cx:axisId></cx:series>"#
    );
    let read = registry
        .node_from_xml_preserving("cx:CT_Series", &series, &BTreeMap::new(), 1)
        .unwrap();
    assert!(read.preserved.is_empty(), "{:?}", read.preserved);
    let (out, _) = registry
        .xml_from_node("cx:CT_Series", "cx:series", &read.node)
        .unwrap();
    assert!(
        out.contains(r#"<cx:axisId val="2"/><cx:axisId val="3"/>"#),
        "{out}"
    );
}

/// A simple element holding its value as text, carrying an attribute the schema does not
/// declare, is kept as written: reading the attribute would be a guess.
#[test]
fn a_text_simple_element_carrying_an_attribute_is_kept_as_written() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let cx = r#"xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex""#;
    let attributed = format!(r#"<cx:dataLabels {cx}><cx:separator val=", "/></cx:dataLabels>"#);
    let read = registry
        .node_from_xml_preserving("cx:CT_DataLabels", &attributed, &BTreeMap::new(), 1)
        .unwrap();
    assert!(
        !read.node.props.contains_key("separator"),
        "{:?}",
        read.node
    );
    assert_eq!(read.preserved.len(), 1, "{:?}", read.node);
    assert!(
        read.preserved[0].xml.contains(r#"val=", ""#),
        "{:?}",
        read.preserved
    );
}

const M: &str = r#"xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math""#;

#[test]
fn arguments_of_one_type_fill_their_fields_in_schema_order() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let fraction = format!(
        r#"<m:f {M}><m:num><m:r><m:t>one</m:t></m:r></m:num><m:den><m:r><m:t>two</m:t></m:r></m:den></m:f>"#
    );
    let (node, problems) = registry
        .node_from_xml("m:CT_F", &fraction, &BTreeMap::new())
        .unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    let (written, _) = registry.xml_from_node("m:CT_F", "m:f", &node).unwrap();
    let at = positions(&written, &["<m:num>", "one", "<m:den>", "two"]);
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{written}");

    // An empty degree is a prop, so the one argument node is the radicand.
    let radical = format!(r#"<m:rad {M}><m:deg/><m:e><m:r><m:t>x</m:t></m:r></m:e></m:rad>"#);
    let (node, _) = registry
        .node_from_xml("m:CT_Rad", &radical, &BTreeMap::new())
        .unwrap();
    let (written, _) = registry.xml_from_node("m:CT_Rad", "m:rad", &node).unwrap();
    let at = positions(&written, &["<m:deg/>", "<m:e>", ">x<"]);
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{written}");
}

#[test]
fn fewer_arguments_than_fields_stay_ambiguous() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let one = Node::new("F").child(Node::new("OMathArg").child(Node::new("MR")));
    let found = registry.xml_from_node("m:CT_F", "m:f", &one).unwrap_err();
    let ambiguous = found
        .iter()
        .find(|f| f.message.contains("ambiguous"))
        .unwrap_or_else(|| panic!("{found:?}"));
    assert_eq!(ambiguous.code, Code::ChildAmbiguous);
    assert_eq!(
        ambiguous.expected,
        vec!["m:num", "m:den"],
        "the fields it could fill"
    );
}

#[test]
fn an_argument_the_source_leaves_out_is_written_empty_in_its_place() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    for (fraction, order) in [
        (
            format!(r#"<m:f {M}><m:num><m:r><m:t>one</m:t></m:r></m:num></m:f>"#),
            ["<m:num>", "one", "<m:den/>"],
        ),
        (
            format!(r#"<m:f {M}><m:den><m:r><m:t>two</m:t></m:r></m:den></m:f>"#),
            ["<m:num/>", "<m:den>", "two"],
        ),
    ] {
        let (node, problems) = registry
            .node_from_xml("m:CT_F", &fraction, &BTreeMap::new())
            .unwrap();
        assert_eq!(problems.len(), 1, "{problems:?}");
        let (written, _) = registry
            .xml_from_node("m:CT_F", "m:f", &node)
            .unwrap_or_else(|f| panic!("{fraction}: {f:?}"));
        let at = positions(&written, &order);
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{written}");
    }
}

#[test]
fn an_element_name_several_types_share_reads_as_the_type_its_child_names() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let xml = concat!(
        r#"<c:ext xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" "#,
        r#"xmlns:c16="http://schemas.microsoft.com/office/drawing/2014/chart" uri="u">"#,
        r#"<c16:filteredLitCache><c16:numCache><c:ptCount val="1"/></c16:numCache></c16:filteredLitCache></c:ext>"#,
    );
    let (node, problems) = registry
        .node_from_xml("c:CT_Extension", xml, &BTreeMap::new())
        .unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    assert!(
        node.props.contains_key("numFilteredLiteralCache"),
        "{node:?}"
    );
    let (written, _) = registry
        .xml_from_node("c:CT_Extension", "c:ext", &node)
        .unwrap();
    assert!(
        written.contains("<c16:filteredLitCache><c16:numCache><c:ptCount val=\"1\"/></c16:numCache></c16:filteredLitCache>"),
        "{written}"
    );
}
