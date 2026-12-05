//! A shape's sketched outline (`line.sketch`): the sketch style PowerPoint draws a shape's
//! outline and fill in, written as PowerPoint 16.114 writes a style picked in its format pane
//! (`testing/powerpoint-probes/sketched-outlines`).
//!
//! The line keeps the shape's own geometry in its sketch extension
//! (`a:ln/a:extLst/a:ext/ask:lineSketchStyleProps`) with the seed and the style, and the
//! shape's own properties hold the sketched path, the custom geometry generated from the
//! stored geometry at the shape's size
//! ([`typecore_model::geometry::sketched_geometry`]). The source states the style and the
//! seed, never the path, so a shape written at another size takes the path of that size.
//!
//! Expansion moves the geometry into the extension and leaves in its place a custom geometry
//! whose path list is empty ([`awaits_path`]). The writer replaces it with the path when the
//! shape states its size; the layout replaces it, or the path the writer wrote, when it sets
//! the size (the part plan's `sketches`).

use std::collections::BTreeMap;
#[cfg(test)]
use std::fs;

use typecore_model::geometry::{PICKED_SEED, SKETCH_EXTENSION, sketched_geometry};
use typecore_model::schema::a;
use typecore_ooxml::{Element, write_fragment};
use typeslides_model::read_part;

use super::*;
#[cfg(test)]
use crate::PRESENTATION_COMPONENTS;
use crate::Registry;
// The shared core is what the writing hook is given; the presentation's registry wraps it.
use typecore_registry::Registry as SharedRegistry;
use typecore_registry::diagnostic::ExpectedRange;
use typecore_registry::node::Node;
use typecore_registry::queries::SchemaOnly;

/// Each sketch style by its authored name and the element of `ask:type` that writes it, in
/// the order PowerPoint's format pane lists them (곡선, 자유형, 자유 곡선).
const STYLES: &[(&str, &str)] = &[
    ("curved", "lineSketchCurved"),
    ("freehand", "lineSketchFreehand"),
    ("scribble", "lineSketchScribble"),
];

/// Whether `props` (an element's authored props) ask for a sketched outline.
pub(crate) fn requested(props: &Props) -> bool {
    matches!(props.get("line"), Some(Prop::Object(l)) if l.contains_key("sketch"))
}

/// A `line` value without its `sketch`, and the sketch it states.
pub(super) fn split(value: &Prop) -> (Prop, Option<Prop>) {
    match value {
        Prop::Object(l) if l.contains_key("sketch") => {
            let mut rest = l.clone();
            let sketch = rest.remove("sketch");
            (Prop::Object(rest), sketch)
        }
        _ => (value.clone(), None),
    }
}

/// The custom geometry a sketched shape is written with until its size is known: a path list
/// with no path, which the writer or the layout replaces with the sketched path.
pub(crate) fn awaiting() -> Prop {
    obj(vec![("pathLst", Prop::Bool(true))])
}

/// Whether `geometry` (a `custGeom` value) is the one a sketched shape is written with until
/// its size is known.
pub(crate) fn awaits_path(geometry: &Prop) -> bool {
    *geometry == awaiting()
}

/// The authored name of the sketch style `element` (`lineSketchCurved`) writes.
pub(crate) fn style_name(element: &str) -> Option<&'static str> {
    STYLES.iter().find(|(_, e)| *e == element).map(|(n, _)| *n)
}

