//! Sketched outlines generated against the paths PowerPoint 16.114 wrote when it saved the
//! sketched-outline probe's decks (`testing/powerpoint-probes/sketched-outlines/saved`): every
//! shape whose sketch stores a geometry and whose own geometry is the sketched path.

use std::fs;
use std::path::PathBuf;

use typecore_model::geometry::{
    GREATEST_SKETCHED_SIZE, MOST_PIECES, MOST_SKETCHED_COMMANDS, MOST_STORED_COMMANDS, PICKED_SEED,
    ShapeSketch, SketchCommand, SketchInput, SketchRefusal, SketchStyle, custom, preset, sketch,
    sketch_stores_nothing, sketched_geometry, states_fill, store_geometry,
};
use typecore_model::schema::a;
use typeslides_model::read_part;
use typeslides_model::schema::p;

fn saved_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/sketched-outlines/saved")
}

/// Each saved shape's or picture's name and its shape properties.
fn saved_shapes() -> Vec<(String, a::ShapeProperties)> {
    let mut names: Vec<_> = fs::read_dir(saved_dir())
        .expect("the saved shapes")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "xml"))
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|path| {
            let xml = fs::read(&path).expect("a saved shape");
            let sp_pr = if xml.starts_with(b"<p:pic") {
                let picture: p::Picture = read_part(&xml).expect("a picture");
                picture.sp_pr
            } else {
                let shape: p::Shape = read_part(&xml).expect("a shape");
                shape.sp_pr
            };
            let name = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            (name, *sp_pr.expect("shape properties"))
        })
        .collect()
}

/// What differs between two geometries, path by path and command by command.
fn first_difference(ours: &a::CustomGeometry2D, theirs: &a::CustomGeometry2D) -> String {
    let paths = |g: &a::CustomGeometry2D| {
        g.path_lst
            .as_deref()
            .map(|l| l.path.clone())
            .unwrap_or_default()
    };
    let (o, t) = (paths(ours), paths(theirs));
    if o.len() != t.len() {
        return format!("{} paths against {}", o.len(), t.len());
    }
    for (i, (po, pt)) in o.iter().zip(&t).enumerate() {
        if (po.w, po.h, &po.fill, po.stroke, po.extrusion_ok)
            != (pt.w, pt.h, &pt.fill, pt.stroke, pt.extrusion_ok)
        {
            return format!("path {i} attributes {po:?} against {pt:?}")
                .chars()
                .take(400)
                .collect();
        }
        if po.choice.len() != pt.choice.len() {
            return format!(
                "path {i}: {} commands against {}",
                po.choice.len(),
                pt.choice.len()
            );
        }
        for (j, (co, ct)) in po.choice.iter().zip(&pt.choice).enumerate() {
            if co != ct {
                return format!("path {i} command {j}: {co:?} against {ct:?}");
            }
        }
    }
    if ours.gd_lst != theirs.gd_lst {
        return "guides differ".to_owned();
    }
    if ours.cxn_lst != theirs.cxn_lst {
        return "connection sites differ".to_owned();
    }
    "the rest of the geometry differs".to_owned()
}

/// The saved shapes the generator does not reproduce, and how they stand apart.
const APART: &[(&str, &str)] = &[(
    "sk-seed-1",
    "a sketch saved without a seed: PowerPoint wrote a seed and a path that seed does not draw; opened again it drew the path the generator makes from that seed (the PDF of sk-seed-saved, measured in PowerPoint 16.114)",
)];

/// The shapes [`APART`] names still stand apart: one the generator came to reproduce is taken
/// off the list.
#[test]
fn the_shapes_set_apart_still_differ() {
    for (name, sp_pr) in saved_shapes() {
        if !APART.iter().any(|(n, _)| *n == name) {
            continue;
        }
        let sp_pr = &sp_pr;
        let Some(a::ShapePropertiesChoiceChoice::CustGeom(written)) = sp_pr.choice.as_ref() else {
            panic!("{name} holds no custom geometry");
        };
        let ext = sp_pr
            .xfrm
            .as_deref()
            .and_then(|x| x.ext.as_deref())
            .expect("a size");
        let (w, h) = (ext.cx.map_or(0, |v| v.0), ext.cy.map_or(0, |v| v.0));
        let shape_sketch = ShapeSketch::of(sp_pr).expect("a sketch");
        let (geometry, adjust) = shape_sketch.stored.as_ref().expect("a stored geometry");
        let sketched = sketch(&SketchInput {
            geometry,
            adjust,
            width: w,
            height: h,
            seed: shape_sketch.seed,
            style: shape_sketch.style,
            filled: states_fill(sp_pr),
        })
        .expect("a sketch");
        assert_ne!(&sketched.to_custom_geometry(), written.as_ref(), "{name}");
    }
}

