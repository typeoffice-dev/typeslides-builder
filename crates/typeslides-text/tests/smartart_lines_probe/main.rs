//! The SmartArt lines probe's measurements
//! (`testing/powerpoint-probes/smartart-lines`, `readings.json`): the node text of
//! process and list SmartArts PowerPoint laid out and saved, in fourteen faces and seven pairs
//! of a Latin and an East Asian face, each
//! node's body as PowerPoint saved it in its drawing part, read as PowerPoint drew the
//! SmartArt and as it drew the same body in a plain text box.
//!
//! Every node is laid out twice: with its lines set by their faces' own lines
//! (`BodyProperties::face_lines`, as the renderer sets a diagram's text) against the
//! SmartArt's baselines, and as a text box against the box's. The faces are PowerPoint
//! for Mac's, which this repository may use but not distribute: the trial reads them from
//! where they are installed and is ignored with the reason where one is absent, unless
//! `TYPECORE_REQUIRE_FONTS` is set. A reading is the PDF's, on a grid of 0.24 pt, so a
//! baseline we place agrees within half a step.

use std::path::PathBuf;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::Value;
use typecore_font::text_model::{
    BodyProperties, BulletType, Paragraph, ParagraphAlignment, ParagraphProperties, RunProperties,
    SpacingValue, TextBody, TextRun, VerticalAnchor,
};
use typecore_font::{
    CjkPlatform, Kinsoku, PairedTextMeasurer, ScriptFontContext, default_font_mapping,
};
use typecore_text::drawn::{DrawRequest, draw_body};
use typecore_text::text_block::PX_PER_PT;
use typecore_units::{Emu, HundredthPt, Pt};

#[allow(dead_code)]
#[path = "../text_metrics_probe/faces.rs"]
mod faces;
#[path = "../text_metrics_probe/rig.rs"]
mod rig;
use rig::{Rig, rig};

/// Half the PDF's 0.24 pt grid, and the hundredth of a point `read.py` rounds a reading
/// to: a baseline held at the middle stands off the whole point.
const SNAP_PT: f64 = 0.125;

/// The probe's faces: family, file and PostScript name.
const FACES: [(&str, &str, &str); 17] = [
    ("Calibri", "Calibri.ttf", "Calibri"),
    ("Arial", "arial.ttf", "ArialMT"),
    ("Aptos", "Aptos.ttf", "Aptos"),
    ("Candara", "Candara.ttf", "Candara"),
    ("Times New Roman", "times.ttf", "TimesNewRomanPSMT"),
    ("Verdana", "Verdana.ttf", "Verdana"),
    ("Tahoma", "tahoma.ttf", "Tahoma"),
    ("Yu Gothic", "YuGothR.ttc", "YuGothic-Regular"),
    ("Malgun Gothic", "malgun.ttf", "MalgunGothic"),
    ("Meiryo", "meiryo.ttc", "Meiryo"),
    ("MS Gothic", "msgothic.ttc", "MS-Gothic"),
    ("Batang", "batang.ttc", "Batang"),
    ("Gulim", "gulim.ttc", "Gulim"),
    ("Microsoft YaHei", "msyh.ttc", "MicrosoftYaHei"),
    ("Bauhaus 93", "Bauhaus93.ttf", "Bauhaus93"),
    ("Gabriola", "Gabriola.ttf", "Gabriola"),
    ("MingLiU", "mingliu.ttc", "MingLiU"),
];

