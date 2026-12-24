//! A slide master or a slide layout drawn as a page of its own, as the slide master view shows
//! it (PowerPoint 16.114, measured on its view):
//!
//! - the page's own shapes are drawn with its placeholders, each showing its own text; a
//!   placeholder holding no text shows the prompt of its type ([`prompts`]);
//! - a layout's page shows, under its own shapes, its master's shapes that are not
//!   placeholders, when the layout shows them;
//! - a slide number field prints the number mark and a date field the date.
//!
//! What the view marks on a placeholder is no part of the drawing, since PowerPoint draws it in
//! screen units, the same at every zoom: the dashed outline around a placeholder and the insert
//! buttons at the centre of one that takes content. [`master_page_placeholders`] names the
//! placeholders, the box of each and what each takes; the view paints the marks over the page's
//! picture.
//!
//! Every element is keyed as a slide's is, the page's part key and its place in that part's
//! shape tree (`master1/2`), and the page's own elements are recorded as its own part's, so an
//! edit of one maps back to its source.
//!
//! The view lists the pages in the order of [`master_pages`]: each master, then its layouts.

use std::mem;

use typecore_draw::{DisplayList, Item, Rect};
use typecore_font::DrawingFonts;
use typecore_model::relationship::Relationship;
use typecore_render::element_style::{Composing, ElementStyle};
use typecore_render::error::RenderError;
use typecore_render::transform::Frame;
use typeslides_model::deck::Deck;
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;

use super::element::keyed;
use super::fields::template_fields;
use super::prompts::PromptPage;
use super::walker::Walker;
use super::{
    RenderOptions, Rendered, Renderer, SlidePart, background, deck_renderer, prompts, slide_size,
    tree,
};
use crate::deck_resources::DeckResources;
use crate::frame_shapes::FrameDrawings;
use crate::resolve_failure;

/// A page of the slide master view: a slide master, or one of a master's slide layouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MasterPage {
    /// The master at this place among the deck's masters.
    Master(usize),
    /// The layout at the second place among the layouts of the master at the first.
    Layout(usize, usize),
}

impl MasterPage {
    /// The place of the page's master among the deck's masters.
    #[must_use]
    pub fn master(self) -> usize {
        match self {
            MasterPage::Master(master) | MasterPage::Layout(master, _) => master,
        }
    }

    /// The page at `row` of the slide master view's list of `deck`, which shows each master and
    /// then that master's layouts; `None` past the last row.
    #[must_use]
    pub fn at(deck: &Deck, row: usize) -> Option<Self> {
        let mut left = row;
        for (master, m) in deck.masters.iter().enumerate() {
            if left == 0 {
                return Some(MasterPage::Master(master));
            }
            left -= 1;
            if left < m.layouts.len() {
                return Some(MasterPage::Layout(master, left));
            }
            left -= m.layouts.len();
        }
        None
    }

    /// The page's row in the slide master view's list of `deck` ([`MasterPage::at`]); `None`
    /// for a page the deck does not hold.
    #[must_use]
    pub fn row(self, deck: &Deck) -> Option<usize> {
        let master = deck.masters.get(self.master())?;
        let before: usize = deck.masters[..self.master()]
            .iter()
            .map(|m| 1 + m.layouts.len())
            .sum();
        match self {
            MasterPage::Master(_) => Some(before),
            MasterPage::Layout(_, layout) => {
                (layout < master.layouts.len()).then_some(before + 1 + layout)
            }
        }
    }
}

/// How many pages the slide master view of `deck` lists: its masters and their layouts.
#[must_use]
pub fn master_page_count(deck: &Deck) -> usize {
    deck.masters.iter().map(|m| 1 + m.layouts.len()).sum()
}

/// What a page is drawn from: the part it is, with what its values resolve through.
struct Own<'a> {
    scope: Scope<'a>,
    key: &'a str,
    rels: &'a [Relationship],
    c_sld: Option<&'a p::CommonSlideData>,
    /// Whether the page shows its master's shapes under its own: a layout that shows them.
    shows_master: bool,
}

impl<'a> Own<'a> {
    /// The part `page` of `deck` is.
    fn of(deck: &'a Deck, page: MasterPage) -> Result<Self, RenderError> {
        match page {
            MasterPage::Master(master) => {
                let scope = Scope::master(deck, master).map_err(resolve_failure)?;
                let m = &deck.masters[master];
                Ok(Own {
                    scope,
                    key: &m.key,
                    rels: &m.rels,
                    c_sld: m.master.c_sld.as_deref(),
                    shows_master: false,
                })
            }
            MasterPage::Layout(master, layout) => {
                let scope = Scope::layout(deck, master, layout).map_err(resolve_failure)?;
                let l = &deck.masters[master].layouts[layout];
                Ok(Own {
                    scope,
                    key: &l.key,
                    rels: &l.rels,
                    c_sld: l.layout.c_sld.as_deref(),
                    shows_master: l.layout.show_master_sp.unwrap_or(true),
                })
            }
        }
    }

