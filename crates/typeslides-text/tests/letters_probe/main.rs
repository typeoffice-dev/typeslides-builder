//! The places PowerPoint put letters at in text boxes and in the cells of tables (`readings.json` of
//! `testing/powerpoint-probes/justified-text`, `line-breaks`, `line-ends`, `text-directions`, `cell-spacing` and
//! `small-capitals`): every box is laid out again, its lines have to be PowerPoint's and stand on its baselines, one of its glyphs has to start wherever PowerPoint
//! started one, and none may start where PowerPoint started none.
//!
//! The faces are PowerPoint for Mac's and macOS's, which this repository may use but not distribute: the trials read them
//! from where they are installed and are ignored with the reason where one is absent, unless `TYPECORE_REQUIRE_FONTS` is
//! set.

use std::collections::BTreeMap;
use std::iter::once;
use std::path::PathBuf;

use libtest_mimic::{Arguments, Failed, Trial};
use typecore_font::env::REQUIRE_FONTS;
use typecore_font::{
    CjkPlatform, Kinsoku, PairedTextMeasurer, ScriptFontContext, default_font_mapping,
};
use typecore_text::body::{MeasureConstraint, MeasureContext, TextRequest};
use typecore_text::drawn::{DrawRequest, DrawnBody, DrawnBullet, draw_body};
use typecore_text::text_block::PX_PER_PT;
use unicode_normalization::char::is_combining_mark;

mod boxes;
#[allow(dead_code)]
#[path = "../text_metrics_probe/faces.rs"]
mod faces;
#[path = "../text_metrics_probe/rig.rs"]
mod rig;
use boxes::{ReadBox, read_boxes};
use rig::{Rig, rig};

/// The probes' faces: family, file and PostScript name.
const FACES: [(&str, &str, &str); 14] = [
    ("Arial", "arial.ttf", "ArialMT"),
    ("Arial Bold", "arialbd.ttf", "Arial-BoldMT"),
    ("Arial Italic", "ariali.ttf", "Arial-ItalicMT"),
    ("Times New Roman", "times.ttf", "TimesNewRomanPSMT"),
    ("Tahoma", "tahoma.ttf", "Tahoma"),
    ("Calibri", "Calibri.ttf", "Calibri"),
    ("Malgun Gothic", "malgun.ttf", "MalgunGothic"),
    ("Yu Gothic", "YuGothR.ttc", "YuGothic-Regular"),
    ("Microsoft YaHei", "msyh.ttc", "MicrosoftYaHei"),
    ("Meiryo", "meiryo.ttc", "Meiryo"),
    (
        "Kohinoor Devanagari",
        "Kohinoor.ttc",
        "KohinoorDevanagari-Regular",
    ),
    ("Lao Sangam MN", "Lao Sangam MN.ttf", "LaoSangamMN"),
    ("Khmer Sangam MN", "Khmer Sangam MN.ttf", "KhmerSangamMN"),
    (
        "Myanmar Sangam MN",
        "Myanmar Sangam MN.ttc",
        "MyanmarSangamMN",
    ),
];

/// How far a glyph may start from where PowerPoint started one, in points: the PDF holds the places on a grid of 0.24.
const PLACE: f64 = 0.35;

/// How far a baseline may stand from PowerPoint's, in points: whole points, read on the same grid.
const BASELINE: f64 = 0.6;

/// The sign that joins a letter of Devanagari to the next.
const VIRAMA: char = '\u{94d}';

/// Boxes of a deck laid out in another way than PowerPoint lays them out.
struct Apart {
    deck: &'static str,
    /// The slides, each with how many of its boxes are.
    slides: &'static [(usize, usize)],
    /// What of them is.
    what: &'static str,
}

