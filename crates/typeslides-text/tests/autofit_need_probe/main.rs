//! The room PowerPoint 16.114 for Mac resizes a box to (`a:spAutoFit`), measured again: the
//! autofit probe (`testing/powerpoint-probes/autofit`) typed text into boxes and read the
//! extent PowerPoint wrote, which is the text's need with the insets around it times
//! `1 + 5/512` (PowerPoint's bisection over the shape's extent). The need
//! read back from each extent is compared with what [`MeasureContext::measure_text`] gives
//! for the same body.
//!
//! - `nowrap`: one 18 pt Calibri line, `wrap="none"`, kerned from 12 pt as the deck's
//!   default text style states; the line needs its kerned width, not the column on the
//!   advance grid holding it.
//! - `stacked`: two paragraphs of 18 pt Korean and a digit, `wordArtVert`, in a box 216 pt
//!   tall wrapping and in one that does not; the columns stand as drawn, each character in
//!   the cell of its own face (Hangul in Malgun Gothic, the spaces and the digit in Calibri).
//!
//! The faces are PowerPoint for Mac's, which this repository may use but not distribute: the
//! trials read them from where they are installed and are ignored with the reason where one is
//! absent, unless `TYPECORE_REQUIRE_FONTS` is set.

use libtest_mimic::{Arguments, Failed, Trial};
use typecore_font::text_model::{
    BodyProperties, Paragraph, ParagraphProperties, RunProperties, TextBody, TextRun,
    TextVerticalType, WrapMode,
};
use typecore_font::{
    CjkPlatform, Kinsoku, PairedTextMeasurer, ScriptFontContext, default_font_mapping,
};
use typecore_text::body::{FRAME_ROUNDING_PX, MeasureConstraint, MeasureContext, TextRequest};
use typecore_text::text_block::PX_PER_PT;
use typecore_units::{HundredthPt, Pt};

#[allow(dead_code)]
#[path = "../text_metrics_probe/faces.rs"]
mod faces;
#[path = "../text_metrics_probe/rig.rs"]
mod rig;
use rig::{Rig, rig};

/// The probe's faces: family, file and PostScript name.
const FACES: [(&str, &str, &str); 2] = [
    ("Calibri", "Calibri.ttf", "Calibri"),
    ("Malgun Gothic", "malgun.ttf", "MalgunGothic"),
];

/// EMU in a point.
const EMU_PER_PT: f64 = 12_700.0;

/// What PowerPoint writes over the need of a rectangle it resizes.
const AUTOFIT_OVER_NEED: f64 = 1.0 + 5.0 / 512.0;

/// The default insets across and down a line, both sides together, in pt.
const INSETS_ACROSS_PT: f64 = 14.4;
const INSETS_DOWN_PT: f64 = 7.2;

/// The need, in pt, PowerPoint resized a box to an extent of `emu` for, less `insets_pt`.
fn need_pt(emu: f64, insets_pt: f64) -> f64 {
    emu / AUTOFIT_OVER_NEED / EMU_PER_PT - insets_pt
}

fn run(text: &str, lang: &str, kern: Option<i64>) -> TextRun {
    TextRun {
        text: text.to_owned(),
        properties: RunProperties {
            font_size: Some(Pt::new(18.0)),
            font_family: Some("Calibri".to_owned()),
            // The probe deck's theme names no Hangul face; PowerPoint drew the Hangul in
            // Malgun Gothic, its Korean default.
            font_family_ea: Some("Malgun Gothic".to_owned()),
            lang: Some(lang.to_owned()),
            kern: kern.map(HundredthPt),
            ..RunProperties::default()
        },
        field_type: None,
    }
}

fn paragraph(runs: Vec<TextRun>) -> Paragraph {
    Paragraph {
        runs,
        properties: ParagraphProperties::default(),
        end_para_run_properties: None,
    }
}

fn body(paragraphs: Vec<Paragraph>, vert: TextVerticalType, wrap: WrapMode) -> TextBody {
    TextBody {
        paragraphs,
        body_properties: BodyProperties {
            vert,
            wrap,
            ..BodyProperties::default()
        },
    }
}

/// Each comparison: what was measured, ours and PowerPoint's need in pt, and how far apart
/// they may be.
type Rows = Vec<(String, f64, f64, f64)>;