    fn tree(&self) -> Option<&'a p::GroupShape> {
        self.c_sld.and_then(|c| c.sp_tree.as_deref())
    }
}

/// The key of the part `page` of `deck` is, which its elements are keyed under; `None` for a
/// page the deck does not hold.
#[must_use]
pub fn master_page_key(deck: &Deck, page: MasterPage) -> Option<&str> {
    let master = deck.masters.get(page.master())?;
    match page {
        MasterPage::Master(_) => Some(&master.key),
        MasterPage::Layout(_, layout) => master.layouts.get(layout).map(|l| l.key.as_str()),
    }
}

/// The page `page` of `deck`, drawn as the slide master view shows it.
///
/// # Errors
///
/// a [`RenderError::Product`] failure to resolve when the master or the layout is not in the
/// deck, [`RenderError::Waiting`] when its text waits for app font groups not fetched, and the
/// errors of [`crate::render_slide`] for what it draws.
pub fn render_master_page(
    deck: &Deck,
    page: MasterPage,
    options: &RenderOptions<'_>,
) -> Result<Rendered, RenderError> {
    let (rendered, fonts) = DrawingFonts::recording(|| draw(deck, page, options));
    let rendered = rendered?;
    if fonts.waits() {
        return Err(RenderError::Waiting(
            fonts.groups().into_iter().map(str::to_owned).collect(),
        ));
    }
    Ok(rendered)
}

/// The element of the page `page` that `composing` names, alone, with its words as the edits
/// leave them: [`crate::render_composing`] for a master's or a layout's own element, in the
/// page's own scope, its date and number fields printed as the page prints them. A placeholder
/// whose prompt stands in for its words is drawn with the words being typed, not the prompt.
///
/// One call lays out the one body and draws the one element of the page's own shape tree; the
/// slides, the other pages and the master's shapes under a layout are not read.
///
/// # Errors
///
/// The errors of [`render_master_page`].
pub fn render_master_composing<'a>(
    deck: &'a Deck,
    page: MasterPage,
    composing: &'a Composing<'a>,
    options: &RenderOptions<'a>,
) -> Result<Option<Rendered>, RenderError> {
    // Held for the whole drawing: the element is drawn as stated but for its words.
    let as_stated = ElementStyle::default();
    let (width, height) = slide_size(deck);
    let own = Own::of(deck, page)?;
    let Some(tree) = own.tree() else {
        return Ok(None);
    };
    let resources = DeckResources::of(deck);
    let mut frame_shapes = FrameDrawings::default();
    frame_shapes.collect(&resources, &own.scope, own.rels, tree);
    let walker = Walker::new(Some(&frame_shapes), options);
    let mut r = deck_renderer(
        deck,
        &resources,
        own.scope.palette()?,
        DisplayList::new(width, height)?,
        options,
        template_fields(options.timestamp),
    );
    r.frame_content = Some(&walker);
    r.style = Some((composing.key, &as_stated));
    r.composing = Some(composing);
    let part = SlidePart::new(own.scope, own.key, own.rels, true);
    let items = tree::draw_tree(&mut r, &walker, &part, tree)?;
    let Some(item) = keyed(items, composing.key) else {
        return Ok(None);
    };
    r.finish(vec![item]).map(Some)
}

/// The drawing [`render_master_page`] makes.
fn draw(
    deck: &Deck,
    page: MasterPage,
    options: &RenderOptions<'_>,
) -> Result<Rendered, RenderError> {
    let (width, height) = slide_size(deck);
    let own = Own::of(deck, page)?;
    let prompted = own.tree().map_or_else(Vec::new, |t| {
        prompts::prompted(t, PromptPage::Template, options.ui_language)
    });
    let resources = DeckResources::of(deck);
    let mut frame_shapes = FrameDrawings::default();
    collect_frames(deck, page, &resources, &mut frame_shapes)?;
    let walker = Walker::new(Some(&frame_shapes), options);
    let mut r = deck_renderer(
        deck,
        &resources,
        own.scope.palette()?,
        DisplayList::new(width, height)?,
        options,
        template_fields(options.timestamp),
    );
    r.frame_content = Some(&walker);
    let items = page_items(&mut r, &walker, deck, page, &prompted)?;
    r.finish(items)
}

