//! Measurement: the column a line is fitted to, the height a block takes, the cache
//! that answers the same question twice, and a text body's `a:bodyPr` reaching the
//! request.

use typecore_font::shaping::ADVANCE_GRID_PX;
use typecore_font::text_model::{
    AutoFit, BodyProperties, Paragraph, ParagraphAlignment, ParagraphProperties, RunProperties,
    SpacingValue, TextBody, TextRun, TextVerticalType, VerticalAnchor, WrapMode,
};
use typecore_font::{HeuristicTextMeasurer, Kinsoku, TextMeasurer};
use typecore_text::autofit::{
    FitFrame, NormalFit, POWERPOINT_RANGES, fit_text, request_with, step,
};
use typecore_text::body::{
    FRAME_ROUNDING_PX, Insets, MeasureConstraint, MeasureContext, TextFlow, TextRequest,
};
use typecore_text::drawn::stacked::stacked_extent;
use typecore_text::drawn::{DrawRequest, draw_body};
use typecore_text::text_block::PX_PER_PT;
use typecore_text::{
    BlockAnchor, BlockBox, WrapColumn, column_holding, layout_paragraphs, place_paragraphs,
};
use typecore_units::{Emu, HundredthPt, Pt};

/// The repository keeps no licensed font files, so these read the estimate a build with
/// no font files reads.
fn ctx() -> MeasureContext<'static> {
    MeasureContext::new(Box::new(HeuristicTextMeasurer), Kinsoku::default())
}

fn paragraph(text: &str, size_pt: f64, family: &str) -> Paragraph {
    Paragraph {
        runs: vec![TextRun {
            text: text.to_owned(),
            properties: RunProperties {
                font_size: Some(Pt::new(size_pt)),
                font_family: Some(family.to_owned()),
                font_family_ea: Some(family.to_owned()),
                ..RunProperties::default()
            },
            field_type: None,
        }],
        properties: ParagraphProperties::default(),
        end_para_run_properties: None,
    }
}

fn request(text: &str) -> TextRequest {
    TextRequest::new(vec![paragraph(text, 18.0, "Arial")], Pt::new(18.0))
}

fn width(w: f64) -> MeasureConstraint {
    MeasureConstraint {
        width: Some(w),
        height: None,
    }
}

/// The natural width holds every line: at that width, and at that width rounded down
/// to whole EMU as a frame is written, the words stay on one line; one advance grid
/// step narrower, they break.
#[test]
fn the_natural_width_holds_the_words_through_the_frames_emu_rounding() {
    let mut ctx = ctx();
    let request = request("Antidisestablishmentarianism");
    let natural = ctx.measure_text(&request, MeasureConstraint::default());
    assert_eq!(natural.lines.len(), 1);
    let held = natural.width - FRAME_ROUNDING_PX;
    let steps = held / ADVANCE_GRID_PX;
    assert!(
        (steps - steps.round()).abs() < 1e-6,
        "{held} px is not on the grid"
    );

    let mut lines_at = |w: f64| ctx.measure_text(&request, width(w)).lines.len();
    let emu_floor = (natural.width * 9525.0).floor() / 9525.0;
    assert_eq!(lines_at(natural.width), 1);
    assert_eq!(lines_at(emu_floor), 1);
    assert!(lines_at(held - ADVANCE_GRID_PX) > 1);
}

#[test]
fn a_boxs_height_is_the_blocks_height() {
    let mut ctx = ctx();
    let paragraphs = vec![
        paragraph(
            "The quick brown fox jumps over the lazy dog, and then does it again.",
            18.0,
            "Arial",
        ),
        paragraph("A second paragraph, to bring the gaps in.", 14.0, "Arial"),
    ];
    let request = TextRequest::new(paragraphs.clone(), Pt::new(18.0));
    let measured = ctx.measure_text(&request, width(240.6));
    let expected = layout_paragraphs(
        &paragraphs,
        18.0,
        true,
        &WrapColumn::new(240.6),
        0.0,
        1.0,
        ctx.fonts(),
    );
    assert!((measured.height - expected.height).abs() < 1e-9);
    let widest = expected
        .lines
        .iter()
        .map(|l| column_holding(l.width))
        .fold(0.0, f64::max);
    assert!((measured.width - widest - FRAME_ROUNDING_PX).abs() < 1e-9);
    assert_eq!(measured.lines.len(), expected.lines.len());
    assert!(measured.lines.len() > 1, "the words were meant to wrap");
}

