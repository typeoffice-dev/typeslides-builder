//! A slide drawn as a display list: its background, its master's and its
//! layout's own shapes, then its own shapes, bottom first.
//!
//! The master's and the layout's placeholders are templates and are not
//! drawn. `@showMasterSp="0"` on the layout hides the master's shapes and
//! keeps the layout's own; on the slide it hides the layout's shapes as well
//! as the master's (`SlideGlance/slideglance:testing/corpus/decks/probes/background.pptx`, slides 23
//! and 24, against PowerPoint's export; SlideGlance 1's
//! `rendered_elements`).
//!
//! Every element is drawn as one group keyed by its provenance: the key of
//! the part that states it and the element's path in that part's shape
//! tree (`slide2/3.1` is the second child of the fourth element of slide
//! `slide2`), so a key names the same element whatever is drawn around it.

mod background;
mod element;
pub(crate) mod fields;
mod handout_boxes;
mod insert_marks;
mod layout_icons;
mod master_page;
mod page_master;
mod prompts;
pub(crate) mod tree;
pub(crate) mod walker;

pub use element::{SlideElements, render_composing, render_element};
pub use fields::slide_number;
pub(crate) use handout_boxes::handout_line_boxes;
pub use handout_boxes::{HandoutSlides, handout_slide_boxes};
pub use insert_marks::{InsertButton, InsertSizes, insert_buttons};
pub use layout_icons::{InsertGlyph, insert_glyph};
pub use master_page::{
    InsertOffer, MasterPage, PagePlaceholder, master_page_count, master_page_key,
    master_page_of_slide, master_page_placeholders, master_pages, render_master_composing,
    render_master_page,
};
pub use page_master::{page_master_placeholders, render_page_master, render_page_master_composing};
pub use typecore_render::element_style::{
    Composing, ElementStyle, FormatPart, Recolour, TextAt, TextFormat,
};

pub(crate) use background::draw as draw_background;
pub(crate) use page_master::handout_master;
pub(crate) use tree::{draw_child, draw_tree, is_hidden, top_place};

use std::mem;
use std::ops::Deref;
use std::rc::Rc;

use typecore_draw::{DisplayList, Item};
use typecore_font::DrawingFonts;
use typecore_model::resolve::{Palette, stated_language};
use typeslides_model::deck::Deck;
use typeslides_model::resolve::{PRESENTATION_DRAWING_DEFAULTS, ResolveError, Scope};
use typeslides_model::schema::p;

use crate::deck_resources::DeckResources;
use crate::drawing::{SlideDrawing, draw_slide};
use crate::frame_shapes::{FrameDrawings, FrameShapes};
use crate::grayscale::ColourMode;
use crate::inheritance::SlideScope;
use crate::resolve_failure;
use fields::slide_fields;
use typecore_model::linked::LinkedSource;
use typecore_model::relationship::Relationship;
use typecore_render::error::RenderError;
use typecore_render::fields::{FieldContext, Timestamp};
use typecore_render::text::{TextFonts, TextOptions, TextState};
use typecore_render::ui_language::UiLanguage;
use typecore_render::units::emu_px;
use typecore_text::LayoutMemo;
use typeslides_text::applied::deck_kinsoku;
use walker::Walker;

pub use typecore_render::renderer::{
    Approximated, ChartPart, GraphicPartBox, NotDrawn, Rendered, TextRangeBox, TextUnitPlace,
    Undrawn, Unported, background_key, chart_point_key, letter_key, paragraph_key, word_key,
};
pub(crate) use typecore_render::renderer::{GroupScene, Part, Place, Renderer};

