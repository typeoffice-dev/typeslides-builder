//! Effective values: what a node's inheritable properties come to once the layout, the
//! master, the master's text styles, the presentation's default text style and the theme
//! have been consulted.
//!
//! The model stores authored values only, so a slide still inherits from its layout and
//! master in the PPTX it writes. This module computes the effective value beside it and
//! never writes into the deck: every answer borrows from the deck and comes with the node
//! and stage that set it ([`Applied`]), which is what an editor shows as "inherited from
//! layout `Title and Content`". `docs/design/model.md` (inheritance) holds the lookup order
//! this module implements.

mod apart;
mod body;
mod builtin;
mod parts;
mod scope_theme;
mod shape;
mod table;
mod text_chain;

use std::fmt;

use typecore_model::resolve::{
    Applied, AppliedLine, AppliedShape, ColorError, DefaultRule, DrawingDefaults, Effects, Fill,
    LineJoin, Palette, Source, Theme, Themed, Typeface, fonts,
};

use crate::deck::{Deck, Layout};
use crate::schema::p;
use typecore_model::relationship::Relationship;
use typecore_model::schema::a;

pub use apart::Taken;
pub use builtin::{body_style_level, body_style_levels, other_margin, title_style_levels};
pub use parts::NOTES_MASTER_KEY;
use parts::{MasterPart, OwnPart};
pub use shape::{Background, PRESENTATION_DRAWING_DEFAULTS};
pub use table::{
    AppliedCell, CellFill, CellPosition, Edge, Region, regions, table_style, table_style_of,
};

/// The stages of a presentation's inheritance, as `Origin::stage` names them.
pub mod stage {
    use typecore_model::resolve::{Origin, Source};

    use super::MasterTextStyle;

    /// The paired placeholder of a layout.
    pub const LAYOUT: &str = "layout";
    /// The paired placeholder of a master.
    pub const MASTER: &str = "master";
    /// A master's title text style (`p:titleStyle`).
    pub const MASTER_TITLE_STYLE: &str = "master-title-style";
    /// A master's body text style (`p:bodyStyle`).
    pub const MASTER_BODY_STYLE: &str = "master-body-style";
    /// A master's other text style (`p:otherStyle`).
    pub const MASTER_OTHER_STYLE: &str = "master-other-style";
    /// The presentation's `p:defaultTextStyle`.
    pub const PRESENTATION_DEFAULT: &str = "presentation-default";

    /// The paired placeholder of the layout with this key.
    pub fn layout(key: &str) -> Source<'_> {
        Source::Inherited(Origin {
            stage: LAYOUT,
            key: Some(key),
        })
    }

    /// The paired placeholder of the master with this key.
    pub fn master(key: &str) -> Source<'_> {
        Source::Inherited(Origin {
            stage: MASTER,
            key: Some(key),
        })
    }

    /// The text style `style` of the master with this key.
    pub fn master_text_style(master: &str, style: MasterTextStyle) -> Source<'_> {
        Source::Inherited(Origin {
            stage: style.stage(),
            key: Some(master),
        })
    }

    /// The presentation's `p:defaultTextStyle`.
    pub fn presentation_default() -> Source<'static> {
        Source::Inherited(Origin {
            stage: PRESENTATION_DEFAULT,
            key: None,
        })
    }
}

/// Which of a master's `p:txStyles` a text body takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MasterTextStyle {
    Title,
    Body,
    Other,
}

impl MasterTextStyle {
    /// The stage a value stated in this style comes from.
    pub fn stage(self) -> &'static str {
        match self {
            MasterTextStyle::Title => stage::MASTER_TITLE_STYLE,
            MasterTextStyle::Body => stage::MASTER_BODY_STYLE,
            MasterTextStyle::Other => stage::MASTER_OTHER_STYLE,
        }
    }

    /// The style a master text style stage names; `None` for any other stage.
    pub fn of_stage(stage: &str) -> Option<Self> {
        [
            MasterTextStyle::Title,
            MasterTextStyle::Body,
            MasterTextStyle::Other,
        ]
        .into_iter()
        .find(|style| style.stage() == stage)
    }
}

