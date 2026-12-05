//! The text-metrics probe's measurements, laid out again and drawn by
//! `draw_body`: every baseline PowerPoint drew for a probe box, and every
//! glyph origin of every kerning line
//! (`testing/powerpoint-probes/text-metrics`, `readings.json`).
//!
//! The boxes are rebuilt from their labels as `make_decks.py` writes them:
//! no insets and top-anchored except the `scripts/*` copy of feature-deck
//! slide `text/scripts`, which keeps the default insets. The deck's
//! `kern` from the list style is resolved into the run when a model is
//! read (`typeslides-model`, `resolve/run.rs`), so the `run` and `style`
//! arms are the same run here: `kern="1200"`.
//!
//! A reading is the PDF's, whose baselines stand on a grid of 0.24 pt, so
//! a baseline we place agrees when it lies within half a step of it. A
//! glyph's step from the glyph before it agrees within half a step as
//! well, and its origin, which adds up the steps from the line's start,
//! within one: PowerPoint's own kerning in Noto Sans draws `To` 0.05 pt
//! tighter at 28 pt than the face's `GPOS` value, which three pairs add up
//! to 0.17 pt along the line. A baseline is left out where the rule puts
//! its offset from 0.010 pt below a half to 0.002 pt above it, at any size:
//! PowerPoint rounds those either way and no rule tried settles which
//! (README, `Rounding near a half`). The trials print how many baselines
//! they left out. A stated line spacing is laid out at the whole percent
//! (README, `Line spacing`).
//!
//! The faces are PowerPoint for Mac's and the Noto faces PowerPoint drew
//! with on the probe's machine, which this repository may use but not
//! distribute, so every trial reads them from where they are installed and
//! is ignored with the reason where one is absent, unless
//! `TYPECORE_REQUIRE_FONTS` is set. CJK equality: the kerning lines are
//! Latin, kana, Hangul, Simplified and Traditional Chinese in Japanese,
//! Korean and Chinese runs, and the baselines are Hangul, Japanese and
//! Traditional Chinese faces beside Latin ones, and lines ended by a break
//! in Arial or in a Korean, Japanese, Simplified or Traditional Chinese
//! face other than the text's (`breaks`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::Value;
use typecore_font::text_model::{BodyProperties, TextBody};
use typecore_font::{
    AppFonts, CjkPlatform, DirectorySource, FontFace, FontReport, FontResolver, Kinsoku,
    PairedTextMeasurer, ScriptFontContext, SetFont, deck_resolver, default_font_mapping,
};
use typecore_text::drawn::{DrawRequest, DrawnBody, draw_body};
use typecore_text::text_block::{
    PX_PER_PT, SINGLE_LINE_PITCH_EM, below_baseline_pt, first_baseline_offset_pt,
};
use typecore_units::Emu;

mod boxes;
mod faces;

use boxes::{
    Box_, break_box, kerning_family, kerning_text, mixed_box, paragraph, pitch_box, rounding_box,
    run, width_em,
};
use faces::{FACES, faces, postscript_name};

/// Half the PDF's 0.24 pt grid: how far a reading lies from the point it
/// stands for.
const SNAP_PT: f64 = 0.12;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn app_fonts() -> Result<Arc<AppFonts>, Failed> {
    let dir = typecore_font::env::FONTS
        .get()
        .map_or_else(|| root().join("target/fonts"), PathBuf::from);
    AppFonts::checked(DirectorySource::new(dir))
        .map(Arc::new)
        .map_err(|e| format!("the app font set: {e}").into())
}

fn readings() -> Result<Value, Failed> {
    let path = root().join("testing/powerpoint-probes/text-metrics/readings.json");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()).into())
}

/// Everything a trial draws with.
struct Rig {
    faces: Vec<SetFont>,
    /// The product's chain over the probe's faces and the app font set,
    /// as `testing/vrt` draws a deck PowerPoint drew in those faces.
    resolver: Box<dyn FontResolver + Send + Sync>,
    readings: Value,
}