/// How a slide is drawn.
#[derive(Clone, Copy, Default)]
pub struct RenderOptions<'a> {
    pub unported: Unported,
    /// The faces text is measured and drawn in; `None` draws no text and
    /// reports it in [`Rendered::not_drawn`].
    pub text: Option<TextFonts<'a>>,
    /// The time a datetime field prints; `None` prints the text the file
    /// stores in the field.
    pub timestamp: Option<Timestamp>,
    /// Whether to record where every character of the slide's shapes and
    /// table cells is drawn ([`Rendered::text`]) and to review their
    /// paragraphs' middle-dot breaks ([`Rendered::item_breaks`]): what an
    /// editor and a checker ask, and no backend needs.
    pub text_geometry: bool,
    /// Whether to record what edit mode draws over each element and hit tests it by
    /// ([`Rendered::elements`]): its turned and flipped frame, its outline, its adjust handles
    /// and connection sites. What an editor asks, and no backend needs. An element with a link
    /// is recorded without being asked for: its link answers on the element itself.
    pub edit_geometry: bool,
    /// The language of the text the renderer provides itself, such as a chart's display-unit
    /// label; the application's UI language. The same language draws the same pixels, and a
    /// text a deck states is drawn as written in every language.
    pub ui_language: UiLanguage,
    /// Whether each paragraph of a shape's text is drawn as a group of its own, keyed
    /// [`paragraph_key`] inside the shape's group: what a paragraph build in the slide show
    /// targets (`docs/design/playback.md`, 「상태를 그리기 목록으로」). Off, the words of a body
    /// are drawn in one group. A body bent by a warp is drawn in one group either way.
    pub text_ranges: bool,
    /// Whether, inside the paragraph groups [`RenderOptions::text_ranges`] draws, each word is
    /// drawn as a group of its own keyed [`word_key`] and each letter of it as one keyed
    /// [`letter_key`]: what an effect played word by word or letter by letter targets
    /// (`p:iterate`, `p:charRg`). Words and letters are [`typecore_text::units`]'. Off, or
    /// with the paragraph groups off, no word or letter is grouped.
    pub text_units: bool,
    /// Whether each chart's points and the runs of its background are drawn as groups of their
    /// own, keyed [`chart_point_key`] and `<frame>#bg<n>` inside the chart's group, and each
    /// shape's fill and line as one keyed [`background_key`] under its words: what a chart build
    /// and an effect on a shape's background target in the slide show
    /// (`docs/design/playback.md`, 「차트와 다이어그램의 빌드」, 「도형의 배경」). Off, a chart and
    /// a shape are each drawn as one group, which draws the same pixels.
    pub graphic_parts: bool,
    /// Where the files the deck's pictures link are read from, each when a drawn picture
    /// needs it ([`typecore_model::linked`]); `None` reaches no linked file, which draws
    /// each link as unreachable.
    pub linked: Option<&'a dyn LinkedSource>,
    /// Whether the slide is drawn in colour or in grayscale, each element by its `bwMode`
    /// ([`ColourMode`]).
    pub colour: ColourMode,
    /// What the drawings through [`Self::text`]'s faces keep from one drawing to the next:
    /// the runs measured and shaped and each paragraph's lines, so a drawing after an edit
    /// measures and lays out again only the lines the edit changed. It belongs to the font
    /// chain of [`TextFonts::resolver`] ([`LayoutMemo`]); `None` keeps nothing past one
    /// drawing. The drawing is the same either way.
    pub text_memo: Option<&'a LayoutMemo>,
    /// Whether the deck's ink is left undrawn: every content part of a slide, a layout or a
    /// master draws nothing and records no element, so it is neither seen nor selected, as
    /// PowerPoint 16.114's 「잉크 숨기기」 shows a deck while it is on. The deck is unchanged.
    pub hide_ink: bool,
}

impl<'a> RenderOptions<'a> {
    /// These options drawing text as `text` says: its faces, what its drawings keep from one
    /// to the next, and the language of the renderer's own text.
    #[must_use]
    pub fn with_text(self, text: TextOptions<'a>) -> Self {
        RenderOptions {
            text: text.text,
            text_memo: text.text_memo,
            ui_language: text.ui_language,
            ..self
        }
    }
}

/// A part of the presentation: the part the drawers read, and the scope the presentation's
/// own drawing (its shape trees, tables, canvases and ink) resolves through.
#[derive(Clone)]
pub(crate) struct SlidePart<'a> {
    part: Part<'a>,
    pub scope: Scope<'a>,
}

