use typecore_model::geometry::GREATEST_SKETCHED_SIZE;

use super::*;
use crate::PRESENTATION_COMPONENTS;
use crate::Registry;
use typecore_registry::node::object;
use typecore_registry::write::prop_names;

fn props(entries: Vec<(&str, Prop)>) -> Props {
    entries
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect()
}

#[test]
fn a_shape_frame_and_fill_become_shape_properties() {
    let out = expand(
        "p:CT_Shape",
        &props(vec![
            (
                "frame",
                object([
                    ("x", "1cm".into()),
                    ("y", "2cm".into()),
                    ("width", "3cm".into()),
                    ("height", "4cm".into()),
                ]),
            ),
            ("fill", "#1f4e79".into()),
            ("placeholder", object([("type", "title".into())])),
        ]),
    )
    .unwrap();
    let Prop::Object(sp) = &out["spPr"] else {
        panic!()
    };
    assert_eq!(
        sp["solidFill"],
        object([("srgbClr", object([("val", "1F4E79".into())]))])
    );
    let Prop::Object(xfrm) = &sp["xfrm"] else {
        panic!()
    };
    assert_eq!(
        xfrm["ext"],
        object([("cx", "3cm".into()), ("cy", "4cm".into())])
    );
    assert_eq!(
        out["nvSpPr"],
        object([("nvPr", object([("ph", object([("type", "title".into())]))]))])
    );
}

#[test]
fn writing_a_value_both_ways_is_refused() {
    let err = expand(
        "a:CT_RegularTextRun",
        &props(vec![
            ("bold", Prop::Bool(true)),
            ("rPr", object([("b", Prop::Bool(false))])),
        ]),
    )
    .unwrap_err();
    assert!(err[0].message().contains("already given"), "{err:?}");
    assert_eq!(err[0].code(), Code::PropConflict);
}

#[test]
fn run_and_paragraph_props_resolve() {
    let out = expand(
        "a:CT_RegularTextRun",
        &props(vec![
            ("bold", Prop::Bool(true)),
            ("size", "18pt".into()),
            ("href", "slide:cover".into()),
        ]),
    )
    .unwrap();
    assert_eq!(
        out["rPr"],
        object([
            ("b", Prop::Bool(true)),
            (
                "hlinkClick",
                object([
                    ("action", "ppaction://hlinksldjump".into()),
                    ("rId", "slide:cover".into())
                ])
            ),
            ("sz", "18pt".into()),
        ])
    );
    let out = expand(
        "a:CT_TextParagraph",
        &props(vec![
            ("align", "center".into()),
            ("lineSpacing", "120%".into()),
        ]),
    )
    .unwrap();
    assert_eq!(
        out["pPr"],
        object([
            ("algn", "ctr".into()),
            (
                "lnSpc",
                object([("spcPct", object([("val", "120%".into())]))])
            )
        ])
    );
}

/// The text options of the format pane: the letters' fill, outline and effects.
#[test]
fn a_run_takes_its_fill_outline_and_effects() {
    let glow = object([
        ("rad", "5pt".into()),
        ("srgbClr", object([("val", "4472C4".into())])),
    ]);
    let out = expand(
        "a:CT_RegularTextRun",
        &props(vec![
            ("fill", "none".into()),
            (
                "outline",
                object([("width", "1pt".into()), ("color", "#1f4e79".into())]),
            ),
            ("effects", object([("glow", glow.clone())])),
        ]),
    )
    .unwrap();
    assert_eq!(
        out["rPr"],
        object([
            ("effectLst", object([("glow", glow)])),
            (
                "ln",
                object([
                    (
                        "solidFill",
                        object([("srgbClr", object([("val", "1F4E79".into())]))])
                    ),
                    ("w", "1pt".into()),
                ])
            ),
            ("noFill", Prop::Bool(true)),
        ])
    );
    let err = expand(
        "a:CT_RegularTextRun",
        &props(vec![
            ("color", "#1f4e79".into()),
            ("fill", object([("solid", "#000000".into())])),
        ]),
    )
    .unwrap_err();
    assert_eq!(err[0].code(), Code::PropConflict, "color and a solid fill");
}

#[test]
fn text_styles_become_master_text_styles() {
    let out = expand(
        "p:CT_SlideMaster",
        &props(vec![(
            "textStyles",
            object([(
                "title",
                object([(
                    "levels",
                    Prop::List(vec![object([
                        ("size", "40pt".into()),
                        ("latin", "+mj-lt".into()),
                    ])]),
                )]),
            )]),
        )]),
    )
    .unwrap();
    assert_eq!(
        out["txStyles"],
        object([(
            "titleStyle",
            object([(
                "lvl1pPr",
                object([(
                    "defRPr",
                    object([
                        ("latin", object([("typeface", "+mj-lt".into())])),
                        ("sz", "40pt".into())
                    ])
                )])
            )])
        )])
    );
}