/// The element of `ask:type` and the seed a `sketch` value states: a style (`"curved"`,
/// `"freehand"`, `"scribble"`), which takes the seed PowerPoint writes when a style is picked,
/// or `{ style, seed }`.
fn style_and_seed(value: &Prop) -> Result<(&'static str, u32), Problem> {
    let (name, seed) = match value {
        Prop::String(name) => (name.as_str(), None),
        Prop::Object(o) => {
            if let Some(other) = o.keys().find(|k| *k != "style" && *k != "seed") {
                return Err(bad(format!(
                    "a sketch has no {other}: it is a style or {{ style, seed }}"
                )));
            }
            let Some(Prop::String(name)) = o.get("style") else {
                return Err(bad("a sketch object states its style"));
            };
            (name.as_str(), o.get("seed"))
        }
        _ => {
            return Err(bad(
                "a sketch is \"curved\", \"freehand\", \"scribble\" or { style, seed }",
            ));
        }
    };
    let element = STYLES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, e)| *e)
        .ok_or_else(|| {
            Problem::new(Code::EnumInvalid, format!("{name} is not a sketch style"))
                .actual(name)
                .expected(STYLES.iter().map(|(n, _)| *n))
        })?;
    let max = f64::from(u32::MAX);
    let seed = match seed {
        None => PICKED_SEED,
        Some(Prop::Number(n)) if n.fract() == 0.0 && (0.0..=max).contains(n) => *n as u32,
        Some(_) => {
            return Err(Problem::new(
                Code::ValueRange,
                format!("a sketch's seed is a whole number from 0 to {}", u32::MAX),
            )
            .expected_range(ExpectedRange {
                min: Some(0.0),
                max: Some(max),
                unit: None,
            }));
        }
    };
    Ok((element, seed))
}

/// Writes the sketch `value` into `out`, a shape's or a picture's props (`nv` naming their
/// non-visual properties) with its other conveniences resolved: the geometry the element
/// states (by `geometry` or in `spPr`, a rectangle when it states none) goes into the line's
/// sketch extension with the seed and the style, and the element takes the custom geometry
/// that awaits its sketched path. A placeholder stating no geometry is drawn with the one its
/// slide layout or master gives it, which the element does not know: its sketch stores none
/// until the layout stores that geometry (`PartPlan::sketches`). Storing the inherited geometry
/// is this crate's own rule; what PowerPoint stores for such a placeholder was not measured.
///
/// # Errors
///
/// A problem when `value` is no sketch, when the geometry is the `line` preset, for which
/// PowerPoint 16.114 offers no sketch style, and when the line states a sketch already.
pub(super) fn apply(out: &mut Props, value: &Prop, nv: &str) -> Result<(), Problem> {
    let (element, seed) = style_and_seed(value)?;
    let placeholder = matches!(
        out.get(nv),
        Some(Prop::Object(nv)) if matches!(nv.get("nvPr"), Some(Prop::Object(pr)) if pr.contains_key("ph"))
    );
    let sp_pr = out
        .entry("spPr".to_string())
        .or_insert_with(|| Prop::Object(Props::new()));
    if *sp_pr == Prop::Bool(true) {
        *sp_pr = Prop::Object(Props::new());
    }
    let Prop::Object(sp_pr) = sp_pr else {
        return Err(bad("spPr is an object"));
    };
    let stored = match (sp_pr.remove("prstGeom"), sp_pr.remove("custGeom")) {
        (Some(_), Some(_)) => {
            return Err(Problem::new(
                Code::PropConflict,
                "spPr states a preset and a custom geometry",
            ));
        }
        (Some(g), None) => Some(("prstGeom", g)),
        (None, Some(g)) => Some(("custGeom", g)),
        (None, None) if placeholder => None,
        (None, None) => Some((
            "prstGeom",
            obj(vec![("prst", s("rect")), ("avLst", Prop::Bool(true))]),
        )),
    };
    if matches!(&stored, Some(("prstGeom", Prop::Object(g))) if g.get("prst") == Some(&s("line"))) {
        return Err(Problem::new(
            Code::PropConflict,
            "a shape whose geometry is the line preset takes no sketch: PowerPoint 16.114 offers \
             no sketch style for it",
        )
        .actual("line"));
    }
    let mut sketch = vec![
        ("sd", Prop::Number(f64::from(seed))),
        ("type", obj(vec![(element, Prop::Bool(true))])),
    ];
    if let Some(stored) = stored {
        sketch.push(stored);
    }
    let entry = obj(vec![
        ("uri", s(SKETCH_EXTENSION)),
        ("lineSketchStyleProps", obj(sketch)),
    ]);
    let ln = sp_pr
        .entry("ln".to_string())
        .or_insert_with(|| Prop::Object(Props::new()));
    if *ln == Prop::Bool(true) {
        *ln = Prop::Object(Props::new());
    }
    let Prop::Object(ln) = ln else {
        return Err(bad("a sketched shape's line is an object"));
    };
    let ext_lst = ln
        .entry("extLst".to_string())
        .or_insert_with(|| Prop::Object(Props::new()));
    if *ext_lst == Prop::Bool(true) {
        *ext_lst = Prop::Object(Props::new());
    }
    let Prop::Object(ext_lst) = ext_lst else {
        return Err(bad("the line's extLst is an object"));
    };
    let exts = match ext_lst.remove("ext") {
        None => Vec::new(),
        Some(Prop::List(exts)) => exts,
        Some(one @ Prop::Object(_)) => vec![one],
        Some(_) => return Err(bad("the line's extLst.ext is a list of extensions")),
    };
    if exts
        .iter()
        .any(|e| matches!(e, Prop::Object(o) if o.get("uri") == Some(&s(SKETCH_EXTENSION))))
    {
        return Err(Problem::new(
            Code::PropConflict,
            "the line states its sketch extension already; give sketch once",
        ));
    }
    let mut exts = exts;
    exts.push(entry);
    ext_lst.insert("ext".into(), Prop::List(exts));
    sp_pr.insert("custGeom".into(), awaiting());
    Ok(())
}