impl Rig {
    /// `paragraphs` drawn in a box `width_pt` wide, held at the top.
    fn draw(&self, b: &Box_) -> Result<DrawnBody, Failed> {
        let script = ScriptFontContext::empty();
        let mapping = default_font_mapping();
        let measurer = PairedTextMeasurer::new(
            self.resolver.as_ref(),
            &script,
            &mapping,
            CjkPlatform::MacOs,
        );
        let none = Emu::new(0);
        let body_properties = if b.insets {
            BodyProperties::default()
        } else {
            BodyProperties {
                margin_left: none,
                margin_right: none,
                margin_top: none,
                margin_bottom: none,
                ..BodyProperties::default()
            }
        };
        let body = TextBody {
            paragraphs: b.paragraphs.clone(),
            body_properties,
        };
        let kinsoku = Kinsoku::default();
        let request = DrawRequest {
            body: &body,
            width: b.width_pt * PX_PER_PT,
            height: 600.0 * PX_PER_PT,
            correction: 1.0,
            is_table_cell: false,
            kinsoku: &kinsoku,
            equations: None,
            highlighted: &|_, _| false,
        };
        Ok(draw_body(&request, &measurer))
    }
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

fn text(v: &Value, key: &str) -> Result<String, String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("no {key}"))
}

/// Where the probe's rule puts each baseline of a stack of one-size lines
/// below the block's top, unrounded, from the shares `read.py` gave them;
/// `spacing`, the stated percent, laid out at the whole percent.
fn rule_offsets(size: f64, spacing: f64, shares: &[f64]) -> Vec<f64> {
    let spacing = (spacing + 0.5).floor() / 100.0;
    let pitch = size * SINGLE_LINE_PITCH_EM * spacing;
    let mut out = Vec::with_capacity(shares.len());
    for (k, &share) in shares.iter().enumerate() {
        let offset = if k == 0 {
            first_baseline_offset_pt(size, share, spacing, false)
        } else {
            out[k - 1] + below_baseline_pt(size, shares[k - 1], pitch) + pitch
                - below_baseline_pt(size, share, pitch)
        };
        out.push(offset);
    }
    out
}

/// Whether a baseline is one PowerPoint rounds either way: the rule's
/// offset from 0.010 pt below a half to 0.002 pt above it, at any size
/// (README, `Rounding near a half`).
fn undecided(offset: f64) -> bool {
    let fraction = offset - offset.floor();
    (0.490..=0.502).contains(&fraction)
}

/// The baselines our layout draws for `b`, in pt below the block's top.
fn our_baselines(rig: &Rig, b: &Box_) -> Result<Vec<f64>, Failed> {
    let drawn = rig.draw(b)?;
    Ok(drawn
        .lines
        .iter()
        .map(|line| (line.baseline - drawn.block_top) / PX_PER_PT)
        .collect())
}

/// Every baseline of `deck`'s boxes against ours; `build` rebuilds a box.
fn baselines(
    rig: &Rig,
    deck: &str,
    build: fn(&str, usize) -> Result<Box_, String>,
) -> Result<(), Failed> {
    let boxes = rig
        .readings
        .get(deck)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("readings.json holds no {deck}"))?;
    let (mut held, mut skipped, mut misses) = (0, 0, Vec::new());
    for entry in boxes {
        let label = text(entry, "box")?;
        let read = numbers(entry, "baselines")?;
        let b = build(&label, read.len())?;
        // A box with insets reads its baselines from the box's top.
        let inset = if b.insets { 3.6 } else { 0.0 };
        let ours = our_baselines(rig, &b)?;
        if ours.len() != read.len() {
            misses.push(format!(
                "{label}: {} lines drawn, PowerPoint {}",
                ours.len(),
                read.len()
            ));
            continue;
        }
        let size = b.size;
        // `offsets` holds the rule's offsets to the millionth; a row read
        // before `read.py` wrote them has its shares, held to 1e-5.
        let offsets = match (entry.get("offsets"), entry.get("share")) {
            (Some(_), _) => numbers(entry, "offsets")?,
            (None, Some(_)) => {
                rule_offsets(size, number(entry, "spacing")?, &numbers(entry, "share")?)
            }
            (None, None) => Vec::new(),
        };
        for (k, (&read, &ours)) in read.iter().zip(&ours).enumerate() {
            if offsets.get(k).is_some_and(|&offset| undecided(offset)) {
                skipped += 1;
                continue;
            }
            held += 1;
            let read = read - inset;
            if (ours - read).abs() > SNAP_PT + 1e-6 {
                misses.push(format!(
                    "{label} line {}: ours {ours:.2}, PowerPoint {read:.2}",
                    k + 1
                ));
            }
        }
    }
    println!("{deck}: {held} baselines held, {skipped} left out near a half");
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

