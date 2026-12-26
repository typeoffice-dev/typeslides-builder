//! The pages a deck is printed on, each the size of the paper it goes on, as PowerPoint 16.114 for
//! Mac makes them (measured on the pages of its print window).
//!
//! A print is a run of steps ([`PrintRun`]): one slide, one page of a handout, one slide's notes or
//! the whole outline, each drawn when it is asked for, so an app can say how far it is and stop
//! between two of them. A step draws one page, or more where a note or the outline goes on.
//!
//! What a page shows is chosen by [`PrintSetup`]; the colours by [`RenderOptions::colour`]. A page
//! draws nothing of the document that is not printed, and nothing of it is recorded for an editor.

use handout::Contents;
use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Fill, FillRule, Item, Paint, Path, PathItem, Rect, Stroke};
use typecore_font::DrawingFonts;
use typecore_render::error::RenderError;
use typeslides_model::deck::Deck;

use crate::notes::{notes_size, render_notes_page};
use crate::slide::{HandoutSlides, RenderOptions, Rendered, draw, slide_size};
use crate::units::PX_PER_PT;

mod handout;
mod outline;
mod sheet;
#[cfg(test)]
mod tests;
mod words;

/// What a printer leaves white of the paper, in points at the two edges together: across its
/// short side, and along the long side of paper that stands and of paper that lies (PowerPoint
/// 16.114, A4). A page is centred on the paper itself.
const WHITE_SHORT_PT: f64 = 36.0;
const WHITE_LONG_STANDING_PT: f64 = 59.0;
const WHITE_LONG_LYING_PT: f64 = 82.0;

/// How thick a line of the print's own is on the paper, in points.
const LINE_PT: f64 = 1.0;

/// What the pages of a print show, as 「인쇄 모양」 names it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum PrintShape {
    /// One slide a page.
    #[default]
    Slides,
    /// The slides small, several a page, or the outline of their text.
    Handouts(HandoutSlides),
    /// One slide's notes page a page.
    Notes,
}

/// A sheet of paper as the page stands on it: a page that lies wide is wider than high, in px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paper {
    pub width: f64,
    pub height: f64,
}

impl Paper {
    /// The paper of `width` by `height` points.
    #[must_use]
    pub fn points(width: f64, height: f64) -> Self {
        Paper {
            width: width * PX_PER_PT,
            height: height * PX_PER_PT,
        }
    }

    /// How wide and how high a page is drawn at the most, for a printer to draw all of it.
    fn room(self) -> (f64, f64) {
        let (across, down) = match self.width > self.height {
            true => (WHITE_LONG_LYING_PT, WHITE_SHORT_PT),
            false => (WHITE_SHORT_PT, WHITE_LONG_STANDING_PT),
        };
        (
            (self.width - across * PX_PER_PT).max(0.0),
            (self.height - down * PX_PER_PT).max(0.0),
        )
    }
}

/// How the pages of a print are laid out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrintSetup {
    pub shape: PrintShape,
    pub paper: Paper,
    /// Whether a page smaller than the paper is drawn as large as the paper takes
    /// (「용지에 맞게 크기 조정」); one larger than the paper is always drawn small enough, and a
    /// handout's page always as large as the paper takes.
    pub fit: bool,
    /// Whether each slide has a thin line round it (「슬라이드 테두리」); notes pages and the
    /// outline have none.
    pub frame: bool,
    /// Whether a handout prints each slide's number under it (「유인물에 슬라이드 번호 인쇄」).
    pub numbers: bool,
}

impl PrintSetup {
    /// Where a page of `size` stands on the paper: in its middle, at its own size where there
    /// is room for it, else as large as there is; at that size always when it is fitted.
    fn placed(&self, size: (f64, f64)) -> Rect {
        let room = self.paper.room();
        let most = (room.0 / size.0).min(room.1 / size.1);
        let scale = match self.shape {
            PrintShape::Handouts(_) => most,
            _ if self.fit => most,
            _ => most.min(1.0),
        };
        let (width, height) = (size.0 * scale, size.1 * scale);
        Rect::new(
            (self.paper.width - width) / 2.0,
            (self.paper.height - height) / 2.0,
            width,
            height,
        )
    }

    /// `page` stretched over `at` on the paper.
    fn on_paper(&self, page: Rendered, at: Rect) -> Result<Rendered, RenderError> {
        Ok(Rendered {
            list: page
                .list
                .on_sheet(self.paper.width, self.paper.height, at)?,
            ..page
        })
    }
}

