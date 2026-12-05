//! The probe's boxes rebuilt from their labels as `make_decks.py` writes
//! them, and the strings of its kerning lines.

use typecore_font::text_model::{Paragraph, ParagraphProperties, RunProperties, TextRun};
use typecore_units::{HundredthPt, Pt};

use crate::faces::FACES;

/// One run as the decks write it.
#[derive(Clone)]
pub(crate) struct Run {
    latin: &'static str,
    ea: &'static str,
    text: String,
    lang: &'static str,
}

pub(crate) fn run(latin: &'static str, ea: &'static str, text: &str, lang: &'static str) -> Run {
    Run {
        latin,
        ea,
        text: text.to_owned(),
        lang,
    }
}

/// A box rebuilt from its label: its paragraphs, its width and whether it
/// keeps the default insets.
pub(crate) struct Box_ {
    pub(crate) paragraphs: Vec<Paragraph>,
    pub(crate) size: f64,
    pub(crate) width_pt: f64,
    pub(crate) insets: bool,
}

fn props(r: &Run, size: f64, kern: bool) -> RunProperties {
    RunProperties {
        font_size: Some(Pt::new(size)),
        font_family: Some(r.latin.to_owned()),
        font_family_ea: Some(r.ea.to_owned()),
        lang: Some(r.lang.to_owned()),
        kern: kern.then(|| HundredthPt::new(1200)),
        ..RunProperties::default()
    }
}

fn text_run(r: &Run, size: f64, kern: bool) -> TextRun {
    TextRun {
        text: r.text.clone(),
        properties: props(r, size, kern),
        field_type: None,
    }
}

/// A paragraph of `lines`, each a list of runs, broken by `<a:br/>` in the
/// first run's faces; `spacing` in percent, `end` the faces of an
/// `<a:endParaRPr>`.
pub(crate) fn paragraph(
    lines: &[Vec<Run>],
    size: f64,
    spacing: Option<f64>,
    end: Option<&Run>,
    kern: bool,
) -> Paragraph {
    let mut runs = Vec::new();
    for (k, line) in lines.iter().enumerate() {
        if k > 0 {
            let mut brk = line[0].clone();
            brk.text = "\n".to_owned();
            runs.push(text_run(&brk, size, kern));
        }
        runs.extend(line.iter().map(|r| text_run(r, size, kern)));
    }
    Paragraph {
        runs,
        properties: ParagraphProperties {
            line_spacing: spacing.map(|percent| percent * 1000.0),
            ..ParagraphProperties::default()
        },
        end_para_run_properties: end.map(|r| props(r, size, kern)),
    }
}

/// `make_decks.py`'s width estimate, in em.
pub(crate) fn width_em(text: &str) -> f64 {
    text.chars()
        .map(|c| if u32::from(c) < 0x2000 { 0.8 } else { 1.0 })
        .sum()
}

const CAL: &str = "Calibri";
const NOTO: &str = "Noto Sans CJK KR";

fn family(name: &str) -> Result<&'static str, String> {
    FACES
        .iter()
        .map(|(family, _, _)| *family)
        .find(|family| *family == name)
        .ok_or_else(|| format!("no face for {name}"))
}

fn lang_of(family: &str) -> &'static str {
    match family {
        "Noto Sans CJK KR" | "Malgun Gothic" => "ko-KR",
        "Yu Gothic" | "Meiryo" => "ja-JP",
        "Microsoft JhengHei" => "zh-TW",
        _ => "en-US",
    }
}

fn mixed_text(kind: &str) -> &'static str {
    match kind {
        "ea" => "文字",
        "latin" => "Hxg",
        _ => "Hx文字",
    }
}