/// The lines handed back are the lines `place_paragraphs` places, so a caret drawn on
/// them lands where the renderer drew the glyph.
#[test]
fn the_lines_are_place_paragraphss_own() {
    let mut ctx = ctx();
    let mut centred = paragraph("One line, held in the middle.", 20.0, "Arial");
    centred.properties.alignment = Some(ParagraphAlignment::Ctr);
    let paragraphs = vec![centred];
    let insets = Insets {
        left: 9.6,
        right: 9.6,
        top: 4.8,
        bottom: 4.8,
    };
    let request = TextRequest {
        insets,
        anchor: BlockAnchor::Centre,
        ..TextRequest::new(paragraphs.clone(), Pt::new(20.0))
    };
    let at = MeasureConstraint {
        width: Some(300.6),
        height: Some(120.0),
    };
    let measured = ctx.measure_text(&request, at);
    let expected = place_paragraphs(
        &paragraphs,
        BlockBox {
            width: 300.6 + insets.left + insets.right,
            height: 120.0,
            margin_left: insets.left,
            margin_right: insets.right,
            margin_top: insets.top,
            margin_bottom: insets.bottom,
            anchor: BlockAnchor::Centre,
            spc_first_last_para: false,
            face_lines: false,
        },
        20.0,
        true,
        0.0,
        1.0,
        false,
        &Kinsoku::default(),
        ctx.fonts(),
    );
    assert_eq!(measured.lines, expected);
}

#[test]
fn an_unconstrained_probe_never_wraps() {
    let mut ctx = ctx();
    let request = request("A sentence long enough that it would certainly wrap in a column.");
    assert_eq!(
        ctx.measure_text(&request, MeasureConstraint::default())
            .lines
            .len(),
        1
    );
}

/// A text box probed at zero reports its natural size; taken literally, a zero width
/// puts every token on its own line. The measurement path does not choose.
#[test]
fn an_empty_width_is_the_nodes_own_question() {
    let mut ctx = ctx();
    let request = request("A sentence long enough that it would certainly wrap in a column.");
    let empty = width(0.0);
    assert!(ctx.measure_text(&request, empty).lines.len() > 5);
    let probed = ctx.measure_text(&request, empty.without_empty_width());
    let unbounded = ctx.measure_text(&request, MeasureConstraint::default());
    assert_eq!(probed.lines.len(), 1);
    assert!((probed.width - unbounded.width).abs() < 1e-9);
}

#[test]
fn no_wrap_measures_one_line_at_any_width() {
    let mut ctx = ctx();
    let request = TextRequest {
        wrap: false,
        ..request("A sentence long enough that it would certainly wrap in a column.")
    };
    assert_eq!(ctx.measure_text(&request, width(40.0)).lines.len(), 1);
}

/// The same words at the same width are measured once, and asking again K times keeps
/// one entry.
#[test]
fn the_same_block_is_measured_once_and_repeats_retain_nothing_more() {
    let mut ctx = ctx();
    let request = request("Measured once");
    assert_eq!(ctx.cached(), 0);
    let first = ctx.measure_text(&request, width(200.0));
    for _ in 0..1000 {
        assert_eq!(ctx.measure_text(&request, width(200.0)), first);
    }
    assert_eq!(ctx.cached(), 1);
    ctx.measure_text(&request, width(150.0));
    assert_eq!(ctx.cached(), 2);
    let bigger = TextRequest::new(
        vec![paragraph("Measured once", 24.0, "Arial")],
        Pt::new(24.0),
    );
    ctx.measure_text(&bigger, width(200.0));
    assert_eq!(ctx.cached(), 3);
}

