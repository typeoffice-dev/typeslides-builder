//! The anchored-spacing probe's measurements
//! (`testing/powerpoint-probes/anchored-spacing`, `readings.json`): boxes
//! laid out like the nodes of a process SmartArt, 183 by 216 pt with
//! 14.7 pt insets, held at the top, the middle or the foot, at single,
//! 80, 90, 100, 120 and 150 % line spacing, with and without a 35 % space
//! after and `spcFirstLastPara`, every baseline against ours.
//!
//! The boxes are Calibri, PowerPoint for Mac's face, which this repository
//! may use but not distribute: the trial reads it from where it is
//! installed and is ignored with the reason where it is absent, unless
//! `TYPECORE_REQUIRE_FONTS` is set. A reading is the PDF's, on a grid
//! of 0.24 pt, so a baseline we place agrees within half a step.

use std::path::PathBuf;
use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::Value;
use typecore_font::text_model::{
    BodyProperties, BulletType, Paragraph, ParagraphProperties, RunProperties, SpacingValue,
    TextBody, TextRun, VerticalAnchor,
};
use typecore_font::{
    AppFonts, CjkPlatform, DirectorySource, FontReport, FontResolver, Kinsoku, PairedTextMeasurer,
    ScriptFontContext, SetFont, deck_resolver, default_font_mapping,
};
use typecore_text::drawn::{DrawRequest, draw_body};
use typecore_text::text_block::PX_PER_PT;
use typecore_units::{Emu, Pt};

#[allow(dead_code)]
#[path = "../text_metrics_probe/faces.rs"]
mod faces;

/// Half the PDF's 0.24 pt grid.
const SNAP_PT: f64 = 0.12;
const WIDTH_EMU: i64 = 2_321_718;
const HEIGHT_EMU: i64 = 2_743_200;
const INSET_EMU: i64 = 186_690;
const EMU_PER_PT: f64 = 12_700.0;

/// `make_decks.py`'s paragraph sets: text, size in pt and level.
fn set(name: &str) -> Result<&'static [(&'static str, f64, u8)], String> {
    match name {
        "one" => Ok(&[("Plan", 49.0, 0)]),
        "nested" => Ok(&[("Build", 49.0, 0), ("Draft", 38.0, 1), ("Review", 38.0, 1)]),
        "three" => Ok(&[("One", 20.0, 0), ("Two", 20.0, 0), ("Three", 20.0, 0)]),
        _ => Err(format!("no paragraph set {name}")),
    }
}

fn pct(percent: f64) -> SpacingValue {
    SpacingValue::Pct {
        value: percent * 1000.0,
    }
}

/// The body `make_decks.py` writes for `label`
/// (`<set>/<anchor>/<spacing>/<after>/<fl|nofl>`).
fn body(label: &str) -> Result<TextBody, String> {
    let parts: Vec<&str> = label.split('/').collect();
    let [set_name, anchor, spacing, after, first_last] = parts[..] else {
        return Err(format!("{label}: not a probe label"));
    };
    let anchor = match anchor {
        "t" => VerticalAnchor::T,
        "ctr" => VerticalAnchor::Ctr,
        "b" => VerticalAnchor::B,
        _ => return Err(format!("{label}: no anchor {anchor}")),
    };
    let spacing = match spacing {
        "none" => None,
        s => Some(s.parse::<f64>().map_err(|e| format!("{label}: {e}"))? * 1000.0),
    };
    let after: f64 = after.parse().map_err(|e| format!("{label}: {e}"))?;
    let paragraphs = set(set_name)?
        .iter()
        .map(|&(t, size, level)| {
            let nested = level > 0;
            Paragraph {
                runs: vec![TextRun {
                    text: t.to_owned(),
                    properties: RunProperties {
                        font_size: Some(Pt::new(size)),
                        font_family: Some("Calibri".to_owned()),
                        font_family_ea: Some("Calibri".to_owned()),
                        lang: Some("en-US".to_owned()),
                        ..RunProperties::default()
                    },
                    field_type: None,
                }],
                properties: ParagraphProperties {
                    line_spacing: spacing,
                    space_before: Some(pct(0.0)),
                    space_after: Some(pct(match (nested, after > 0.0) {
                        (true, true) => 15.0,
                        (true, false) => 0.0,
                        (false, _) => after,
                    })),
                    level,
                    bullet: Some(if nested {
                        BulletType::Char {
                            char: "\u{2022}".to_owned(),
                        }
                    } else {
                        BulletType::None
                    }),
                    margin_left: Some(Emu::new(if nested { 285_750 } else { 0 })),
                    indent: Some(Emu::new(if nested { -285_750 } else { 0 })),
                    ..ParagraphProperties::default()
                },
                end_para_run_properties: None,
            }
        })
        .collect();
    let inset = Emu::new(INSET_EMU);
    Ok(TextBody {
        paragraphs,
        body_properties: BodyProperties {
            anchor,
            margin_left: inset,
            margin_right: inset,
            margin_top: inset,
            margin_bottom: inset,
            spc_first_last_para: first_last == "fl",
            ..BodyProperties::default()
        },
    })
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The product's chain over Calibri and the app font set.
struct Rig {
    resolver: Box<dyn FontResolver + Send + Sync>,
}

fn rig(calibri: Vec<u8>) -> Result<Rig, Failed> {
    let dir = typecore_font::env::FONTS
        .get()
        .map_or_else(|| root().join("target/fonts"), PathBuf::from);
    let app = AppFonts::checked(DirectorySource::new(dir))
        .map_err(|e| format!("the app font set: {e}"))?;
    let faces = [SetFont {
        bytes: Arc::new(calibri),
        family: None,
    }];
    let report = Arc::new(FontReport::default());
    let resolver =
        deck_resolver(&faces, &Arc::new(app), &report).map_err(|e| format!("Calibri: {e}"))?;
    Ok(Rig {
        resolver: Box::new(resolver),
    })
}

fn numbers(v: &Value, key: &str) -> Result<Vec<f64>, String> {
    v.get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("no {key}"))?
        .iter()
        .map(|x| x.as_f64().ok_or_else(|| format!("{key}: not a number")))
        .collect()
}