/// A box of `mixed.pptx`, `lines` baselines deep.
pub(crate) fn mixed_box(label: &str, lines: usize) -> Result<Box_, String> {
    let parts: Vec<&str> = label.split('/').collect();
    let size: f64 = parts
        .last()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("{label}: no size"))?;
    let spacing: f64 = parts
        .get(parts.len() - 2)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("{label}: no spacing"))?;
    let stack = |per_line: Vec<Vec<Run>>| {
        let widest = per_line
            .iter()
            .map(|line| width_em(&line.iter().map(|r| r.text.as_str()).collect::<String>()))
            .fold(0.0, f64::max);
        Box_ {
            paragraphs: per_line
                .iter()
                .map(|line| paragraph(std::slice::from_ref(line), size, Some(spacing), None, false))
                .collect(),
            size,
            width_pt: widest * size * 1.25 + 20.0,
            insets: false,
        }
    };
    let han = run(CAL, NOTO, "文字", "ko-KR");
    let one = |r: Run| vec![vec![r]; lines];
    Ok(match (parts[0], parts[1]) {
        ("single", face) => {
            let face = family(face)?;
            stack(one(run(face, face, mixed_text(parts[2]), lang_of(face))))
        }
        ("pair", faces) => {
            let (latin, ea) = faces
                .split_once('+')
                .ok_or_else(|| format!("{label}: no pair"))?;
            let (latin, ea) = (family(latin)?, family(ea)?);
            let kind = parts[2];
            let lang = if kind == "latin" {
                "en-US"
            } else {
                lang_of(ea)
            };
            stack(one(run(latin, ea, mixed_text(kind), lang)))
        }
        ("fallback", faces) => {
            let (latin, ea) = faces
                .split_once('+')
                .ok_or_else(|| format!("{label}: no pair"))?;
            stack(one(run(family(latin)?, family(ea)?, "한글", "ko-KR")))
        }
        ("join", "latin-ko") => stack(one(run(CAL, NOTO, "Hxg", "ko-KR"))),
        ("join", "two-runs") => stack(vec![
            vec![
                run(CAL, CAL, "Hxg", "en-US"),
                run(NOTO, NOTO, "文字", "ko-KR")
            ];
            lines
        ]),
        ("join", "two-runs-jhenghei") => {
            let jh = "Microsoft JhengHei";
            stack(vec![
                vec![
                    run(CAL, CAL, "Hxg", "en-US"),
                    run(jh, jh, "文字", "zh-TW")
                ];
                lines
            ])
        }
        ("join", "alternating") => {
            let cycle = [
                vec![run(CAL, CAL, "Hxg", "en-US")],
                vec![han.clone()],
                vec![run(NOTO, NOTO, "文字", "ko-KR")],
                vec![han.clone()],
            ];
            stack((0..lines).map(|k| cycle[k % 4].clone()).collect())
        }
        ("join", which @ ("end-noto" | "noto-end-calibri")) => {
            let (r, end) = if which == "end-noto" {
                (han.clone(), run(NOTO, NOTO, "", "en-US"))
            } else {
                (
                    run(NOTO, NOTO, "文字", "ko-KR"),
                    run(CAL, NOTO, "", "en-US"),
                )
            };
            Box_ {
                paragraphs: (0..lines)
                    .map(|_| paragraph(&[vec![r.clone()]], size, Some(100.0), Some(&end), false))
                    .collect(),
                size,
                width_pt: 2.0 * size * 1.25 + 20.0,
                insets: false,
            }
        }
        ("join", "breaks") => Box_ {
            paragraphs: vec![paragraph(
                &vec![vec![han.clone()]; lines],
                size,
                Some(100.0),
                None,
                false,
            )],
            size,
            width_pt: 2.0 * size * 1.25 + 20.0,
            insets: false,
        },
        ("join", "wrapped") => Box_ {
            paragraphs: vec![paragraph(
                &[vec![run(CAL, NOTO, &"文字".repeat(lines), "ko-KR")]],
                size,
                Some(100.0),
                None,
                false,
            )],
            size,
            width_pt: 2.0 * size + 0.6 * size,
            insets: false,
        },
        _ => return Err(format!("{label}: not a mixed box")),
    })
}