impl<'a> SlidePart<'a> {
    /// The part `key` of `scope`, its pictures and links found in `rels`.
    pub(crate) fn new(
        scope: Scope<'a>,
        key: &'a str,
        rels: &'a [Relationship],
        is_slide: bool,
    ) -> Self {
        SlidePart {
            part: Part::new(Rc::new(SlideScope::new(scope.clone())), key, rels, is_slide),
            scope,
        }
    }

    /// The part the shapes `shapes` of a frame of `part` stand in, resolving through `scope`.
    pub(crate) fn of_frame(part: &Part<'a>, shapes: &FrameShapes<'a>, scope: Scope<'a>) -> Self {
        let part = part.with_rels(shapes.rels);
        let words = match shapes.chart {
            Some(chart) => SlideScope::over_chart(scope.clone(), chart),
            None => SlideScope::in_frame(scope.clone()),
        };
        let part = part.read_through(Rc::new(words));
        SlidePart { part, scope }
    }

    /// This part with its elements' pictures found through `rels`.
    pub(crate) fn with_rels(&self, rels: &'a [Relationship]) -> Self {
        SlidePart {
            part: self.part.with_rels(rels),
            scope: self.scope.clone(),
        }
    }
}

impl<'a> Deref for SlidePart<'a> {
    type Target = Part<'a>;

    fn deref(&self) -> &Part<'a> {
        &self.part
    }
}

/// The language a deck's text states by default: the presentation's `p:defaultTextStyle`, its
/// `a:defPPr` then its `a:lvl1pPr`.
pub(crate) fn default_language(deck: &Deck) -> Option<&str> {
    stated_language(deck.presentation.default_text_style.as_deref()?)
}

/// A renderer drawing a part of `deck` into `list`, its files, parts and links answered by
/// `resources`.
pub(crate) fn deck_renderer<'a>(
    deck: &'a Deck,
    resources: &'a DeckResources<'a>,
    palette: Palette,
    list: DisplayList,
    options: &RenderOptions<'a>,
    fields: FieldContext,
) -> Renderer<'a> {
    let text = options.text.map(|fonts| {
        TextState::new(fonts, deck_kinsoku(&deck.presentation), fields).with_memo(options.text_memo)
    });
    let mut r = Renderer::new(
        resources,
        resources,
        default_language(deck),
        PRESENTATION_DRAWING_DEFAULTS,
        (palette, list),
        text,
    );
    r.unported = options.unported;
    r.records_text = options.text_geometry;
    r.records_elements = options.edit_geometry;
    r.ui_language = options.ui_language;
    r.text_ranges = options.text_ranges;
    r.text_units = options.text_units;
    r.graphic_parts = options.graphic_parts;
    r.linked = options.linked;
    r.monochrome = options.colour == ColourMode::BlackAndWhite;
    r
}

/// The slide size, in px.
pub fn slide_size(deck: &Deck) -> (f64, f64) {
    let size = deck.presentation.sld_sz.as_deref();
    (
        emu_px(size.and_then(|s| s.cx)),
        emu_px(size.and_then(|s| s.cy)),
    )
}

/// The slide at `index` of `deck`, drawn: [`crate::draw_slide`] with what
/// its text was drawn in left out.
///
/// # Errors
///
/// a [`RenderError::Product`] failure to resolve when the slide or its layout is not in the
/// deck, [`RenderError::Color`] for a colour that cannot be resolved,
/// [`RenderError::Draw`] for a value the display list refuses,
/// [`RenderError::NotImplemented`] for a feature not drawn yet when
/// `options` refuses those, and [`RenderError::Waiting`] for a slide whose
/// text waits for app font groups not fetched.
pub fn render_slide(
    deck: &Deck,
    index: usize,
    options: &RenderOptions<'_>,
) -> Result<Rendered, RenderError> {
    match draw_slide(deck, index, options)? {
        SlideDrawing::Drawn { rendered, .. } => Ok(*rendered),
        SlideDrawing::Waiting(fonts) => Err(RenderError::Waiting(
            fonts.groups().into_iter().map(str::to_owned).collect(),
        )),
    }
}