/// Every glyph origin of `deck`'s kerning lines against ours.
fn origins(rig: &Rig, deck: &str) -> Result<(), Failed> {
    let lines = rig
        .readings
        .get(deck)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("readings.json holds no {deck}"))?;
    let (mut held, mut worst, mut worst_step, mut misses) = (0, 0.0_f64, 0.0_f64, Vec::new());
    for entry in lines {
        let face = text(entry, "face")?;
        let class = text(entry, "class")?;
        let arm = text(entry, "arm")?;
        let lang = text(entry, "lang")?;
        let size = number(entry, "size")?;
        let read = numbers(entry, "x")?;
        let family = kerning_family(&face)?;
        let line = kerning_text(&face, &class)?;
        let lang: &'static str = match lang.as_str() {
            "ko-KR" => "ko-KR",
            "ja-JP" => "ja-JP",
            "zh-CN" => "zh-CN",
            "zh-TW" => "zh-TW",
            _ => "en-US",
        };
        let b = Box_ {
            paragraphs: vec![paragraph(
                &[vec![run(family, family, line, lang)]],
                size,
                None,
                None,
                arm != "none",
            )],
            size,
            width_pt: width_em(line) * size + 30.0,
            insets: false,
        };
        let drawn = rig.draw(&b)?;
        let ours: Vec<f64> = drawn
            .lines
            .iter()
            .flat_map(|line| &line.pieces)
            .flat_map(|piece| &piece.glyphs)
            .map(|glyph| glyph.x / PX_PER_PT)
            .collect();
        let label = format!("{face}/{class}/{size}/{arm}/{lang}");
        if ours.len() != read.len() {
            misses.push(format!(
                "{label}: {} glyphs drawn, PowerPoint {}",
                ours.len(),
                read.len()
            ));
            continue;
        }
        let (Some(&ours_left), Some(&read_left)) = (ours.first(), read.first()) else {
            continue;
        };
        for k in 1..ours.len() {
            let off = (ours[k] - ours_left) - (read[k] - read_left);
            let step_off = (ours[k] - ours[k - 1]) - (read[k] - read[k - 1]);
            held += 1;
            worst = worst.max(off.abs());
            worst_step = worst_step.max(step_off.abs());
            if step_off.abs() > SNAP_PT + 1e-6 || off.abs() > 2.0 * SNAP_PT + 1e-6 {
                misses.push(format!(
                    "{label} glyph {k}: step off by {step_off:+.3} pt, origin by {off:+.3} pt"
                ));
                break;
            }
        }
    }
    println!(
        "{deck}: {held} origins held, the farthest {worst:.3} pt from PowerPoint's, \
         a step {worst_step:.3} pt"
    );
    if misses.is_empty() {
        Ok(())
    } else {
        Err(format!("{} lines missed:\n{}", misses.len(), misses.join("\n")).into())
    }
}

/// The face files are the ones PowerPoint drew with: each states the
/// vertical metrics `read.py` read from it.
fn the_faces_are_powerpoints(rig: &Rig) -> Result<(), Failed> {
    let faces = rig
        .readings
        .get("faces")
        .and_then(Value::as_object)
        .ok_or("readings.json holds no faces")?;
    let mut by_family: BTreeMap<&str, &SetFont> = BTreeMap::new();
    for ((family, _, _), set) in FACES.iter().zip(&rig.faces) {
        by_family.insert(family, set);
    }
    for (family, recorded) in faces {
        let set = by_family
            .get(family.as_str())
            .ok_or_else(|| format!("no face for {family}"))?;
        let index = recorded.get("index").and_then(Value::as_u64).unwrap_or(0);
        let face = ttf_parser::Face::parse(&set.bytes, u32::try_from(index).unwrap_or(0))
            .map_err(|e| format!("{family}: {e}"))?;
        let os2 = face
            .tables()
            .os2
            .ok_or_else(|| format!("{family}: no OS/2"))?;
        let win = numbers(recorded, "win")?;
        let ours = [
            f64::from(os2.windows_ascender()),
            f64::from(os2.windows_descender()),
        ];
        if (ours[0] - win[0]).abs() > 0.5 || (ours[1].abs() - win[1]).abs() > 0.5 {
            return Err(format!("{family}: win {ours:?}, the probe's {win:?}").into());
        }
    }
    Ok(())
}