/// A box of `rounding.pptx`, `rounding-deep.pptx` or `rounding-pct.pptx`,
/// `lines` baselines deep: `sweep/<faces>/<size in hundredths>`,
/// `deep/<faces>/<size>`, `pct/<faces>/<size>/<spacing>` or
/// `spacing/<faces>/<size>/<spacing>`, where `<faces>` is one face, whose
/// run holds `Hxg` in a Latin face and Han otherwise, or a Latin and an
/// East Asian face whose run holds Han (`make_decks.py`, `ROUNDING_SETS`).
pub(crate) fn rounding_box(label: &str, lines: usize) -> Result<Box_, String> {
    let parts: Vec<&str> = label.split('/').collect();
    let number = |k: usize| -> Result<f64, String> {
        parts
            .get(k)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| format!("{label}: no number at {k}"))
    };
    let (size, spacing) = match parts[0] {
        "sweep" => (number(2)? / 100.0, 100.0),
        "deep" => (number(2)?, 100.0),
        "pct" | "spacing" => (number(2)?, number(3)?),
        _ => return Err(format!("{label}: not a rounding box")),
    };
    let faces = parts.get(1).ok_or_else(|| format!("{label}: no faces"))?;
    let r = match faces.split_once('+') {
        Some((latin, ea)) => {
            let ea = family(ea)?;
            run(family(latin)?, ea, "文字", lang_of(ea))
        }
        None => {
            let face = family(faces)?;
            let lang = lang_of(face);
            run(
                face,
                face,
                if lang == "en-US" { "Hxg" } else { "文字" },
                lang,
            )
        }
    };
    let width_pt = width_em(&r.text) * size * 1.25 + 20.0;
    Ok(Box_ {
        paragraphs: (0..lines)
            .map(|_| paragraph(&[vec![r.clone()]], size, Some(spacing), None, false))
            .collect(),
        size,
        width_pt,
        insets: false,
    })
}

/// The text of a `breaks.pptx` face: its first and second line and its
/// language (`make_decks.py`, `BREAK_TEXT`).
fn break_text(family: &str) -> Result<(&'static str, &'static str, &'static str), String> {
    Ok(match family {
        "Arial" => ("Hx", "Hy", "en-US"),
        "Malgun Gothic" => ("한x", "한y", "ko-KR"),
        "Yu Gothic" => ("文x", "文y", "ja-JP"),
        "Microsoft YaHei" => ("文x", "文y", "zh-CN"),
        "Microsoft JhengHei" => ("文x", "文y", "zh-TW"),
        other => return Err(format!("no break text for {other}")),
    })
}

/// A box of `breaks.pptx`: three lines in the text's face, one of them
/// ended by an `<a:br>` whose run names the break's face, first (a
/// paragraph `Tx <a:br/> Ty`, then `Tx`) or later (`Tx`, then
/// `Tx <a:br/> Ty`).
pub(crate) fn break_box(label: &str, lines: usize) -> Result<Box_, String> {
    let parts: Vec<&str> = label.split('/').collect();
    let [_, variant, faces, spacing, size] = parts[..] else {
        return Err(format!("{label}: not a break box"));
    };
    if lines != 3 {
        return Err(format!("{label}: {lines} lines read, the box holds 3"));
    }
    let spacing: f64 = spacing
        .parse()
        .map_err(|_| format!("{label}: no spacing"))?;
    let size: f64 = size.parse().map_err(|_| format!("{label}: no size"))?;
    let (text, brk) = faces
        .split_once('+')
        .ok_or_else(|| format!("{label}: no pair"))?;
    let (text, brk) = (family(text)?, family(brk)?);
    let (a, b, lang) = break_text(text)?;
    let first = run(text, text, a, lang);
    let mut broken = paragraph(&[vec![first.clone()]], size, Some(spacing), None, false);
    broken.runs.push(text_run(
        &run(brk, brk, "\n", break_text(brk)?.2),
        size,
        false,
    ));
    broken
        .runs
        .push(text_run(&run(text, text, b, lang), size, false));
    let single = paragraph(&[vec![first]], size, Some(spacing), None, false);
    let paragraphs = match variant {
        "first" => vec![broken, single],
        "later" => vec![single, broken],
        other => return Err(format!("{label}: no variant {other}")),
    };
    Ok(Box_ {
        paragraphs,
        size,
        width_pt: 2.0 * size * 1.25 + 20.0,
        insets: false,
    })
}