#[test]
fn no_convenience_prop_takes_the_name_of_a_schema_prop_of_its_type() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    for (ct, prop, ..) in CONVENIENCE {
        let ty = registry
            .type_of(ct)
            .unwrap_or_else(|| panic!("{ct} is no type"));
        assert!(
            !prop_names(&ty).iter().any(|(n, _)| n == prop),
            "{ct} has a schema prop {prop}, which its convenience would shadow"
        );
    }
}

#[test]
fn descr_and_decorative_write_the_alt_text_and_the_decorative_mark() {
    for (ct, nv) in [
        ("p:CT_Shape", "nvSpPr"),
        ("p:CT_Picture", "nvPicPr"),
        ("p:CT_Connector", "nvCxnSpPr"),
        ("p:CT_GraphicalObjectFrame", "nvGraphicFramePr"),
        ("p:CT_GroupShape", "nvGrpSpPr"),
    ] {
        let out = expand(ct, &props(vec![("descr", "A logo".into())])).unwrap();
        assert_eq!(
            out[nv],
            object([("cNvPr", object([("descr", "A logo".into())]))]),
            "{ct}"
        );
        let out = expand(ct, &props(vec![("decorative", Prop::Bool(true))])).unwrap();
        assert_eq!(
            out[nv],
            object([(
                "cNvPr",
                object([(
                    "extLst",
                    object([(
                        "ext",
                        Prop::List(vec![object([
                            ("uri", DECORATIVE_EXTENSION.into()),
                            ("decorative", object([("val", Prop::Bool(true))])),
                        ])])
                    )])
                )])
            )]),
            "{ct}"
        );
        let out = expand(ct, &props(vec![("decorative", Prop::Bool(false))])).unwrap();
        assert!(!out.contains_key(nv), "{ct}");
    }
}

#[test]
fn an_empty_descr_or_one_with_decorative_is_refused() {
    let empty = expand("p:CT_Shape", &props(vec![("descr", " ".into())]));
    assert!(empty.is_err());
    let both = expand(
        "p:CT_Picture",
        &props(vec![
            ("descr", "x".into()),
            ("decorative", Prop::Bool(true)),
        ]),
    );
    let problems = both.unwrap_err();
    assert!(problems.iter().any(|p| p.code() == Code::PropConflict));
}

/// PowerPoint 16.114 gives a shape it made of a path a connection site at every point its commands
/// end on, each placed by two guides: its shares of the shape's width and height
/// (`testing/powerpoint-probes/shape-editing/saved`).
#[test]
fn a_drawn_geometry_has_a_connection_site_at_every_point_its_commands_end_on() {
    let path = |d: &str| {
        object([
            ("width", Prop::Number(100.0)),
            ("height", Prop::Number(50.0)),
            ("d", d.into()),
        ])
    };
    let paths = vec![path("M 0 50 C 10 20 30 40 100 0 Z"), path("M 5 6 L 7 8")];
    let out = expand(
        "p:CT_Shape",
        &props(vec![("geometry", object([("paths", Prop::List(paths))]))]),
    )
    .unwrap();
    let geometry = object_at(&out, &["spPr", "custGeom"]);
    let ends = [(0, 50), (100, 0), (5, 6), (7, 8)];
    let guides = ends.iter().enumerate().flat_map(|(i, (x, y))| {
        [
            (format!("csX{i}"), format!("*/ {x} w 100")),
            (format!("csY{i}"), format!("*/ {y} h 50")),
        ]
    });
    let guides = guides.map(|(name, fmla)| {
        object([
            ("name", name.as_str().into()),
            ("fmla", fmla.as_str().into()),
        ])
    });
    assert_eq!(
        geometry["gdLst"],
        object([("gd", Prop::List(guides.collect()))])
    );
    let sites = (0..ends.len()).map(|i| {
        let at = object([
            ("x", format!("csX{i}").as_str().into()),
            ("y", format!("csY{i}").as_str().into()),
        ]);
        object([("ang", "0".into()), ("pos", at)])
    });
    assert_eq!(
        geometry["cxnLst"],
        object([("cxn", Prop::List(sites.collect()))])
    );
}

fn object_at<'p>(props: &'p Props, path: &[&str]) -> &'p Props {
    let mut here = props;
    for key in path {
        let Some(Prop::Object(inner)) = here.get(*key) else {
            panic!("no object at {key} of {path:?} in {here:?}");
        };
        here = inner;
    }
    here
}