/// A node the resolver was asked about is not in the deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolveError {
    NoSlide(usize),
    NoMaster(usize),
    NoLayout {
        master: usize,
        layout: usize,
    },
    /// A slide names a layout key no master holds.
    UnknownLayout {
        slide: String,
        layout: String,
    },
    /// The slide at this index has no notes page.
    NoNotes(usize),
    /// The deck has no notes master.
    NoNotesMaster,
    /// The deck has no handout master.
    NoHandoutMaster,
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResolveError::NoSlide(i) => write!(f, "the deck has no slide {i}"),
            ResolveError::NoMaster(i) => write!(f, "the deck has no master {i}"),
            ResolveError::NoLayout { master, layout } => {
                write!(f, "master {master} has no layout {layout}")
            }
            ResolveError::UnknownLayout { slide, layout } => {
                write!(
                    f,
                    "slide {slide} follows layout {layout}, which no master holds"
                )
            }
            ResolveError::NoNotes(i) => write!(f, "slide {i} has no notes page"),
            ResolveError::NoNotesMaster => f.write_str("the deck has no notes master"),
            ResolveError::NoHandoutMaster => f.write_str("the deck has no handout master"),
        }
    }
}

impl std::error::Error for ResolveError {}

/// The part a node is drawn on, with the parts it inherits from.
#[derive(Debug, Clone, Copy)]
pub struct Scope<'a> {
    deck: &'a Deck,
    master: MasterPart<'a>,
    layout: Option<&'a Layout>,
    slide: Option<OwnPart<'a>>,
}

impl<'a> Scope<'a> {
    /// A slide, inheriting from its layout and that layout's master.
    pub fn slide(deck: &'a Deck, index: usize) -> Result<Self, ResolveError> {
        let slide = deck.slides.get(index).ok_or(ResolveError::NoSlide(index))?;
        let (master, layout) = deck
            .masters
            .iter()
            .find_map(|m| {
                m.layouts
                    .iter()
                    .find(|l| l.key == slide.layout)
                    .map(|l| (m, l))
            })
            .ok_or_else(|| ResolveError::UnknownLayout {
                slide: slide.key.clone(),
                layout: slide.layout.clone(),
            })?;
        Ok(Scope {
            deck,
            master: MasterPart::Slide(master),
            layout: Some(layout),
            slide: Some(OwnPart::Slide(slide)),
        })
    }

    /// A layout, inheriting from its master.
    pub fn layout(deck: &'a Deck, master: usize, layout: usize) -> Result<Self, ResolveError> {
        let m = deck
            .masters
            .get(master)
            .ok_or(ResolveError::NoMaster(master))?;
        let l = m
            .layouts
            .get(layout)
            .ok_or(ResolveError::NoLayout { master, layout })?;
        Ok(Scope {
            deck,
            master: MasterPart::Slide(m),
            layout: Some(l),
            slide: None,
        })
    }

    /// A master, which inherits only its own text styles and the presentation's.
    pub fn master(deck: &'a Deck, master: usize) -> Result<Self, ResolveError> {
        let m = deck
            .masters
            .get(master)
            .ok_or(ResolveError::NoMaster(master))?;
        Ok(Scope {
            deck,
            master: MasterPart::Slide(m),
            layout: None,
            slide: None,
        })
    }

