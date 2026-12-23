//! The emphases and the motion path: each writes the time node PowerPoint 16.114 wrote for the same
//! effect (`testing/powerpoint-probes/effect-options`), and reads back from it.

use super::text_builds::{filled, read_from};
use super::*;

/// The element of `xml` that starts at `at`, to its end.
fn element(xml: &str, at: usize) -> &str {
    let name_end = xml[at..].find([' ', '>', '/']).expect("a name ends") + at;
    let (open, close) = (&xml[at..name_end], format!("</{}>", &xml[at + 1..name_end]));
    let (mut depth, mut from) = (0, at);
    loop {
        let next_open = xml[from..].find(open).map(|i| i + from);
        let next_close = xml[from..]
            .find(&close)
            .map(|i| i + from)
            .unwrap_or(xml.len());
        match next_open.filter(|i| *i < next_close) {
            Some(i) => {
                let end = xml[i..].find('>').expect("a tag ends") + i;
                if !xml[..end].ends_with('/') {
                    depth += 1;
                } else if depth == 0 {
                    return &xml[at..=end];
                }
                from = end + 1;
            }
            None => {
                depth -= 1;
                from = next_close + close.len();
                if depth == 0 {
                    return &xml[at..from];
                }
            }
        }
    }
}

/// The time node of the call's one effect on a filled shape with text, the shape numbered 2, and
/// the slide's build list.
fn node_of(component: &str, props: &[(&str, Prop)]) -> (String, String) {
    let shapes = [filled("box", &[(0.0, "One point")])];
    let call = animate(vec![effect(component, props)]);
    let xml = written(&shapes, &call, None).unwrap_or_else(|f| panic!("{f:?}"));
    let shape = quoted(&xml, "<p:cNvPr id=\"")[1].to_string();
    let xml = xml.replace(&format!("spid=\"{shape}\""), "spid=\"2\"");
    let at = xml.find("presetID").expect("an effect");
    let at = xml[..at].rfind("<p:cTn ").expect("its time node");
    let list = xml
        .find("<p:bldLst>")
        .map_or(String::new(), |at| element(&xml, at).to_string());
    (element(&xml, at).to_string(), list)
}

const ON_BOX: &str = r#"<p:tgtEl><p:spTgt spid="2"/></p:tgtEl>"#;
const START: &str = r#"<p:stCondLst><p:cond delay="0"/></p:stCondLst>"#;