/// The shapes and pictures of the probe this crate's sketch tests author again: each saved
/// element, its type, the geometry and the sketch that write it.
fn sketched_cases() -> Vec<(&'static str, &'static str, Option<Prop>, Prop)> {
    vec![
        // A rectangle under the curved style: a shape stating no geometry stores its
        // rectangle.
        ("sk-vrt-1", "p:CT_Shape", None, "curved".into()),
        // A triangle scribbled with seed 5.
        (
            "sk-matrix-30",
            "p:CT_Shape",
            Some("triangle".into()),
            object([("style", "scribble".into()), ("seed", Prop::Number(5.0))]),
        ),
        // A picture under the freehand style, a rounded rectangle stored.
        (
            "sk-vrt-5",
            "p:CT_Picture",
            Some("roundRect".into()),
            "freehand".into(),
        ),
        // A picture stating no geometry stores its rectangle.
        ("sk-picture-1-1", "p:CT_Picture", None, "curved".into()),
    ]
}

/// A shape or a picture whose line states a sketch writes the extension PowerPoint 16.114
/// writes when the style is picked, prop for prop, and, once the writer writes its path at the
/// size it states, the sketched path PowerPoint saved: a picture counts as filled, as its
/// properties state no `a:noFill`.
#[test]
fn a_sketched_shape_or_picture_writes_the_extension_and_the_path_powerpoint_saved() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    for (name, ct, geometry, sketch) in sketched_cases() {
        let saved = saved_sketched_shape(name);
        let saved_sp = object_at(&saved.props, &["spPr"]);
        let mut authored = props(vec![
            (
                "frame",
                object([
                    ("x", "3in".into()),
                    ("y", "2.5in".into()),
                    ("width", "4in".into()),
                    ("height", "2.5in".into()),
                ]),
            ),
            (
                "line",
                object([
                    ("width", "2pt".into()),
                    ("color", "#C00000".into()),
                    ("sketch", sketch),
                ]),
            ),
        ]);
        if ct == "p:CT_Shape" {
            authored.insert("fill".into(), "#4472C4".into());
        }
        if let Some(g) = geometry {
            authored.insert("geometry".into(), g);
        }
        let mut out = expand(ct, &authored).unwrap();
        let sp = object_at(&out, &["spPr"]);
        assert_eq!(
            object_at(sp, &["ln", "extLst"]),
            object_at(saved_sp, &["ln", "extLst"]),
            "{name}"
        );
        assert!(!sp.contains_key("prstGeom"), "{name}");
        assert!(sketch::awaits_path(&sp["custGeom"]), "{name}");
        sketch::write_path(&registry, &mut out, false).unwrap();
        assert_eq!(
            object_at(&out, &["spPr", "custGeom"]),
            object_at(saved_sp, &["custGeom"]),
            "{name}"
        );
    }
}

/// A sketched shape stating no size keeps the geometry awaiting its path for the layout, as
/// does one whose height the build sets from its text, and one stating a width or a height of
/// zero holds the geometry its sketch stores.
#[test]
fn a_sketched_shape_without_a_size_awaits_it() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let sketched = |frame: Option<Prop>| {
        let mut p = props(vec![
            ("geometry", "ellipse".into()),
            ("line", object([("sketch", "curved".into())])),
        ]);
        if let Some(f) = frame {
            p.insert("frame".into(), f);
        }
        expand("p:CT_Shape", &p).unwrap()
    };
    let mut no_size = sketched(None);
    sketch::write_path(&registry, &mut no_size, false).unwrap();
    assert!(sketch::awaits_path(
        &object_at(&no_size, &["spPr"])["custGeom"]
    ));
    let flat = object([
        ("x", "1cm".into()),
        ("y", "1cm".into()),
        ("width", "3cm".into()),
        ("height", Prop::Number(0.0)),
    ]);
    let mut fitted = sketched(Some(flat.clone()));
    sketch::write_path(&registry, &mut fitted, true).unwrap();
    assert!(sketch::awaits_path(
        &object_at(&fitted, &["spPr"])["custGeom"]
    ));
    let mut zero = sketched(Some(flat));
    sketch::write_path(&registry, &mut zero, false).unwrap();
    let sp = object_at(&zero, &["spPr"]);
    assert!(!sp.contains_key("custGeom"), "{sp:?}");
    assert_eq!(
        sp.get("prstGeom"),
        Some(&object([
            ("prst", "ellipse".into()),
            ("avLst", Prop::Bool(true))
        ]))
    );
}