/// PowerPoint 16.114 for Mac wrote, for every sketched shape of the probe's decks it saved, the
/// path the generator makes from the stored geometry, the seed, the style, the shape's size and
/// its fill, to the EMU, a picture's as a shape's: rectangles, ellipses and triangles at two sizes, two seeds and three
/// styles; every preset of the standard, `irregularSeal1`'s steep sides judged straight at the
/// shape's size and the pieces of `circularArrow`'s and `flowChartMagneticTape`'s split arcs at
/// whole angles; an arc and a can; custom paths in units that do not
/// divide the box, holding a quadratic, a three-quarter arc and an almost vertical side; a box
/// 5,000 EMU tall; fills from a style; an adjusted rounded rectangle; text boxes with no fill, with
/// no fill element (filled, as any shape whose own properties state no `a:noFill`) and filled, and
/// the speech bubbles the Callout component writes.
#[test]
fn every_sketched_shape_powerpoint_saved_is_generated_to_the_emu() {
    let mut checked = 0;
    let mut failures = Vec::new();
    for (name, sp_pr) in saved_shapes() {
        if APART.iter().any(|(n, _)| *n == name) {
            continue;
        }
        let sp_pr = &sp_pr;
        let Some(a::ShapePropertiesChoiceChoice::CustGeom(written)) = sp_pr.choice.as_ref() else {
            continue;
        };
        let Some(sketch) = ShapeSketch::of(sp_pr) else {
            continue;
        };
        let ext = sp_pr
            .xfrm
            .as_deref()
            .and_then(|x| x.ext.as_deref())
            .expect("a size");
        let (w, h) = (ext.cx.map_or(0, |v| v.0), ext.cy.map_or(0, |v| v.0));
        let Ok(sketched) = sketch.sketched(sp_pr, w, h) else {
            continue;
        };
        checked += 1;
        let ours = sketched.to_custom_geometry();
        if &ours != written.as_ref() {
            failures.push(format!("{name}: {}", first_difference(&ours, written)));
        }
    }
    assert!(checked >= 257, "only {checked} shapes checked");
    assert!(
        failures.is_empty(),
        "{} of {checked} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Two seeds draw two paths, one seed the same path every time.
#[test]
fn a_seed_draws_its_own_path() {
    let rect = preset("rect").expect("rect");
    let adjust = Default::default();
    let at = |seed| {
        sketch(&SketchInput {
            geometry: &rect,
            adjust: &adjust,
            width: 3_657_600,
            height: 2_286_000,
            seed,
            style: SketchStyle::Scribble,
            filled: true,
        })
    };
    assert_ne!(at(PICKED_SEED), at(5));
    assert_eq!(at(5), at(5));
}

/// A custom geometry of one path `body`, `w` by `h` path units.
fn custom_definition(w: i64, h: i64, body: &str) -> typecore_model::geometry::Definition {
    let xml = format!(
        r#"<a:custGeom xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="l" t="t" r="r" b="b"/><a:pathLst><a:path w="{w}" h="{h}">{body}</a:path></a:pathLst></a:custGeom>"#
    );
    let geometry: a::CustomGeometry2D = read_part(xml.as_bytes()).expect("a custom geometry");
    custom(&geometry)
}

fn scribbled(
    geometry: &typecore_model::geometry::Definition,
    width: i64,
    height: i64,
) -> Result<typecore_model::geometry::Sketched, SketchRefusal> {
    let adjust = Default::default();
    sketch(&SketchInput {
        geometry,
        adjust: &adjust,
        width,
        height,
        seed: PICKED_SEED,
        style: SketchStyle::Scribble,
        filled: true,
    })
}

fn command_total(sketched: &typecore_model::geometry::Sketched) -> usize {
    sketched.paths.iter().map(|p| p.commands.len()).sum()
}

/// A deck is outside input and the generator runs on every draw and edit of a sketched shape:
/// an arc swinging a thousand turns is drawn as one turn, four cubics a path; coordinates far
/// past the model's range are held to it and a line across them is cut into at most twice
/// `MOST_PIECES` pieces; a shape wider than the model reads, and a stored geometry of more
/// commands than the generator takes, are refused.
#[test]
fn the_work_one_sketch_asks_for_stays_bounded() {
    let turns = custom_definition(
        1000,
        1000,
        r#"<a:moveTo><a:pt x="1000" y="500"/></a:moveTo><a:arcTo wR="500" hR="500" stAng="0" swAng="21600000000"/><a:close/>"#,
    );
    let drawn = scribbled(&turns, 914_400, 914_400).expect("a sketch");
    for path in &drawn.paths {
        let cubics = path
            .commands
            .iter()
            .filter(|c| matches!(c, SketchCommand::Cubic(..)))
            .count();
        assert!(cubics <= 4, "{cubics} cubics");
    }

    let far = custom_definition(
        1,
        1,
        r#"<a:moveTo><a:pt x="-27273042329600" y="0"/></a:moveTo><a:lnTo><a:pt x="27273042316900" y="27273042316900"/></a:lnTo><a:close/>"#,
    );
    let far = scribbled(&far, 914_400, 914_400).expect("a sketch");
    for path in &far.paths {
        assert!(
            path.commands.len() as f64 <= 2.0 * (2.0 * MOST_PIECES) + 4.0,
            "{}",
            path.commands.len()
        );
    }
    assert!(command_total(&far) <= MOST_SKETCHED_COMMANDS);
    let long = custom_definition(
        1,
        1,
        r#"<a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="1" y="0"/></a:lnTo>"#,
    );
    let wide = scribbled(&long, GREATEST_SKETCHED_SIZE, 1).expect("a sketch");
    for path in &wide.paths {
        assert!(
            path.commands.len() as f64 <= 2.0 * MOST_PIECES + 1.0,
            "{}",
            path.commands.len()
        );
    }

    let rect = preset("rect").expect("rect");
    assert_eq!(
        scribbled(&rect, GREATEST_SKETCHED_SIZE + 1, 914_400),
        Err(SketchRefusal::Size {
            width: GREATEST_SKETCHED_SIZE + 1,
            height: 914_400
        })
    );
    assert!(matches!(
        scribbled(&rect, -1, 914_400),
        Err(SketchRefusal::Size { .. })
    ));
    let many = custom_definition(
        100,
        100,
        &format!(
            r#"<a:moveTo><a:pt x="0" y="0"/></a:moveTo>{}"#,
            r#"<a:lnTo><a:pt x="100" y="0"/></a:lnTo>"#.repeat(MOST_STORED_COMMANDS)
        ),
    );
    assert_eq!(
        scribbled(&many, 914_400, 914_400),
        Err(SketchRefusal::StoredCommands(MOST_STORED_COMMANDS + 1))
    );
}

/// PowerPoint 16.114 wrote a placeholder stating no geometry, picked 곡선, with a sketch storing
/// no geometry and the path generated from the geometry the placeholder inherits: the generator
/// makes it to the EMU from the master's rectangle and from a master's ellipse for a title, and
/// from the rectangle a body, centred title, subtitle, date, footer and slide number placeholder
/// stating no geometry anywhere is drawn as.
#[test]
fn a_sketched_placeholder_holds_the_path_of_the_geometry_it_inherits() {
    let shapes: Vec<_> = saved_shapes()
        .into_iter()
        .filter(|(n, sp_pr)| {
            (n.starts_with("sk-ph-") || n.starts_with("sk-kinds-")) && sketch_stores_nothing(sp_pr)
        })
        .collect();
    let names: Vec<&str> = shapes.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "sk-kinds-3-3",
            "sk-kinds-4-4",
            "sk-kinds-5-5",
            "sk-kinds-6-6",
            "sk-kinds-7-7",
            "sk-kinds-8-8",
            "sk-ph-1-1",
            "sk-ph-ellipse-1-1"
        ]
    );
    for (name, sp_pr) in shapes {
        assert!(sketch_stores_nothing(&sp_pr), "{name}");
        let inherited = if name.contains("ellipse") {
            a::ShapeType::Ellipse
        } else {
            a::ShapeType::Rect
        };
        let stored = store_geometry(
            &sp_pr,
            &a::ShapePropertiesChoiceChoice::PrstGeom(Box::new(a::PresetGeometry2D {
                prst: Some(inherited),
                av_lst: Some(Box::default()),
                unknown: Default::default(),
            })),
        );
        let Some(a::ShapePropertiesChoiceChoice::CustGeom(written)) = sp_pr.choice.as_ref() else {
            panic!("{name} holds no custom geometry");
        };
        let ext = sp_pr
            .xfrm
            .as_deref()
            .and_then(|x| x.ext.as_deref())
            .expect("a size");
        let (w, h) = (ext.cx.map_or(0, |v| v.0), ext.cy.map_or(0, |v| v.0));
        let generated = sketched_geometry(&stored, w, h).expect("a sketch");
        assert_eq!(&generated, written.as_ref(), "{name}");
    }
}
