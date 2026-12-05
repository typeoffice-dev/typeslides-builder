//! Where a line breaks around the symbols PowerPoint draws in the East Asian slot and the
//! vertical, compatibility and small forms, against every reading of
//! TypeCORE's `testing/powerpoint-probes/east-asian-slot` (`breaks`, `kinsoku`, `hangul`, `spaced`, `korean` and `glued`): PowerPoint
//! 16.114 for Mac setting `xx aaaa`, `xx 1234` and `日日日日`, then a mark, then `bbbb`, `5678`
//! and `日日日日`, and spaced Hangul around the mark, in a column as wide as the text through
//! the mark and in one as wide as the text before it, each 1 pt wider, under `en-US`, `ja-JP`,
//! `zh-CN`, `zh-TW` and `ko-KR` (CJK equality: each East Asian language is read).
//!
//! The readings are the first line of each box. The column is laid out again here with
//! every character 10 px and a space 5 px, 1 px wider than what was meant to fit, so the
//! next character is the first that does not, as it was in PowerPoint's faces.

#[path = "../../typeslides-model/tests/typecore/mod.rs"]
mod typecore;

use serde_json::Value;
use typecore_font::text_measurer::{FontStyle, TextMeasurer};
use typecore_font::text_model::{Paragraph, ParagraphProperties, RunProperties, TextRun};
use typecore_text::text_wrap::{WrapColumn, wrap_paragraph_with_first_line};

struct TenPx;

impl TextMeasurer for TenPx {
    fn measure_text_width(
        &self,
        text: &str,
        _font_size_pt: f64,
        _style: FontStyle,
        _font_family: Option<&str>,
        _font_family_ea: Option<&str>,
    ) -> f64 {
        text.chars()
            .map(|c| if c == ' ' { 5.0 } else { 10.0 })
            .sum()
    }

    fn get_line_height_ratio(&self, _: Option<&str>, _: Option<&str>) -> f64 {
        1.2
    }

    fn get_ascender_ratio(&self, _: Option<&str>, _: Option<&str>) -> f64 {
        0.8
    }
}

fn readings() -> Value {
    let bytes = typecore::read("powerpoint-probes/east-asian-slot/readings.json");
    serde_json::from_slice(&bytes).expect("the readings parse")
}

/// The first line of `text` in a run of `lang`, in a column 1 px wider than `fitted`,
/// spaces left out as the readings leave them out.
fn first_line(text: &str, fitted: &str, lang: &str) -> String {
    let paragraph = Paragraph {
        runs: vec![TextRun {
            text: text.to_owned(),
            properties: RunProperties {
                lang: Some(lang.to_owned()),
                ..RunProperties::default()
            },
            field_type: None,
        }],
        properties: ParagraphProperties {
            east_asian_line_break: Some(true),
            latin_line_break: Some(false),
            hanging_punctuation: Some(true),
            ..ParagraphProperties::default()
        },
        end_para_run_properties: None,
    };
    let column = WrapColumn::new(
        TenPx.measure_text_width(fitted, 0.0, FontStyle::default(), None, None) + 1.0,
    );
    let lines = wrap_paragraph_with_first_line(&paragraph, &column, 18.0, 1.0, &TenPx, &|_| None);
    lines
        .first()
        .map(|line| {
            line.segments
                .iter()
                .map(|s| s.text.as_str())
                .collect::<String>()
        })
        .unwrap_or_default()
        .replace(' ', "")
}

/// The contexts in which a `zh-TW` run hung `］` past the column: the mark alone between two
/// spaces. It opened the next line when it touched the word before it, and
/// `EastAsianBreaking::hangs` keeps `］` back for `zh-TW`, from the 16.113 reading; these boxes
/// stay unasserted until a probe settles which build and which neighbours decide it.
const ZH_TW_BRACKET_HANGS: [&str; 4] = [
    "hangul-spaced",
    "spaced-ideographs",
    "spaced-digits",
    "spaced-latin",
];

#[test]
fn lines_break_around_east_asian_symbols_where_powerpoint_broke_them() {
    let readings = readings();
    let boxes: Vec<&Value> = ["breaks", "kinsoku", "hangul", "spaced", "korean", "glued"]
        .iter()
        .flat_map(|deck| readings[deck].as_array().expect("break readings"))
        .collect();
    let mut failures = Vec::new();
    let mut unasserted = 0;
    for reading in &boxes {
        let text = reading["text"].as_str().expect("a text");
        let mark = reading["mark"].as_str().expect("a mark");
        let lang = reading["lang"].as_str().expect("a language");
        let kind = reading["kind"].as_str().expect("a kind");
        if lang == "zh-TW"
            && mark == "］"
            && kind == "before"
            && reading["context"]
                .as_str()
                .is_some_and(|context| ZH_TW_BRACKET_HANGS.contains(&context))
        {
            unasserted += 1;
            continue;
        }
        let at = text.find(mark).expect("the mark is in the text");
        let fitted = match kind {
            "through" => &text[..at + mark.len()],
            _ => &text[..at],
        };
        // Noto Sans CJK JP draws `日` and `⽇` in one glyph, which the PDF names U+2F47 and
        // the readings `日`.
        let expected = reading["lines"][0].as_str().expect("a first line");
        let got = first_line(text, fitted, lang).replace('⽇', "日");
        if got != expected {
            failures.push(format!(
                "{lang} {text} ({kind}): {got} where PowerPoint set {expected}"
            ));
        }
    }
    assert!(
        boxes.len() > 5500,
        "the readings hold {} boxes",
        boxes.len()
    );
    assert_eq!(unasserted, 4, "the unasserted zh-TW boxes");
    assert!(
        failures.is_empty(),
        "{} of {}:\n{}",
        failures.len(),
        boxes.len(),
        failures.join("\n")
    );
}