/// Baselines PowerPoint stood a whole point higher than the rule puts them, each the last
/// of several lines of one size below a larger one (face, variant, the node's first word,
/// line): a size PowerPoint laid out finer than the whole point its drawing part saves
/// would step them so, and the saved size is all a deck carries. The two Bauhaus 93 lines
/// are Latin sub-items below Batang ones (`mixed-readings.json`), the Arial ones in
/// `fit-readings.json` and `sweep-readings.json` the last of five or seven sub-items and the
/// first sub-item below an East Asian line, the Microsoft YaHei ones the first lines of
/// nodes at 51 pt.
const STOOD_HIGHER: [(&str, &str, &str, usize); 21] = [
    ("Candara", "kids4", "Build", 5),
    ("Verdana", "list6", "Two", 4),
    ("Bauhaus 93", "alt2", "Build", 3),
    ("Bauhaus 93", "one", "Build 구축", 5),
    ("Arial", "k5", "Build", 6),
    ("Arial", "one", "Build 構築", 3),
    ("Arial", "one43", "Build 構築", 3),
    ("Arial", "nosp", "Build構築", 3),
    ("Arial", "w10", "Build", 8),
    ("Arial", "n2w", "Build", 8),
    ("Arial", "one249", "Build 構築", 2),
    ("Arial", "one251", "Build 構築", 2),
    ("Arial", "one253", "Build 構築", 2),
    ("Arial", "one255", "Build 構築", 2),
    ("Arial", "one289", "Build 構築", 3),
    ("Microsoft YaHei", "kids1_2050", "Plan", 1),
    ("Microsoft YaHei", "kids1_2050", "Build", 1),
    ("Microsoft YaHei", "kids1_2050", "Ship", 1),
    ("Microsoft YaHei", "kids1_2075", "Plan", 1),
    ("Microsoft YaHei", "kids1_2075", "Build", 1),
    ("Microsoft YaHei", "kids1_2075", "Ship", 1),
];

/// East Asian faces of a reading that hold no Han letters: PowerPoint draws its East Asian
/// words in a face the probe does not carry, so those nodes are not compared (the sweep's
/// Calibri pair, whose sub-item slides hold Latin words alone).
const NO_HAN: [&str; 1] = ["Calibri"];

/// A text box's baseline PowerPoint stood a whole point higher than the text box's rule
/// puts it (face, variant, the node's first word, line): 「Draft」 after 「Build」 in Candara
/// with 50 % space after, the SmartArt of the same body standing where its rule says.
const BOX_STOOD_HIGHER: [(&str, &str, &str, usize); 1] = [("Candara", "faft", "Build", 2)];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn number(v: &Value, key: &str) -> Result<f64, String> {
    v.get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("no {key}"))
}

fn numbers(v: &Value, key: &str) -> Result<Vec<f64>, String> {
    v.get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("no {key}"))?
        .iter()
        .map(|x| x.as_f64().ok_or_else(|| format!("{key}: not a number")))
        .collect()
}

/// A spacing as `read.py` writes it: a percent, or `{"pts": points}`.
fn spacing(v: &Value) -> Option<SpacingValue> {
    if let Some(percent) = v.as_f64() {
        return Some(SpacingValue::Pct {
            value: percent * 1000.0,
        });
    }
    v.get("pts")
        .and_then(Value::as_f64)
        .map(|pts| SpacingValue::Pts {
            value: HundredthPt((pts * 100.0).round() as i64),
        })
}