/// The drawing both [`render_slide`] and [`crate::draw_slide`] make.
pub(crate) fn draw(
    deck: &Deck,
    index: usize,
    options: &RenderOptions<'_>,
) -> Result<Rendered, RenderError> {
    let (width, height) = slide_size(deck);
    let palette = Scope::slide(deck, index)
        .map_err(resolve_failure)?
        .palette()?;
    let frame_shapes = slide_frame_shapes(deck, index)?;
    let walker = Walker::new(Some(&frame_shapes), options);
    let resources = DeckResources::of(deck);
    let mut r = deck_renderer(
        deck,
        &resources,
        palette,
        DisplayList::new(width, height)?,
        options,
        slide_fields(deck, index, options.timestamp),
    );
    r.frame_content = Some(&walker);
    let items = slide_items(&mut r, &walker, deck, index)?;
    r.finish(items)
}

/// The slide layout at `layout` of the master at `master` of `deck`, drawn as the gallery of
/// 「새 슬라이드」 and 「레이아웃」 shows it (PowerPoint 16.114, measured): its background, its
/// master's shapes when the layout shows them, and the layout's own shapes and controls; no
/// placeholder of either is drawn, not even one holding text or a field.
///
/// # Errors
///
/// a [`RenderError::Product`] failure to resolve when the master or the layout is not in the deck,
/// [`RenderError::Waiting`] when its text waits for app font groups not fetched, and the errors
/// of [`render_slide`] for what it draws.
pub fn render_layout(
    deck: &Deck,
    master: usize,
    layout: usize,
    options: &RenderOptions<'_>,
) -> Result<Rendered, RenderError> {
    let (rendered, fonts) = DrawingFonts::recording(|| draw_layout(deck, master, layout, options));
    let rendered = rendered?;
    if fonts.waits() {
        return Err(RenderError::Waiting(
            fonts.groups().into_iter().map(str::to_owned).collect(),
        ));
    }
    Ok(rendered)
}

/// The drawing [`render_layout`] makes.
fn draw_layout(
    deck: &Deck,
    master: usize,
    layout: usize,
    options: &RenderOptions<'_>,
) -> Result<Rendered, RenderError> {
    let (width, height) = slide_size(deck);
    let scope = Scope::layout(deck, master, layout).map_err(resolve_failure)?;
    // A gallery draws a layout with no slide's frames converted.
    let walker = Walker::new(None, options);
    let resources = DeckResources::of(deck);
    let mut r = deck_renderer(
        deck,
        &resources,
        scope.palette()?,
        DisplayList::new(width, height)?,
        options,
        slide_fields(deck, 0, options.timestamp),
    );
    let m = &deck.masters[master];
    let l = &m.layouts[layout];
    let layout_tree = l.layout.c_sld.as_deref();
    let mut items = background::draw(
        &mut r,
        walker.colour,
        &scope,
        layout_tree.and_then(|c| c.sp_tree.as_deref()),
        width,
        height,
    )?;
    let master_part = SlidePart::new(scope.master_under(), &m.key, &m.rels, false);
    // The layout's placeholders are templates here as on a slide: the gallery draws none of
    // them, only the insert icons of the empty content placeholders, over everything.
    let icons = layout_icons::draw(
        &scope,
        layout_tree.and_then(|c| c.sp_tree.as_deref()),
        width,
    )?;
    let layout_part = SlidePart::new(scope, &l.key, &l.rels, false);
    let trees = [
        (
            l.layout.show_master_sp.unwrap_or(true),
            master_part,
            m.master.c_sld.as_deref(),
        ),
        (true, layout_part, layout_tree),
    ];
    for (shown, part, c_sld) in trees {
        let Some(c_sld) = c_sld.filter(|_| shown) else {
            continue;
        };
        if let Some(tree) = c_sld.sp_tree.as_deref() {
            items.extend(tree::draw_tree(&mut r, &walker, &part, tree)?);
        }
        if let Some(controls) = c_sld.controls.as_deref() {
            items.extend(tree::draw_controls(&mut r, &part, controls)?);
        }
    }
    items.extend(icons);
    r.finish(items)
}

