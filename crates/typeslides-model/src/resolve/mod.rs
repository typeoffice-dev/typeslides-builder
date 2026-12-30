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

mod above;
mod apart;
mod body;
mod builtin;
mod pairs;
mod parts;
mod scope_theme;
mod shape;
mod table;
mod text_chain;

use std::fmt;
use std::sync::Arc;

use typecore_model::resolve::{
    Applied, AppliedLine, AppliedShape, ColorError, DefaultRule, DrawingDefaults, Effects, Fill,
    LineJoin, Palette, Source, Theme, Themed, Typeface,
};

use crate::deck::{Deck, Layout};
use crate::schema::p;
use typecore_model::relationship::Relationship;
use typecore_model::schema::a;

use above::Above;
pub use apart::Taken;
pub(crate) use builtin::default_text;
pub use builtin::{
    body_style_level, body_style_levels, default_text_levels, plain_levels, plain_margin,
    title_style_levels,
};
pub use pairs::{PlaceholdersAbove, each_placeholder, placeholder_type};
pub use parts::NOTES_MASTER_KEY;
use parts::{MasterPart, OwnPart};
pub use shape::{Background, PRESENTATION_DRAWING_DEFAULTS};
pub use table::{
    AppliedCell, CellFill, CellPosition, Edge, Region, StyleOfTable, regions, table_style,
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

/// A text style of a master (`p:txStyles`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MasterTextStyle {
    /// What its titles take.
    Title,
    /// What its bodies and every placeholder that holds content take.
    Body,
    /// What the cells of tables take.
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

/// The part a node is drawn on, with the parts it inherits from. A copy shares what was read of
/// the parts above.
#[derive(Debug, Clone)]
pub struct Scope<'a> {
    deck: &'a Deck,
    master: MasterPart<'a>,
    layout: Option<&'a Layout>,
    slide: Option<OwnPart<'a>>,
    above: Arc<Above<'a>>,
    /// The theme the part's elements are drawn in instead of its own ([`Scope::drawn_in`]).
    drawn_in: Option<Theme<'a>>,
    /// Which frame of the part shows the elements, for those that are not on the part itself.
    framed: Option<Framed>,
}

/// The frames whose shapes' words end in no text style of the deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Framed {
    /// A chart the shapes stand over ([`Scope::over_chart`]).
    Chart,
    /// A SmartArt or a locked canvas that holds them ([`Scope::in_frame`]).
    Drawing,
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
        let master = MasterPart::Slide(master);
        Ok(Scope {
            deck,
            master,
            layout: Some(layout),
            slide: Some(OwnPart::Slide(slide)),
            above: Arc::new(Above::of(Some(layout), master.c_sld())),
            drawn_in: None,
            framed: None,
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
        let master = MasterPart::Slide(m);
        Ok(Scope {
            deck,
            master,
            layout: Some(l),
            slide: None,
            above: Arc::new(Above::of(None, master.c_sld())),
            drawn_in: None,
            framed: None,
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
            above: Arc::default(),
            drawn_in: None,
            framed: None,
        })
    }

    pub fn deck(&self) -> &'a Deck {
        self.deck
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
            // A style of the deck's list; one a table holds itself is found where the table is
            // (`Scope::table_style_of`).
            Source::TableStyle => &self.deck.table_styles_rels,
            Source::Theme(_) => self.theme().format_rels,
            Source::Default(_) => &[],
        }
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

    /// The node's `p:cNvPr`: its id, its name and what it is described by.
    #[must_use]
    pub fn c_nv_pr(self) -> Option<&'a a::NonVisualDrawingProps> {
        match self {
            Placed::Shape(s) => s.nv_sp_pr.as_deref()?.c_nv_pr.as_deref(),
            Placed::Picture(s) => s.nv_pic_pr.as_deref()?.c_nv_pr.as_deref(),
            Placed::Frame(s) => s.nv_graphic_frame_pr.as_deref()?.c_nv_pr.as_deref(),
            Placed::Connector(s) => s.nv_cxn_sp_pr.as_deref()?.c_nv_pr.as_deref(),
        }
    }

    /// The node's `p:ph`, when it is a placeholder.
    pub fn placeholder(self) -> Option<&'a p::Placeholder> {
        self.nv_pr()?.ph.as_deref()
    }

    /// The node's `p:spPr`; a graphic frame has none.
    fn properties(self) -> Option<&'a a::ShapeProperties> {
        match self {
            Placed::Shape(s) => s.sp_pr.as_deref(),
            Placed::Picture(s) => s.sp_pr.as_deref(),
            Placed::Connector(s) => s.sp_pr.as_deref(),
            Placed::Frame(_) => None,
        }
    }

    /// The node's `p:style`; a graphic frame has none.
    fn style(self) -> Option<&'a a::ShapeStyle> {
        match self {
            Placed::Shape(s) => s.style.as_deref(),
            Placed::Picture(s) => s.style.as_deref(),
            Placed::Connector(s) => s.style.as_deref(),
            Placed::Frame(_) => None,
        }
    }

    /// The position and size the node states itself.
    #[must_use]
    pub fn xfrm(self) -> Option<&'a a::Transform2D> {
        match self {
            Placed::Frame(s) => s.xfrm.as_deref(),
            _ => self.properties()?.xfrm.as_deref(),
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