    pub fn deck(&self) -> &'a Deck {
        self.deck
    }

    /// The key of the master this scope inherits from.
    fn master_key(&self) -> &'a str {
        self.master.key()
    }

    /// The overrides of this scope's theme, nearest first: the slide's, then its
    /// layout's.
    fn theme_overrides(&self) -> impl Iterator<Item = &'a a::BaseStylesOverride> {
        let slide = self.slide.and_then(OwnPart::theme_override);
        let layout = self.layout.and_then(|l| l.theme_override.as_ref());
        slide.into_iter().chain(layout)
    }

    /// The nearest theme override stating a scheme, else the master's theme's.
    fn theme_scheme<T>(
        &self,
        of_override: impl Fn(&'a a::BaseStylesOverride) -> Option<&'a T>,
        of_theme: impl Fn(&'a a::BaseStyles) -> Option<&'a T>,
    ) -> Option<&'a T> {
        self.theme_overrides().find_map(of_override).or_else(|| {
            self.master
                .theme()
                .theme_elements
                .as_deref()
                .and_then(of_theme)
        })
    }

    /// The theme's font scheme: the slide's override, the layout's, then the master's
    /// theme.
    pub fn font_scheme(&self) -> Option<&'a a::FontScheme> {
        self.theme_scheme(|o| o.font_scheme.as_deref(), |t| t.font_scheme.as_deref())
    }

    /// The theme's colour scheme, by the same order as [`Scope::font_scheme`].
    pub fn color_scheme(&self) -> Option<&'a a::ColorScheme> {
        self.theme_scheme(|o| o.clr_scheme.as_deref(), |t| t.clr_scheme.as_deref())
    }

    /// The theme's format scheme, by the same order as [`Scope::font_scheme`].
    pub fn format_scheme(&self) -> Option<&'a a::StyleMatrix> {
        self.theme_scheme(|o| o.fmt_scheme.as_deref(), |t| t.fmt_scheme.as_deref())
    }

    /// A stated face, a theme token resolved against this scope's theme for a run in
    /// `lang`.
    pub fn typeface(&self, font: &'a a::TextFont, lang: Option<&str>) -> Option<Typeface<'a>> {
        fonts::stated(font, self.font_scheme(), lang)
    }

    /// The relationships of the part a value from `source` was stated in, which is where
    /// a relationship ID in that value (a picture bullet's `r:embed`, a link's `r:id`)
    /// is looked up. A stage stating no part's XML has none.
    pub fn rels(&self, source: Source<'a>) -> &'a [Relationship] {
        match source {
            Source::Own | Source::ListStyle | Source::FontRef | Source::Group => {
                match (self.slide, self.layout) {
                    (Some(slide), _) => slide.rels(),
                    (None, Some(layout)) => &layout.rels,
                    (None, None) => self.master.rels(),
                }
            }
            Source::Inherited(origin) => match origin.stage {
                stage::LAYOUT => self.layout.map_or(&[], |l| &l.rels),
                stage::MASTER => self.master.rels(),
                stage::PRESENTATION_DEFAULT => &self.deck.presentation_rels,
                other if MasterTextStyle::of_stage(other).is_some() => self.master.rels(),
                // A stage no presentation states has no part's XML here.
                _ => &[],
            },
            // The deck keeps no relationships of a theme part of its own.
            Source::TableStyle | Source::Theme(_) | Source::Default(_) => &[],
        }
    }

    /// The placeholders a placeholder on this scope's part inherits from, nearest first.
    ///
    /// A slide placeholder pairs with the layout placeholder of the same `idx`, or of the
    /// same type where no `idx` matches. A layout placeholder pairs with the master's by
    /// type alone, through [`master_type`]: a master numbers its `idx` its own way, so a
    /// slide body with `idx="2"` takes the master's body and not a master date numbered 2
    /// (SlideGlance 1 corpus `lecture-en` slide 7).
    fn pairs(&self, ph: &'a p::Placeholder) -> Pairs<'a> {
        self.pairs_of(placeholder_type(ph), ph.idx)
    }

    /// [`pairs`](Self::pairs) for a placeholder of type `own_type` and index `idx`.
    fn pairs_of(&self, own_type: p::PlaceholderType, idx: Option<i64>) -> Pairs<'a> {
        let (layout, master_query) = match (self.slide, self.layout) {
            (Some(_), Some(layout)) => {
                let found = layout_site(layout, own_type.clone(), idx);
                let query = found.map_or(own_type, |site| placeholder_type(site.ph));
                (found.map(|site| (layout.key.as_str(), site)), Some(query))
            }
            // A layout placeholder, and a notes page's, which has no layout, pair with
            // the master's by type alone: PowerPoint writes a notes page's body as
            // `idx="1"` and the master's as `idx="3"`, whose `idx="1"` is its date, and
            // prints the body in the master body's box (SlideGlance 1's probes/notes.pptx).
            (None, Some(_)) | (Some(_), None) => (None, Some(own_type)),
            (None, None) => (None, None),
        };
        let master = master_query.clone().and_then(|ty| {
            let wanted = master_type(ty);
            shapes_of(self.master.c_sld())
                .find_placeholder(|other| master_type(placeholder_type(other)) == wanted)
                .map(|site| (self.master.key(), site))
        });
        Pairs {
            layout,
            master,
            ty: master_query,
        }
    }

    /// The placeholders of this scope's slide that pair with no placeholder of its
    /// layout, in document order: they inherit nothing from the layout, and PowerPoint
    /// draws them with what they state alone (`docs/design/agent-authoring.md`,
    /// `placeholder-unpaired`). A layout or master scope has none.
    pub fn unpaired_placeholders(&self) -> Vec<&'a p::Placeholder> {
        self.unpaired().map(|(_, ph)| ph).collect()
    }

    /// Where the placeholders of [`unpaired_placeholders`](Self::unpaired_placeholders) stand:
    /// each one's location in the slide's shape tree, the places of its children from the top.
    pub fn unpaired_locations(&self) -> Vec<Vec<usize>> {
        self.unpaired().map(|(location, _)| location).collect()
    }

    fn unpaired(&self) -> impl Iterator<Item = (Vec<usize>, &'a p::Placeholder)> {
        let slide = self.slide.filter(|_| self.layout.is_some());
        located_placeholders(slide.and_then(|slide| slide.c_sld()))
            .into_iter()
            .filter(|(_, ph)| self.pairs(ph).layout.is_none())
    }

    /// The placeholder `node` pairs with on the part right above its own, whose values it takes
    /// where it states none: the layout's for one on a slide, the slide master's for one on a
    /// layout, the notes master's for one on a notes page. None on a master, for a node that is
    /// not a placeholder, and for one that pairs with nothing there.
    pub fn pair(&self, node: Placed<'a>) -> Option<&'a p::Placeholder> {
        let pairs = self.pairs(node.placeholder()?);
        let above = match (self.slide, self.layout) {
            (Some(_), Some(_)) => pairs.layout,
            _ => pairs.master,
        };
        above.map(|(_, site)| site.ph)
    }

    /// The placeholders of this scope's layout, in document order.
    pub fn layout_placeholders(&self) -> Vec<&'a p::Placeholder> {
        self.layout
            .map(|l| placeholders_of(l.layout.c_sld.as_deref()))
            .unwrap_or_default()
    }

    /// A placeholder-bearing node's position and size: its own `a:xfrm`, else its paired
    /// layout placeholder's, else its paired master placeholder's. A node that is not a
    /// placeholder inherits none.
    pub fn transform(&self, node: Placed<'a>) -> Option<Applied<'a, &'a a::Transform2D>> {
        if let Some(own) = node.xfrm() {
            return Some(Applied::new(own, Source::Own));
        }
        self.inherited_transform(node)
    }

    /// The position and size a slide placeholder of type `ty` and index `idx` takes from
    /// this scope's layout and master: its paired layout placeholder's, else its paired master
    /// placeholder's. A `Box`'s `area` lays its content out in this frame
    /// (`docs/design/component-model.md`, 「슬라이드 레이아웃」).
    pub fn placeholder_transform(
        &self,
        ty: p::PlaceholderType,
        idx: Option<i64>,
    ) -> Option<Applied<'a, &'a a::Transform2D>> {
        self.applied_transform(self.pairs_of(ty, idx))
    }

    /// The position and size a placeholder takes when it states none of its own: its paired
    /// layout placeholder's, else its paired master placeholder's. `None` for a node that is
    /// not a placeholder or whose pairs state none.
    pub fn inherited_transform(&self, node: Placed<'a>) -> Option<Applied<'a, &'a a::Transform2D>> {
        self.applied_transform(self.pairs(node.placeholder()?))
    }

    /// The paired layout placeholder's position and size, else the paired master's.
    fn applied_transform(&self, pairs: Pairs<'a>) -> Option<Applied<'a, &'a a::Transform2D>> {
        pairs
            .layout
            .and_then(|(key, site)| {
                site.node
                    .xfrm()
                    .map(|x| Applied::new(x, stage::layout(key)))
            })
            .or_else(|| {
                pairs.master.and_then(|(key, site)| {
                    site.node
                        .xfrm()
                        .map(|x| Applied::new(x, stage::master(key)))
                })
            })
    }
}