/// The three shape trees a slide shows, bottom first: its master's, its layout's and its
/// own, each with the part it is stated in and whether the slide shows it.
type SlideTrees<'a> = [(bool, SlidePart<'a>, Option<&'a p::CommonSlideData>); 3];

/// The trees of the slide at `index`, all of them drawn in the slide's theme.
fn slide_trees(deck: &Deck, index: usize) -> Result<SlideTrees<'_>, RenderError> {
    let scope = Scope::slide(deck, index).map_err(resolve_failure)?;
    let slide = deck
        .slides
        .get(index)
        .ok_or(resolve_failure(ResolveError::NoSlide(index)))?;
    let unknown_layout = || {
        resolve_failure(ResolveError::UnknownLayout {
            slide: slide.key.clone(),
            layout: slide.layout.clone(),
        })
    };
    let (master, layout) = deck
        .masters
        .iter()
        .find_map(|master| {
            let layout = master.layouts.iter().find(|l| l.key == slide.layout)?;
            Some((master, layout))
        })
        .ok_or_else(unknown_layout)?;
    let slide_shows_master = slide.slide.show_master_sp.unwrap_or(true);
    let layout_shows_master = layout.layout.show_master_sp.unwrap_or(true);
    let master_part = SlidePart::new(scope.master_under(), &master.key, &master.rels, false);
    let layout_part = SlidePart::new(
        scope.layout_under().ok_or_else(unknown_layout)?,
        &layout.key,
        &layout.rels,
        false,
    );
    let slide_part = SlidePart::new(scope, &slide.key, &slide.rels, true);
    Ok([
        (
            slide_shows_master && layout_shows_master,
            master_part,
            master.master.c_sld.as_deref(),
        ),
        (
            slide_shows_master,
            layout_part,
            layout.layout.c_sld.as_deref(),
        ),
        (true, slide_part, slide.slide.c_sld.as_deref()),
    ])
}

/// The shapes every chart and diagram frame the slide at `index` shows draws, which a
/// renderer drawing that slide draws its frames through ([`Renderer::frame_content`]).
pub(crate) fn slide_frame_shapes(
    deck: &Deck,
    index: usize,
) -> Result<FrameDrawings<'_>, RenderError> {
    let mut frame_shapes = FrameDrawings::default();
    let resources = DeckResources::of(deck);
    for (shown, part, c_sld) in &slide_trees(deck, index)? {
        let tree = c_sld.filter(|_| *shown).and_then(|c| c.sp_tree.as_deref());
        if let Some(tree) = tree {
            frame_shapes.collect(&resources, &part.scope, part.rels, tree);
        }
    }
    Ok(frame_shapes)
}

/// The items of the slide at `index`, at the slide's size: its background,
/// its master's and its layout's own shapes, then its own. `r` may be
/// drawing another page (a notes page's slide image): the slide's palette
/// and background stand in for the page's while it is drawn.
pub(crate) fn slide_items<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    deck: &'a Deck,
    index: usize,
) -> Result<Vec<Item>, RenderError> {
    let trees = slide_trees(deck, index)?;
    let scope = trees[2].1.scope.clone();
    let (width, height) = slide_size(deck);
    let page_palette = mem::replace(&mut r.palette, scope.palette()?);
    let page_background = r.background.take();

    let tree = trees[2].2.and_then(|c| c.sp_tree.as_deref());
    let mut items = background::draw(r, walker.colour, &scope, tree, width, height)?;

    for (shown, part, c_sld) in trees {
        let Some(c_sld) = c_sld.filter(|_| shown) else {
            continue;
        };
        if let Some(tree) = c_sld.sp_tree.as_deref() {
            items.extend(tree::draw_tree(r, walker, &part, tree)?);
        }
        if let Some(controls) = c_sld.controls.as_deref() {
            items.extend(tree::draw_controls(r, &part, controls)?);
        }
    }
    r.palette = page_palette;
    r.background = page_background;
    Ok(items)
}

#[cfg(test)]
mod chartex_frame_tests;
#[cfg(test)]
pub(crate) mod drawer_tests;
#[cfg(test)]
mod outline_moved_tests;
#[cfg(test)]
mod outline_tests;
#[cfg(test)]
mod tests;