/// What a sketched shape's custom geometry is written as.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SketchPath {
    /// The sketched path at the size the shape states, as the custom geometry's props.
    Path(Prop),
    /// The shape states no size: the layout sets it, or the shape takes it from its slide
    /// layout.
    Unsized,
    /// The shape states a width or a height of zero, at which no sketched path is written:
    /// its guides divide by the size.
    Empty,
}

/// The width and height `properties` state, in EMU.
fn size(properties: &a::ShapeProperties) -> Option<(i64, i64)> {
    let ext = properties.xfrm.as_deref()?.ext.as_deref()?;
    Some((ext.cx.map_or(0, |v| v.0), ext.cy.map_or(0, |v| v.0)))
}

/// `props` written as an element `qname` of type `ct` and read back as the model reads it.
fn as_model<T: Element>(
    registry: &SharedRegistry,
    ct: &str,
    qname: &str,
    props: Props,
) -> Result<T, String> {
    let mut node = Node::new(registry.component_name(ct));
    node.props = props;
    let (xml, _) = registry
        .xml_from_node_with(&SchemaOnly(registry), ct, qname, &node)
        .map_err(|findings| {
            findings
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        })?;
    read_part(xml.as_bytes()).map_err(|e| e.to_string())
}

/// What of a shape's expanded `spPr` props its sketched path is made from, in the model:
/// its frame, whether it states no fill, and its line's extensions. The rest (a picture
/// fill and its relationship, effects) does not change the path.
fn sketch_properties(
    registry: &SharedRegistry,
    sp_pr: &Props,
) -> Result<a::ShapeProperties, String> {
    let mut props = Props::new();
    for key in ["xfrm", "noFill"] {
        if let Some(v) = sp_pr.get(key) {
            props.insert(key.into(), v.clone());
        }
    }
    if let Some(Prop::Object(ln)) = sp_pr.get("ln")
        && let Some(ext_lst) = ln.get("extLst")
    {
        props.insert("ln".into(), obj(vec![("extLst", ext_lst.clone())]));
    }
    as_model(registry, "a:CT_ShapeProperties", "p:spPr", props)
}

