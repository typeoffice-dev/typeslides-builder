//! The outline of the slides printed, on the pages of the handout master, as PowerPoint 16.114
//! for Mac prints it (measured on A4 upright and lying wide).
//!
//! - Each slide has its number, a small picture of a slide, and its title in bold; the
//!   paragraphs of its body placeholders follow, a level further in each. Words outside a
//!   title or a body placeholder are not in the outline, and a slide without a title keeps the
//!   line of one.
//! - Every line is of one size and one height. Of a run's own look, italic and underline are
//!   kept; its size, weight, face and colour are not. A bullet or a number stays, right before
//!   its words.
//! - Two bodies or more on one slide are told apart by their number in a small box.
//! - A page ends where the next line has no room; a slide goes on over the end of a page.
//!
//! The lines are set in the body face of the handout master's theme.

use std::mem;
use std::ops::Range;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Fill, FillRule, Item, Paint, Path, PathItem, Rect, Stroke};
use typecore_font::text_model::{BulletType, Paragraph, ParagraphProperties, TextRun};
use typecore_render::error::RenderError;
use typecore_render::fields::{FieldContext, PageNumber};
use typecore_render::text::{TextState, measuring};
use typecore_text::body::{MeasureConstraint, MeasureContext, TextRequest};
use typecore_text::paragraph_room::{AutoNumCounters, paragraph_has_text};
use typecore_units::Pt;
use typeslides_model::deck::Deck;
use typeslides_model::resolve::Scope;
use typeslides_text::applied::{deck_kinsoku, shape_text_body};

use super::PrintRun;
use super::handout::{self, Contents};
use super::words::{BodyFaces, grey, line, plain};
use crate::notes::notes_size;
use crate::outline_view::{OutlineRow, places, tree_of};
use crate::resolve_failure;
use crate::slide::{
    HandoutSlides, RenderOptions, Rendered, Renderer, handout_master, handout_slide_boxes,
    slide_number,
};
use crate::units::PX_PER_PT;

/// The size of the lines, in points.
const SIZE: f64 = 12.6;
/// The size of the numbers of slides and bodies, in points.
const NUMBER_SIZE: f64 = 12.0;
/// How far one line is from the next, in points, and its baseline from its top.
const LINE: f64 = 22.3;
const BASELINE: f64 = 19.2;
/// The room over a title, under it, and over a paragraph of a body, in points.
const OVER_TITLE: f64 = LINE / 2.0;
const UNDER_TITLE: f64 = LINE / 10.0;
const OVER_BODY: f64 = LINE / 10.0;
/// Where the lines start below the top of the page and end above its foot, in points.
const TOP: f64 = 42.6;
const FOOT: f64 = 65.0;
/// Where the picture of a slide starts across the page: so far in, and this share of the page's
/// width further (80.2 pt on a page 540 pt wide, 94.7 pt on one of 720 pt), and the words after it.
const LEFT: f64 = 36.7 + PICTURE_BEFORE;
const LEFT_SHARE: f64 = 0.0806;
/// How much further in a level stands than the one over it, and how far a bullet stands before
/// its words, in points.
const LEVEL: f64 = 11.6;
const HANG: f64 = 5.8;
/// The picture of a slide: its size, how far its middle is inside it, its left before the
/// words and its top over their baseline, in points.
const PICTURE: (f64, f64) = (17.4, 14.5);
const PICTURE_EDGE: f64 = 2.9;
const PICTURE_BEFORE: f64 = 22.2;
const PICTURE_OVER: f64 = 11.6;
/// The gap between a slide's number and its picture, in points.
const NUMBER_GAP: f64 = 2.1;
/// The box of a body's number: its size, its left before the words and its top over their
/// baseline, the baseline of the number over theirs and the width of its line, in points.
const LABEL: (f64, f64) = (11.6, 14.5);
const LABEL_BEFORE: f64 = 15.0;
const LABEL_OVER: f64 = 13.0;
const LABEL_BASELINE: f64 = 1.9;
const LABEL_LINE: f64 = 0.08;
/// The greys of the picture's edge and of the box of a body's number.
const PICTURE_GREY: ResolvedColor = ResolvedColor::new(Rgb::new(0xD1, 0xD5, 0xD9), 1.0);
const LABEL_GREY: u8 = 0xBD;

/// The bullet that stands for a picture: a line of the outline holds words alone.
const PICTURE_BULLET: (&str, &str) = ("\u{2022}", "Arial");

/// What an outline puts on one page, in points of the page.
#[derive(Debug, Default)]
pub(super) struct Page {
    lines: Vec<Line>,
    /// The left and the top of each slide's picture.
    pictures: Vec<(f64, f64)>,
    /// The left and the top of the box round each body's number.
    labels: Vec<(f64, f64)>,
}

