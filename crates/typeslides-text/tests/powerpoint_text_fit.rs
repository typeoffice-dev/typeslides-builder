//! PowerPoint's line breaks at widths around one line's width, replayed through the
//! measurement a layout asks: every box of `testing/powerpoint-probes/text-fit` breaks
//! into as many lines here as PowerPoint broke it into, and a natural width written as a
//! whole-EMU frame is one PowerPoint keeps on one line.
//!
//! PowerPoint read the boxes in Calibri; the app font set holds Carlito, whose digits and
//! space have Calibri's advances, under Calibri's name.

use crate::common;

use std::collections::BTreeSet;
use std::sync::Arc;

use typecore_font::text_model::{Paragraph, ParagraphProperties, RunProperties, TextRun};
use typecore_font::{Kinsoku, SetFont, font_set_measurer};
use typecore_text::body::{Insets, MeasureConstraint, MeasureContext, TextRequest};
use typecore_units::Pt;

const EMU_PER_PX: f64 = 9525.0;
const EMU_PER_EIGHTH_PT: f64 = 12700.0 / 8.0;

struct Reading {
    text: String,
    size_pt: f64,
    line_eighths: i64,
    cx_emu: i64,
    powerpoint_lines: usize,
}

fn readings() -> Vec<Reading> {
    let path = common::root().join("testing/powerpoint-probes/text-fit/readings.tsv");
    let source = std::fs::read_to_string(&path).expect("the probe's readings are committed");
    source
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 5, "a reading has five fields: {line:?}");
            Reading {
                text: fields[0].to_owned(),
                size_pt: fields[1].parse().expect("a size"),
                line_eighths: fields[2].parse().expect("a line width"),
                cx_emu: fields[3].parse().expect("a box width"),
                powerpoint_lines: fields[4].parse().expect("a line count"),
            }
        })
        .collect()
}

fn ctx() -> MeasureContext<'static> {
    let measurer = font_set_measurer(&[SetFont {
        bytes: Arc::new(common::font("Carlito-Regular.ttf")),
        family: Some("Calibri".to_owned()),
    }])
    .expect("Carlito measures");
    MeasureContext::new(Box::new(measurer), Kinsoku::default())
}

fn request(text: &str, size_pt: f64) -> TextRequest {
    let paragraph = Paragraph {
        runs: vec![TextRun {
            text: text.to_owned(),
            properties: RunProperties {
                font_size: Some(Pt::new(size_pt)),
                font_family: Some("Calibri".to_owned()),
                lang: Some("en-US".to_owned()),
                ..RunProperties::default()
            },
            field_type: None,
        }],
        properties: ParagraphProperties::default(),
        end_para_run_properties: None,
    };
    let mut request = TextRequest::new(vec![paragraph], Pt::new(size_pt));
    request.insets = Insets::default();
    request
}

fn at_width(px: f64) -> MeasureConstraint {
    MeasureConstraint {
        width: Some(px),
        height: None,
    }
}

#[test]
fn every_box_breaks_into_the_lines_powerpoint_broke_it_into() {
    let readings = readings();
    assert!(
        readings.iter().any(|r| r.powerpoint_lines == 1)
            && readings.iter().any(|r| r.powerpoint_lines == 2),
        "the readings hold boxes on both sides of the line's width"
    );
    let mut ctx = ctx();
    let mut differing = Vec::new();
    for r in &readings {
        let lines = ctx
            .measure_text(
                &request(&r.text, r.size_pt),
                at_width(r.cx_emu as f64 / EMU_PER_PX),
            )
            .lines
            .len();
        if lines != r.powerpoint_lines {
            differing.push(format!(
                "{:?} at {} pt in {} EMU: {lines} lines, PowerPoint {}",
                r.text, r.size_pt, r.cx_emu, r.powerpoint_lines
            ));
        }
    }
    assert!(differing.is_empty(), "{}", differing.join("\n"));
}

/// The narrowest box PowerPoint kept on one line is the line's width rounded up to the
/// next whole EMU; a natural width, rounded to the nearest EMU as a frame is written,
/// is never under it and at most two EMU over it.
#[test]
fn a_natural_width_written_as_a_frame_is_one_powerpoint_keeps_on_one_line() {
    let readings = readings();
    let mut ctx = ctx();
    let mut seen = BTreeSet::new();
    for r in &readings {
        if !seen.insert((r.text.clone(), r.line_eighths)) {
            continue;
        }
        let narrowest_held = readings
            .iter()
            .filter(|o| o.text == r.text && o.line_eighths == r.line_eighths)
            .filter(|o| o.powerpoint_lines == 1)
            .map(|o| o.cx_emu)
            .min()
            .expect("a box PowerPoint kept on one line");
        assert_eq!(
            narrowest_held,
            (r.line_eighths as f64 * EMU_PER_EIGHTH_PT).ceil() as i64,
            "PowerPoint held {:?} at {} pt from the line's width rounded up",
            r.text,
            r.size_pt
        );
        let request = request(&r.text, r.size_pt);
        let natural = ctx.measure_text(&request, MeasureConstraint::default());
        let frame = (natural.width * EMU_PER_PX).round_ties_even() as i64;
        assert!(
            (narrowest_held..=narrowest_held + 2).contains(&frame),
            "{:?} at {} pt: frame {frame} EMU, PowerPoint holds it from {narrowest_held}",
            r.text,
            r.size_pt
        );
        let lines = ctx
            .measure_text(&request, at_width(frame as f64 / EMU_PER_PX))
            .lines
            .len();
        assert_eq!(lines, 1);
    }
}