/// The master's shapes a layout's page shows under its own, as a slide on that layout shows them:
/// their scope and their slide data. `None` for a master's page and for a layout that hides them.
fn under<'a>(
    deck: &'a Deck,
    page: MasterPage,
    own: &Own<'a>,
) -> Result<Option<(Scope<'a>, &'a p::CommonSlideData)>, RenderError> {
    if !own.shows_master {
        return Ok(None);
    }
    let scope = Scope::master(deck, page.master()).map_err(resolve_failure)?;
    let c_sld = deck.masters[page.master()].master.c_sld.as_deref();
    Ok(c_sld.map(|c_sld| (scope, c_sld)))
}

/// Adds the shapes every chart and diagram frame of the page `page` draws to `frames`, which a
/// renderer drawing the page draws its frames through ([`Renderer::frame_content`]).
pub(super) fn collect_frames<'a>(
    deck: &'a Deck,
    page: MasterPage,
    resources: &DeckResources<'a>,
    frames: &mut FrameDrawings<'a>,
) -> Result<(), RenderError> {
    let own = Own::of(deck, page)?;
    if let Some((scope, c_sld)) = under(deck, page, &own)?
        && let Some(tree) = c_sld.sp_tree.as_deref()
    {
        frames.collect(resources, &scope, &deck.masters[page.master()].rels, tree);
    }
    if let Some(tree) = own.tree() {
        frames.collect(resources, &own.scope, own.rels, tree);
    }
    Ok(())
}

/// The items of the page `page` at the slide's size: its background, its master's shapes under a
/// layout's, then its own, the ones `prompted` names showing their prompts. `r` may be drawing
/// another page (the slide image of the notes master): the page's palette and background stand in
/// for that page's while it is drawn.
pub(super) fn page_items<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    deck: &'a Deck,
    page: MasterPage,
    prompted: &'a [(usize, p::GroupShapeChoiceChoice)],
) -> Result<Vec<Item>, RenderError> {
    let own = Own::of(deck, page)?;
    let outer_palette = mem::replace(&mut r.palette, own.scope.palette()?);
    let outer_background = r.background.take();
    let items = own_items(r, walker, deck, page, &own, prompted);
    r.palette = outer_palette;
    r.background = outer_background;
    items
}

/// The items [`page_items`] draws, with the page's palette set.
fn own_items<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    deck: &'a Deck,
    page: MasterPage,
    own: &Own<'a>,
    prompted: &'a [(usize, p::GroupShapeChoiceChoice)],
) -> Result<Vec<Item>, RenderError> {
    let (width, height) = slide_size(deck);
    let own_tree = own.tree();
    let master = &deck.masters[page.master()];
    let mut items = background::draw(r, walker.colour, &own.scope, own_tree, width, height)?;
    if let Some((scope, c_sld)) = under(deck, page, own)? {
        let part = SlidePart::new(scope, &master.key, &master.rels, false);
        if let Some(tree) = c_sld.sp_tree.as_deref() {
            items.extend(tree::draw_tree(r, walker, &part, tree)?);
        }
        if let Some(controls) = c_sld.controls.as_deref() {
            items.extend(tree::draw_controls(r, &part, controls)?);
        }
    }
    // The page's own part: its placeholders are what the page is for, so they are drawn and
    // recorded as its own elements.
    let part = SlidePart::new(own.scope, own.key, own.rels, true);
    if let Some(tree) = own_tree {
        let place = tree::top_place(tree);
        for (at, child) in tree.choice.iter().enumerate() {
            if tree::is_hidden(child) {
                continue;
            }
            let key = format!("{}/{at}", own.key);
            if !r.draws(&key) {
                continue;
            }
            match prompted.iter().find(|(place, _)| *place == at) {
                Some((_, prompt)) => items.extend(prompts::draw_prompted(
                    r,
                    walker,
                    &part,
                    &place,
                    (child, prompt),
                    &key,
                )?),
                None => items.extend(tree::draw_child(r, walker, &part, &place, child, &key)?),
            }
        }
    }
    if let Some(controls) = own.c_sld.and_then(|c| c.controls.as_deref()) {
        items.extend(tree::draw_controls(r, &part, controls)?);
    }
    Ok(items)
}

/// What a placeholder offers to insert, which the slide master view shows as buttons at its
/// centre (PowerPoint 16.114, measured): six for a content placeholder, one for a placeholder
/// of one kind of content.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InsertOffer {
    /// A content placeholder (`obj`, or one of no type): a picture, a SmartArt graphic, an
    /// online picture, a media clip, a table and a chart, in two rows of three.
    Content,
    /// `pic`: a picture that fills the placeholder.
    Picture,
    /// `clipArt`: a picture fitted into the placeholder.
    ClipArt,
    /// `chart`.
    Chart,
    /// `tbl`.
    Table,
    /// `media`.
    Media,
    /// `dgm`: a SmartArt graphic.
    SmartArt,
}