/// A sketched shape wider than the model reads is refused where its path would be written,
/// saying why.
#[test]
fn a_sketched_shape_too_large_to_sketch_is_refused() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let mut p = expand(
        "p:CT_Shape",
        &props(vec![
            ("geometry", "rect".into()),
            ("line", object([("sketch", "scribble".into())])),
            (
                "frame",
                object([
                    ("x", Prop::Number(0.0)),
                    ("y", Prop::Number(0.0)),
                    ("width", Prop::Number((GREATEST_SKETCHED_SIZE + 1) as f64)),
                    ("height", Prop::Number(914_400.0)),
                ]),
            ),
        ]),
    )
    .unwrap();
    let refused = sketch::write_path(&registry, &mut p, false).expect_err("a refusal");
    let message = format!("{refused:?}");
    assert!(message.contains("the sketched path"), "{message}");
    assert!(
        message.contains(&(GREATEST_SKETCHED_SIZE + 1).to_string()),
        "{message}"
    );
}

fn sketched_line(sketch: Prop) -> Prop {
    object([("width", "2pt".into()), ("sketch", sketch)])
}

fn refused(ct: &str, p: Props) -> Vec<Problem> {
    expand(ct, &p).expect_err(&format!("{ct} {p:?} is refused"))
}

/// PowerPoint 16.114 offers no sketch style for a connector.
#[test]
fn a_connector_takes_no_sketch() {
    let connector = refused(
        "p:CT_Connector",
        props(vec![("line", sketched_line("curved".into()))]),
    );
    assert!(
        connector[0].message().contains("connector"),
        "{connector:?}"
    );
}

/// PowerPoint 16.114 offers no sketch style for a shape whose geometry is the line preset.
#[test]
fn a_line_preset_takes_no_sketch() {
    let preset = refused(
        "p:CT_Shape",
        props(vec![
            ("geometry", "line".into()),
            ("line", sketched_line("curved".into())),
        ]),
    );
    assert_eq!(preset[0].code(), Code::PropConflict, "{preset:?}");
}

/// A run's outline follows its glyphs, with no geometry of its own for a sketch to store, and a
/// shape properties element is also a chart element's, drawn by its chart: neither takes a
/// sketch, which is a setting of the shape or picture that owns its geometry.
#[test]
fn a_run_outline_and_a_shape_properties_element_take_no_sketch() {
    for ct in ["a:CT_ShapeProperties", "a:CT_ChartShapeProperties"] {
        let other = refused(ct, props(vec![("line", sketched_line("curved".into()))]));
        assert!(
            other[0].message().contains("a shape (Shape"),
            "{ct}: {other:?}"
        );
    }
    let outline = refused(
        "a:CT_RegularTextRun",
        props(vec![("outline", sketched_line("curved".into()))]),
    );
    assert!(
        outline[0].message().contains("a shape (Shape"),
        "{outline:?}"
    );
}

/// A placeholder stating no geometry is drawn with its slide layout's: its sketch stores no
/// geometry and its geometry awaits the path until the layout stores the one it inherits, even
/// at a size it states.
#[test]
fn a_sketched_placeholder_stating_no_geometry_awaits_the_one_it_inherits() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let mut out = expand(
        "p:CT_Shape",
        &props(vec![
            ("placeholder", object([("type", "title".into())])),
            (
                "frame",
                object([
                    ("x", "1cm".into()),
                    ("y", "1cm".into()),
                    ("width", "3cm".into()),
                    ("height", "2cm".into()),
                ]),
            ),
            ("line", sketched_line("curved".into())),
        ]),
    )
    .unwrap();
    let sp = object_at(&out, &["spPr"]);
    let Some(Prop::List(exts)) = object_at(sp, &["ln", "extLst"]).get("ext") else {
        panic!("no extension in {sp:?}");
    };
    let [Prop::Object(entry)] = exts.as_slice() else {
        panic!("{exts:?}");
    };
    let stored = object_at(entry, &["lineSketchStyleProps"]);
    assert!(
        !stored.contains_key("prstGeom") && !stored.contains_key("custGeom"),
        "{stored:?}"
    );
    sketch::write_path(&registry, &mut out, false).unwrap();
    assert!(sketch::awaits_path(&object_at(&out, &["spPr"])["custGeom"]));
}

/// A style the sketch has not, and a seed that is no whole number from 0 to 2^32 - 1, are
/// refused.
#[test]
fn a_style_or_seed_the_sketch_has_not_is_refused() {
    let style = refused(
        "p:CT_Shape",
        props(vec![("line", sketched_line("wobbly".into()))]),
    );
    assert_eq!(style[0].code(), Code::EnumInvalid, "{style:?}");
    for seed in [
        Prop::Number(-1.0),
        Prop::Number(4_294_967_296.0),
        Prop::Number(1.5),
    ] {
        let range = refused(
            "p:CT_Shape",
            props(vec![(
                "line",
                sketched_line(object([("style", "curved".into()), ("seed", seed)])),
            )]),
        );
        assert_eq!(range[0].code(), Code::ValueRange, "{range:?}");
    }
}