/// Single spacing is `100_000`, a percentage times a thousand.
const PERCENT: f64 = 100_000.0;
const LEADING_SIZE_PT: f64 = 20.0;

fn spaced(text: &str, factor: f64) -> Paragraph {
    let mut para = paragraph(text, LEADING_SIZE_PT, "Arial");
    para.properties.line_spacing = Some(factor * PERCENT);
    para
}

fn first_baseline(
    ctx: &mut MeasureContext<'_>,
    paragraphs: &[Paragraph],
    anchor: BlockAnchor,
    is_table_cell: bool,
) -> f64 {
    let request = TextRequest {
        anchor,
        is_table_cell,
        ..TextRequest::new(paragraphs.to_vec(), Pt::new(LEADING_SIZE_PT))
    };
    ctx.measure_text(
        &request,
        MeasureConstraint {
            width: Some(300.0),
            height: Some(200.0),
        },
    )
    .lines
    .first()
    .expect("the block holds a line")
    .baseline
}

/// A frame held at the top and spaced above single puts its first baseline three
/// quarters of the way down its first line box (PowerPoint 16.113 for Mac: 54.0 pt for
/// 40 pt at 150 %, Calibri, Arial and MS Gothic alike).
#[test]
fn a_top_held_frame_sits_three_quarters_down_its_box() {
    let mut ctx = ctx();
    let spacing = 2.0;
    let paragraphs = vec![spaced("One line, spaced double.", spacing)];
    let frame = first_baseline(&mut ctx, &paragraphs, BlockAnchor::Top, false);
    let three_quarters = 0.75 * 1.2 * spacing * LEADING_SIZE_PT * PX_PER_PT;
    assert!(
        (frame - three_quarters).abs() < 1e-9,
        "{frame} is not {three_quarters}"
    );
}

/// A cell sets its first line as a frame does (`testing/powerpoint-probes/cell-spacing`,
/// `anchored-spacing`): at the top under any spacing, and at the middle and the foot of a
/// box both are laid out in at once.
#[test]
fn a_cell_sets_its_first_line_as_a_frame_does() {
    let mut ctx = ctx();
    for spacing in [0.7, 1.0, 1.5, 2.0] {
        let paragraphs = vec![spaced("One line.", spacing)];
        for anchor in [BlockAnchor::Top, BlockAnchor::Centre, BlockAnchor::Bottom] {
            let frame = first_baseline(&mut ctx, &paragraphs, anchor, false);
            let cell = first_baseline(&mut ctx, &paragraphs, anchor, true);
            assert!(
                (frame - cell).abs() < 1e-9,
                "{anchor:?} at {spacing}: {cell} and {frame}"
            );
        }
    }
}

/// The words of a cell are as high as they reach: from the top of the first line's box to
/// the single descent of the last line, however its spacing cuts its box
/// (`testing/powerpoint-probes/cell-spacing`: at 16 pt and 70 % a line of Arial makes its row
/// 13.7 pt high, at 200 % 32.4 pt).
#[test]
fn a_cells_words_end_at_the_descent_of_their_last_line() {
    let mut ctx = ctx();
    let single = 1.2 * LEADING_SIZE_PT;
    for spacing in [0.7, 0.9, 1.0, 1.5, 2.0] {
        for lines in [1, 3] {
            let mut words = spaced("Hx", spacing);
            let line = words.runs[0].clone();
            for _ in 1..lines {
                let mut line_break = line.clone();
                line_break.text = "\n".to_owned();
                words.runs.extend([line_break, line.clone()]);
            }
            let paragraphs = vec![words];
            let first = first_baseline(&mut ctx, &paragraphs, BlockAnchor::Top, true);
            let request = TextRequest {
                is_table_cell: true,
                ..TextRequest::new(paragraphs.clone(), Pt::new(LEADING_SIZE_PT))
            };
            let height = ctx.measure_text(&request, width(300.0)).height / PX_PER_PT;
            let ratio = HeuristicTextMeasurer.get_ascender_ratio(Some("Arial"), Some("Arial"));
            let descent = single - LEADING_SIZE_PT * ratio;
            let steps = (lines - 1) as f64 * spacing * single;
            let reach = first / PX_PER_PT + steps + descent;
            // The baseline stands on a whole point, the height is not rounded.
            assert!(
                (height - reach).abs() <= 0.5 + 1e-9,
                "{lines} at {spacing}: {height} and {reach}"
            );
        }
    }
}