/// The pages of the slides chosen, step by step.
#[derive(Debug, Clone)]
pub struct PrintRun<'a> {
    deck: &'a Deck,
    setup: PrintSetup,
    slides: &'a [usize],
}

impl<'a> PrintRun<'a> {
    /// The print of `slides` of `deck`, in the order given, as `setup` lays them out.
    #[must_use]
    pub fn new(deck: &'a Deck, slides: &'a [usize], setup: PrintSetup) -> Self {
        PrintRun {
            deck,
            setup,
            slides,
        }
    }

    /// How many steps the print has: none when it has no slide.
    #[must_use]
    pub fn steps(&self) -> usize {
        self.slides.len().div_ceil(self.slides_a_step())
    }

    /// The slides step `at` draws, by their index in the deck.
    #[must_use]
    pub fn slides_of(&self, at: usize) -> &'a [usize] {
        self.slides
            .chunks(self.slides_a_step())
            .nth(at)
            .unwrap_or_default()
    }

    /// The pages of step `at`, in order.
    ///
    /// # Errors
    ///
    /// The errors of [`crate::render_slide`] for a slide of the step, [`RenderError::Waiting`]
    /// when anything the pages show waits for app font groups not fetched, and
    /// [`RenderError::Draw`] for paper with no room between its margins.
    pub fn draw(
        &self,
        at: usize,
        options: &RenderOptions<'_>,
    ) -> Result<Vec<Rendered>, RenderError> {
        let (pages, fonts) = DrawingFonts::recording(|| self.pages(at, options));
        let pages = pages?;
        match fonts.waits() {
            true => Err(RenderError::Waiting(
                fonts.groups().into_iter().map(str::to_owned).collect(),
            )),
            false => Ok(pages),
        }
    }

    /// The pages [`Self::draw`] makes, whether or not their text was drawn in its own faces.
    fn pages(&self, at: usize, options: &RenderOptions<'_>) -> Result<Vec<Rendered>, RenderError> {
        let (deck, setup) = (self.deck, &self.setup);
        let slides = self.slides_of(at);
        let Some(&first) = slides.first() else {
            return Ok(Vec::new());
        };
        match setup.shape {
            PrintShape::Slides => {
                let page = setup.placed(slide_size(deck));
                let mut drawn = setup.on_paper(draw(deck, first, options)?, page)?;
                if setup.frame {
                    drawn.list.items.push(frame(page, LINE_PT * PX_PER_PT)?);
                }
                Ok(vec![drawn])
            }
            PrintShape::Notes => render_notes_page(deck, first, options)?
                .into_iter()
                .map(|page| {
                    let at = setup.placed(notes_size(deck));
                    setup.on_paper(page, at)
                })
                .collect(),
            PrintShape::Handouts(HandoutSlides::Outline) => outline::draw(self, options),
            PrintShape::Handouts(count) => {
                let contents = Contents::Slides(count, slides);
                Ok(vec![handout::page(self, at, contents, options)?])
            }
        }
    }

    fn slides_a_step(&self) -> usize {
        match self.setup.shape {
            PrintShape::Slides | PrintShape::Notes => 1,
            PrintShape::Handouts(slides) => slides.a_page().unwrap_or(self.slides.len()).max(1),
        }
    }
}

/// `at` painted white.
fn white(at: Rect) -> Result<Item, RenderError> {
    let white = Fill {
        paint: Paint::Solid(ResolvedColor::new(Rgb::new(255, 255, 255), 1.0)),
        rule: FillRule::NonZero,
    };
    Ok(Item::Path(PathItem::filled(Path::rect(at)?, white)))
}

/// The black line `width` px wide a print puts round the slide at `at`, just inside its edges.
fn frame(at: Rect, width: f64) -> Result<Item, RenderError> {
    let inside = Rect::new(
        at.x + width / 2.0,
        at.y + width / 2.0,
        (at.width - width).max(0.0),
        (at.height - width).max(0.0),
    );
    Ok(Item::Path(PathItem::stroked(
        Path::rect(inside)?,
        black(width)?,
    )))
}

/// A black stroke `width` px wide.
fn black(width: f64) -> Result<Stroke, RenderError> {
    let black = ResolvedColor::new(Rgb::new(0, 0, 0), 1.0);
    Ok(Stroke::new(Paint::Solid(black), width)?)
}
