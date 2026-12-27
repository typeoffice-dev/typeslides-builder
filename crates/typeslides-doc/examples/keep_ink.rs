//! Usage: keep_ink <in.pptx> <out.pptx> <slide> [effect]
//!
//! Imports `in.pptx`, keeps on slide `slide` (from 0) the ink a viewer keeps from a show in the
//! form PowerPoint keeps it: a highlighter stroke in one content part and a pen stroke in
//! another (`docs/design/viewer.md` 「잉크 저장」), and writes the change into the package as the
//! viewer's session does (`slide_ink_edit`, `typeslides_pptx::set_slide_ink`). Prints the parts
//! it added. The probe in `testing/powerpoint-probes/ink-keep` opens what it writes in
//! PowerPoint.

use std::process::ExitCode;

use typecore_model::ink::{InkBrush, InkEffect, InkPoint, InkRasterOp, InkTip, InkTrace};
use typecore_package::ReadLimits;
use typeslides_doc::{
    DeckModel, ENTRY, InkEdit, build, evaluate, import_pptx, ink_part, slide_ink_edit,
};
use typeslides_pptx::{SlideId, part_names, set_slide_ink};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let (input, output, slide, effect) = match args.as_slice() {
        [_, i, o, s] => (i, o, s, None),
        [_, i, o, s, e] => (i, o, s, Some(e.as_str())),
        _ => {
            eprintln!("usage: keep_ink <in.pptx> <out.pptx> <slide> [effect]");
            return ExitCode::from(2);
        }
    };
    let effect = match effect.map(InkEffect::of) {
        None => None,
        Some(Some(e)) => Some(e),
        Some(None) => {
            eprintln!(
                "keep_ink: {} names no ink effect",
                effect.unwrap_or_default()
            );
            return ExitCode::from(2);
        }
    };
    let Ok(slide) = slide.parse::<usize>() else {
        eprintln!("keep_ink: {slide} is not a slide number");
        return ExitCode::from(2);
    };
    match keep(input, output, slide, effect) {
        Ok(added) => {
            for part in added {
                println!("added {part}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("keep_ink: {e}");
            ExitCode::FAILURE
        }
    }
}

fn keep(
    input: &str,
    output: &str,
    slide: usize,
    effect: Option<InkEffect>,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let original = std::fs::read(input)?;
    let limits = ReadLimits::default();
    let imported = import_pptx(&original)?;
    let files = imported.files;
    let built = build(&files, ENTRY, None)?;
    let names = part_names(&original, &limits)?;
    let at = |x: f64, y: f64, pressure: Option<f64>| InkPoint { x, y, pressure };
    // PowerPoint 16.114 keeps a mouse's pen stroke at 24575 of 32767.
    let mouse = Some(24_575.0 / 32_767.0);
    let pen = InkTrace {
        brush: InkBrush {
            color: [0xFF, 0x00, 0x00],
            width: 0.05292 * 360_000.0,
            height: 0.05292 * 360_000.0,
            ..InkBrush::default()
        },
        points: vec![
            at(2_540_160.0, 2_540_160.0, mouse),
            at(3_810_240.0, 3_810_240.0, mouse),
            at(5_080_320.0, 2_540_160.0, mouse),
        ],
        at: None,
    };
    let highlighter = InkTrace {
        brush: InkBrush {
            color: [0xFF, 0xFF, 0x00],
            width: 0.08819 * 360_000.0,
            height: 0.35278 * 360_000.0,
            tip: InkTip::Rectangle,
            raster_op: InkRasterOp::MaskPen,
            ..InkBrush::default()
        },
        points: vec![
            at(6_350_040.0, 3_175_200.0, None),
            at(10_160_280.0, 3_175_200.0, None),
        ],
        at: None,
    };
    // With an effect, a third part: a stroke of that effect drawn as PowerPoint's Draw tab draws
    // its pencil (`width` 0.05 cm, `height` 0.3 cm), at a mouse's pressure.
    let mut edits = vec![
        InkEdit::Add {
            traces: vec![highlighter],
        },
        InkEdit::Add { traces: vec![pen] },
    ];
    if let Some(effect) = effect {
        edits.push(InkEdit::Add {
            traces: vec![InkTrace {
                brush: InkBrush {
                    width: 0.05 * 360_000.0,
                    height: 0.3 * 360_000.0,
                    effect: Some(effect),
                    ..InkBrush::default()
                },
                points: vec![
                    at(2_540_160.0, 4_445_280.0, mouse),
                    at(5_080_320.0, 4_800_000.0, mouse),
                    at(7_620_480.0, 4_445_280.0, mouse),
                ],
                at: None,
            }],
        });
    }
    let taken = |asset: &str| names.iter().any(|n| *n == ink_part(asset));
    let change = slide_ink_edit(
        &built,
        &evaluate(&files, ENTRY)?.root,
        &files,
        slide,
        &edits,
        &taken,
    )?;
    let id = DeckModel::of(&built)
        .deck
        .slides
        .get(slide)
        .and_then(|s| imported.slide_ids.get(&s.key))
        .ok_or("the slide list gives the slide no identifier")?;
    let written = set_slide_ink(&original, SlideId(*id), &change.package, &limits, None)?.bytes;
    std::fs::write(output, written)?;
    Ok(change.added.iter().map(|a| ink_part(a)).collect())
}