/// Each face is kerned, once a run asks, as PowerPoint kerned it on the
/// probe: a face with a TrueType `kern` table always, one without only
/// when it is not East Asian. Malgun Gothic (`Hang`), Meiryo (`Jpan`) and
/// Microsoft JhengHei (`Hant`) carry the table and are kerned; Yu Gothic
/// (`Jpan`) and the two Noto CJK faces carry `GPOS` kerning alone and are
/// not. Microsoft YaHei, whose baselines alone the probe read, is held to
/// no kerning.
fn each_face_kerns_as_powerpoint_reads_it(rig: &Rig) -> Result<(), Failed> {
    let expected = [
        ("Calibri", false, true),
        ("Arial", false, true),
        ("Verdana", false, true),
        ("Malgun Gothic", true, true),
        ("Meiryo", true, true),
        ("Yu Gothic", true, false),
        ("Microsoft JhengHei", true, true),
        ("Noto Sans", false, true),
        ("Noto Sans CJK KR", true, false),
        ("Noto Serif CJK KR", true, false),
    ];
    for (family, east_asian, kerns) in expected {
        let ((_, file, postscript), set) = FACES
            .iter()
            .zip(&rig.faces)
            .find(|((name, _, _), _)| *name == family)
            .ok_or_else(|| format!("no face for {family}"))?;
        let count = ttf_parser::fonts_in_collection(&set.bytes).unwrap_or(1);
        let index = (0..count)
            .find(|&i| {
                ttf_parser::Face::parse(&set.bytes, i)
                    .ok()
                    .and_then(|face| postscript_name(&face))
                    .is_some_and(|name| name == *postscript)
            })
            .ok_or_else(|| format!("{file}: no {postscript}"))?;
        let face = FontFace::from_shared(Arc::clone(&set.bytes), index)
            .map_err(|e| format!("{file}: {e}"))?;
        if face.is_east_asian() != east_asian || face.kerns() != kerns {
            return Err(format!(
                "{family}: East Asian {}, kerned {}; PowerPoint {east_asian}, {kerns}",
                face.is_east_asian(),
                face.kerns()
            )
            .into());
        }
    }
    Ok(())
}

fn main() {
    let args = Arguments::from_args();
    let required = typecore_font::env::REQUIRE_FONTS.is_set();
    let faces = faces();
    let absent = faces.as_ref().err().cloned();
    if let Some(missing) = &absent
        && !args.list
    {
        println!("text_metrics_probe: ignored, {missing} is not on this machine");
    }
    let rig: Arc<Result<Rig, String>> = Arc::new(match faces {
        Ok(faces) => (|| -> Result<Rig, Failed> {
            let report = Arc::new(FontReport::default());
            let resolver = deck_resolver(&faces, &app_fonts()?, &report)
                .map_err(|e| format!("the probe's faces: {e}"))?;
            Ok(Rig {
                faces,
                resolver: Box::new(resolver),
                readings: readings()?,
            })
        })()
        .map_err(|e| format!("{e:?}")),
        Err(missing) => Err(format!("{missing} is not on this machine")),
    });
    type Check = fn(&Rig) -> Result<(), Failed>;
    let checks: [(&str, Check); 11] = [
        ("the_faces_are_powerpoints", the_faces_are_powerpoints),
        (
            "each_face_kerns_as_powerpoint_reads_it",
            each_face_kerns_as_powerpoint_reads_it,
        ),
        ("kerning_origins", |rig| origins(rig, "kerning")),
        ("kerning_faces_origins", |rig| origins(rig, "kerning-faces")),
        ("pitch_baselines", |rig| baselines(rig, "pitch", pitch_box)),
        ("mixed_baselines", |rig| baselines(rig, "mixed", mixed_box)),
        ("breaks_baselines", |rig| {
            baselines(rig, "breaks", break_box)
        }),
        ("rounding_baselines", |rig| {
            baselines(rig, "rounding", rounding_box)
        }),
        ("rounding_deep_baselines", |rig| {
            baselines(rig, "rounding-deep", rounding_box)
        }),
        ("rounding_pct_baselines", |rig| {
            baselines(rig, "rounding-pct", rounding_box)
        }),
        ("readings_hold_every_deck", |rig| {
            for deck in [
                "kerning",
                "kerning-faces",
                "pitch",
                "mixed",
                "breaks",
                "rounding",
                "rounding-deep",
                "rounding-pct",
            ] {
                if rig.readings.get(deck).and_then(Value::as_array).is_none() {
                    return Err(format!("readings.json holds no {deck}").into());
                }
            }
            Ok(())
        }),
    ];
    let trials = checks
        .into_iter()
        .map(|(name, check)| {
            let rig = Arc::clone(&rig);
            Trial::test(name, move || match rig.as_ref() {
                Ok(rig) => check(rig),
                Err(why) => Err(why.clone().into()),
            })
            .with_ignored_flag(absent.is_some() && !required)
        })
        .collect();
    libtest_mimic::run(&args, trials).exit();
}