fn nowrap(ctx: &mut MeasureContext<'_>, rows: &mut Rows) {
    // The extents PowerPoint wrote (readings r5).
    let readings = [
        ("11111111", 1_120_820.0),
        ("Autofit", 836_447.0),
        ("A", 317_716.0),
        ("Autofit text line 1", 1_818_639.0),
        ("MMMM", 973_343.0),
        ("iiii", 396_262.0),
    ];
    for (text, cx) in readings {
        let body = body(
            vec![paragraph(vec![run(text, "en-US", Some(1200))])],
            TextVerticalType::Horz,
            WrapMode::None,
        );
        let m = ctx.measure_text(&TextRequest::of_body(&body), MeasureConstraint::default());
        let ours = (m.width - FRAME_ROUNDING_PX) / PX_PER_PT;
        // The need is rounded up to whole EMU before the bisection.
        rows.push((
            format!("nowrap {text:?} width"),
            ours,
            need_pt(cx, INSETS_ACROSS_PT),
            0.01,
        ));
    }
}

fn stacked(ctx: &mut MeasureContext<'_>, rows: &mut Rows) {
    let words = |n: &str| {
        paragraph(vec![
            run("자동 맞춤 한국어 문장 ", "ko-KR", None),
            run(n, "en-US", None),
        ])
    };
    let paragraphs = vec![words("1"), words("2")];
    // A box 216 pt tall that wraps: PowerPoint resized it to 1617366 EMU across (r6).
    let wrapping = body(
        paragraphs.clone(),
        TextVerticalType::WordArtVert,
        WrapMode::Square,
    );
    let m = ctx.measure_text(
        &TextRequest::of_body(&wrapping),
        MeasureConstraint {
            width: None,
            height: Some((216.0 - INSETS_DOWN_PT) * PX_PER_PT),
        },
    );
    rows.push((
        "stacked wrap square, 216 pt tall: width".to_owned(),
        m.width / PX_PER_PT,
        need_pt(1_617_366.0, INSETS_ACROSS_PT),
        0.1,
    ));
    rows.push((
        "stacked wrap square: columns".to_owned(),
        m.lines.len() as f64,
        4.0,
        0.0,
    ));
    // The same box not wrapping: 901016 EMU across and 4959627 down (r6).
    let open = body(paragraphs, TextVerticalType::WordArtVert, WrapMode::None);
    let m = ctx.measure_text(&TextRequest::of_body(&open), MeasureConstraint::default());
    rows.push((
        "stacked wrap none: width".to_owned(),
        m.width / PX_PER_PT,
        need_pt(901_016.0, INSETS_ACROSS_PT),
        0.1,
    ));
    rows.push((
        "stacked wrap none: height".to_owned(),
        (m.height - FRAME_ROUNDING_PX) / PX_PER_PT,
        need_pt(4_959_627.0, INSETS_DOWN_PT),
        0.15,
    ));
}

fn needs(rig: &Rig) -> Result<(), Failed> {
    let script = ScriptFontContext::empty();
    let mapping = default_font_mapping();
    let measurer =
        PairedTextMeasurer::new(rig.resolver.as_ref(), &script, &mapping, CjkPlatform::MacOs);
    let mut ctx = MeasureContext::new(Box::new(measurer), Kinsoku::default());
    let mut rows = Rows::new();
    nowrap(&mut ctx, &mut rows);
    stacked(&mut ctx, &mut rows);
    let mut misses = Vec::new();
    for (label, ours, theirs, tolerance) in &rows {
        println!("{label}: ours {ours:.3}, PowerPoint {theirs:.3}");
        if (ours - theirs).abs() > tolerance + 1e-9 {
            misses.push(format!("{label}: ours {ours:.3}, PowerPoint {theirs:.3}"));
        }
    }
    if misses.is_empty() {
        Ok(())
    } else {
        Err(misses.join("\n").into())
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
        println!("autofit_need_probe: ignored, {absent} is not on this machine");
    }
    let absent = found.is_err();
    let trial = Trial::test(
        "autofit_needs_what_powerpoint_resized_to",
        move || match found {
            Ok(bytes) => needs(&rig(bytes)?),
            Err(absent) => Err(format!("{absent} is not on this machine").into()),
        },
    )
    .with_ignored_flag(absent && !required);
    libtest_mimic::run(&args, vec![trial]).exit();
}