impl InsertOffer {
    /// What a placeholder of type `kind` offers (none: a content placeholder); `None` for a
    /// placeholder that takes text alone.
    fn of(kind: Option<&p::PlaceholderType>) -> Option<Self> {
        use p::PlaceholderType as T;
        match kind {
            None | Some(T::Obj) => Some(InsertOffer::Content),
            Some(T::Pic) => Some(InsertOffer::Picture),
            Some(T::ClipArt) => Some(InsertOffer::ClipArt),
            Some(T::Chart) => Some(InsertOffer::Chart),
            Some(T::Tbl) => Some(InsertOffer::Table),
            Some(T::Media) => Some(InsertOffer::Media),
            Some(T::Dgm) => Some(InsertOffer::SmartArt),
            Some(_) => None,
        }
    }
}

/// A placeholder of a page of the slide master view, with what the view marks on it.
#[derive(Clone, Debug, PartialEq)]
pub struct PagePlaceholder {
    /// The key its group is drawn under.
    pub key: String,
    /// Its box on the page, in the drawing's px, as stated before any rotation: its own
    /// position and size, else its layout's or its master's placeholder's. `None` when none
    /// of them states one.
    pub frame: Option<Rect>,
    /// How far it is turned about the middle of its box, clockwise, in degrees.
    pub rotation: f64,
    /// Whether the view outlines it: its geometry resolves, its own or the one its master's
    /// placeholder states. A placeholder with no geometry takes no outline (PowerPoint 16.114,
    /// measured).
    pub outlined: bool,
    /// What it offers to insert, whether or not it holds text.
    pub offer: Option<InsertOffer>,
}

/// The placeholders the page `page` of `deck` shows, in the order they are drawn. Nothing for a
/// page the deck does not hold.
#[must_use]
pub fn master_page_placeholders(deck: &Deck, page: MasterPage) -> Vec<PagePlaceholder> {
    let Ok(own) = Own::of(deck, page) else {
        return Vec::new();
    };
    let Some(tree) = own.tree() else {
        return Vec::new();
    };
    placeholders_of(&own.scope, own.key, tree)
        .into_iter()
        .map(|(_, placeholder)| placeholder)
        .collect()
}

/// The placeholders of `tree`, the shape tree of the part keyed `key`, in the order they are
/// drawn, each with its type.
pub(super) fn placeholders_of<'a>(
    scope: &Scope<'a>,
    key: &str,
    tree: &'a p::GroupShape,
) -> Vec<(Option<p::PlaceholderType>, PagePlaceholder)> {
    tree.choice
        .iter()
        .enumerate()
        .filter(|(_, child)| !tree::is_hidden(child))
        .filter_map(|(at, child)| {
            let (node, outlined, shape) = match child {
                p::GroupShapeChoiceChoice::Sp(shape) => (
                    Placed::Shape(shape),
                    scope.shape_properties(shape).geometry.is_some(),
                    true,
                ),
                p::GroupShapeChoiceChoice::Pic(picture) => (
                    Placed::Picture(picture),
                    scope.picture_properties(picture).geometry.is_some(),
                    false,
                ),
                _ => return None,
            };
            let kind = node.placeholder()?.type_.clone();
            let frame = frame(scope, node);
            let placeholder = PagePlaceholder {
                key: format!("{key}/{at}"),
                frame: frame.map(|f| Rect::new(f.x, f.y, f.w, f.h)),
                rotation: frame.map_or(0.0, |f| f.rotation),
                outlined,
                // A picture standing in a placeholder has taken what it offered.
                offer: shape.then(|| InsertOffer::of(kind.as_ref())).flatten(),
            };
            Some((kind, placeholder))
        })
        .collect()
}

/// The frame the placeholder `node` takes in `scope`; none where the frame states no position
/// or no size.
fn frame<'a>(scope: &Scope<'a>, node: Placed<'a>) -> Option<Frame> {
    let xfrm = scope.transform(node)?.value;
    (xfrm.off.is_some() && xfrm.ext.is_some()).then(|| Frame::of(xfrm))
}

/// The pages of the slide master view of `deck`, in the order its list shows them: each
/// master, then that master's layouts.
#[must_use]
pub fn master_pages(deck: &Deck) -> Vec<MasterPage> {
    (0..master_page_count(deck))
        .filter_map(|row| MasterPage::at(deck, row))
        .collect()
}