/// Every box laid out in another way than PowerPoint lays it out.
const APART: [Apart; 18] = [
    Apart {
        deck: "justified-text",
        slides: &[(9, 6)],
        what: THAI,
    },
    Apart {
        deck: "justified-text",
        slides: &[(11, 2)],
        what: KASHIDAS,
    },
    Apart {
        deck: "justified-text",
        slides: &[(12, 6), (15, 1), (16, 1), (25, 1), (30, 1), (42, 1)],
        what: DIRECTIONS,
    },
    Apart {
        deck: "justified-cells",
        slides: &[(4, 5)],
        what: THAI,
    },
    Apart {
        deck: "justified-cells",
        slides: &[(5, 10)],
        what: FRACTION,
    },
    Apart {
        deck: "justified-cells",
        slides: &[(7, 1)],
        what: SIGNS,
    },
    Apart {
        deck: "justified-cells",
        slides: &[(8, 3), (9, 3), (10, 3), (11, 3), (12, 3)],
        what: SIZES,
    },
    Apart {
        deck: "justified-words",
        slides: &[(1, 8), (2, 8), (3, 8), (4, 8), (5, 8), (6, 8), (7, 4)],
        what: FRACTION,
    },
    Apart {
        deck: "break-marks",
        slides: &[
            (4, 5),
            (6, 25),
            (7, 12),
            (11, 9),
            (12, 15),
            (14, 13),
            (15, 1),
        ],
        what: SIGNS,
    },
    Apart {
        deck: "break-languages",
        slides: &[
            (2, 3),
            (3, 6),
            (4, 15),
            (6, 2),
            (7, 3),
            (8, 6),
            (9, 15),
            (12, 3),
            (13, 6),
            (14, 15),
            (17, 3),
            (18, 6),
            (19, 13),
            (22, 3),
            (23, 6),
            (24, 13),
        ],
        what: SIGNS,
    },
    Apart {
        deck: "broken-words",
        slides: &[(3, 2), (6, 1), (9, 1)],
        what: DIRECTIONS,
    },
    Apart {
        deck: "words-without-spaces",
        slides: &[
            (1, 5),
            (2, 3),
            (3, 5),
            (4, 3),
            (5, 4),
            (6, 3),
            (7, 4),
            (8, 4),
            (9, 4),
            (10, 4),
        ],
        what: THAI,
    },
    Apart {
        deck: "line-tails",
        slides: &[
            (1, 4),
            (2, 4),
            (3, 4),
            (4, 6),
            (5, 4),
            (6, 4),
            (7, 4),
            (8, 4),
        ],
        what: SIGNS,
    },
    Apart {
        deck: "more-languages",
        slides: &[(1, 48), (2, 39), (3, 7)],
        what: DIRECTIONS,
    },
    Apart {
        deck: "direction-languages",
        slides: &[(1, 44), (2, 20)],
        what: DIRECTIONS,
    },
    Apart {
        deck: "direction-languages",
        slides: &[(3, 9), (4, 3)],
        what: FRACTION,
    },
    Apart {
        deck: "text-directions",
        slides: &[
            (1, 42),
            (2, 40),
            (3, 42),
            (4, 2),
            (5, 27),
            (6, 29),
            (7, 27),
            (8, 22),
            (9, 10),
            (10, 10),
            (11, 10),
            (12, 10),
            (13, 10),
            (14, 10),
        ],
        what: DIRECTIONS,
    },
    Apart {
        deck: "small-capitals",
        slides: &[(4, 6), (5, 2)],
        what: KERNING,
    },
];

const THAI: &str = "a line of Thai breaks between two words, which takes a dictionary of them";
const KASHIDAS: &str =
    "the letters of a line with kashidas advance off the grid, and kashidas lie over each other";
const DIRECTIONS: &str =
    "the order of stretches of text of two directions, their digits and the spaces at their ends";
const KERNING: &str = "the kerning of two letters of one run at two sizes";
const FRACTION: &str =
    "the lines of a paragraph read from the right move by what its column is off a whole point";
const SIZES: &str = "the baseline of a line of two faces at two sizes";
const SIGNS: &str =
    "the faces of the signs and spaces the run's own lack, and the figures beside a fraction slash";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Letters that stand as far from a line's baseline as this are of the same line, as `letter_places.py` reads them.
const SAME_LINE: f64 = 1.6;

/// Whether a letter draws something: not a space, and not a sign that only says how the text around it is set.
fn draws(letter: char) -> bool {
    !letter.is_whitespace() && !matches!(letter, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}')
}

/// A glyph that draws something.
#[derive(Clone, Copy)]
struct Glyph {
    /// Its baseline and where it starts, in points from the page's top and left.
    baseline: f64,
    x: f64,
    /// Whether a letter starts with it: a mark that stands on one does not.
    letter: bool,
}

/// Each glyph of a body that draws something.
fn glyphs(drawn: &DrawnBody) -> Vec<Glyph> {
    let mut glyphs = Vec::new();
    for line in &drawn.lines {
        if let Some(DrawnBullet::Text {
            baseline,
            glyphs: of_bullet,
            ..
        }) = &line.bullet
        {
            glyphs.extend(of_bullet.iter().map(|glyph| (*baseline, glyph.x, true)));
        }
        for piece in &line.pieces {
            let characters: Vec<char> = piece.text.chars().collect();
            let mut cluster = None;
            for glyph in &piece.glyphs {
                let opens = cluster.replace(glyph.cluster) != Some(glyph.cluster);
                if let Some(&letter) = characters.get(glyph.cluster).filter(|c| draws(**c)) {
                    let starts = opens && !is_combining_mark(letter);
                    glyphs.push((piece.baseline, glyph.x, starts));
                }
            }
        }
    }
    glyphs
        .into_iter()
        .map(|(baseline, x, letter)| Glyph {
            baseline: baseline / PX_PER_PT,
            x: x / PX_PER_PT,
            letter,
        })
        .collect()
}