/// The custom geometry a shape whose expanded `spPr` props are `sp_pr` is written with
/// for its line's sketch, at the size it states.
///
/// # Errors
///
/// What the props could not be written or read as, or that the sketch stores no
/// geometry.
pub(crate) fn sketch_path(registry: &SharedRegistry, sp_pr: &Props) -> Result<SketchPath, String> {
    let properties = sketch_properties(registry, sp_pr)?;
    let Some((width, height)) = size(&properties) else {
        return Ok(SketchPath::Unsized);
    };
    if width == 0 || height == 0 {
        return Ok(SketchPath::Empty);
    }
    let geometry =
        sketched_geometry(&properties, width, height).map_err(|refusal| refusal.to_string())?;
    let xml = write_fragment(&geometry, "a:custGeom");
    let (node, problems) =
        registry.node_from_xml("a:CT_CustomGeometry2D", &xml, &BTreeMap::new())?;
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    Ok(SketchPath::Path(if node.props.is_empty() {
        Prop::Bool(true)
    } else {
        Prop::Object(node.props)
    }))
}

impl Registry {
    /// Whether the custom geometry `sp_pr` (a shape's `spPr` props) states is the sketched
    /// path its line's sketch makes at the size it states, as a shape PowerPoint saved with a
    /// sketch style holds it: compared in the model, whatever form the props state it in.
    pub(crate) fn holds_sketched_path(&self, sp_pr: &Props) -> bool {
        let written = match sp_pr.get("custGeom") {
            Some(Prop::Object(o)) => o.clone(),
            Some(Prop::Bool(true)) => Props::new(),
            _ => return false,
        };
        let Ok(properties) = sketch_properties(self, sp_pr) else {
            return false;
        };
        let Some((width, height)) = size(&properties).filter(|(w, h)| *w > 0 && *h > 0) else {
            return false;
        };
        // A sketch the generator refuses (a size or a stored geometry past its bounds) keeps
        // its schema props.
        let Ok(generated) = sketched_geometry(&properties, width, height) else {
            return false;
        };
        as_model::<a::CustomGeometry2D>(self, "a:CT_CustomGeometry2D", "a:custGeom", written)
            .is_ok_and(|written| written == generated)
    }
}

/// The geometry a shape's `spPr` props `sp_pr` store in their line's sketch extension, by the
/// prop that writes it (`prstGeom` or `custGeom`).
fn stored(sp_pr: &Props) -> Option<(&'static str, Prop)> {
    let Some(Prop::Object(ln)) = sp_pr.get("ln") else {
        return None;
    };
    let Some(Prop::Object(ext_lst)) = ln.get("extLst") else {
        return None;
    };
    let Some(Prop::List(exts)) = ext_lst.get("ext") else {
        return None;
    };
    exts.iter().find_map(|e| {
        let Prop::Object(e) = e else { return None };
        if e.get("uri") != Some(&s(SKETCH_EXTENSION)) {
            return None;
        }
        let Some(Prop::Object(props)) = e.get("lineSketchStyleProps") else {
            return None;
        };
        ["prstGeom", "custGeom"]
            .into_iter()
            .find_map(|name| props.get(name).map(|g| (name, g.clone())))
    })
}

/// Writes into `expanded` (a shape's or a picture's props, its conveniences resolved) the
/// sketched path in place of the custom geometry expansion left for it, when the element
/// states its size and its sketch stores a geometry. An element stating no size keeps it for
/// the layout, as do a placeholder whose sketch stores no geometry yet and a shape whose height
/// the build sets from its text (`fits_text`), which states a height of zero until then. Any
/// other element stating no width or no height holds the geometry its sketch stores
/// ([`typecore_model::geometry::sketched_own_geometry`], this crate's own rule).
///
/// # Errors
///
/// A problem when the path cannot be made.
pub(crate) fn write_path(
    registry: &SharedRegistry,
    expanded: &mut Props,
    fits_text: bool,
) -> Result<(), Problem> {
    let Some(Prop::Object(sp_pr)) = expanded.get_mut("spPr") else {
        return Ok(());
    };
    // A placeholder's sketch storing no geometry takes the one it inherits from the layout.
    if !sp_pr.get("custGeom").is_some_and(awaits_path) || stored(sp_pr).is_none() {
        return Ok(());
    }
    let failed = |e: String| {
        Problem::new(Code::ValueInvalid, format!("the sketched path: {e}")).prop("line")
    };
    match sketch_path(registry, sp_pr).map_err(failed)? {
        SketchPath::Path(geometry) => {
            sp_pr.insert("custGeom".into(), geometry);
        }
        SketchPath::Unsized => {}
        SketchPath::Empty if fits_text => {}
        SketchPath::Empty => {
            let (name, geometry) = stored(sp_pr)
                .ok_or_else(|| failed("the line's sketch stores no geometry".into()))?;
            sp_pr.remove("custGeom");
            sp_pr.insert(name.into(), geometry);
        }
    }
    Ok(())
}

