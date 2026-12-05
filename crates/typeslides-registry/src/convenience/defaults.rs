//! The geometry an authored element that states none is written with.

use std::collections::BTreeMap;

use typecore_registry::node::Prop;

/// A shape or a picture that is no placeholder and states no geometry takes a rectangle, and a
/// connector a line: PowerPoint 16.114 draws neither the fill, the line nor the picture of a
/// shape or picture that has none, and asks to repair a deck whose connector has none
/// (`testing/powerpoint-probes/path-validity`, `geometry-pic-none`, `geometry-sp-none` and
/// `geometry-cxn-none`), while a placeholder draws the geometry it inherits. A picture that plays
/// a media file keeps none, as PowerPoint writes it (`testing/powerpoint-probes/clipboard`), and a
/// shape whose properties come as a child element states them there. It is the writer's default
/// for authored modules only: an imported module writes the package's own elements, a few of
/// which (PowerPoint saved a picture with none) state no geometry.
pub(crate) fn authored_defaults(ct: &str, props: &mut BTreeMap<String, Prop>) {
    let (nv, preset) = match ct {
        "p:CT_Shape" => ("nvSpPr", "rect"),
        "p:CT_Picture" => ("nvPicPr", "rect"),
        "p:CT_Connector" => ("nvCxnSpPr", "line"),
        _ => return,
    };
    let object = |props: &BTreeMap<String, Prop>, key: &str| match props.get(key) {
        Some(Prop::Object(o)) => Some(o.clone()),
        _ => None,
    };
    let non_visual = object(props, nv).and_then(|nv| object(&nv, "nvPr"));
    let placeholder = non_visual
        .as_ref()
        .is_some_and(|nv_pr| nv_pr.contains_key("ph"));
    let media = non_visual.as_ref().is_some_and(|nv_pr| {
        [
            "videoFile",
            "audioFile",
            "wavAudioFile",
            "audioCd",
            "quickTimeFile",
        ]
        .iter()
        .any(|file| nv_pr.contains_key(*file))
    });
    if placeholder || media {
        return;
    }
    let entry = props
        .entry("spPr".to_string())
        .or_insert_with(|| Prop::Object(BTreeMap::new()));
    // An empty `p:spPr` is stated as `true`.
    if matches!(entry, Prop::Bool(true)) {
        *entry = Prop::Object(BTreeMap::new());
    }
    let Prop::Object(sp_pr) = entry else {
        return;
    };
    if sp_pr.contains_key("prstGeom") || sp_pr.contains_key("custGeom") {
        return;
    }
    sp_pr.insert(
        "prstGeom".to_string(),
        Prop::Object(BTreeMap::from([
            ("prst".to_string(), Prop::String(preset.to_string())),
            ("avLst".to_string(), Prop::Bool(true)),
        ])),
    );
}
