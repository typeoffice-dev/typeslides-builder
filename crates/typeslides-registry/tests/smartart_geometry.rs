//! The SmartArt layout engine replayed against the drawings PowerPoint for macOS saved
//! for TypeSlides's own definitions (`testing/powerpoint-probes/smartart-drawing`):
//! every shape's box and text rectangle, in the probe's three sets of readings (the
//! layouts and counts of `readings`, and the `cycle` frames of `readings-cycle` and
//! `readings-cycle-boundary` that show how a cycle shrinks its nodes). Geometry does not
//! depend on text, so every node's text is taken to fit; the text size is replayed with
//! the fonts in `typeslides-doc`'s `smartart_drawing` test.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;
use typecore_layout::Frame;
use typecore_layout::smartart::{TextNeed, lay_out};
use typecore_model::schema::dgm;
use typecore_registry::{SmartArtItem as Item, smartart_data, smartart_layout};
use typeslides_model::read_part;
use typeslides_registry::PRESENTATION_COMPONENTS;

/// PowerPoint truncates its float arithmetic to whole EMU, and a length that is whole in
/// exact arithmetic (3048000, half the frame less a node) comes back one under; one EMU
/// is the most a box may differ by.
const TRUNCATION: i64 = 1;

/// The URN the presentation names its SmartArt definitions under.
const URN: &str = PRESENTATION_COMPONENTS.writing.smartart_urn;

/// Each set of readings and how many cases it holds.
const SETS: &[(&str, usize)] = &[
    ("readings", 108),
    ("readings-cycle", 241),
    ("readings-cycle-boundary", 226),
];

fn readings(set: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/smartart-drawing")
        .join(set)
}

fn items(v: &Value) -> Vec<Item> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|i| match i {
                    Value::String(s) => Item {
                        text: s.clone(),
                        items: Vec::new(),
                    },
                    other => Item {
                        text: other["text"].as_str().unwrap_or_default().to_string(),
                        items: items(&other["items"]),
                    },
                })
                .collect()
        })
        .unwrap_or_default()
}

fn frame(v: &Value) -> Frame {
    let n = |k: &str| v[k].as_i64().unwrap();
    Frame {
        x: n("x"),
        y: n("y"),
        cx: n("cx"),
        cy: n("cy"),
    }
}

fn off_by(a: Frame, b: Frame) -> i64 {
    [a.x - b.x, a.y - b.y, a.cx - b.cx, a.cy - b.cy]
        .iter()
        .map(|d| d.abs())
        .max()
        .unwrap_or(0)
}

#[test]
fn every_shape_lands_where_powerpoint_put_it() {
    let mut files = Vec::new();
    for (set, count) in SETS {
        let mut found: Vec<PathBuf> = fs::read_dir(readings(set))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(found.len(), *count, "the probe's {set}");
        found.sort();
        files.extend(found);
    }
    let mut failures = Vec::new();
    let mut worst = 0;
    for path in &files {
        let reading: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        let key = reading["key"].as_str().unwrap();
        let layout = reading["layout"].as_str().unwrap();
        let definition: dgm::DiagramDefinition =
            read_part(smartart_layout(URN, layout).unwrap().as_bytes()).unwrap();
        let data: dgm::DataModelRoot = read_part(
            smartart_data(URN, key, layout, "accent1", &items(&reading["items"])).as_bytes(),
        )
        .unwrap();
        let (w, h) = (
            reading["frame"]["cx"].as_f64().unwrap(),
            reading["frame"]["cy"].as_f64().unwrap(),
        );
        let shapes = lay_out(&data, &definition, w, h, &mut |_| TextNeed::fitting(true))
            .unwrap()
            .shapes;
        let read = reading["shapes"].as_array().unwrap();
        if shapes.len() != read.len() {
            failures.push(format!(
                "{key}: {} shapes, PowerPoint {}",
                shapes.len(),
                read.len()
            ));
            continue;
        }
        for (i, (shape, r)) in shapes.iter().zip(read).enumerate() {
            let role = shape.name.as_str();
            if Some(role) != r["presName"].as_str()
                || Some(shape.preset.as_str()) != r["preset"].as_str()
            {
                failures.push(format!("{key} #{i}: {role} {} vs {r}", shape.preset));
                continue;
            }
            let d = off_by(shape.frame, frame(r)).max(off_by(shape.text_frame, frame(&r["text"])));
            worst = worst.max(d);
            if d > TRUNCATION {
                failures.push(format!(
                    "{key} #{i}: {:?} text {:?}, PowerPoint {} text {}",
                    shape.frame, shape.text_frame, r, r["text"]
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(worst <= TRUNCATION);
}
