//! A displayed equation is measured for layout at the width it is drawn at: the column
//! its line is set in (`drawn::limit_equation_widths`).

use typecore_font::text_model::{
    BodyProperties, Paragraph, ParagraphProperties, RunProperties, TextBody, TextRun,
};
use typecore_font::{HeuristicTextMeasurer, Kinsoku};
use typecore_math::typeset::MathFontSource;
use typecore_text::body::{MeasureConstraint, MeasureContext, TextRequest};
use typecore_text::drawn::limit_equation_widths;
use typecore_text::{EquationFace, MathMeasurer};
use typecore_units::Pt;

/// A paragraph of one run standing in for `markup`, at 18 pt; `words` beside it when given.
fn paragraph(markup: &str, words: Option<&str>) -> Paragraph {
    let run = |text: &str, math: Option<&str>| TextRun {
        text: text.to_owned(),
        properties: RunProperties {
            font_size: Some(Pt::new(18.0)),
            math: math.map(str::to_owned),
            ..RunProperties::default()
        },
        field_type: None,
    };
    let mut runs = Vec::new();
    if let Some(words) = words {
        runs.push(run(words, None));
    }
    runs.push(run("", Some(markup)));
    Paragraph {
        runs,
        properties: ParagraphProperties::default(),
        end_para_run_properties: None,
    }
}

/// `a+a+...+a`, wide enough at 18 pt to break in a narrow column.
fn long_sum() -> String {
    typecore_math::latex_to_omml(&vec!["a"; 24].join("+")).expect("converts")
}

/// The height `paragraphs` take at a column `width` px wide.
fn height(face: &EquationFace<'_>, paragraphs: Vec<Paragraph>, width: f64) -> f64 {
    let measurer = MathMeasurer::new(Box::new(HeuristicTextMeasurer), face);
    let mut ctx = MeasureContext::new(Box::new(measurer), Kinsoku::default());
    let request = TextRequest::new(paragraphs, Pt::new(18.0));
    ctx.measure_text(
        &request,
        MeasureConstraint {
            width: Some(width),
            height: None,
        },
    )
    .height
}

/// The paragraphs as drawing sets them in a column `width` px wide.
fn as_drawn(paragraphs: Vec<Paragraph>, width: f64) -> Vec<Paragraph> {
    let body = TextBody {
        paragraphs,
        body_properties: BodyProperties::default(),
    };
    limit_equation_widths(body, width).paragraphs
}

#[test]
fn a_displayed_equation_is_measured_at_its_column_width() {
    let face = EquationFace::of(MathFontSource::bundled());
    let narrow = 200.0;
    let alone = vec![paragraph(&long_sum(), None)];
    let measured = height(&face, alone.clone(), narrow);
    let drawn = height(&face, as_drawn(alone.clone(), narrow), narrow);
    let one_line = height(&face, alone, 20_000.0);
    assert!(
        drawn > one_line,
        "the equation breaks: {drawn} against {one_line}"
    );
    assert!(
        (measured - drawn).abs() < 1e-9,
        "layout {measured}, drawing {drawn}"
    );
}

#[test]
fn an_equation_sharing_its_paragraph_with_words_is_not_limited() {
    let face = EquationFace::of(MathFontSource::bundled());
    let narrow = 200.0;
    let beside = vec![paragraph(&long_sum(), Some("words "))];
    let measured = height(&face, beside.clone(), narrow);
    let drawn = height(&face, as_drawn(beside, narrow), narrow);
    assert!(
        (measured - drawn).abs() < 1e-9,
        "layout {measured}, drawing {drawn}"
    );
}
