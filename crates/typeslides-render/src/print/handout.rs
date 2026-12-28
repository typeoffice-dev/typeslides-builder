//! A page of a handout as PowerPoint 16.114 for Mac prints it: the page of the handout master at
//! the notes size, with the slides of the page in their boxes over it.
//!
//! - The master's background, its shapes and the placeholders that hold words are drawn. A date
//!   prints the time of the print and a number the number of the page, not of a slide.
//! - A placeholder the master turns off (`p:hf`) is left out.
//! - Each slide stands whole in its box ([`handout_slide_boxes`]), with its frame and its number
//!   under it where the print asks for them, the number on a white band as wide as the slide. The
//!   box of a slide a page does not fill stays empty.
//! - A page of three has seven lines to write on beside each slide it holds, in a box as large as
//!   the slide: a whole number of points apart, the seventh part of the box rounded down, and the
//!   first four fifths of that under the box's top.
//! - The lines round and beside the slides are as wide on the paper whatever the page is scaled
//!   by.

use typecore_draw::{DisplayList, Item, PathBuilder, PathItem, Rect};
use typecore_render::error::RenderError;
use typecore_render::fields::{FieldContext, PageNumber};
use typeslides_model::deck::Deck;
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;
use typeslides_registry::kinds::PageMaster;

use super::sheet::{Shapes, slide_at};
use super::words::{BodyFaces, grey, line, plain};
use super::{LINE_PT, PrintRun, black, frame, outline, white};
use crate::deck_resources::DeckResources;
use crate::frame_shapes::FrameDrawings;
use crate::notes::notes_size;
use crate::resolve_failure;
use crate::slide::walker::Walker;
use crate::slide::{
    HandoutSlides, RenderOptions, Rendered, Renderer, SlidePart, deck_renderer, draw_background,
    draw_child, handout_line_boxes, handout_master, handout_slide_boxes, is_hidden, slide_number,
    top_place,
};
use crate::units::PX_PER_PT;

/// Where the number under a slide starts below it, its size and its grey, in points.
const NUMBER_GAP: f64 = 3.6;
const NUMBER_SIZE: f64 = 10.0;
const NUMBER_GREY: u8 = 0x26;

/// How high the white band a number stands on is, over the slide's height.
const NUMBER_BAND: f64 = 0.25;

/// How many lines to write on stand beside a slide of a page of three.
const LINES: u8 = 7;

/// How far under its box's top the first line stands, over the distance of two lines.
const FIRST_LINE: f64 = 0.8;

