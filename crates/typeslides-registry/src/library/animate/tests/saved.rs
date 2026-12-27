//! A timing a bookmark starts effects of goes in the alternate content PowerPoint saves it in and
//! comes back from it as the timing.

use std::collections::BTreeMap;

use typecore_registry::node::{Child, Node};

use super::super::saved::{alternate, field};
use super::registry;

const NAMESPACES: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main""#;

const SHAPES: &str = r#"<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>"#;

/// The fade of shape `shape` in the build group `group`, its time nodes numbered from `first`.
fn fade(first: u32, shape: u32, group: u32, node_type: &str) -> String {
    let [set, animated] = [first + 1, first + 2];
    let aim = format!(r#"<p:tgtEl><p:spTgt spid="{shape}"/></p:tgtEl>"#);
    let start = r#"<p:stCondLst><p:cond delay="0"/></p:stCondLst>"#;
    format!(
        r#"<p:par><p:cTn id="{first}" presetID="10" presetClass="entr" presetSubtype="0" fill="hold" grpId="{group}" nodeType="{node_type}">{start}<p:childTnLst><p:set><p:cBhvr><p:cTn id="{set}" dur="1" fill="hold">{start}</p:cTn>{aim}<p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set><p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="{animated}" dur="500"/>{aim}</p:cBhvr></p:animEffect></p:childTnLst></p:cTn></p:par>"#
    )
}

/// The main sequence, whose one effect starts with the slide.
fn main_sequence() -> String {
    let slide = |event: &str| {
        format!(r#"<p:cond evt="{event}" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond>"#)
    };
    format!(
        r#"<p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst><p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/><p:cond evt="onBegin" delay="0"><p:tn val="2"/></p:cond></p:stCondLst><p:childTnLst><p:par><p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:prevCondLst>{}</p:prevCondLst><p:nextCondLst>{}</p:nextCondLst></p:seq>"#,
        fade(5, 3, 0, "afterEffect"),
        slide("onPrev"),
        slide("onNext"),
    )
}

/// The node that plays the sound of shape 4.
const SOUND: &str = r#"<p:audio><p:cMediaNode vol="80000"><p:cTn id="8" fill="hold" display="0"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:endCondLst><p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst></p:cTn><p:tgtEl><p:spTgt spid="4"/></p:tgtEl></p:cMediaNode></p:audio>"#;

/// The sequence the condition with `event` and `target` starts.
fn started(event: &str, target: &str) -> String {
    let cond = format!(r#"<p:cond evt="{event}" delay="0"><p:tgtEl>{target}</p:tgtEl></p:cond>"#);
    let start = r#"<p:stCondLst><p:cond delay="0"/></p:stCondLst>"#;
    format!(
        r#"<p:seq concurrent="1" nextAc="seek"><p:cTn id="9" restart="whenNotActive" fill="hold" evtFilter="cancelBubble" nodeType="interactiveSeq"><p:stCondLst>{cond}</p:stCondLst><p:endSync evt="end" delay="0"><p:rtn val="all"/></p:endSync><p:childTnLst><p:par><p:cTn id="10" fill="hold">{start}<p:childTnLst><p:par><p:cTn id="11" fill="hold">{start}<p:childTnLst>{}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:nextCondLst>{cond}</p:nextCondLst></p:seq>"#,
        fade(12, 2, 0, "clickEffect"),
    )
}

fn by_the_bookmark() -> String {
    started(
        "onMediaBookmark",
        r#"<p14:bmkTgt spid="4" bmkName="Here"/>"#,
    )
}

/// A timing whose root plays `nodes`, with the builds of the shapes `built`.
fn timing(nodes: &str, built: &[u32]) -> String {
    let builds: String = built
        .iter()
        .map(|shape| format!(r#"<p:bldP spid="{shape}" grpId="0" animBg="1"/>"#))
        .collect();
    let list = match builds.is_empty() {
        true => String::new(),
        false => format!("<p:bldLst>{builds}</p:bldLst>"),
    };
    format!(
        r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>{nodes}</p:childTnLst></p:cTn></p:par></p:tnLst>{list}</p:timing>"#
    )
}

fn in_branches(choice: &str, fallback: &str) -> String {
    format!(
        r#"<mc:AlternateContent><mc:Choice Requires="p14">{choice}</mc:Choice><mc:Fallback>{fallback}</mc:Fallback></mc:AlternateContent>"#
    )
}

fn slide(own: &str) -> String {
    format!("<p:sld {NAMESPACES}>{SHAPES}{own}</p:sld>")
}

fn read(own: &str) -> Node {
    let (node, problems) = registry()
        .node_from_xml("p:CT_Slide", &slide(own), &BTreeMap::new())
        .unwrap();
    assert_eq!(problems, Vec::<String>::new());
    node
}

/// The slide with its timing in the form a deck is written in.
fn written(mut node: Node) -> String {
    let timing = node.props.remove("timing").expect("a timing");
    let ty = registry().type_of("p:CT_Slide").unwrap();
    assert_eq!(field(&ty).as_deref(), Some("timing"));
    let form = alternate("timing", &timing).expect("a bookmark starts an effect");
    node.children.push(Child::from(form));
    let written = registry().xml_from_node("p:CT_Slide", "p:sld", &node);
    written.unwrap_or_else(|f| panic!("{f:?}")).0
}

/// The branches of the alternate content in `xml`.
fn branches(xml: &str) -> [String; 2] {
    ["mc:Choice", "mc:Fallback"].map(|name| {
        let start = xml.find(&format!("<{name}")).expect(name);
        let inner = start + xml[start..].find('>').unwrap() + 1;
        let end = xml.find(&format!("</{name}>")).expect(name);
        xml[inner..end].to_string()
    })
}

/// What PowerPoint 16.114 saved for an effect set to play at a bookmark of the slide's sound.
#[test]
fn a_timing_with_a_bookmarks_effects_falls_back_to_the_rest() {
    let all = format!("{}{SOUND}{}", main_sequence(), by_the_bookmark());
    let choice = timing(&all, &[2, 3]);
    let fallback = timing(&format!("{}{SOUND}", main_sequence()), &[3]);
    let node = read(&in_branches(&choice, &fallback));
    assert!(node.props.contains_key("timing"), "{node:?}");
    assert_eq!(node.props.get("timing"), read(&choice).props.get("timing"));

    let [own, rest] = branches(&written(node));
    assert_eq!(own.matches("<p14:bmkTgt ").count(), 2, "{own}");
    let numbers = |xml: &str| super::quoted(xml, "<p:cTn id=\"").join(" ");
    assert_eq!(numbers(&own), "1 2 3 4 5 6 7 8 9 10 11 12 13 14");
    assert_eq!(numbers(&rest), "1 2 3 4 5 6 7 8");
    assert_eq!(super::quoted(&rest, "<p:bldP spid=\""), ["3"], "{rest}");
}

#[test]
fn a_fallback_without_other_effects_lists_no_builds() {
    let all = format!("{SOUND}{}", by_the_bookmark());
    let node = read(&in_branches(&timing(&all, &[2]), &timing(SOUND, &[])));
    assert!(node.props.contains_key("timing"), "{node:?}");
    let [_, rest] = branches(&written(node));
    assert!(
        rest.contains("<p:audio>") && !rest.contains("bldLst"),
        "{rest}"
    );
}

/// A fallback that is not the one written keeps the alternate content as it was read.
#[test]
fn another_fallback_stays_alternate_content() {
    let all = format!("{}{SOUND}{}", main_sequence(), by_the_bookmark());
    for fallback in [timing(SOUND, &[]), String::new()] {
        let node = read(&in_branches(&timing(&all, &[2, 3]), &fallback));
        assert!(!node.props.contains_key("timing"), "{node:?}");
    }
}

#[test]
fn a_timing_no_bookmark_starts_an_effect_of_is_written_as_it_is() {
    let click = started("onClick", r#"<p:spTgt spid="3"/>"#);
    for nodes in [
        main_sequence(),
        format!("{}{SOUND}{click}", main_sequence()),
    ] {
        let node = read(&timing(&nodes, &[3]));
        assert_eq!(alternate("timing", &node.props["timing"]), None);
    }
}