/// Words on one line, and where the box they are set in starts.
#[derive(Debug)]
struct Line {
    paragraph: Paragraph,
    at: (f64, f64),
}

/// The pages of the outline `run` prints.
pub(super) fn draw(
    run: &PrintRun<'_>,
    options: &RenderOptions<'_>,
) -> Result<Vec<Rendered>, RenderError> {
    let deck = run.deck;
    let master = handout_master(deck)?;
    let scope = Scope::handout_master_of(deck, master.as_ref());
    let slides = run
        .slides
        .iter()
        .map(|&index| words_of(deck, index))
        .collect::<Result<Vec<_>, _>>()?;
    let numbered = run.slides.iter().map(|&index| slide_number(deck, index));
    let set = |ctx: Option<&mut MeasureContext<'_>>| {
        let mut set = Setting::new(deck, BodyFaces::of(&scope), ctx);
        for (number, words) in numbered.zip(slides) {
            set.slide(number, words);
        }
        set.done()
    };
    let pages = match options.text {
        Some(fonts) => {
            let fields = FieldContext {
                slide_number: PageNumber::Of(1),
                timestamp: options.timestamp,
            };
            let state = TextState::new(fonts, deck_kinsoku(&deck.presentation), fields);
            measuring(&state, &scope.theme(), |ctx| set(Some(ctx)))
        }
        None => set(None),
    };
    pages
        .iter()
        .enumerate()
        .map(|(at, page)| handout::page(run, at, Contents::Outline(page), options))
        .collect()
}

/// What `page` draws over the shapes of the handout master `scope` is of.
pub(super) fn items(
    r: &mut Renderer<'_>,
    scope: &Scope<'_>,
    page: &Page,
) -> Result<Vec<Item>, RenderError> {
    let mut items = Vec::new();
    for &(x, y) in &page.pictures {
        let (width, height) = PICTURE;
        let e = PICTURE_EDGE;
        items.push(filled((x, y, width, height), PICTURE_GREY)?);
        items.push(filled(
            (x + e, y + e, width - 2.0 * e, height - 2.0 * e),
            grey(0xFF),
        )?);
    }
    for &(x, y) in &page.labels {
        items.push(Item::Path(PathItem::stroked(
            Path::rect(on_page((x, y, LABEL.0, LABEL.1)))?,
            Stroke::new(Paint::Solid(grey(LABEL_GREY)), LABEL_LINE * PX_PER_PT)?,
        )));
    }
    for (n, words) in page.lines.iter().enumerate() {
        let paragraph = words.paragraph.clone();
        items.extend(line(
            r,
            scope,
            paragraph,
            grey(0),
            words.at,
            &format!("outline/{n}"),
        )?);
    }
    Ok(items)
}

/// The box of points `(x, y, width, height)` in px.
fn on_page((x, y, width, height): (f64, f64, f64, f64)) -> Rect {
    Rect::new(
        x * PX_PER_PT,
        y * PX_PER_PT,
        width * PX_PER_PT,
        height * PX_PER_PT,
    )
}

fn filled(at: (f64, f64, f64, f64), colour: ResolvedColor) -> Result<Item, RenderError> {
    Ok(Item::Path(PathItem::filled(
        Path::rect(on_page(at))?,
        Fill {
            paint: Paint::Solid(colour),
            rule: FillRule::NonZero,
        },
    )))
}

/// The words of a slide the outline holds: its title and its bodies.
#[derive(Debug, Default)]
struct SlideWords {
    title: Vec<Paragraph>,
    bodies: Vec<Vec<Paragraph>>,
}

/// The words the outline holds of the slide at `index` of `deck`.
fn words_of(deck: &Deck, index: usize) -> Result<SlideWords, RenderError> {
    let scope = Scope::slide(deck, index).map_err(resolve_failure)?;
    let mut found = SlideWords::default();
    for (_, row, shape) in tree_of(deck, index).map(places).unwrap_or_default() {
        let paragraphs = shape_text_body(&scope, shape)?
            .map(|body| body.paragraphs)
            .filter(|all| all.iter().any(paragraph_has_text));
        match (paragraphs, row) {
            (Some(words), OutlineRow::Title) if found.title.is_empty() => found.title = words,
            (Some(words), _) => found.bodies.push(words),
            (None, _) => {}
        }
    }
    Ok(found)
}

/// What stands before the first line of a paragraph.
enum Mark {
    Nothing,
    /// The number of a slide, before its picture.
    Slide(u32),
    /// The number of a body, in its box.
    Body(usize),
}

/// A paragraph as the outline sets it.
struct Entry {
    paragraph: Paragraph,
    mark: Mark,
    /// Its level's place across the page, in points.
    left: f64,
    /// The room over it, in points.
    over: f64,
}

