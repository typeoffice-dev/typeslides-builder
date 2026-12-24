//! Expanding a node's conveniences into the properties they stand for.

use typeslides_model::timing::MEDIA_EXTENSION;

use super::*;

/// A `ct` element's props without its convenience props: what is written when resolving
/// them failed, whose problems are reported, so a convenience the element takes is not
/// reported again as a prop it has not.
pub(crate) fn without_conveniences(ct: &str, props: &Props) -> Props {
    props
        .iter()
        .filter(|(k, _)| !CONVENIENCE.iter().any(|(c, p, ..)| *c == ct && p == k))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// The sketch a `ct` element's `line` states, which a shape and a picture take, as
/// PowerPoint 16.114 offers the sketch styles for both and none for a connector
/// (`testing/powerpoint-probes/sketched-outlines`, `sk-ui`, `sk-picture`). A component written
/// as a shape (a text box, a placeholder, a speech bubble) takes it as the shape it writes;
/// PowerPoint 16.114 offers the styles for each of these (`sk-kinds`). A run's outline
/// follows its glyphs and has no geometry of its own for a sketch to store and replace, and a
/// shape properties element on its own (`a:CT_ShapeProperties`, a chart element's
/// `a:CT_ChartShapeProperties`) is also the properties of a chart element, drawn by its chart
/// with no geometry of its own: the sketch is a setting of the shape or picture that owns the
/// geometry and the frame.
fn sketch_for(ct: &str, sketch: Prop) -> Result<Prop, Problem> {
    match ct {
        "p:CT_Shape" | "p:CT_Picture" => Ok(sketch),
        "p:CT_Connector" => Err(bad(
            "a connector's line takes no sketch: PowerPoint 16.114 offers no sketch style for a connector",
        )),
        _ => Err(bad(
            "sketch is the line setting of a shape (Shape, or a component written as one, such as TextBox) or a picture (Picture)",
        )),
    }
}

/// Resolves the convenience props of a `ct` element's props into schema props.
pub(crate) fn expand(ct: &str, props: &Props) -> Result<Props, Vec<Problem>> {
    if !CONVENIENCE.iter().any(|(c, ..)| *c == ct) {
        return Ok(props.clone());
    }
    let mut out = Props::new();
    let mut conveniences = Vec::new();
    for (k, v) in props {
        if CONVENIENCE.iter().any(|(c, p, ..)| *c == ct && p == k) {
            conveniences.push((k.as_str(), v));
        } else {
            out.insert(k.clone(), v.clone());
        }
    }
    let mut conflicts = Vec::new();
    let mut errors = Vec::new();
    // The sketch a shape's `line` states, written once every other convenience is resolved,
    // since it takes the geometry they write.
    let mut sketch_asked: Option<Prop> = None;
    let nv = match ct {
        "p:CT_Shape" => "nvSpPr",
        "p:CT_Picture" => "nvPicPr",
        "p:CT_Connector" => "nvCxnSpPr",
        "p:CT_GraphicalObjectFrame" => "nvGraphicFramePr",
        _ => "nvGrpSpPr",
    };
    // Shape properties sit in `spPr` of a shape, `grpSpPr` of a group, and are the props
    // themselves of a shape properties element.
    let sp_pr: &[&str] = match ct {
        "p:CT_GroupShape" => &["grpSpPr"],
        "a:CT_ShapeProperties" | "a:CT_ChartShapeProperties" => &[],
        _ => &["spPr"],
    };
    // An OLE object's conveniences are taken when the shape tree lifts it into its frame.
    if ct == "p:CT_OleObject" {
        return Err(conveniences
            .iter()
            .map(|(k, _)| {
                Problem::new(
                    Code::PropUnknown,
                    format!(
                        "{k}: an OleObject takes {k} as a child of a shape tree, which shows it in a graphic frame"
                    ),
                )
                .prop(*k)
            })
            .collect());
    }
    for (key, value) in conveniences {
        let mut step = || -> Result<(), Problem> {
            match (ct, key) {
                // A run's props are its character properties, whatever other elements write
                // under the same names (`fill`, `effects`).
                ("a:CT_RegularTextRun", _) => {
                    let mut rpr = Props::new();
                    run_props(key, value, &mut rpr, &mut conflicts)?;
                    put(&mut out, &["rPr"], Prop::Object(rpr), &mut conflicts, key)
                }
                ("p:CT_GraphicalObjectFrame", "frame") => {
                    put(&mut out, &["xfrm"], frame(value)?, &mut conflicts, key)
                }
                ("p:CT_GroupShape", "frame") => {
                    // The children are placed in the group's own coordinates.
                    let Prop::Object(mut xfrm) = frame(value)? else {
                        return Err(bad("a frame is { x, y, width, height }"));
                    };
                    let off = xfrm.get("off").cloned().unwrap_or(Prop::Null);
                    let ext = xfrm.get("ext").cloned().unwrap_or(Prop::Null);
                    xfrm.insert("chOff".into(), off);
                    xfrm.insert("chExt".into(), ext);
                    put(
                        &mut out,
                        &["grpSpPr", "xfrm"],
                        Prop::Object(xfrm),
                        &mut conflicts,
                        key,
                    )
                }
                // A shape whose height the build sets from its text (`autofit="shape"`) may
                // leave the height out: it starts at none.
                (_, "frame")
                    if matches!(props.get("autofit"), Some(Prop::String(a)) if a == "shape")
                        && matches!(value, Prop::Object(f) if !f.contains_key("height")) =>
                {
                    let Prop::Object(mut f) = value.clone() else {
                        return Err(bad("a frame is { x, y, width, height }"));
                    };
                    f.insert("height".into(), Prop::Number(0.0));
                    put(
                        &mut out,
                        &joined(sp_pr, &["xfrm"]),
                        frame(&Prop::Object(f))?,
                        &mut conflicts,
                        key,
                    )
                }
                (_, "frame") => put(
                    &mut out,
                    &joined(sp_pr, &["xfrm"]),
                    frame(value)?,
                    &mut conflicts,
                    key,
                ),
                (_, "placeholder") => put(
                    &mut out,
                    &[nv, "nvPr", "ph"],
                    value.clone(),
                    &mut conflicts,
                    key,
                ),
                (_, "geometry") if is_custom_geometry(value) => put(
                    &mut out,
                    &joined(sp_pr, &["custGeom"]),
                    custom_geometry(value)?,
                    &mut conflicts,
                    key,
                ),
                (_, "geometry") => put(
                    &mut out,
                    &joined(sp_pr, &["prstGeom"]),
                    geometry(value)?,
                    &mut conflicts,
                    key,
                ),
                (_, "effects") => put(
                    &mut out,
                    &joined(sp_pr, &["effectLst"]),
                    effects(value)?,
                    &mut conflicts,
                    key,
                ),
                (_, "scene3d") => put(
                    &mut out,
                    &joined(sp_pr, &["scene3d"]),
                    element_props(value, key)?,
                    &mut conflicts,
                    key,
                ),
                (_, "shape3d") => put(
                    &mut out,
                    &joined(sp_pr, &["sp3d"]),
                    element_props(value, key)?,
                    &mut conflicts,
                    key,
                ),
                // The text body these describe joins the one the shape's paragraphs
                // gather into when the element is written.
                (_, "body") => put(
                    &mut out,
                    &["txBody", "bodyPr"],
                    element_props(value, key)?,
                    &mut conflicts,
                    key,
                ),
                // The request to fit the text: the build fits it as PowerPoint does after a
                // text change and writes the settings or the height it finds; what the
                // request writes here is the autofit element alone, nothing stated in it.
                (_, "autofit") => {
                    let element = match value {
                        Prop::String(v) if v == "shrink" => "normAutofit",
                        Prop::String(v) if v == "shape" => "spAutoFit",
                        _ => return Err(bad("autofit is \"shrink\" or \"shape\"")),
                    };
                    put(
                        &mut out,
                        &["txBody", "bodyPr", element],
                        Prop::Bool(true),
                        &mut conflicts,
                        key,
                    )
                }
                (_, "listStyle") => put(
                    &mut out,
                    &["txBody", "lstStyle"],
                    element_props(value, key)?,
                    &mut conflicts,
                    key,
                ),
                (_, "hyperlink") => put(
                    &mut out,
                    &[nv, "cNvPr", "hlinkClick"],
                    hyperlink(value)?,
                    &mut conflicts,
                    key,
                ),
                (_, "hoverHyperlink") => put(
                    &mut out,
                    &[nv, "cNvPr", "hlinkHover"],
                    hyperlink(value)?,
                    &mut conflicts,
                    key,
                ),
                (_, "textBox") => {
                    let Prop::Bool(b) = value else {
                        return Err(bad("textBox is true or false"));
                    };
                    put(
                        &mut out,
                        &[nv, "cNvSpPr", "txBox"],
                        Prop::Bool(*b),
                        &mut conflicts,
                        key,
                    )
                }
                (_, "descr") => {
                    let Prop::String(v) = value else {
                        return Err(bad("descr is the alt text"));
                    };
                    if v.trim().is_empty() {
                        return Err(bad("descr is the alt text, not empty"));
                    }
                    put(&mut out, &[nv, "cNvPr", "descr"], s(v), &mut conflicts, key)
                }
                (_, "decorative") => {
                    let Prop::Bool(on) = value else {
                        return Err(bad("decorative is true or false"));
                    };
                    if *on && props.contains_key("descr") {
                        return Err(Problem::new(
                            Code::PropConflict,
                            "descr and decorative both describe the element; a decorative element has no alt text",
                        ));
                    }
                    if *on {
                        put(
                            &mut out,
                            &[nv, "cNvPr", "extLst"],
                            object([(
                                "ext",
                                Prop::List(vec![object([
                                    ("uri", s(DECORATIVE_EXTENSION)),
                                    ("decorative", object([("val", Prop::Bool(true))])),
                                ])]),
                            )]),
                            &mut conflicts,
                            key,
                        )
                    }
                }
                (_, "morph") => {
                    let Prop::String(v) = value else {
                        return Err(bad("morph is a name"));
                    };
                    if v.is_empty() {
                        return Err(bad("morph is a name, not empty"));
                    }
                    if props.contains_key("name") {
                        return Err(Problem::new(
                            Code::PropConflict,
                            "morph and name both write cNvPr/@name; give one",
                        ));
                    }
                    put(
                        &mut out,
                        &[nv, "cNvPr", "name"],
                        s(&format!("{MORPH_PREFIX}{v}")),
                        &mut conflicts,
                        key,
                    )
                }
                ("p:CT_Connector", "from" | "to") => {
                    let (element, other) = match key {
                        "from" => ("stCxn", "to"),
                        _ => ("endCxn", "from"),
                    };
                    match connection(value)? {
                        Some(glued) => put(
                            &mut out,
                            &[nv, "cNvCxnSpPr", element],
                            glued,
                            &mut conflicts,
                            key,
                        ),
                        // The layout spans the connector to a point, which needs to know where
                        // the other end stands and no box beside it.
                        None if props.contains_key("frame") => {
                            return Err(Problem::new(
                                Code::PropConflict,
                                format!(
                                    "{key} is a point and frame says where the connector stands; \
                                     give one"
                                ),
                            ));
                        }
                        None if !props.contains_key(other) => {
                            return Err(Problem::new(
                                Code::RequiredMissing,
                                format!(
                                    "a connector whose {key} is a point says where it stands at \
                                     the other end: {other} is {{ shape, site }} or {{ x, y }}"
                                ),
                            ));
                        }
                        None => {}
                    }
                }
                // With `src`, the fill mode is written by `src`.
                (_, "fillMode") if props.contains_key("src") => {
                    fill_mode(value)?;
                }
                (_, "fillMode") => {
                    let (mode, element) = fill_mode(value)?;
                    put(&mut out, &["blipFill", mode], element, &mut conflicts, key)
                }
                (_, "headerFooter") => put(
                    &mut out,
                    &["hf"],
                    header_footer(value)?,
                    &mut conflicts,
                    key,
                ),
                (_, "fill") => {
                    let (variant, f) = fill(value)?;
                    put(
                        &mut out,
                        &joined(sp_pr, &[variant.as_str()]),
                        f,
                        &mut conflicts,
                        key,
                    )
                }
                (_, "line") => {
                    let (rest, sketch) = sketch::split(value);
                    if let Some(sketch) = sketch {
                        sketch_asked = Some(sketch_for(ct, sketch)?);
                    }
                    put(
                        &mut out,
                        &joined(sp_pr, &["ln"]),
                        line(&rest)?,
                        &mut conflicts,
                        key,
                    )
                }
                ("p:CT_Slide" | "p:CT_SlideLayout", "name") => put(
                    &mut out,
                    &["cSld", "name"],
                    value.clone(),
                    &mut conflicts,
                    key,
                ),
                (_, "name") => put(
                    &mut out,
                    &[nv, "cNvPr", "name"],
                    value.clone(),
                    &mut conflicts,
                    key,
                ),
                // The corrections are written with `src`, into its blip; resolving them is
                // reported under `corrections`.
                ("p:CT_Picture", "corrections") => {
                    let Some(src) = props.get("src") else {
                        return Err(bad(
                            "corrections are computed from the picture src names: give src",
                        ));
                    };
                    corrections::blip(src, value)?;
                }
                (_, "src") => {
                    let (mode, element) = match props.get("fillMode") {
                        Some(m) => fill_mode(m)?,
                        None => ("stretch", obj(vec![("fillRect", Prop::Bool(true))])),
                    };
                    let blip = match props.get("corrections") {
                        Some(c) if ct == "p:CT_Picture" => corrections::blip(value, c)
                            .unwrap_or_else(|_| obj(vec![("rEmbed", value.clone())])),
                        _ => obj(vec![("rEmbed", value.clone())]),
                    };
                    // The extensions stated beside the corrections stand after theirs.
                    let corrected = matches!(&blip, Prop::Object(b) if b.contains_key("extLst"));
                    let blip = match corrected.then(|| corrections::taken_extensions(&mut out)) {
                        Some(Some(exts)) => corrections::with_extensions(blip, exts),
                        _ => blip,
                    };
                    put(
                        &mut out,
                        &["blipFill"],
                        obj(vec![("blip", blip), (mode, element)]),
                        &mut conflicts,
                        key,
                    )
                }
                (_, "crop") => {
                    let Prop::Object(c) = value else {
                        return Err(bad("a crop is { left, top, right, bottom }"));
                    };
                    let mut rect = Props::new();
                    for (from, to) in [("left", "l"), ("top", "t"), ("right", "r"), ("bottom", "b")]
                    {
                        if let Some(v) = c.get(from) {
                            rect.insert(to.into(), v.clone());
                        }
                    }
                    put(
                        &mut out,
                        &["blipFill", "srcRect"],
                        Prop::Object(rect),
                        &mut conflicts,
                        key,
                    )
                }
                // A media file, linked from the picture and embedded through p14:media,
                // as PowerPoint inserts one: clicking the picture plays it.
                ("p:CT_Picture", "video" | "audio") => {
                    let value = match value {
                        Prop::String(_) => value,
                        Prop::Object(o) => match o.get("src") {
                            Some(src @ Prop::String(_)) => src,
                            _ => {
                                return Err(bad(format!(
                                    "{key} is a media file's path or {{ src }}"
                                )));
                            }
                        },
                        _ => return Err(bad(format!("{key} is a media file's path or {{ src }}"))),
                    };
                    let file = if key == "video" {
                        "videoFile"
                    } else {
                        "audioFile"
                    };
                    put(
                        &mut out,
                        &["nvPicPr"],
                        obj(vec![
                            (
                                "cNvPr",
                                obj(vec![(
                                    "hlinkClick",
                                    obj(vec![("rId", s("")), ("action", s("ppaction://media"))]),
                                )]),
                            ),
                            (
                                "cNvPicPr",
                                obj(vec![(
                                    "picLocks",
                                    obj(vec![("noChangeAspect", Prop::Bool(true))]),
                                )]),
                            ),
                            (
                                "nvPr",
                                obj(vec![
                                    (file, obj(vec![("rLink", value.clone())])),
                                    (
                                        "extLst",
                                        obj(vec![(
                                            "ext",
                                            obj(vec![
                                                ("uri", s(MEDIA_EXTENSION)),
                                                ("media", obj(vec![("rEmbed", value.clone())])),
                                            ]),
                                        )]),
                                    ),
                                ]),
                            ),
                        ]),
                        &mut conflicts,
                        key,
                    )
                }
                (_, "background") => {
                    let (variant, f) = fill(value)?;
                    put(
                        &mut out,
                        &["cSld", "bg", "bgPr"],
                        obj(vec![(variant.as_str(), f), ("effectLst", Prop::Bool(true))]),
                        &mut conflicts,
                        key,
                    )
                }
                (_, "hidden") => put(
                    &mut out,
                    &["show"],
                    Prop::Bool(!matches!(value, Prop::Bool(true))),
                    &mut conflicts,
                    key,
                ),
                // A tag list is written where its relationship goes; the writer turns it
                // into a tags part.
                ("p:CT_Presentation", "tags") => put(
                    &mut out,
                    &["custDataLst", "tags", "rId"],
                    value.clone(),
                    &mut conflicts,
                    key,
                ),
                ("p:CT_SlideMaster" | "p:CT_SlideLayout" | "p:CT_Slide", "tags") => put(
                    &mut out,
                    &["cSld", "custDataLst", "tags", "rId"],
                    value.clone(),
                    &mut conflicts,
                    key,
                ),
                (_, "tags") => put(
                    &mut out,
                    &[nv, "nvPr", "custDataLst", "tags", "rId"],
                    value.clone(),
                    &mut conflicts,
                    key,
                ),
                (_, "slideSize") => put(&mut out, &["sldSz"], size(value)?, &mut conflicts, key),
                (_, "notesSize") => put(&mut out, &["notesSz"], size(value)?, &mut conflicts, key),
                (_, "textStyles") => put(
                    &mut out,
                    &["txStyles"],
                    text_styles(value)?,
                    &mut conflicts,
                    key,
                ),
                ("a:CT_TextParagraph", _) => {
                    let mut ppr = Props::new();
                    paragraph_props(key, value, &mut ppr, &mut conflicts)?;
                    put(&mut out, &["pPr"], Prop::Object(ppr), &mut conflicts, key)
                }
                (_, _) => {
                    let mut rpr = Props::new();
                    run_props(key, value, &mut rpr, &mut conflicts)?;
                    put(&mut out, &["rPr"], Prop::Object(rpr), &mut conflicts, key)
                }
            }
            Ok(())
        };
        if let Err(e) = step() {
            errors.push(e.context(key).prop(key));
        }
    }
    if let Some(sketch) = &sketch_asked
        && errors.is_empty()
        && conflicts.is_empty()
        && let Err(e) = sketch::apply(&mut out, sketch, nv)
    {
        errors.push(e.context("line").prop("line"));
    }
    // A text body `body` makes takes an empty list style, as PowerPoint writes every one.
    if ct == "p:CT_Shape"
        && props.contains_key("body")
        && let Some(Prop::Object(body)) = out.get_mut("txBody")
    {
        body.entry("lstStyle".into()).or_insert(Prop::Bool(true));
    }
    errors.extend(conflicts);
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors)
    }
}