/// A shape-tree node that can be a placeholder.
#[derive(Debug, Clone, Copy)]
pub enum Placed<'a> {
    Shape(&'a p::Shape),
    Picture(&'a p::Picture),
    Frame(&'a p::GraphicalObjectFrame),
    Connector(&'a p::Connector),
}

impl<'a> Placed<'a> {
    /// `child` as an element that can be a placeholder; none for a group and for ink.
    pub fn of(child: &'a p::GroupShapeChoiceChoice) -> Option<Self> {
        match child {
            p::GroupShapeChoiceChoice::Sp(s) => Some(Placed::Shape(s)),
            p::GroupShapeChoiceChoice::Pic(s) => Some(Placed::Picture(s)),
            p::GroupShapeChoiceChoice::GraphicFrame(s) => Some(Placed::Frame(s)),
            p::GroupShapeChoiceChoice::CxnSp(s) => Some(Placed::Connector(s)),
            p::GroupShapeChoiceChoice::GrpSp(_)
            | p::GroupShapeChoiceChoice::ContentPart(_)
            | p::GroupShapeChoiceChoice::ContentPart14(_) => None,
        }
    }

    fn nv_pr(self) -> Option<&'a p::ApplicationNonVisualDrawingProps> {
        match self {
            Placed::Shape(s) => s.nv_sp_pr.as_deref()?.nv_pr.as_deref(),
            Placed::Picture(s) => s.nv_pic_pr.as_deref()?.nv_pr.as_deref(),
            Placed::Frame(s) => s.nv_graphic_frame_pr.as_deref()?.nv_pr.as_deref(),
            Placed::Connector(s) => s.nv_cxn_sp_pr.as_deref()?.nv_pr.as_deref(),
        }
    }

    /// The node's `p:ph`, when it is a placeholder.
    pub fn placeholder(self) -> Option<&'a p::Placeholder> {
        self.nv_pr()?.ph.as_deref()
    }

    fn xfrm(self) -> Option<&'a a::Transform2D> {
        match self {
            Placed::Shape(s) => s.sp_pr.as_deref()?.xfrm.as_deref(),
            Placed::Picture(s) => s.sp_pr.as_deref()?.xfrm.as_deref(),
            Placed::Frame(s) => s.xfrm.as_deref(),
            Placed::Connector(s) => s.sp_pr.as_deref()?.xfrm.as_deref(),
        }
    }

    /// The node's text body; only a shape has one.
    fn text_body(self) -> Option<&'a a::TextBody> {
        match self {
            Placed::Shape(s) => s.tx_body.as_deref(),
            Placed::Picture(_) | Placed::Frame(_) | Placed::Connector(_) => None,
        }
    }
}