/// A box of `pitch.pptx`, `lines` baselines deep.
pub(crate) fn pitch_box(label: &str, lines: usize) -> Result<Box_, String> {
    let parts: Vec<&str> = label.split('/').collect();
    let number = |k: usize| -> Result<f64, String> {
        parts
            .get(k)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| format!("{label}: no number at {k}"))
    };
    if parts[0] == "scripts" {
        let size = number(1)?;
        let width = match size as i64 {
            12 => 216.0,
            18 => 279.0,
            _ => 375.0,
        };
        let scripts = [
            ("en-US", "Glyphs set side by side"),
            ("ko-KR", "글자를 나란히 놓습니다"),
            ("zh-CN", "文字并排排列"),
            ("zh-TW", "文字並排排列"),
            ("ja-JP", "文字を並べて置きます"),
        ];
        return Ok(Box_ {
            paragraphs: scripts
                .iter()
                .map(|(lang, text)| {
                    paragraph(&[vec![run(CAL, NOTO, text, lang)]], size, None, None, true)
                })
                .collect(),
            size,
            width_pt: width,
            insets: true,
        });
    }
    if parts[0] == "han-calibri" {
        let size = number(2)?;
        let han = run(CAL, NOTO, "文字并排", "zh-CN");
        let first = if parts[3] == "after-calibri" {
            run(CAL, CAL, "Hxg", "en-US")
        } else {
            han.clone()
        };
        let mut paragraphs = vec![paragraph(&[vec![first]], size, None, None, false)];
        paragraphs
            .extend((1..lines).map(|_| paragraph(&[vec![han.clone()]], size, None, None, false)));
        return Ok(Box_ {
            paragraphs,
            size,
            width_pt: 4.0 * size + 20.0,
            insets: false,
        });
    }
    let (face, word, lang) = match parts[0] {
        "calibri" => (CAL, "Hxg", "en-US"),
        "noto-sans-kr" => (NOTO, "한글가", "ko-KR"),
        other => return Err(format!("{label}: no face {other}")),
    };
    let spacing = number(1)?;
    let size = number(2)?;
    let texts: Vec<String> = (1..=lines).map(|n| format!("{word} {n}")).collect();
    let line_of = |text: &str| vec![run(face, face, text, lang)];
    let kind = parts[3];
    let paragraphs = if kind == "paragraphs" {
        texts
            .iter()
            .map(|t| paragraph(&[line_of(t)], size, Some(spacing), None, false))
            .collect()
    } else if kind == "breaks" {
        let lines: Vec<Vec<Run>> = texts.iter().map(|t| line_of(t)).collect();
        vec![paragraph(&lines, size, None, None, false)]
    } else if kind == "wrapped" {
        let text = vec![word; lines].join(" ");
        vec![paragraph(&[line_of(&text)], size, None, None, false)]
    } else {
        texts
            .iter()
            .map(|t| paragraph(&[line_of(t)], size, None, None, false))
            .collect()
    };
    let width_pt = if kind == "wrapped" {
        width_em(word) * size * 1.3
    } else {
        170.0
    };
    Ok(Box_ {
        paragraphs,
        size,
        width_pt,
        insets: false,
    })
}

/// The kerning lines' strings (`make_decks.py`).
pub(crate) fn kerning_text(face: &str, class: &str) -> Result<&'static str, String> {
    Ok(match (class, face) {
        ("latin", _) => "AVAVAVToToToWaWaWaYoYoYo",
        ("kana", "noto-sans-kr") => "べてべてべてアノアノアノすへすへすへ",
        ("kana", "noto-serif-kr") => "アノアノアノすイすイすイアイアイアイ",
        ("kana-punct", _) => "ア、ア、ア、す。す。す。",
        ("hangul", _) => "글자를나란히놓습니다",
        ("hans", _) => "文字并排排列",
        ("hant", _) => "文字並排排列",
        _ => return Err(format!("no string for {face} {class}")),
    })
}

pub(crate) fn kerning_family(face: &str) -> Result<&'static str, String> {
    Ok(match face {
        "calibri" => "Calibri",
        "noto-sans-kr" => "Noto Sans CJK KR",
        "noto-serif-kr" => "Noto Serif CJK KR",
        "yu-gothic" => "Yu Gothic",
        "noto-sans" => "Noto Sans",
        "meiryo" => "Meiryo",
        "arial" => "Arial",
        "malgun-gothic" => "Malgun Gothic",
        "verdana" => "Verdana",
        other => return Err(format!("no family for {other}")),
    })
}