/// The glyphs of a body by the lines they stand on, from the top: each line's baseline and its glyphs.
fn lines(drawn: &DrawnBody) -> Vec<(f64, Vec<Glyph>)> {
    let mut glyphs = glyphs(drawn);
    glyphs.sort_by(|a, b| a.baseline.total_cmp(&b.baseline));
    let mut lines: Vec<(f64, Vec<Glyph>)> = Vec::new();
    for glyph in glyphs {
        match lines.last_mut() {
            Some((baseline, on_line)) if glyph.baseline - *baseline < SAME_LINE => {
                on_line.push(glyph);
            }
            _ => lines.push((glyph.baseline, vec![glyph])),
        }
    }
    lines
}

/// Whether each letter of a line as it was read stands where a glyph starts: not the marks that stand on a letter, whose
/// faces place them, and not a letter after a virama, which is read from inside the glyph of its conjunct.
fn starts_a_glyph(letters: &str) -> impl Iterator<Item = bool> + '_ {
    let before = once(None).chain(letters.chars().map(Some));
    letters
        .chars()
        .zip(before)
        .map(|(letter, before)| !is_combining_mark(letter) && before != Some(VIRAMA))
}

/// How high the row of a cell is, in points, whose words make it as high as it is.
fn row_height(read: &ReadBox, rig: &Rig) -> f64 {
    let script = ScriptFontContext::empty();
    let mapping = default_font_mapping();
    let measurer =
        PairedTextMeasurer::new(rig.resolver.as_ref(), &script, &mapping, CjkPlatform::MacOs);
    let mut request = TextRequest::of_body(&read.text_body());
    request.is_table_cell = true;
    let insets = request.insets;
    let [_, _, width, stated] = read.place;
    let constraint = MeasureConstraint {
        width: Some(width * PX_PER_PT - insets.left - insets.right),
        height: None,
    };
    let words = MeasureContext::new(Box::new(measurer), Kinsoku::default())
        .measure_text(&request, constraint)
        .height;
    stated.max((words + insets.top + insets.bottom) / PX_PER_PT)
}

/// How far below the top of its table each of `boxes` stands, in points, for the cells whose lines are measured from
/// there: under the cells before it in its column.
fn below_the_tables_top(boxes: &[ReadBox], rig: &Rig) -> Vec<Option<f64>> {
    let mut column = None;
    let mut below = 0.0;
    boxes
        .iter()
        .map(|read| {
            if !read.is_from_table() {
                return None;
            }
            let own = (read.slide, read.place[0].to_bits());
            if column.replace(own) != Some(own) {
                below = 0.0;
            }
            let top = below;
            below += row_height(read, rig);
            Some(top)
        })
        .collect()
}

/// How far the glyphs of a box laid out here start from PowerPoint's at most, in points, or what tells the box from
/// PowerPoint's; `below` as [`below_the_tables_top`] gives it.
fn compare(read: &ReadBox, below: Option<f64>, rig: &Rig) -> Result<f64, String> {
    let script = ScriptFontContext::empty();
    let mapping = default_font_mapping();
    let measurer =
        PairedTextMeasurer::new(rig.resolver.as_ref(), &script, &mapping, CjkPlatform::MacOs);
    let body = read.text_body();
    let [_, _, width, height] = read.place;
    let request = DrawRequest {
        body: &body,
        width: width * PX_PER_PT,
        height: height * PX_PER_PT,
        correction: 1.0,
        is_table_cell: read.is_cell(),
        kinsoku: &Kinsoku::default(),
        equations: None,
        highlighted: &|_, _| false,
    };
    let ours = lines(&draw_body(&request, &measurer));
    let (left, top) = read.inset();
    let top = below.map_or(top, |below| -below);
    if ours.len() != read.lines.len() {
        return Err(format!(
            "{} lines, PowerPoint {}",
            ours.len(),
            read.lines.len()
        ));
    }
    let mut farthest: f64 = 0.0;
    for (number, ((at, places), (baseline, letters, theirs))) in
        ours.iter().zip(&read.lines).enumerate()
    {
        let off = at - top - baseline;
        if off.abs() > BASELINE {
            return Err(format!("line {number} {off:+.2} pt down: {letters}"));
        }
        let read = theirs
            .iter()
            .zip(letters.chars())
            .zip(starts_a_glyph(letters));
        for (place, letter) in read.filter(|(_, starts)| *starts).map(|(at, _)| at) {
            let off = places
                .iter()
                .map(|glyph| glyph.x - left - place)
                .min_by(|a, b| a.abs().total_cmp(&b.abs()))
                .unwrap_or(f64::INFINITY);
            if off.abs() > PLACE {
                return Err(format!(
                    "line {number}: {letter} at {place} pt, the nearest glyph {off:+.2} off: {letters}"
                ));
            }
            farthest = farthest.max(off.abs());
        }
        let extra = places
            .iter()
            .filter(|glyph| glyph.letter)
            .map(|glyph| glyph.x - left)
            .find(|x| theirs.iter().all(|place| (x - place).abs() > PLACE));
        if let Some(x) = extra {
            return Err(format!(
                "line {number}: a glyph at {x:.2} pt where PowerPoint has none: {letters}"
            ));
        }
    }
    Ok(farthest)
}