/// What a page holds over the shapes of the handout master.
pub(super) enum Contents<'c> {
    /// Slides, by their index in the deck, in the boxes of so many a page.
    Slides(HandoutSlides, &'c [usize]),
    Outline(&'c outline::Page),
}

/// Page `at` of the print `run` makes on the handout master, holding `contents`.
pub(super) fn page(
    run: &PrintRun<'_>,
    at: usize,
    contents: Contents<'_>,
    options: &RenderOptions<'_>,
) -> Result<Rendered, RenderError> {
    let (deck, setup) = (run.deck, &run.setup);
    let master = handout_master(deck)?;
    let master = master.as_ref();
    let scope = Scope::handout_master_of(deck, master);
    let c_sld = master.master.c_sld.as_deref();
    let tree = c_sld.and_then(|c| c.sp_tree.as_deref());
    let resources = DeckResources::of(deck);
    let mut master_shapes = FrameDrawings::default();
    if let Some(tree) = tree {
        master_shapes.collect(&resources, &scope, &master.rels, tree);
    }
    let walker = Walker::new(Some(&master_shapes), options);
    let shapes = Shapes::of(
        deck,
        match contents {
            Contents::Slides(_, slides) => slides,
            Contents::Outline(_) => &[],
        },
    )?;
    let slides = shapes.walkers(options);
    let size = notes_size(deck);
    let fields = FieldContext {
        slide_number: PageNumber::Of(u32::try_from(at + 1).unwrap_or(u32::MAX)),
        timestamp: options.timestamp,
    };
    let mut r = deck_renderer(
        deck,
        &resources,
        scope.palette()?,
        DisplayList::new(size.0, size.1)?,
        options,
        fields,
    );
    r.frame_content = Some(&walker);
    let mut items = draw_background(&mut r, walker.colour, &scope, tree, size.0, size.1)?;
    let part = SlidePart::new(scope, PageMaster::Handout.key(), &master.rels, true);
    if let Some(tree) = tree {
        let place = top_place(tree);
        for (index, child) in tree.choice.iter().enumerate() {
            if is_hidden(child) || turned_off(child, master.master.hf.as_deref()) {
                continue;
            }
            let key = format!("{}/{index}", PageMaster::Handout.key());
            items.extend(draw_child(&mut r, &walker, &part, &place, child, &key)?);
        }
    }
    match contents {
        Contents::Outline(page) => items.extend(outline::items(&mut r, &part.scope, page)?),
        Contents::Slides(count, _) => {
            // A point of the paper, in the px of the page.
            let point = PX_PER_PT * size.0 / setup.placed(size).width;
            for ((slide, walker), place) in slides.iter().zip(handout_slide_boxes(deck, count)) {
                items.push(slide_at(&mut r, (deck, *slide), walker, options, place)?);
                if setup.frame {
                    items.push(frame(place, LINE_PT * point)?);
                }
                if setup.numbers {
                    items.push(white(Rect::new(
                        place.x,
                        place.bottom(),
                        place.width,
                        place.height * NUMBER_BAND,
                    ))?);
                    items.extend(number(&mut r, (deck, *slide), place)?);
                }
            }
            if count == HandoutSlides::Three {
                for (_, beside) in slides.iter().zip(handout_line_boxes(deck)) {
                    items.push(lines(beside, point)?);
                }
            }
        }
    }
    let page = r.finish(items)?;
    setup.on_paper(page, setup.placed(size))
}

/// The lines to write on in the box `beside` a slide, where a point of the paper is `point` px.
fn lines(beside: Rect, point: f64) -> Result<Item, RenderError> {
    let width = LINE_PT * point;
    let apart = (beside.height / point / f64::from(LINES)).floor();
    let first = beside.y + (apart * FIRST_LINE).floor() * point + width / 2.0;
    let mut path = PathBuilder::new();
    for line in 0..LINES {
        let y = first + f64::from(line) * apart * point;
        path.move_to(beside.x + width / 2.0, y);
        path.line_to(beside.right(), y);
    }
    Ok(Item::Path(PathItem::stroked(path.finish()?, black(width)?)))
}

/// The number the slide at `index` prints, under the slide's box, in the body face of its theme.
fn number(
    r: &mut Renderer<'_>,
    (deck, index): (&Deck, usize),
    slide: Rect,
) -> Result<Option<Item>, RenderError> {
    let scope = Scope::slide(deck, index).map_err(resolve_failure)?;
    let text = slide_number(deck, index).to_string();
    let paragraph = plain(vec![BodyFaces::of(&scope).run(text, NUMBER_SIZE)]);
    let at = (slide.x / PX_PER_PT, slide.bottom() / PX_PER_PT + NUMBER_GAP);
    line(
        r,
        &scope,
        paragraph,
        grey(NUMBER_GREY),
        at,
        &format!("number/{index}"),
    )
}

/// Whether `child` is a header, footer, date or number the master turns off for its pages.
fn turned_off(child: &p::GroupShapeChoiceChoice, shown: Option<&p::HeaderFooter>) -> bool {
    let kind = Placed::of(child)
        .and_then(Placed::placeholder)
        .and_then(|ph| ph.type_.as_ref());
    let stated = |pick: fn(&p::HeaderFooter) -> Option<bool>| shown.and_then(pick) == Some(false);
    match kind {
        Some(p::PlaceholderType::Hdr) => stated(|hf| hf.hdr),
        Some(p::PlaceholderType::Ftr) => stated(|hf| hf.ftr),
        Some(p::PlaceholderType::Dt) => stated(|hf| hf.dt),
        Some(p::PlaceholderType::SldNum) => stated(|hf| hf.sld_num),
        _ => false,
    }
}