/// The placeholder of `layout` a slide placeholder `ph` pairs with: the one of the same
/// `idx`, else the first of the same type (an absent `type` is `obj`). A slide that changes
/// its layout pairs its placeholders with the new layout's by this rule
/// (`docs/design/component-model.md`, 「슬라이드 레이아웃」).
pub fn layout_pair<'l>(layout: &'l Layout, ph: &p::Placeholder) -> Option<&'l p::Placeholder> {
    layout_site(layout, placeholder_type(ph), ph.idx).map(|site| site.ph)
}

/// [`layout_pair`] for a placeholder of type `own_type` and index `idx`, with the node that
/// holds the placeholder.
fn layout_site<'l>(
    layout: &'l Layout,
    own_type: p::PlaceholderType,
    idx: Option<i64>,
) -> Option<Site<'l>> {
    let shapes = shapes_of(layout.layout.c_sld.as_deref());
    shapes
        .find_placeholder(|other| idx.is_some() && other.idx == idx)
        .or_else(|| shapes.find_placeholder(|other| placeholder_type(other) == own_type))
}

/// A placeholder found on a layout or master.
#[derive(Debug, Clone, Copy)]
struct Site<'a> {
    ph: &'a p::Placeholder,
    node: Placed<'a>,
}

/// The paired placeholders, each with the key of the part it is on.
#[derive(Debug, Clone, Default)]
struct Pairs<'a> {
    layout: Option<(&'a str, Site<'a>)>,
    master: Option<(&'a str, Site<'a>)>,
    /// The type the master was looked up by: the paired layout placeholder's, else the
    /// placeholder's own.
    ty: Option<p::PlaceholderType>,
}