/// Our baselines for `label`, in pt below the box's top.
fn ours(rig: &Rig, label: &str) -> Result<Vec<f64>, Failed> {
    let body = body(label)?;
    let script = ScriptFontContext::empty();
    let mapping = default_font_mapping();
    let measurer =
        PairedTextMeasurer::new(rig.resolver.as_ref(), &script, &mapping, CjkPlatform::MacOs);
    let kinsoku = Kinsoku::default();
    let px = |emu: i64| emu as f64 / EMU_PER_PT * PX_PER_PT;
    let request = DrawRequest {
        body: &body,
        width: px(WIDTH_EMU),
        height: px(HEIGHT_EMU),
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

/// Every baseline of the probe's boxes against ours.
fn anchored_baselines(rig: &Rig) -> Result<(), Failed> {
    let path = root().join("testing/powerpoint-probes/anchored-spacing/readings.json");
    let readings: Value = serde_json::from_str(
        &std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?,
    )
    .map_err(|e| format!("{}: {e}", path.display()))?;
    let boxes = readings
        .get("spacing")
        .and_then(Value::as_array)
        .ok_or("readings.json holds no spacing")?;
    let (mut held, mut misses) = (0, Vec::new());
    for entry in boxes {
        let label = entry
            .get("label")
            .and_then(Value::as_str)
            .ok_or("a box without a label")?;
        let read = numbers(entry, "baselines")?;
        let ours = ours(rig, label)?;
        if ours.len() != read.len() {
            misses.push(format!(
                "{label}: {} lines drawn, PowerPoint {}",
                ours.len(),
                read.len()
            ));
            continue;
        }
        for (k, (&read, &ours)) in read.iter().zip(&ours).enumerate() {
            held += 1;
            if (ours - read).abs() > SNAP_PT + 1e-6 {
                misses.push(format!(
                    "{label} line {}: ours {ours:.2}, PowerPoint {read:.2}",
                    k + 1
                ));
            }
        }
    }
    println!("anchored-spacing: {held} baselines held");
    if misses.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} of {held} baselines missed:\n{}",
            misses.len(),
            misses.join("\n")
        )
        .into())
    }
}

fn main() {
    let args = Arguments::from_args();
    let required = typecore_font::env::REQUIRE_FONTS.is_set();
    let calibri = faces::find_face("Calibri.ttf", "Calibri");
    if calibri.is_none() && !args.list {
        println!("anchored_spacing_probe: ignored, Calibri is not on this machine");
    }
    let absent = calibri.is_none();
    let trial = Trial::test("anchored_spacing_baselines", move || match calibri {
        Some(bytes) => anchored_baselines(&rig(bytes)?),
        None => Err("Calibri (Calibri.ttf) is not on this machine".into()),
    })
    .with_ignored_flag(absent && !required);
    libtest_mimic::run(&args, vec![trial]).exit();
}
