//! An authored SmartArt laid out with the app fonts and replayed against the drawing
//! PowerPoint for macOS saved for it (`testing/powerpoint-probes/smartart-drawing`): the
//! text size every node shares, each paragraph's size and margin, the insets and the
//! anchor. The boxes are replayed in `typeslides-registry`'s `smartart_geometry` test.

use crate::common;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use common::{app_fonts, n, theme};
use serde_json::Value;
use typecore_font::AppFonts;
use typecore_model::schema::{a, dsp};
use typecore_registry::{Node, Prop, object};
use typeslides_doc::{DeckModel, lay_out};
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};

fn readings() -> Vec<Value> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/smartart-drawing/readings");
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    files
        .iter()
        .map(|p| serde_json::from_slice(&fs::read(p).unwrap()).unwrap())
        .collect()
}

fn items(v: &Value) -> Prop {
    Prop::List(
        v.as_array()
            .unwrap()
            .iter()
            .map(|i| match i {
                Value::String(s) => Prop::String(s.clone()),
                other => object([
                    ("text", other["text"].as_str().unwrap().into()),
                    ("items", items(&other["items"])),
                ]),
            })
            .collect(),
    )
}

/// The drawing the layout pass makes of the reading's SmartArt.
fn drawing(reading: &Value) -> dsp::Drawing {
    let f = &reading["frame"];
    let frame = object([
        ("x", n(f["x"].as_f64().unwrap())),
        ("y", n(f["y"].as_f64().unwrap())),
        ("width", n(f["cx"].as_f64().unwrap())),
        ("height", n(f["cy"].as_f64().unwrap())),
    ]);
    let smartart = Node::new("SmartArt")
        .keyed("d")
        .prop("frame", frame)
        .prop("layout", reading["layout"].as_str().unwrap().into())
        .prop("items", items(&reading["items"]));
    let root = Node::new("Presentation")
        .child(
            Node::new("Master")
                .prop("id", "m".into())
                .child(theme())
                .child(Node::new("Layout").prop("id", "l".into())),
        )
        .child(
            Node::new("Slide")
                .prop("layout", "l".into())
                .child(smartart),
        );
    let files = BTreeMap::new();
    let built = build_deck(&Registry::new(&PRESENTATION_COMPONENTS), &root, &files)
        .unwrap_or_else(|f| panic!("{f:?}"));
    static FONTS: OnceLock<Arc<AppFonts>> = OnceLock::new();
    let fonts = FONTS.get_or_init(app_fonts);
    let laid = lay_out(built, &files, Some(fonts)).unwrap_or_else(|e| panic!("{e}"));
    let laid_model = DeckModel::of(&laid);
    laid_model.deck.diagrams[0]
        .drawing
        .clone()
        .expect("an authored SmartArt gets a drawing")
}

/// One shape's text: per paragraph, its size and margin; the insets; whether it hangs
/// from the top.
type ShapeText = (Vec<(i64, i64)>, i64, bool);

/// Each shape's text as the drawing states it.
fn text_of(drawing: &dsp::Drawing) -> Vec<ShapeText> {
    let tree = drawing.sp_tree.as_deref().unwrap();
    tree.choice
        .iter()
        .filter_map(|c| match c {
            dsp::GroupShapeChoiceChoice::Sp(sp) => Some(sp),
            _ => None,
        })
        .map(|sp| {
            let body = sp.tx_body.as_deref().unwrap();
            let pr = body.body_pr.as_deref().unwrap();
            let paragraphs = body
                .p
                .iter()
                .map(|p| {
                    let size = p
                        .choice
                        .iter()
                        .find_map(|c| match c {
                            a::TextParagraphChoiceChoice::R(r) => r.r_pr.as_deref()?.sz,
                            _ => None,
                        })
                        .or_else(|| p.end_para_r_pr.as_deref().and_then(|r| r.sz))
                        .map_or(0, |s| s.0);
                    let margin = p.p_pr.as_deref().and_then(|p| p.mar_l).map_or(0, |m| m.0);
                    (size, margin)
                })
                .collect();
            let inset = pr.l_ins.map_or(-1, |v| v.0);
            let top = pr.anchor == Some(a::TextAnchoringType::T);
            (paragraphs, inset, top)
        })
        .collect()
}

fn read_text(reading: &Value) -> Vec<ShapeText> {
    reading["shapes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            let paragraphs = s["paragraphs"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (p["size"].as_i64().unwrap(), p["marL"].as_i64().unwrap()))
                .collect();
            (
                paragraphs,
                s["insets"][0].as_i64().unwrap(),
                s["anchor"].as_str() == Some("t"),
            )
        })
        .collect()
}

/// Replays every reading of `layout`.
fn replay(layout: &str) {
    let mut misses = Vec::new();
    let all: Vec<Value> = readings()
        .into_iter()
        .filter(|r| r["layout"].as_str() == Some(layout))
        .collect();
    assert_eq!(all.len(), 36, "the probe's {layout} readings");
    for reading in &all {
        let key = reading["key"].as_str().unwrap();
        let ours = text_of(&drawing(reading));
        let theirs = read_text(reading);
        if ours != theirs {
            let size = |t: &[ShapeText]| t.first().map_or(0, |s| s.0[0].0);
            misses.push(format!(
                "{key}: {} pt, PowerPoint {} pt",
                size(&ours) / 100,
                size(&theirs) / 100
            ));
        }
    }
    assert!(
        misses.is_empty(),
        "{} of {} readings differ:\n{}",
        misses.len(),
        all.len(),
        misses.join("\n")
    );
}

#[test]
fn list_nodes_take_the_text_size_powerpoint_fits() {
    replay("list");
}

#[test]
fn process_nodes_take_the_text_size_powerpoint_fits() {
    replay("process");
}

#[test]
fn cycle_nodes_take_the_text_size_powerpoint_fits() {
    replay("cycle");
}