/// The body `read.py` recorded for a node, its runs in `face` (and in the node's East Asian
/// face for East Asian text, where the reading names one), laid out by the faces' own
/// lines when `face_lines` is set.
fn body(node: &Value, face: &str, face_lines: bool) -> Result<TextBody, String> {
    let b = node.get("body").ok_or("a node without a body")?;
    let ea = node.get("ea").and_then(Value::as_str).unwrap_or(face);
    let emu = |key: &str| number(b, key).map(|v| Emu::new(v as i64));
    let paragraphs = b
        .get("paragraphs")
        .and_then(Value::as_array)
        .ok_or("a body without paragraphs")?
        .iter()
        .map(|p| -> Result<Paragraph, String> {
            let runs = p
                .get("runs")
                .and_then(Value::as_array)
                .ok_or("a paragraph without runs")?
                .iter()
                .map(|r| -> Result<TextRun, String> {
                    Ok(TextRun {
                        text: r
                            .get("text")
                            .and_then(Value::as_str)
                            .ok_or("a run without text")?
                            .to_owned(),
                        properties: RunProperties {
                            font_size: Some(Pt::new(number(r, "sz")?)),
                            font_family: Some(face.to_owned()),
                            font_family_ea: Some(ea.to_owned()),
                            lang: Some("en-US".to_owned()),
                            kern: match number(r, "kern")? as i64 {
                                0 => None,
                                threshold => Some(HundredthPt(threshold)),
                            },
                            ..RunProperties::default()
                        },
                        field_type: None,
                    })
                })
                .collect::<Result<_, _>>()?;
            let bullet = match p.get("bullet").and_then(Value::as_str) {
                Some(c) => BulletType::Char { char: c.to_owned() },
                None => BulletType::None,
            };
            let level = number(p, "lvl")? as u8;
            Ok(Paragraph {
                runs,
                properties: ParagraphProperties {
                    line_spacing: p
                        .get("lnSpc")
                        .and_then(Value::as_f64)
                        .map(|percent| percent * 1000.0),
                    space_before: p.get("spcBef").and_then(spacing),
                    space_after: p.get("spcAft").and_then(spacing),
                    level,
                    alignment: Some(match p.get("algn").and_then(Value::as_str) {
                        Some("ctr") => ParagraphAlignment::Ctr,
                        Some("r") => ParagraphAlignment::R,
                        _ => ParagraphAlignment::L,
                    }),
                    bullet: Some(bullet),
                    margin_left: Some(Emu::new(number(p, "marL")? as i64)),
                    indent: Some(Emu::new(number(p, "indent")? as i64)),
                    ..ParagraphProperties::default()
                },
                end_para_run_properties: None,
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(TextBody {
        paragraphs,
        body_properties: BodyProperties {
            anchor: match b.get("anchor").and_then(Value::as_str) {
                Some("ctr") => VerticalAnchor::Ctr,
                Some("b") => VerticalAnchor::B,
                _ => VerticalAnchor::T,
            },
            margin_left: emu("lIns")?,
            margin_right: emu("rIns")?,
            margin_top: emu("tIns")?,
            margin_bottom: emu("bIns")?,
            spc_first_last_para: b
                .get("spcFirstLastPara")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            face_lines,
            ..BodyProperties::default()
        },
    })
}

/// Our baselines for `node`, in pt below its text rectangle's top.
fn ours(rig: &Rig, node: &Value, face: &str, face_lines: bool) -> Result<Vec<f64>, Failed> {
    let body = body(node, face, face_lines)?;
    let script = ScriptFontContext::empty();
    let mapping = default_font_mapping();
    let measurer =
        PairedTextMeasurer::new(rig.resolver.as_ref(), &script, &mapping, CjkPlatform::MacOs);
    let kinsoku = Kinsoku::default();
    let px = |pt: f64| pt * PX_PER_PT;
    let request = DrawRequest {
        body: &body,
        width: px(number(node, "w")?),
        height: px(number(node, "h")?),
        correction: 1.0,
        is_table_cell: false,
        kinsoku: &kinsoku,
        equations: None,
        highlighted: &|_, _| false,
    };
    let drawn = draw_body(&request, &measurer);
    Ok(drawn
        .lines
        .iter()
        .map(|line| line.baseline / PX_PER_PT)
        .collect())
}

/// Every baseline of `column` (`smartart` or `box`) against ours, laid out by the faces'
/// own lines when `face_lines` is set.
fn baselines(rig: &Rig, file: &str, column: &str, face_lines: bool) -> Result<(), Failed> {
    let path = root()
        .join("testing/powerpoint-probes/smartart-lines")
        .join(file);
    let readings: Value = serde_json::from_str(
        &std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?,
    )
    .map_err(|e| format!("{}: {e}", path.display()))?;
    let nodes = readings
        .get("nodes")
        .and_then(Value::as_array)
        .ok_or("readings.json holds no nodes")?;
    let (mut held, mut higher, mut misses) = (0, 0, Vec::new());
    for node in nodes {
        let face = node
            .get("face")
            .and_then(Value::as_str)
            .ok_or("a node without a face")?;
        let variant = node.get("variant").and_then(Value::as_str).unwrap_or("");
        let first_word = node
            .pointer("/body/paragraphs/0/runs/0/text")
            .and_then(Value::as_str)
            .unwrap_or("");
        let label = match node.get("ea").and_then(Value::as_str) {
            Some(ea) => format!("{face} + {ea} {variant} {first_word}"),
            None => format!("{face} {variant} {first_word}"),
        };
        let han = node
            .pointer("/body/paragraphs")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .flat_map(|p| {
                p.get("runs")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
            })
            .filter_map(|r| r.get("text").and_then(Value::as_str))
            .any(|t| t.chars().any(|c| u32::from(c) >= 0x2E80));
        if han
            && node
                .get("ea")
                .and_then(Value::as_str)
                .is_some_and(|ea| NO_HAN.contains(&ea))
        {
            continue;
        }
        let read = numbers(node, column)?;
        let ours = ours(rig, node, face, face_lines)?;
        if ours.len() != read.len() {
            misses.push(format!(
                "{label}: {} lines drawn, PowerPoint {}",
                ours.len(),
                read.len()
            ));
            continue;
        }
        for (k, (&read, &ours)) in read.iter().zip(&ours).enumerate() {
            let line = k + 1;
            let stood_higher = if face_lines {
                &STOOD_HIGHER[..]
            } else {
                &BOX_STOOD_HIGHER[..]
            };
            let known = stood_higher.contains(&(face, variant, first_word, line))
                && (ours - read - 1.0).abs() <= SNAP_PT + 1e-6;
            if known {
                higher += 1;
            } else if (ours - read).abs() > SNAP_PT + 1e-6 {
                misses.push(format!(
                    "{label} line {line}: ours {ours:.2}, PowerPoint {read:.2}"
                ));
            } else {
                held += 1;
            }
        }
    }
    println!(
        "smartart-lines {file} {column}: {held} baselines held, {higher} a whole point higher as known"
    );
    if misses.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} baselines missed ({held} held):\n{}",
            misses.len(),
            misses.join("\n")
        )
        .into())
    }
}