/// A behaviour's common part: its time node numbered `id`, its target and the attributes.
fn common(id: u32, settings: &str, timing: &str, attributes: &[&str]) -> String {
    let names: String = attributes
        .iter()
        .map(|name| format!("<p:attrName>{name}</p:attrName>"))
        .collect();
    let names = match attributes {
        [] => names,
        _ => format!("<p:attrNameLst>{names}</p:attrNameLst>"),
    };
    format!(r#"<p:cBhvr{settings}><p:cTn id="{id}" {timing}/>{ON_BOX}{names}</p:cBhvr>"#)
}

const HELD: &str = r#"dur="2000" fill="hold""#;
const WHOLE_SHAPE: &str = r#"<p:bldLst><p:bldP spid="2" grpId="0" animBg="1"/></p:bldLst>"#;

#[test]
fn a_spin_turns_by_the_angle_it_states() {
    let form = |by: &str| {
        format!(
            r#"<p:cTn id="5" presetID="8" presetClass="emph" presetSubtype="0" fill="hold" grpId="0" nodeType="clickEffect">{START}<p:childTnLst><p:animRot by="{by}">{}</p:animRot></p:childTnLst></p:cTn>"#,
            common(6, "", HELD, &["r"])
        )
    };
    let (node, list) = node_of("Spin", &[]);
    assert_eq!(node, form("21600000"));
    assert_eq!(list, WHOLE_SHAPE);
    let (node, _) = node_of("Spin", &[("by", "-180deg".into())]);
    assert_eq!(node, form("-10800000"));
}

#[test]
fn a_target_grows_to_the_size_stated_on_each_side() {
    let form = |x: u32, y: u32| {
        format!(
            r#"<p:cTn id="5" presetID="6" presetClass="emph" presetSubtype="0" fill="hold" grpId="0" nodeType="clickEffect">{START}<p:childTnLst><p:animScale>{}<p:by x="{x}" y="{y}"/></p:animScale></p:childTnLst></p:cTn>"#,
            common(6, "", HELD, &[])
        )
    };
    assert_eq!(node_of("GrowShrink", &[]).0, form(150_000, 150_000));
    let sides = object([("width", "120%".into())]);
    assert_eq!(
        node_of("GrowShrink", &[("size", sides)]).0,
        form(120_000, 100_000)
    );
}

#[test]
fn a_target_passes_through_the_sizes_listed_at_their_moments() {
    let key = |at: &str, size: &str| object([("at", at.into()), ("size", size.into())]);
    let sizes = Prop::List(vec![
        key("0%", "100%"),
        key("50%", "115%"),
        key("100%", "80%"),
    ]);
    let (node, _) = node_of("GrowShrink", &[("size", sizes)]);
    let anim = |id: u32, attr: &str| {
        let key = |at: u32, value: &str| {
            format!(r#"<p:tav tm="{at}"><p:val><p:strVal val="{value}"/></p:val></p:tav>"#)
        };
        format!(
            r#"<p:anim calcmode="lin" valueType="num">{}<p:tavLst>{}{}{}</p:tavLst></p:anim>"#,
            common(id, "", HELD, &[attr]),
            key(0, &format!("#{attr}")),
            key(50_000, &format!("#{attr}*1.15")),
            key(100_000, &format!("#{attr}*0.8")),
        )
    };
    assert_eq!(
        node,
        format!(
            r#"<p:cTn id="5" presetID="0" presetClass="emph" presetSubtype="0" fill="hold" grpId="0" nodeType="clickEffect">{START}<p:childTnLst>{}{}</p:childTnLst></p:cTn>"#,
            anim(6, "ppt_w"),
            anim(7, "ppt_h"),
        )
    );
}

#[test]
fn a_transparency_lasts_until_the_slide_ends_or_for_its_duration() {
    let form = |timing: &str, end: &str, shown: &str| {
        format!(
            r#"<p:cTn id="5" presetID="9" presetClass="emph" presetSubtype="0"{end} grpId="0" nodeType="clickEffect">{START}<p:childTnLst><p:set>{}<p:to><p:strVal val="{shown}"/></p:to></p:set><p:animEffect filter="image" prLst="opacity: {shown}">{}</p:animEffect></p:childTnLst></p:cTn>"#,
            common(6, "", timing, &["style.opacity"]),
            common(7, r#" rctx="IE""#, timing, &[]),
        )
    };
    assert_eq!(
        node_of("Transparency", &[]).0,
        form(r#"dur="indefinite""#, "", "0.5")
    );
    let props = [
        ("amount", "75%".into()),
        ("duration", n(3.0)),
        ("rewind", Prop::Bool(true)),
    ];
    assert_eq!(
        node_of("Transparency", &props).0,
        form(r#"dur="3000""#, r#" fill="remove""#, "0.25")
    );
}

#[test]
fn a_colour_change_of_the_shape_is_on_no_build_list_and_one_of_its_text_leaves_the_background() {
    let recolor = |attr: &str, settings: &str| {
        format!(
            r#"<p:animClr clrSpc="rgb" dir="cw">{}<p:to><a:schemeClr val="accent2"/></p:to></p:animClr>"#,
            common(6, settings, HELD, &[attr])
        )
    };
    let set = |id: u32, attr: &str, value: &str| {
        format!(
            r#"<p:set>{}<p:to><p:strVal val="{value}"/></p:to></p:set>"#,
            common(id, "", HELD, &[attr])
        )
    };
    let form = |preset: u32, group: &str, behaviours: String| {
        format!(
            r#"<p:cTn id="5" presetID="{preset}" presetClass="emph" presetSubtype="2" fill="hold"{group} nodeType="clickEffect">{START}<p:childTnLst>{behaviours}</p:childTnLst></p:cTn>"#
        )
    };
    let fill =
        recolor("fillcolor", "") + &set(7, "fill.type", "solid") + &set(8, "fill.on", "true");
    assert_eq!(
        node_of("FillColor", &[]),
        (form(1, "", fill), String::new())
    );
    let line = recolor("stroke.color", "") + &set(7, "stroke.on", "true");
    assert_eq!(
        node_of("LineColor", &[]),
        (form(7, "", line), String::new())
    );
    assert_eq!(
        node_of("FontColor", &[]),
        (
            form(
                3,
                r#" grpId="0""#,
                recolor("style.color", r#" override="childStyle""#)
            ),
            r#"<p:bldLst><p:bldP spid="2" grpId="0"/></p:bldLst>"#.to_string()
        )
    );
}

#[test]
fn a_target_moves_along_the_path_its_effect_states() {
    let form = |preset: u32, path: &str, ease: &str| {
        format!(
            r#"<p:cTn id="5" presetID="{preset}" presetClass="path" presetSubtype="0"{ease} fill="hold" grpId="0" nodeType="clickEffect">{START}<p:childTnLst><p:animMotion origin="layout" path="{path}" pathEditMode="relative" ptsTypes="">{}</p:animMotion></p:childTnLst></p:cTn>"#,
            common(6, "", HELD, &["ppt_x", "ppt_y"])
        )
    };
    let eased = r#" accel="50000" decel="50000""#;
    assert_eq!(
        node_of("MotionPath", &[]).0,
        form(42, "M 0 0 L 0 0.25 E", eased)
    );
    let left = "M 0 0 L -0.25 0 E";
    assert_eq!(
        node_of("MotionPath", &[("path", left.into()), ("preset", n(35.0))]).0,
        form(35, left, eased)
    );
    assert_eq!(
        node_of(
            "MotionPath",
            &[
                ("path", left.into()),
                ("accel", "0%".into()),
                ("decel", "0%".into())
            ]
        )
        .0,
        form(0, left, "")
    );
}

#[test]
fn a_value_an_emphasis_or_a_path_cannot_play_is_refused() {
    let key = |at: &str| object([("at", at.into()), ("size", "100%".into())]);
    for (component, props, named) in [
        ("Spin", vec![("by", n(90.0))], "by is an angle"),
        ("GrowShrink", vec![("size", n(1.5))], "size is a percent"),
        ("GrowShrink", vec![("size", "-20%".into())], "at least 0%"),
        (
            "GrowShrink",
            vec![("size", Prop::List(vec![key("0%")]))],
            "at least two keys",
        ),
        (
            "GrowShrink",
            vec![("size", Prop::List(vec![key("50%"), key("20%")]))],
            "in the order",
        ),
        (
            "Transparency",
            vec![("amount", "120%".into())],
            "between 0% and 100%",
        ),
        ("FillColor", vec![("color", n(3.0))], "colo"),
        ("FillColor", vec![("build", "word".into())], "no prop build"),
        ("MotionPath", vec![("path", "M 0 0 Q 1 1".into())], "path"),
        (
            "MotionPath",
            vec![("marks", object([("angle", n(45.0))]))],
            "marks is { points, angle, center }",
        ),
        ("Fade", vec![("by", "90deg".into())], "no prop by"),
    ] {
        let call = animate(vec![effect(component, &props)]);
        let message = match registry().expand(&call) {
            Ok(_) => panic!("{component} {props:?} is written"),
            Err(f) => f.to_string(),
        };
        assert!(message.contains(named), "{component} {props:?}: {message}");
    }
}

#[test]
fn an_emphasis_and_a_path_read_back_from_the_timing_they_write() {
    let key = |at: &str, size: &str| object([("at", at.into()), ("size", size.into())]);
    let shapes = [filled("box", &[(0.0, "One point")])];
    for (component, props) in [
        ("Spin", vec![]),
        ("Spin", vec![("by", "-90deg".into()), ("repeat", n(2.0))]),
        ("GrowShrink", vec![("size", "80%".into())]),
        (
            "GrowShrink",
            vec![("size", object([("height", "50%".into())]))],
        ),
        (
            "GrowShrink",
            vec![(
                "size",
                Prop::List(vec![
                    key("0%", "100%"),
                    key("40%", "115%"),
                    key("100%", "100%"),
                ]),
            )],
        ),
        ("Transparency", vec![]),
        (
            "Transparency",
            vec![("amount", "30%".into()), ("duration", n(1.5))],
        ),
        ("FillColor", vec![]),
        (
            "FillColor",
            vec![
                ("color", "#C00000".into()),
                ("rewind", Prop::Bool(true)),
                ("start", "withPrevious".into()),
            ],
        ),
        (
            "LineColor",
            vec![("color", object([("scheme", "accent4".into())]))],
        ),
        (
            "FontColor",
            vec![("color", "#00B050".into()), ("build", "letter".into())],
        ),
        ("MotionPath", vec![]),
        (
            "MotionPath",
            vec![
                ("path", "M 0 0 C 0.05 -0.1 0.2 -0.1 0.25 0 E".into()),
                ("delay", n(0.4)),
                ("autoReverse", Prop::Bool(true)),
            ],
        ),
        (
            "MotionPath",
            vec![
                ("path", "M 0 0 L 0.25 0 E".into()),
                ("preset", n(63.0)),
                ("accel", "0%".into()),
                (
                    "marks",
                    object([
                        ("points", "AA".into()),
                        ("angle", "-45deg".into()),
                        (
                            "center",
                            object([("x", "12.5%".into()), ("y", "0%".into())]),
                        ),
                    ]),
                ),
            ],
        ),
    ] {
        let call = animate(vec![effect(component, &props)]);
        assert_eq!(
            read_from(&shapes, &call, None),
            call,
            "{component} {props:?}"
        );
    }
}