/// One line a paragraph breaks into: the characters it holds, where they start across the
/// column and how far their baseline is under the top of their box, in points.
struct Broken {
    chars: Range<usize>,
    x: f64,
    ascent: f64,
}

/// The outline being set, line by line, on its pages.
struct Setting<'c, 'f> {
    /// What breaks the lines; without fonts a paragraph is one line.
    ctx: Option<&'c mut MeasureContext<'f>>,
    faces: BodyFaces,
    /// Where the words of a title start and every line ends, across the page.
    left: f64,
    right: f64,
    /// Where the last line of a page may end.
    foot: f64,
    /// Where the next line starts.
    y: f64,
    page: Page,
    full: Vec<Page>,
}

impl<'c, 'f> Setting<'c, 'f> {
    fn new(deck: &Deck, faces: BodyFaces, ctx: Option<&'c mut MeasureContext<'f>>) -> Self {
        let (width, height) = notes_size(deck);
        let (width, height) = (width / PX_PER_PT, height / PX_PER_PT);
        let room = handout_slide_boxes(deck, HandoutSlides::Outline);
        Setting {
            ctx,
            faces,
            left: LEFT + width * LEFT_SHARE,
            right: room.first().map_or(width, |at| at.right() / PX_PER_PT),
            foot: height - FOOT,
            y: TOP,
            page: Page::default(),
            full: Vec::new(),
        }
    }

    /// The pages set, the last one as far as it goes.
    fn done(mut self) -> Vec<Page> {
        self.full.push(self.page);
        self.full
    }

    /// Sets the slide that prints `number`.
    fn slide(&mut self, number: u32, words: SlideWords) {
        let title = match words.title.is_empty() {
            true => vec![plain(Vec::new())],
            false => words.title,
        };
        for (n, paragraph) in title.iter().enumerate() {
            let (mark, over) = match n {
                0 => (Mark::Slide(number), OVER_TITLE),
                _ => (Mark::Nothing, 0.0),
            };
            self.set(Entry {
                paragraph: plain(self.runs(paragraph, true)),
                mark,
                left: self.left,
                over,
            });
        }
        self.y += UNDER_TITLE;
        let several = words.bodies.len() > 1;
        for (n, body) in words.bodies.iter().enumerate() {
            let mut numbers = AutoNumCounters::new();
            for (at, paragraph) in body.iter().enumerate() {
                let label =
                    numbers.next_bullet(&paragraph.properties, paragraph_has_text(paragraph));
                self.set(Entry {
                    paragraph: self.bulleted(paragraph, label),
                    mark: match several && at == 0 {
                        true => Mark::Body(n + 1),
                        false => Mark::Nothing,
                    },
                    left: self.left + LEVEL * f64::from(paragraph.properties.level),
                    over: OVER_BODY,
                });
            }
        }
    }

    /// The runs of `paragraph` as the outline shows them.
    fn runs(&self, paragraph: &Paragraph, bold: bool) -> Vec<TextRun> {
        paragraph
            .runs
            .iter()
            .map(|run| {
                let mut shown = self.faces.run(run.text.clone(), SIZE);
                let look = &run.properties;
                shown.properties.bold = Some(bold);
                shown.properties.italic = look.italic;
                shown.properties.underline = look.underline;
                shown.properties.lang.clone_from(&look.lang);
                shown.properties.alt_lang.clone_from(&look.alt_lang);
                shown.properties.math.clone_from(&look.math);
                shown
            })
            .collect()
    }

    /// `paragraph` of a body, `label` its bullet's character or its number: a character stands
    /// before the words, a number is the start of them.
    fn bulleted(&self, paragraph: &Paragraph, label: Option<String>) -> Paragraph {
        let stated = &paragraph.properties;
        let mut runs = self.runs(paragraph, false);
        let (bullet, font) = match (&stated.bullet, label) {
            (Some(BulletType::Char { char }), Some(_)) => {
                (Some(char.clone()), stated.bullet_font.clone())
            }
            (Some(BulletType::Picture { .. }), _) if paragraph_has_text(paragraph) => {
                let (char, font) = PICTURE_BULLET;
                (Some(char.to_owned()), Some(font.to_owned()))
            }
            (_, Some(number)) => {
                runs.insert(0, self.faces.run(number, SIZE));
                (None, None)
            }
            _ => (None, None),
        };
        Paragraph {
            runs,
            properties: ParagraphProperties {
                bullet: bullet.map(|char| BulletType::Char { char }),
                bullet_font: font,
                margin_left: Some(Pt::new(HANG).to_emu()),
                indent: Some(Pt::new(-HANG).to_emu()),
                rtl: stated.rtl,
                ..ParagraphProperties::default()
            },
            end_para_run_properties: None,
        }
    }