/// A part's shape tree, searched in document order with groups entered: a placeholder in
/// a group inherits as one at the top level does (`docs/design/model.md`, groups).
struct Shapes<'a>(Option<&'a p::GroupShape>);

fn shapes_of(c_sld: Option<&p::CommonSlideData>) -> Shapes<'_> {
    Shapes(c_sld.and_then(|c| c.sp_tree.as_deref()))
}

impl<'a> Shapes<'a> {
    fn find_placeholder(
        &self,
        wanted: impl Fn(&p::Placeholder) -> bool + Copy,
    ) -> Option<Site<'a>> {
        fn walk<'a>(
            group: &'a p::GroupShape,
            wanted: impl Fn(&p::Placeholder) -> bool + Copy,
        ) -> Option<Site<'a>> {
            group.choice.iter().find_map(|child| {
                if let p::GroupShapeChoiceChoice::GrpSp(g) = child {
                    return walk(g, wanted);
                }
                let node = Placed::of(child)?;
                let ph = node.placeholder()?;
                wanted(ph).then_some(Site { ph, node })
            })
        }
        walk(self.0?, wanted)
    }
}

/// Calls `each` with every element of `tree` that is a placeholder and its place there (the
/// indexes of the groups around it, then its own), in document order with groups entered.
pub fn each_placeholder<'a>(tree: &'a p::GroupShape, each: &mut dyn FnMut(&[usize], Placed<'a>)) {
    fn walk<'a>(
        group: &'a p::GroupShape,
        place: &mut Vec<usize>,
        each: &mut dyn FnMut(&[usize], Placed<'a>),
    ) {
        for (at, child) in group.choice.iter().enumerate() {
            place.push(at);
            match child {
                p::GroupShapeChoiceChoice::GrpSp(g) => walk(g, place, each),
                child => {
                    if let Some(node) = Placed::of(child)
                        && node.placeholder().is_some()
                    {
                        each(place, node);
                    }
                }
            }
            place.pop();
        }
    }
    walk(tree, &mut Vec::new(), each);
}

/// Every placeholder of a part's shape tree, in document order with groups entered.
fn placeholders_of(c_sld: Option<&p::CommonSlideData>) -> Vec<&p::Placeholder> {
    let located = located_placeholders(c_sld);
    located.into_iter().map(|(_, ph)| ph).collect()
}

/// [`placeholders_of`], each with its location in the shape tree.
fn located_placeholders(c_sld: Option<&p::CommonSlideData>) -> Vec<(Vec<usize>, &p::Placeholder)> {
    let mut out = Vec::new();
    if let Some(tree) = c_sld.and_then(|c| c.sp_tree.as_deref()) {
        each_placeholder(tree, &mut |at, node| {
            out.extend(node.placeholder().map(|ph| (at.to_vec(), ph)));
        });
    }
    out
}

/// A placeholder's type; an absent `type` is `obj`, the schema's default.
fn placeholder_type(ph: &p::Placeholder) -> p::PlaceholderType {
    ph.type_.clone().unwrap_or(p::PlaceholderType::Obj)
}

/// The master placeholder type a layout placeholder of this type pairs with. A master
/// holds the title, body, date, footer, slide number and header placeholders, so a
/// centred title takes the title and every type that holds content takes the body.
fn master_type(ty: p::PlaceholderType) -> p::PlaceholderType {
    use p::PlaceholderType as T;
    match ty {
        T::CtrTitle | T::Title => T::Title,
        T::SubTitle | T::Obj | T::Chart | T::Tbl | T::ClipArt | T::Dgm | T::Media | T::Pic => {
            T::Body
        }
        // A type the schema does not list pairs only with the same type.
        T::Body | T::Dt | T::SldNum | T::Ftr | T::Hdr | T::SldImg | T::Unknown(_) => ty,
    }
}

/// The master text style a placeholder of this type takes; a node that is not a
/// placeholder takes [`MasterTextStyle::Other`].
fn master_text_style(ty: Option<p::PlaceholderType>) -> MasterTextStyle {
    match ty.map(master_type) {
        Some(p::PlaceholderType::Title) => MasterTextStyle::Title,
        Some(p::PlaceholderType::Body) => MasterTextStyle::Body,
        _ => MasterTextStyle::Other,
    }
}
