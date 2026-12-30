//! The boxes of a probe's `readings.json` (`testing/powerpoint-probes/letter_places.py`): what each states, as the text
//! body a deck's text box or cell is laid out from, and where PowerPoint put its letters.

use std::path::Path;

use serde::Deserialize;
use typecore_font::text_model::{
    AutoFit, BodyProperties, BulletType, Paragraph, ParagraphAlignment, ParagraphProperties,
    RunProperties, TabStop, TabStopAlignment, TextBody, TextCaps, TextRun, TextVerticalType,
    VerticalAnchor, WrapMode,
};
use typecore_units::{Emu, HundredthPt, Pt};

const EMU_PER_PT: f64 = 12_700.0;

/// One box: `text_boxes.py` says what each field holds.
#[derive(Deserialize)]
pub(crate) struct ReadBox {
    pub(crate) deck: String,
    pub(crate) slide: usize,
    pub(crate) case: String,
    /// Left, top, width and height, in points.
    pub(crate) place: [f64; 4],
    algn: Alignments,
    rtl: Option<u8>,
    body: String,
    insets: [f64; 4],
    inside: String,
    turn: i32,
    paragraphs: Vec<ReadParagraph>,
    /// `table` for a cell of a row as high as its words make it, whose lines are measured from the top
    /// of its table and not from that of its own text.
    from: Option<String>,
    /// The baseline, the letters and their places, a line at a time.
    #[serde(default)]
    pub(crate) lines: Vec<(f64, String, Vec<f64>)>,
}

/// One alignment for every paragraph of a box, or one for each of a cell.
#[derive(Deserialize)]
#[serde(untagged)]
enum Alignments {
    One(Option<String>),
    Each(Vec<Option<String>>),
}

#[derive(Deserialize)]
struct ReadParagraph {
    runs: Vec<ReadRun>,
    /// The line spacing, in percent.
    spacing: Option<f64>,
    #[serde(rename = "marL")]
    margin_left: Option<i64>,
    #[serde(rename = "marR")]
    margin_right: Option<i64>,
    indent: Option<i64>,
    rtl: Option<u8>,
    #[serde(rename = "eaLnBrk")]
    east_asian_break: Option<u8>,
    #[serde(rename = "latinLnBrk")]
    latin_break: Option<u8>,
    #[serde(rename = "hangingPunct")]
    hanging: Option<u8>,
    bullet: Option<String>,
    #[serde(default)]
    tabs: Vec<(i64, String)>,
}

#[derive(Deserialize)]
struct ReadRun {
    text: String,
    size: f64,
    #[serde(default)]
    face: String,
    #[serde(default)]
    ea: String,
    lang: Option<String>,
    #[serde(rename = "altLang")]
    alt_lang: Option<String>,
    b: Option<u8>,
    i: Option<u8>,
    spc: Option<i64>,
    kern: Option<i64>,
    baseline: Option<f64>,
    cap: Option<String>,
    equation: Option<Vec<String>>,
}

/// The boxes of the readings at `path`.
pub(crate) fn read_boxes(path: &Path) -> Result<Vec<ReadBox>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn emu(points: f64) -> Emu {
    Emu::new((points * EMU_PER_PT).round_ties_even() as i64)
}

/// What `text`, attributes or an element as they are written, gives `name`.
fn attribute<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(&format!("{name}=\""))?;
    rest.split_once('"').map(|(value, _)| value)
}

fn percent(text: &str, name: &str) -> Option<f64> {
    Some(attribute(text, name)?.parse::<f64>().ok()? / 100_000.0)
}

fn caps(name: &str) -> Option<TextCaps> {
    Some(match name {
        "none" => TextCaps::None,
        "small" => TextCaps::Small,
        "all" => TextCaps::All,
        _ => return None,
    })
}

fn alignment(name: &str) -> Option<ParagraphAlignment> {
    Some(match name {
        "l" => ParagraphAlignment::L,
        "ctr" => ParagraphAlignment::Ctr,
        "r" => ParagraphAlignment::R,
        "just" => ParagraphAlignment::Just,
        "justLow" => ParagraphAlignment::JustLow,
        "dist" => ParagraphAlignment::Dist,
        "thaiDist" => ParagraphAlignment::ThaiDist,
        _ => return None,
    })
}

fn tab(kind: &str) -> TabStopAlignment {
    match kind {
        "ctr" => TabStopAlignment::Ctr,
        "r" => TabStopAlignment::R,
        "dec" => TabStopAlignment::Dec,
        _ => TabStopAlignment::L,
    }
}

impl ReadRun {
    /// The run's words and its breaks, each with the run's properties, as a body holds them.
    fn runs(&self) -> Vec<TextRun> {
        let raised = self.baseline.unwrap_or(0.0) / 100_000.0;
        let size = if raised == 0.0 {
            self.size
        } else {
            self.size * (2.0 / 3.0)
        };
        let properties = RunProperties {
            font_size: Some(Pt::new(size)),
            font_family: Some(self.face.clone()),
            font_family_ea: Some(self.ea.clone()),
            font_family_cs: Some(self.face.clone()),
            bold: self.b.map(|b| b == 1),
            italic: self.i.map(|i| i == 1),
            // The decks' text boxes take the threshold of the default text style.
            kern: Some(HundredthPt(self.kern.unwrap_or(1200))),
            char_spacing: self.spc.map(HundredthPt),
            baseline: raised * 100.0,
            caps: self.cap.as_deref().and_then(caps),
            lang: self.lang.clone(),
            alt_lang: self.alt_lang.clone(),
            ..RunProperties::default()
        };
        let mut runs = Vec::new();
        for (i, piece) in self.text.split('\n').enumerate() {
            for text in [
                (i > 0).then_some("\n"),
                (!piece.is_empty()).then_some(piece),
            ]
            .into_iter()
            .flatten()
            {
                runs.push(TextRun {
                    text: text.to_owned(),
                    properties: properties.clone(),
                    field_type: None,
                });
            }
        }
        runs
    }
}