/// A shape's `spPr.ln` sketch extension (`{ uri, lineSketchStyleProps }`) as the `geometry`
/// and `line.sketch` conveniences that write it: the stored preset or custom geometry (`None`
/// when the sketch stores none, as a placeholder's does), and the style, with its seed when it
/// is not the one PowerPoint writes when a style is picked. `None` unless it states the seed,
/// one style, at most one stored geometry and nothing else.
pub(crate) fn folded(
    entry: &Prop,
    geometry: impl Fn(&Prop) -> Option<Prop>,
) -> Option<(Option<Prop>, Prop)> {
    let Prop::Object(e) = entry else { return None };
    if e.len() != 2 || e.get("uri") != Some(&s(SKETCH_EXTENSION)) {
        return None;
    }
    let Some(Prop::Object(props)) = e.get("lineSketchStyleProps") else {
        return None;
    };
    if !(2..=3).contains(&props.len()) {
        return None;
    }
    let Some(Prop::Number(sd)) = props.get("sd") else {
        return None;
    };
    if sd.fract() != 0.0 || !(0.0..=f64::from(u32::MAX)).contains(sd) {
        return None;
    }
    let seed = *sd as u32;
    let Some(Prop::Object(ty)) = props.get("type") else {
        return None;
    };
    let [(element, Prop::Bool(true))] = ty.iter().collect::<Vec<_>>()[..] else {
        return None;
    };
    let style = style_name(element)?;
    let stored = match (props.get("prstGeom"), props.get("custGeom")) {
        (Some(g), None) => Some(geometry(g)?),
        (None, Some(g @ (Prop::Object(_) | Prop::Bool(true)))) => {
            Some(obj(vec![("custom", g.clone())]))
        }
        (None, None) if props.len() == 2 => None,
        _ => return None,
    };
    let sketch = if seed == PICKED_SEED {
        s(style)
    } else {
        obj(vec![
            ("style", s(style)),
            ("seed", Prop::Number(f64::from(seed))),
        ])
    };
    Some((stored, sketch))
}

/// A shape or a picture PowerPoint 16.114 saved after a sketch style was picked, from the
/// sketched-outline probe (`testing/powerpoint-probes/sketched-outlines/saved`), read as the
/// import reads it.
#[cfg(test)]
pub(crate) fn saved_shape(name: &str) -> Node {
    let xml = fs::read_to_string(format!(
        "{}/../../testing/powerpoint-probes/sketched-outlines/saved/{name}.xml",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("the saved shape reads");
    let ct = if xml.starts_with("<p:pic") {
        "p:CT_Picture"
    } else {
        "p:CT_Shape"
    };
    // A saved picture's blip names its file by the relationship `rId2`.
    let rels = BTreeMap::from([("rId2".to_string(), s("img/probe.png"))]);
    let (node, problems) = Registry::new(&PRESENTATION_COMPONENTS)
        .node_from_xml(ct, &xml, &rels)
        .expect("the saved shape is a shape or a picture");
    assert!(problems.is_empty(), "{problems:?}");
    node
}