#[test]
fn a_bodys_insets_anchor_autofit_and_direction_reach_the_request() {
    let body = TextBody {
        paragraphs: vec![paragraph("Body", 24.0, "Arial")],
        body_properties: BodyProperties {
            anchor: VerticalAnchor::Ctr,
            margin_left: Emu::new(190_500),
            margin_top: Emu::new(0),
            auto_fit: AutoFit::NormAutofit,
            font_scale: 0.75,
            ln_spc_reduction: 0.1,
            vert: TextVerticalType::EaVert,
            ..BodyProperties::default()
        },
    };
    let request = TextRequest::of_body(&body);
    assert_eq!(request.insets.left, 20.0);
    assert_eq!(request.insets.right, 9.6);
    assert_eq!(request.insets.top, 0.0);
    assert_eq!(request.anchor, BlockAnchor::Centre);
    assert_eq!((request.font_scale, request.ln_spc_reduction), (0.75, 0.1));
    assert_eq!(request.flow, TextFlow::Turned);
    for (vert, flow) in [
        (TextVerticalType::Horz, TextFlow::Across),
        (TextVerticalType::Vert270, TextFlow::Turned),
        (TextVerticalType::WordArtVert, TextFlow::Stacked),
        (TextVerticalType::WordArtVertRtl, TextFlow::Stacked),
    ] {
        let mut stated = body.clone();
        stated.body_properties.vert = vert;
        assert_eq!(TextRequest::of_body(&stated).flow, flow, "{vert:?}");
    }
    // What a run without a size is set at, whatever the others state.
    assert_eq!(request.default_font_size, Pt::new(18.0));

    // A shape that grows to its text states its scales, and they do not apply.
    let grown = TextBody {
        body_properties: BodyProperties {
            auto_fit: AutoFit::SpAutofit,
            font_scale: 0.5,
            ..BodyProperties::default()
        },
        ..body
    };
    assert_eq!(TextRequest::of_body(&grown).font_scale, 1.0);
}

/// The settings `fit_text` climbs to make the words fit the box they overflow, and the
/// settings one step larger do not.
#[test]
fn the_shrink_settings_fit_the_words_in_the_box() {
    let mut ctx = ctx();
    let text =
        "A paragraph long enough to need several lines in a small box, and then some more words.";
    let request = TextRequest::new(vec![paragraph(text, 28.0, "Arial")], Pt::new(28.0));
    let (w, h) = (200.0, 80.0);
    assert!(ctx.measure_text(&request, width(w)).height > h);
    let frame = FitFrame {
        request: request.clone(),
        vert: TextVerticalType::Horz,
        wrap: WrapMode::Square,
        warped: false,
        geometry: None,
    };
    let emu = (w * 9525.0, h * 9525.0);
    let fit = fit_text(&mut ctx, &frame, emu, NormalFit::FULL);
    assert!(fit.font_scale < 100_000, "{fit:?}");
    let drawn = request_with(&request, fit);
    assert!(ctx.measure_text(&drawn, width(w)).height <= h);
    let larger = step(POWERPOINT_RANGES, false, fit);
    let drawn = request_with(&request, larger);
    assert!(ctx.measure_text(&drawn, width(w)).height > h);
}