impl ReadBox {
    /// The left and the top edge of the box's text, in points from the box's.
    pub(crate) fn inset(&self) -> (f64, f64) {
        (self.insets[0], self.insets[1])
    }

    /// Whether the lines are measured from the top of the box's table.
    pub(crate) fn is_from_table(&self) -> bool {
        self.from.as_deref() == Some("table")
    }

    /// The alignment and the direction the box states, to name it by.
    pub(crate) fn state(&self) -> String {
        let algn = match &self.algn {
            Alignments::One(name) => name.clone().unwrap_or_default(),
            Alignments::Each(names) => names
                .iter()
                .flatten()
                .cloned()
                .collect::<Vec<_>>()
                .join(" "),
        };
        let rtl = self
            .rtl
            .or_else(|| self.paragraphs.first().and_then(|p| p.rtl));
        format!("{algn}{}", if rtl == Some(1) { ", rtl" } else { "" })
    }

    /// Whether the box is a cell of a table.
    pub(crate) fn is_cell(&self) -> bool {
        self.body.starts_with("table")
    }

    /// Whether the box is laid out here: its lines run across the page along no warp, and it holds no equation, whose
    /// face is not one of the probe's.
    pub(crate) fn is_laid_out(&self) -> bool {
        attribute(&self.body, "vert").is_none()
            && self.turn == 0
            && !self.inside.contains("prstTxWarp")
            && self
                .paragraphs
                .iter()
                .flat_map(|p| &p.runs)
                .all(|run| run.equation.is_none())
    }

    fn alignment_of(&self, paragraph: usize) -> Option<ParagraphAlignment> {
        let name = match &self.algn {
            Alignments::One(name) => name.as_deref(),
            Alignments::Each(names) => names.get(paragraph)?.as_deref(),
        };
        name.and_then(alignment)
    }

    fn paragraph(&self, at: usize, read: &ReadParagraph) -> Paragraph {
        let runs: Vec<TextRun> = read
            .runs
            .iter()
            .flat_map(ReadRun::runs)
            .filter(|run| !run.text.is_empty())
            .collect();
        let end = runs
            .last()
            .map_or_else(RunProperties::default, |last| last.properties.clone());
        Paragraph {
            properties: ParagraphProperties {
                alignment: self.alignment_of(at),
                margin_left: read.margin_left.map(Emu::new),
                margin_right: read.margin_right.map(Emu::new),
                indent: read.indent.map(Emu::new),
                rtl: read.rtl.or(self.rtl) == Some(1),
                line_spacing: read.spacing.map(|percent| percent * 1000.0),
                east_asian_line_break: read.east_asian_break.map(|v| v == 1),
                latin_line_break: read.latin_break.map(|v| v == 1),
                hanging_punctuation: read.hanging.map(|v| v == 1),
                bullet: read.bullet.clone().map(|char| BulletType::Char { char }),
                bullet_font: read.bullet.is_some().then(|| "Arial".to_owned()),
                tab_stops: read
                    .tabs
                    .iter()
                    .map(|(position, kind)| TabStop {
                        position: Emu::new(*position),
                        alignment: tab(kind),
                    })
                    .collect(),
                ..ParagraphProperties::default()
            },
            runs,
            end_para_run_properties: Some(end),
        }
    }

    /// What the box states, as the body it is laid out from.
    pub(crate) fn text_body(&self) -> TextBody {
        let [left, top, right, bottom] = self.insets.map(emu);
        let shrunk = self.inside.contains("normAutofit");
        TextBody {
            paragraphs: self
                .paragraphs
                .iter()
                .enumerate()
                .map(|(i, p)| self.paragraph(i, p))
                .collect(),
            body_properties: BodyProperties {
                margin_left: left,
                margin_top: top,
                margin_right: right,
                margin_bottom: bottom,
                wrap: if attribute(&self.body, "wrap") == Some("none") {
                    WrapMode::None
                } else {
                    WrapMode::Square
                },
                auto_fit: if shrunk {
                    AutoFit::NormAutofit
                } else {
                    AutoFit::NoAutofit
                },
                font_scale: percent(&self.inside, "fontScale").unwrap_or(1.0),
                ln_spc_reduction: percent(&self.inside, "lnSpcReduction").unwrap_or(0.0),
                num_col: attribute(&self.body, "numCol")
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(1),
                column_spacing: Emu::new(
                    attribute(&self.body, "spcCol")
                        .and_then(|n| n.parse().ok())
                        .unwrap_or(0),
                ),
                anchor: match attribute(&self.body, "anchor") {
                    Some("ctr") => VerticalAnchor::Ctr,
                    Some("b") => VerticalAnchor::B,
                    _ => VerticalAnchor::T,
                },
                anchor_center: attribute(&self.body, "anchorCtr") == Some("1"),
                vert: TextVerticalType::Horz,
                ..BodyProperties::default()
            },
        }
    }
}