/// The page of the layout the slide at `slide` of `deck` is on, which the slide master view
/// opens on; `None` for a slide the deck does not hold or one naming no layout of the deck.
#[must_use]
pub fn master_page_of_slide(deck: &Deck, slide: usize) -> Option<MasterPage> {
    let key = &deck.slides.get(slide)?.layout;
    deck.masters.iter().enumerate().find_map(|(master, m)| {
        m.layouts
            .iter()
            .position(|l| l.key == *key)
            .map(|layout| MasterPage::Layout(master, layout))
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use typecore_draw::Item;
    use typecore_font::env::FONTS;
    use typecore_font::{BufferFontResolver, CjkPlatform, FontFace, FontMapping};
    use typecore_render::text::Composed;
    use typecore_text::editing::{TextPos, TextSpan};

    use typeslides_model::deck::Slide;

    use super::*;
    use crate::test_support::{Fixture, rect_shape};
    use crate::{TextFonts, render_layout};

    const TITLE: &str = r#"<p:ph type="title"/>"#;

    /// A placeholder with no geometry of its own, at `x`, `y` of `w` by `h` px.
    fn bare(id: u32, (x, y, w, h): (i64, i64, i64, i64), nv: &str) -> String {
        let e = 9525;
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="s{id}"/><p:cNvSpPr/><p:nvPr>{nv}</p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm></p:spPr></p:sp>"#,
            x * e,
            y * e,
            w * e,
            h * e
        )
    }

    fn keys(drawn: &Rendered) -> Vec<String> {
        drawn
            .list
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Group(g) => g.key.as_ref().map(|k| k.as_str().to_owned()),
                _ => None,
            })
            .collect()
    }

    fn page(f: &Fixture, page: MasterPage) -> Rendered {
        render_master_page(&f.deck(), page, &RenderOptions::default()).expect("a page")
    }

    fn two_parts() -> Fixture {
        Fixture {
            master: rect_shape(2, (0, 0, 100, 40), TITLE, "")
                + &rect_shape(3, (0, 500, 960, 40), "", ""),
            layout: rect_shape(2, (0, 0, 100, 40), TITLE, "")
                + &rect_shape(3, (0, 100, 50, 50), "", ""),
            slide: rect_shape(2, (0, 0, 10, 10), "", ""),
            ..Fixture::default()
        }
    }

    #[test]
    fn a_masters_page_draws_its_placeholders_with_its_shapes() {
        let drawn = page(&two_parts(), MasterPage::Master(0));
        assert_eq!(keys(&drawn), ["master/0", "master/1"]);
    }

    #[test]
    fn a_layouts_page_draws_its_placeholders_over_its_masters_other_shapes() {
        let drawn = page(&two_parts(), MasterPage::Layout(0, 0));
        assert_eq!(keys(&drawn), ["master/1", "layout/0", "layout/1"]);
    }

    #[test]
    fn a_layout_hiding_its_masters_shapes_draws_its_own_alone() {
        let drawn = page(
            &Fixture {
                layout_attrs: r#"showMasterSp="0""#.into(),
                ..two_parts()
            },
            MasterPage::Layout(0, 0),
        );
        assert_eq!(keys(&drawn), ["layout/0", "layout/1"]);
    }

    #[test]
    fn the_gallery_picture_of_the_same_layout_still_draws_no_placeholder() {
        let drawn =
            render_layout(&two_parts().deck(), 0, 0, &RenderOptions::default()).expect("a layout");
        assert_eq!(keys(&drawn), ["master/1", "layout/1"]);
    }

    #[test]
    fn a_page_is_the_slides_size_and_takes_its_own_parts_key() {
        let deck = two_parts().deck();
        let drawn = page(&two_parts(), MasterPage::Master(0));
        assert_eq!(drawn.list.bounds().width, 960.0);
        assert_eq!(drawn.list.bounds().height, 540.0);
        assert_eq!(
            master_page_key(&deck, MasterPage::Master(0)),
            Some("master")
        );
        assert_eq!(
            master_page_key(&deck, MasterPage::Layout(0, 0)),
            Some("layout")
        );
        assert_eq!(master_page_key(&deck, MasterPage::Layout(0, 4)), None);
        assert_eq!(master_page_key(&deck, MasterPage::Master(2)), None);
    }

    #[test]
    fn a_page_not_in_the_deck_is_refused() {
        let deck = two_parts().deck();
        let options = RenderOptions::default();
        assert!(render_master_page(&deck, MasterPage::Master(3), &options).is_err());
        assert!(render_master_page(&deck, MasterPage::Layout(0, 5), &options).is_err());
        assert!(master_page_placeholders(&deck, MasterPage::Layout(0, 5)).is_empty());
    }

    fn outlined(deck: &Deck, page: MasterPage) -> Vec<(String, bool)> {
        master_page_placeholders(deck, page)
            .into_iter()
            .map(|p| (p.key, p.outlined))
            .collect()
    }

    #[test]
    fn a_placeholder_is_outlined_where_a_geometry_resolves_for_it() {
        // The master's title states a rectangle and its body none; the layout's title states
        // none and takes the master's, its body pairs with the master's and has none either.
        let deck = Fixture {
            master: rect_shape(2, (0, 0, 100, 40), TITLE, "")
                + &bare(3, (0, 60, 100, 40), r#"<p:ph type="body" idx="1"/>"#)
                + &rect_shape(4, (0, 500, 960, 40), "", ""),
            layout: bare(2, (0, 0, 200, 40), TITLE)
                + &bare(3, (0, 60, 200, 40), r#"<p:ph type="body" idx="1"/>"#),
            ..Fixture::default()
        }
        .deck();
        assert_eq!(
            outlined(&deck, MasterPage::Master(0)),
            [
                ("master/0".to_owned(), true),
                ("master/1".to_owned(), false)
            ]
        );
        assert_eq!(
            outlined(&deck, MasterPage::Layout(0, 0)),
            [
                ("layout/0".to_owned(), true),
                ("layout/1".to_owned(), false)
            ]
        );
    }

    #[test]
    fn a_placeholder_has_the_box_it_states_or_takes_from_its_master() {
        // The layout's title states its own box; its body states none and takes the master's.
        let deck = Fixture {
            master: rect_shape(2, (0, 0, 100, 40), TITLE, "")
                + &rect_shape(3, (10, 60, 300, 200), r#"<p:ph type="body" idx="1"/>"#, ""),
            layout: rect_shape(2, (20, 30, 200, 40), TITLE, "")
                + "<p:sp><p:nvSpPr><p:cNvPr id=\"3\" name=\"s3\"/><p:cNvSpPr/><p:nvPr>\
                   <p:ph type=\"body\" idx=\"1\"/></p:nvPr></p:nvSpPr><p:spPr/></p:sp>",
            ..Fixture::default()
        }
        .deck();
        let frames: Vec<Option<Rect>> = master_page_placeholders(&deck, MasterPage::Layout(0, 0))
            .into_iter()
            .map(|p| p.frame)
            .collect();
        assert_eq!(
            frames,
            [
                Some(Rect::new(20.0, 30.0, 200.0, 40.0)),
                Some(Rect::new(10.0, 60.0, 300.0, 200.0)),
            ]
        );
    }

    #[test]
    fn a_turned_placeholder_has_its_box_before_the_turn_and_how_far_it_is_turned() {
        let turned = "<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"s2\"/><p:cNvSpPr/><p:nvPr>\
                      <p:ph type=\"title\"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm rot=\"5400000\">\
                      <a:off x=\"95250\" y=\"190500\"/><a:ext cx=\"952500\" cy=\"381000\"/>\
                      </a:xfrm></p:spPr></p:sp>";
        let deck = Fixture {
            layout: turned.to_owned() + &rect_shape(3, (0, 60, 200, 40), TITLE, ""),
            ..Fixture::default()
        }
        .deck();
        let placed: Vec<(Option<Rect>, f64)> =
            master_page_placeholders(&deck, MasterPage::Layout(0, 0))
                .into_iter()
                .map(|p| (p.frame, p.rotation))
                .collect();
        assert_eq!(
            placed,
            [
                (Some(Rect::new(10.0, 20.0, 100.0, 40.0)), 90.0),
                (Some(Rect::new(0.0, 60.0, 200.0, 40.0)), 0.0),
            ]
        );
    }

    #[test]
    fn a_placeholder_offers_what_its_type_takes() {
        let ph = |id: u32, nv: &str| rect_shape(id, (0, 0, 100, 40), nv, "");
        let deck = Fixture {
            layout: [
                ph(2, TITLE),
                ph(3, r#"<p:ph idx="1"/>"#),
                ph(4, r#"<p:ph type="obj" idx="2"/>"#),
                ph(5, r#"<p:ph type="pic" idx="3"/>"#),
                ph(6, r#"<p:ph type="clipArt" idx="4"/>"#),
                ph(7, r#"<p:ph type="chart" idx="5"/>"#),
                ph(8, r#"<p:ph type="tbl" idx="6"/>"#),
                ph(9, r#"<p:ph type="media" idx="7"/>"#),
                ph(10, r#"<p:ph type="dgm" idx="8"/>"#),
                ph(11, r#"<p:ph type="body" idx="9"/>"#),
                ph(12, ""),
            ]
            .concat(),
            ..Fixture::default()
        }
        .deck();
        let offers: Vec<Option<InsertOffer>> =
            master_page_placeholders(&deck, MasterPage::Layout(0, 0))
                .into_iter()
                .map(|p| p.offer)
                .collect();
        use InsertOffer as O;
        assert_eq!(
            offers,
            [
                None,
                Some(O::Content),
                Some(O::Content),
                Some(O::Picture),
                Some(O::ClipArt),
                Some(O::Chart),
                Some(O::Table),
                Some(O::Media),
                Some(O::SmartArt),
                None,
            ]
        );
    }

    #[test]
    fn the_pages_run_master_by_master_each_before_its_layouts() {
        let mut deck = two_parts().deck();
        let mut second = deck.masters[0].clone();
        second.key = "master2".into();
        second.layouts[0].key = "layout2".into();
        let mut third = second.layouts[0].clone();
        third.key = "layout3".into();
        second.layouts.push(third);
        deck.masters.push(second);
        assert_eq!(
            master_pages(&deck),
            [
                MasterPage::Master(0),
                MasterPage::Layout(0, 0),
                MasterPage::Master(1),
                MasterPage::Layout(1, 0),
                MasterPage::Layout(1, 1),
            ]
        );
        assert_eq!(master_page_count(&deck), 5);
        for (row, page) in master_pages(&deck).into_iter().enumerate() {
            assert_eq!(MasterPage::at(&deck, row), Some(page));
            assert_eq!(page.row(&deck), Some(row));
        }
        assert_eq!(MasterPage::at(&deck, 5), None);
        assert_eq!(MasterPage::Layout(1, 2).row(&deck), None);
        assert_eq!(MasterPage::Master(2).row(&deck), None);
        assert_eq!(
            master_page_of_slide(&deck, 0),
            Some(MasterPage::Layout(0, 0))
        );
        let mut moved = (*deck.slides[0]).clone();
        moved.layout = "layout3".into();
        deck.slides[0] = Slide::shared(moved);
        assert_eq!(
            master_page_of_slide(&deck, 0),
            Some(MasterPage::Layout(1, 1))
        );
        assert_eq!(master_page_of_slide(&deck, 4), None);
    }

    #[test]
    fn the_pages_own_elements_are_recorded_as_its_own_parts() {
        let deck = two_parts().deck();
        let options = RenderOptions {
            edit_geometry: true,
            ..RenderOptions::default()
        };
        let drawn = render_master_page(&deck, MasterPage::Layout(0, 0), &options).expect("a page");
        let own: Vec<(&str, bool)> = drawn
            .elements
            .iter()
            .map(|e| (e.key.as_str(), e.own_part))
            .collect();
        assert_eq!(
            own,
            [("master/1", false), ("layout/0", true), ("layout/1", true)]
        );
    }

    fn face(name: &str) -> FontFace {
        let dir = FONTS.get().map_or_else(
            || PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/fonts")),
            PathBuf::from,
        );
        let bytes = fs::read(dir.join(name))
            .unwrap_or_else(|e| panic!("{name}: {e}; run TypeCORE's scripts/fetch-fonts.py"));
        FontFace::from_bytes(bytes, 0).expect("the face parses")
    }

    /// The glyph runs drawn under the top-level group keyed `key`.
    fn glyph_runs(drawn: &Rendered, key: &str) -> usize {
        fn count(items: &[Item]) -> usize {
            items
                .iter()
                .map(|i| match i {
                    Item::Glyphs(_) => 1,
                    Item::Group(g) => count(&g.items),
                    Item::Path(_) | Item::Picture(_) | Item::Warp(_) => 0,
                })
                .sum()
        }
        drawn
            .list
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Group(g) if g.key.as_ref().is_some_and(|k| k.as_str() == key) => {
                    Some(count(&g.items))
                }
                _ => None,
            })
            .sum()
    }

    /// The words recorded for the element keyed `key`, as its body states them.
    fn recorded(drawn: &Rendered, key: &str) -> Option<String> {
        drawn
            .text
            .iter()
            .find(|t| t.key == key)
            .map(|t| t.boxes.iter().map(|b| b.text).collect())
    }

    #[test]
    fn an_empty_title_shows_its_prompt_and_a_number_field_the_number_mark() {
        const RUN: &str = r#"<a:rPr lang="en-US" sz="1800"><a:latin typeface="Calibri"/></a:rPr>"#;
        let title = rect_shape(2, (40, 20, 880, 120), TITLE, "").replace(
            "</p:sp>",
            r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="en-US" sz="1800"><a:latin typeface="Calibri"/></a:endParaRPr></a:p></p:txBody></p:sp>"#,
        );
        let number = rect_shape(
            3,
            (700, 480, 220, 40),
            r#"<p:ph type="sldNum" idx="12"/>"#,
            "",
        )
        .replace(
            "</p:sp>",
            &format!(
                r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:fld id="{{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}}" type="slidenum">{RUN}<a:t>7</a:t></a:fld></a:p></p:txBody></p:sp>"#
            ),
        );
        let deck = Fixture {
            master: title + &number,
            ..Fixture::default()
        }
        .deck();
        let mut resolver = BufferFontResolver::new();
        resolver.insert("Calibri", face("Carlito-Regular.ttf"));
        let mapping = FontMapping::new();
        let options = RenderOptions {
            text: Some(TextFonts {
                resolver: &resolver,
                mapping: &mapping,
                platform: CjkPlatform::Other,
            }),
            text_geometry: true,
            ..RenderOptions::default()
        };
        let drawn = render_master_page(&deck, MasterPage::Master(0), &options).expect("a page");
        assert!(drawn.not_drawn.is_empty(), "{:?}", drawn.not_drawn);
        // The prompt is drawn in the title's group, and none of its letters is the title's: the
        // title's own empty body is recorded, where the caret stands.
        assert!(glyph_runs(&drawn, "master/0") > 0);
        assert_eq!(recorded(&drawn, "master/0").as_deref(), Some(""));
        // The field prints the mark, whatever number the file kept.
        assert_eq!(
            recorded(&drawn, "master/1").as_deref(),
            Some("\u{2039}#\u{203a}")
        );
        // A slide of the same deck draws no prompt for a title it leaves empty.
        let slide = crate::render_slide(
            &Fixture {
                slide: rect_shape(2, (40, 20, 880, 120), TITLE, ""),
                ..Fixture::default()
            }
            .deck(),
            0,
            &options,
        )
        .expect("a slide");
        assert_eq!(glyph_runs(&slide, "slide/0"), 0);
    }

    #[test]
    fn the_words_being_typed_in_an_empty_title_are_drawn_alone_in_place_of_its_prompt() {
        let title = rect_shape(2, (40, 20, 880, 120), TITLE, "").replace(
            "</p:sp>",
            r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="en-US" sz="1800"><a:latin typeface="Calibri"/></a:endParaRPr></a:p></p:txBody></p:sp>"#,
        );
        let deck = Fixture {
            master: title + &rect_shape(3, (0, 500, 960, 40), "", ""),
            ..Fixture::default()
        }
        .deck();
        let mut resolver = BufferFontResolver::new();
        resolver.insert("Calibri", face("Carlito-Regular.ttf"));
        let mapping = FontMapping::new();
        let options = RenderOptions {
            text: Some(TextFonts {
                resolver: &resolver,
                mapping: &mapping,
                platform: CjkPlatform::Other,
            }),
            text_geometry: true,
            ..RenderOptions::default()
        };
        let edits = [Composed {
            range: TextSpan {
                start: TextPos::new(0, 0),
                end: TextPos::new(0, 0),
            },
            text: "AB",
        }];
        let composing = Composing {
            key: "master/0",
            cell: None,
            edits: &edits,
            refit: false,
            crop: None,
        };
        let drawn = render_master_composing(&deck, MasterPage::Master(0), &composing, &options)
            .expect("a drawing")
            .expect("the title");
        // The title's group alone, holding the words typed and not the prompt.
        assert_eq!(keys(&drawn), ["master/0"]);
        assert_eq!(recorded(&drawn, "master/0").as_deref(), Some("AB"));
        // An element of another page names nothing on this one.
        let elsewhere = Composing {
            key: "layout/0",
            ..composing
        };
        assert!(
            render_master_composing(&deck, MasterPage::Master(0), &elsewhere, &options)
                .expect("a drawing")
                .is_none()
        );
    }

    #[test]
    fn the_words_being_typed_in_a_layouts_title_are_drawn_alone_on_its_page() {
        let body = r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="en-US" sz="1800"><a:latin typeface="Calibri"/></a:endParaRPr></a:p></p:txBody></p:sp>"#;
        let deck = Fixture {
            master: rect_shape(2, (40, 20, 880, 120), TITLE, "").replace("</p:sp>", body)
                + &rect_shape(3, (0, 500, 960, 40), "", ""),
            layout: rect_shape(2, (40, 40, 880, 100), TITLE, "").replace("</p:sp>", body),
            ..Fixture::default()
        }
        .deck();
        let mut resolver = BufferFontResolver::new();
        resolver.insert("Calibri", face("Carlito-Regular.ttf"));
        let mapping = FontMapping::new();
        let options = RenderOptions {
            text: Some(TextFonts {
                resolver: &resolver,
                mapping: &mapping,
                platform: CjkPlatform::Other,
            }),
            text_geometry: true,
            ..RenderOptions::default()
        };
        let edits = [Composed {
            range: TextSpan {
                start: TextPos::new(0, 0),
                end: TextPos::new(0, 0),
            },
            text: "CD",
        }];
        let composing = Composing {
            key: "layout/0",
            cell: None,
            edits: &edits,
            refit: false,
            crop: None,
        };
        let drawn = render_master_composing(&deck, MasterPage::Layout(0, 0), &composing, &options)
            .expect("a drawing")
            .expect("the layout's title");
        // The layout's own title alone: not the master's band drawn under it on the page.
        assert_eq!(keys(&drawn), ["layout/0"]);
        assert_eq!(recorded(&drawn, "layout/0").as_deref(), Some("CD"));
    }
}