/// Every box of a probe laid out again.
fn holds(probe: &str, rig: &Rig) -> Result<(), Failed> {
    let path = root()
        .join("testing/powerpoint-probes")
        .join(probe)
        .join("readings.json");
    let boxes = read_boxes(&path)?;
    let mut held = 0;
    let mut farthest: f64 = 0.0;
    let mut off: BTreeMap<(&str, usize), Vec<String>> = BTreeMap::new();
    let below = below_the_tables_top(&boxes, rig);
    let laid_out = boxes
        .iter()
        .zip(below)
        .filter(|(read, _)| read.is_laid_out());
    for (read, below) in laid_out {
        match compare(read, below, rig) {
            Ok(off) => {
                held += 1;
                farthest = farthest.max(off);
            }
            Err(what) => off
                .entry((read.deck.as_str(), read.slide))
                .or_default()
                .push(format!("{} {}: {what}", read.case, read.state())),
        }
    }
    println!(
        "{probe}: {held} boxes as PowerPoint sets them, the farthest glyph {farthest:.2} pt off"
    );
    let of_probe = APART
        .iter()
        .filter(|apart| boxes.iter().any(|read| read.deck == apart.deck));
    let expected: BTreeMap<(&str, usize), usize> = of_probe
        .clone()
        .flat_map(|apart| {
            let slides = apart.slides.iter();
            slides.map(|&(slide, count)| ((apart.deck, slide), count))
        })
        .collect();
    for Apart { deck, slides, what } in of_probe {
        let count: usize = slides.iter().map(|(_, count)| count).sum();
        println!("  {deck}: {count} apart, {what}");
    }
    let found: BTreeMap<(&str, usize), usize> =
        off.iter().map(|(at, list)| (*at, list.len())).collect();
    if found == expected {
        return Ok(());
    }
    let listed: Vec<String> = off
        .iter()
        .filter(|(at, list)| expected.get(at) != Some(&list.len()))
        .flat_map(|((deck, slide), list)| {
            list.iter()
                .map(move |what| format!("{deck} {slide}, {what}"))
        })
        .collect();
    let gone: Vec<String> = expected
        .iter()
        .filter(|(at, _)| !found.contains_key(at))
        .map(|((deck, slide), count)| {
            format!("{deck} {slide}: none of the {count} boxes is apart any more")
        })
        .collect();
    Err(format!(
        "{} boxes apart ({held} held):\n{}\n{}",
        listed.len(),
        listed.join("\n"),
        gone.join("\n")
    )
    .into())
}

fn main() {
    let args = Arguments::from_args();
    let required = REQUIRE_FONTS.is_set();
    let found: Result<Vec<Vec<u8>>, String> = FACES
        .iter()
        .map(|(family, file, postscript)| {
            faces::find_face(file, postscript).ok_or_else(|| format!("{family} ({file})"))
        })
        .collect();
    if let (Err(absent), false) = (&found, args.list) {
        println!("letters_probe: ignored, {absent} is not on this machine");
    }
    let absent = found.is_err();
    let trials = [
        "justified-text",
        "line-breaks",
        "line-ends",
        "text-directions",
        "cell-spacing",
        "small-capitals",
    ]
    .map(|probe| {
        let found = found.clone();
        Trial::test(
            format!("letters_stand_where_powerpoint_puts_them::{probe}"),
            move || match found {
                Ok(bytes) => holds(probe, &rig(bytes)?),
                Err(absent) => Err(format!("{absent} is not on this machine").into()),
            },
        )
        .with_ignored_flag(absent && !required)
    })
    .into();
    libtest_mimic::run(&args, trials).exit();
}