/// A body runs past a box at the first line whose room ends below the box's bottom
/// inset: three one-line paragraphs in a box holding two give the third paragraph's
/// start; a box holding all three, or one too short for the first line, gives none.
#[test]
fn a_body_runs_past_its_box_at_the_first_line_below_the_bottom_inset() {
    let mut ctx = ctx();
    let paragraphs: Vec<Paragraph> = ["one", "two", "three"]
        .into_iter()
        .map(|t| paragraph(t, 18.0, "Arial"))
        .collect();
    let mut request = TextRequest::new(paragraphs, Pt::new(18.0));
    request.insets = Insets {
        left: 0.0,
        right: 0.0,
        top: 5.0,
        bottom: 5.0,
    };
    let line = ctx
        .measure_text(&request, width(400.0))
        .lines
        .get(1)
        .map(|l| l.line.height)
        .expect("a second line");
    let two_lines = 10.0 + 2.0 * line + 0.5;
    assert_eq!(
        ctx.first_line_past(&request, 400.0, two_lines),
        Some((2, 0))
    );
    assert_eq!(
        ctx.first_line_past(&request, 400.0, 10.0 + 4.0 * line),
        None
    );
    assert_eq!(ctx.first_line_past(&request, 400.0, 1.0), None);
}

/// A measured block stands its lines where the body is drawn with them, for every
/// anchor and with `@spcFirstLastPara` set or not: a block held at the middle or the
/// foot is held by the first paragraph's space before and the last's space after
/// when the body states the flag.
#[test]
fn a_measured_block_is_held_as_the_body_is_drawn() {
    let pts = |value: i64| {
        Some(SpacingValue::Pts {
            value: HundredthPt::new(value),
        })
    };
    let mut failures = Vec::new();
    for anchor in [VerticalAnchor::T, VerticalAnchor::Ctr, VerticalAnchor::B] {
        for first_last in [false, true] {
            let mut paragraphs = vec![
                paragraph("first paragraph", 18.0, "Arial"),
                paragraph("last paragraph", 18.0, "Arial"),
            ];
            for para in &mut paragraphs {
                para.properties.space_before = pts(1800);
                para.properties.space_after = pts(900);
            }
            let body = TextBody {
                paragraphs,
                body_properties: BodyProperties {
                    anchor,
                    spc_first_last_para: first_last,
                    ..BodyProperties::default()
                },
            };
            let request = TextRequest::of_body(&body);
            assert_eq!(request.spc_first_last_para, first_last);
            let (w, h) = (300.0, 200.0);
            let measured = ctx().measure_text(
                &request,
                MeasureConstraint {
                    width: Some(w - request.insets.left - request.insets.right),
                    height: Some(h),
                },
            );
            let none = |_: usize, _: usize| false;
            let drawn = draw_body(
                &DrawRequest {
                    body: &body,
                    width: w,
                    height: h,
                    correction: 1.0,
                    is_table_cell: false,
                    kinsoku: &Kinsoku::default(),
                    equations: None,
                    highlighted: &none,
                },
                &HeuristicTextMeasurer,
            );
            for (i, (placed, line)) in measured.lines.iter().zip(&drawn.lines).enumerate() {
                if (placed.baseline - line.baseline).abs() >= 0.5 {
                    failures.push(format!(
                        "{anchor:?} fl={first_last}: line {i} measured {}, drawn {}",
                        placed.baseline, line.baseline
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A stacked request (`wordArtVert`) is as wide as the columns its drawing fills stand
/// side by side and as tall as the longest, one placed line a column: in a box 100 px
/// tall, `가나다라마바` stands in columns of as many cells as fit, where a turned request
/// would lay the same words out as one turned line.
#[test]
fn a_stacked_request_measures_the_columns_its_drawing_fills() {
    let mut body = TextBody {
        paragraphs: vec![paragraph("가나다라마바", 18.0, "Malgun Gothic")],
        body_properties: BodyProperties {
            vert: TextVerticalType::WordArtVert,
            ..BodyProperties::default()
        },
    };
    let request = TextRequest::of_body(&body);
    assert_eq!(request.flow, TextFlow::Stacked);
    let height = 100.0;
    let measured = ctx().measure_text(
        &request,
        MeasureConstraint {
            width: None,
            height: Some(height),
        },
    );
    let none = |_: usize, _: usize| false;
    let ins = request.insets;
    body.body_properties.wrap = WrapMode::Square;
    let drawn = draw_body(
        &DrawRequest {
            body: &body,
            width: 1.0e7,
            height: height + ins.top + ins.bottom,
            correction: 1.0,
            is_table_cell: false,
            kinsoku: &Kinsoku::default(),
            equations: None,
            highlighted: &none,
        },
        &HeuristicTextMeasurer,
    );
    let (across, down) = stacked_extent(&drawn.stacked);
    assert!(drawn.stacked.len() > 1, "{:?}", drawn.stacked);
    assert_eq!(measured.lines.len(), drawn.stacked.len());
    assert!(
        (measured.width - across).abs() < 1e-9,
        "{} {across}",
        measured.width
    );
    assert!(
        (measured.height - FRAME_ROUNDING_PX - down).abs() < 1e-9,
        "{} {down}",
        measured.height
    );
    assert!(down <= height + 0.01, "{down}");
    // The columns' starts and the characters each holds.
    let starts: Vec<(usize, usize)> = measured
        .lines
        .iter()
        .map(|l| (l.line.start, l.line.end))
        .collect();
    assert_eq!(starts.first().map(|s| s.0), Some(0));
    assert_eq!(starts.last().map(|s| s.1), Some(6));
}

/// A stacked request with no height, or one that does not wrap, stands each paragraph
/// in one column, however short the box: two paragraphs make two columns.
#[test]
fn a_stacked_request_without_wrapping_stands_a_paragraph_in_one_column() {
    let body = TextBody {
        paragraphs: vec![
            paragraph("가나다라마바", 18.0, "Malgun Gothic"),
            paragraph("사아자", 18.0, "Malgun Gothic"),
        ],
        body_properties: BodyProperties {
            vert: TextVerticalType::WordArtVert,
            wrap: WrapMode::None,
            ..BodyProperties::default()
        },
    };
    let request = TextRequest::of_body(&body);
    let mut ctx = ctx();
    let short = ctx.measure_text(
        &request,
        MeasureConstraint {
            width: None,
            height: Some(30.0),
        },
    );
    let open = ctx.measure_text(&request, MeasureConstraint::default());
    assert_eq!(short.lines.len(), 2);
    assert_eq!(short, open);
    assert!(
        (open.lines[0].line.width - 2.0 * open.lines[1].line.width).abs() < 1e-9,
        "{:?}",
        open.lines
    );
}

/// A stacked request runs past a box at its right inset: in a box holding two of its
/// columns, the first line past is the third column's first character.
#[test]
fn a_stacked_request_runs_past_the_box_at_its_right() {
    let body = TextBody {
        paragraphs: vec![paragraph("가나다라마바", 18.0, "Malgun Gothic")],
        body_properties: BodyProperties {
            vert: TextVerticalType::WordArtVert,
            margin_left: Emu::new(0),
            margin_right: Emu::new(0),
            margin_top: Emu::new(0),
            margin_bottom: Emu::new(0),
            ..BodyProperties::default()
        },
    };
    let request = TextRequest::of_body(&body);
    let mut ctx = ctx();
    let columns = ctx.measure_text(
        &request,
        MeasureConstraint {
            width: None,
            height: Some(70.0),
        },
    );
    assert!(columns.lines.len() >= 3, "{:?}", columns.lines);
    let two = columns.lines[1].top + columns.lines[1].line.height;
    let past = ctx.first_line_past(&request, two + 0.5, 70.0);
    assert_eq!(past, Some((0, columns.lines[2].line.start)));
    assert_eq!(ctx.first_line_past(&request, 1000.0, 70.0), None);
}