fn main() {
    let args = Arguments::from_args();
    let required = typecore_font::env::REQUIRE_FONTS.is_set();
    let found: Result<Vec<Vec<u8>>, String> = FACES
        .iter()
        .map(|(family, file, postscript)| {
            faces::find_face(file, postscript).ok_or_else(|| format!("{family} ({file})"))
        })
        .collect();
    if let (Err(absent), false) = (&found, args.list) {
        println!("smartart_lines_probe: ignored, {absent} is not on this machine");
    }
    let absent = found.is_err();
    let trials = [
        (
            "smartart_lines_face_lines",
            "readings.json",
            "smartart",
            true,
        ),
        ("smartart_lines_text_box", "readings.json", "box", false),
        (
            "smartart_lines_mixed_faces",
            "mixed-readings.json",
            "smartart",
            true,
        ),
        ("smartart_lines_fit", "fit-readings.json", "smartart", true),
        (
            "smartart_lines_sweep",
            "sweep-readings.json",
            "smartart",
            true,
        ),
    ]
    .into_iter()
    .map(|(name, file, column, face_lines)| {
        let found = found.clone();
        Trial::test(name, move || match found {
            Ok(bytes) => baselines(&rig(bytes)?, file, column, face_lines),
            Err(absent) => Err(format!("{absent} is not on this machine").into()),
        })
        .with_ignored_flag(absent && !required)
    })
    .collect();
    libtest_mimic::run(&args, trials).exit();
}