    /// Sets `entry` under what is set, going on to a new page where a line has no room.
    fn set(&mut self, entry: Entry) {
        let lines = self.broken(&entry.paragraph, self.right - entry.left);
        for (n, line) in lines.into_iter().enumerate() {
            let over = if n == 0 { entry.over } else { 0.0 };
            if self.y + over + LINE > self.foot && !self.page.lines.is_empty() {
                self.full.push(mem::take(&mut self.page));
                self.y = TOP;
            }
            let baseline = self.y + over + BASELINE;
            self.y += over + LINE;
            if n == 0 {
                self.mark(&entry.mark, (entry.left, baseline));
            }
            let shown = Paragraph {
                runs: cut(&entry.paragraph.runs, &line.chars),
                properties: match n {
                    0 => entry.paragraph.properties.clone(),
                    _ => ParagraphProperties {
                        rtl: entry.paragraph.properties.rtl,
                        ..ParagraphProperties::default()
                    },
                },
                end_para_run_properties: None,
            };
            // The first line's own margins put its words and its bullet in their places.
            let x = if n == 0 { 0.0 } else { line.x };
            self.page.lines.push(Line {
                paragraph: shown,
                at: (entry.left + x, baseline - line.ascent),
            });
        }
    }

    /// Puts `mark` before the line whose words start at `x` on `baseline`.
    fn mark(&mut self, mark: &Mark, (x, baseline): (f64, f64)) {
        match mark {
            Mark::Nothing => {}
            Mark::Slide(number) => {
                let left = x - PICTURE_BEFORE;
                self.page.pictures.push((left, baseline - PICTURE_OVER));
                self.number(&number.to_string(), (left - NUMBER_GAP, 1.0), baseline);
            }
            Mark::Body(number) => {
                let left = x - LABEL_BEFORE;
                self.page.labels.push((left, baseline - LABEL_OVER));
                let middle = left + LABEL.0 / 2.0;
                self.number(
                    &number.to_string(),
                    (middle, 0.5),
                    baseline - LABEL_BASELINE,
                );
            }
        }
    }

    /// Sets `text` on `baseline` with `share` of its width before `x`.
    fn number(&mut self, text: &str, (x, share): (f64, f64), baseline: f64) {
        let paragraph = plain(vec![self.faces.run(text.to_owned(), NUMBER_SIZE)]);
        let measured = self.ctx.as_deref_mut().map(|ctx| {
            let request = TextRequest::new(vec![paragraph.clone()], Pt::new(NUMBER_SIZE));
            ctx.measure_text(&request, MeasureConstraint::default())
        });
        let (width, ascent) = measured
            .as_ref()
            .and_then(|m| m.lines.first())
            .map_or((0.0, NUMBER_SIZE), |l| {
                (l.line.width / PX_PER_PT, l.baseline / PX_PER_PT)
            });
        self.page.lines.push(Line {
            paragraph,
            at: (x - width * share, baseline - ascent),
        });
    }

    /// The lines `paragraph` breaks into in a column `width` points wide, one at least.
    fn broken(&mut self, paragraph: &Paragraph, width: f64) -> Vec<Broken> {
        let measured = self.ctx.as_deref_mut().map(|ctx| {
            let request = TextRequest::new(vec![paragraph.clone()], Pt::new(SIZE));
            let column = MeasureConstraint {
                width: Some(width * PX_PER_PT),
                height: None,
            };
            ctx.measure_text(&request, column).lines
        });
        let lines: Vec<Broken> = measured
            .iter()
            .flatten()
            .map(|placed| Broken {
                chars: placed.line.start..placed.line.end,
                x: placed.anchor_x / PX_PER_PT,
                ascent: (placed.baseline - placed.top) / PX_PER_PT,
            })
            .collect();
        match lines.is_empty() {
            true => vec![Broken {
                chars: 0..usize::MAX,
                x: 0.0,
                ascent: SIZE,
            }],
            false => lines,
        }
    }
}

/// The characters `chars` of `runs`, a break inside them left out.
fn cut(runs: &[TextRun], chars: &Range<usize>) -> Vec<TextRun> {
    let mut start = 0;
    runs.iter()
        .filter_map(|run| {
            let first = start;
            start += run.text.chars().count();
            let text: String = (first..)
                .zip(run.text.chars())
                .filter(|(at, c)| chars.contains(at) && *c != '\n')
                .map(|(_, c)| c)
                .collect();
            let kept = !text.is_empty() || (run.text.is_empty() && chars.contains(&first));
            kept.then(|| TextRun {
                text,
                ..run.clone()
            })
        })
        .collect()
}
