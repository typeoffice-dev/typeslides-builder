//! The advances probe's measurements (`testing/powerpoint-probes/advances`, `readings.json`):
//! a word alone in text boxes whose widths step 0.05 pt around the width the face's `hmtx`
//! advances give it, in Verdana, Meiryo and Arial, as a plain line, as a bulleted paragraph
//! hanging 22.5 pt, and as the same paragraph with the run stating `kern="1200"` as a
//! SmartArt's runs do. PowerPoint's line count of each box is the reading; the word is laid
//! out again in a box of the same width and must break where PowerPoint's does.
//!
//! The faces are PowerPoint for Mac's, which this repository may use but not distribute: the
//! trials read them from where they are installed and are ignored with the reason where one is
//! absent, unless `TYPECORE_REQUIRE_FONTS` is set.

use std::path::PathBuf;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::Value;
use typecore_font::text_model::{
    BodyProperties, BulletType, Paragraph, ParagraphAlignment, ParagraphProperties, RunProperties,
    TextBody, TextRun,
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

/// The probe's faces: family, file and PostScript name.
const FACES: [(&str, &str, &str); 3] = [
    ("Verdana", "Verdana.ttf", "Verdana"),
    ("Meiryo", "meiryo.ttc", "Meiryo"),
    ("Arial", "arial.ttf", "ArialMT"),
];

/// EMU in a point.
const EMU_PER_PT: f64 = 12_700.0;

/// The hang of the probe's bulleted paragraphs, in EMU.
const HANG: i64 = 285_750;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The body `word` is laid out in: a paragraph of one run, hanging when `bullet` names a bullet
/// kind, kerned from 12 pt when it is the kerned arm.
fn body(face: &str, word: &str, size: f64, bullet: &str) -> TextBody {
    let hanging = !bullet.is_empty();
    TextBody {
        paragraphs: vec![Paragraph {
            runs: vec![TextRun {
                text: word.to_owned(),
                properties: RunProperties {
                    font_size: Some(Pt::new(size)),
                    font_family: Some(face.to_owned()),
                    font_family_ea: Some(face.to_owned()),
                    lang: Some("en-US".to_owned()),
                    kern: (bullet == "char-kern").then_some(HundredthPt(1200)),
                    ..RunProperties::default()
                },
                field_type: None,
            }],
            properties: ParagraphProperties {
                alignment: Some(ParagraphAlignment::L),
                bullet: Some(match bullet {
                    "char" | "face" | "char-kern" => BulletType::Char {
                        char: "\u{2022}".to_owned(),
                    },
                    _ => BulletType::None,
                }),
                margin_left: Some(Emu::new(if hanging { HANG } else { 0 })),
                indent: Some(Emu::new(if hanging { -HANG } else { 0 })),
                ..ParagraphProperties::default()
            },
            end_para_run_properties: None,
        }],
        body_properties: BodyProperties {
            margin_left: Emu::new(0),
            margin_right: Emu::new(0),
            margin_top: Emu::new(0),
            margin_bottom: Emu::new(0),
            ..BodyProperties::default()
        },
    }
}

/// Every box of `readings.json` as PowerPoint broke it against ours.
fn breaks(rig: &Rig) -> Result<(), Failed> {
    let path = root().join("testing/powerpoint-probes/advances/readings.json");
    let readings: Value = serde_json::from_str(
        &std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?,
    )
    .map_err(|e| format!("{}: {e}", path.display()))?;
    let rows = readings
        .get("sweep")
        .and_then(Value::as_array)
        .ok_or("readings.json holds no sweep")?;
    let script = ScriptFontContext::empty();
    let mapping = default_font_mapping();
    let measurer =
        PairedTextMeasurer::new(rig.resolver.as_ref(), &script, &mapping, CjkPlatform::MacOs);
    let kinsoku = Kinsoku::default();
    let (mut held, mut misses) = (0, Vec::new());
    for row in rows {
        let text = |key: &str| {
            row.get(key)
                .and_then(Value::as_str)
                .ok_or(format!("no {key}"))
        };
        let (face, word, bullet) = (text("face")?, text("word")?, text("bullet")?);
        let size = row.get("size").and_then(Value::as_f64).ok_or("no size")?;
        let body = body(face, word, size, bullet);
        for box_ in row
            .get("lines")
            .and_then(Value::as_array)
            .ok_or("no lines")?
        {
            let width = box_[0].as_f64().ok_or("no width")?;
            // The deck holds the box in whole EMU, which `make_decks.py` rounds half to even.
            let drawn_width = (width * EMU_PER_PT).round_ties_even() / EMU_PER_PT;
            let read = box_[1].as_u64().ok_or("no count")? as usize;
            let request = DrawRequest {
                body: &body,
                width: drawn_width * PX_PER_PT,
                height: 1000.0 * PX_PER_PT,
                correction: 1.0,
                is_table_cell: false,
                kinsoku: &kinsoku,
                equations: None,
                highlighted: &|_, _| false,
            };
            let ours = draw_body(&request, &measurer).lines.len();
            if ours == read {
                held += 1;
            } else {
                misses.push(format!(
                    "{face} {word} {size} pt {bullet:?} in {width} pt: {ours} lines drawn, PowerPoint {read}"
                ));
            }
        }
    }
    println!("advances: {held} boxes broken where PowerPoint broke them");
    if misses.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} boxes broken elsewhere ({held} held):\n{}",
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
        println!("advances_probe: ignored, {absent} is not on this machine");
    }
    let absent = found.is_err();
    let trial = Trial::test(
        "advances_breaks_where_powerpoint_breaks",
        move || match found {
            Ok(bytes) => breaks(&rig(bytes)?),
            Err(absent) => Err(format!("{absent} is not on this machine").into()),
        },
    )
    .with_ignored_flag(absent && !required);
    libtest_mimic::run(&args, vec![trial]).exit();
}
