//! The text inheritance chains of a presentation. A shape's chain is its own `a:lstStyle` and
//! its style's `a:fontRef`, the same two of the paired layout placeholder, then of the paired
//! master placeholder (PowerPoint 16.114, `testing/powerpoint-probes/theme-overrides`, `held`),
//! and one text style: the master's of its kind for a title or a body, the presentation's
//! `p:defaultTextStyle` for every other shape. A table cell's is its own list style, the table
//! style's cell text styles and the master's `p:otherStyle`. A shape's over a chart ends in the
//! built-in style of such words after its own two ([`Scope::over_chart`]), one of a SmartArt or a
//! locked canvas with its own two ([`Scope::in_frame`]).
//!
//! The style a chain ends in is the only one it takes: PowerPoint 16.114 gave a text box, a
//! grouped shape, a shape of a layout or a master and a date, footer or slide number nothing of
//! the master's other style, a cell nothing of the presentation's default text style, and a
//! title or a body whose style says little nothing of either. A style the deck leaves out is
//! PowerPoint's built-in one ([`builtin`]) (`testing/powerpoint-probes/text-styles`).

use super::{Framed, MasterTextStyle, Placed, Scope, Source, builtin, stage};
use crate::schema::p;
use typecore_model::resolve::{DefaultRule, Stage, TextChain};
use typecore_model::schema::a;

impl<'a> Scope<'a> {
    /// The chain of a shape's text body.
    ///
    /// A placeholder of the layout or the master without a text body counts as one with an
    /// empty body, which PowerPoint 16.114 saves it with: it states no list style, and the
    /// chain ends in the same text style (`testing/powerpoint-probes/placeholder-pairs`,
    /// `bodiless`).
    pub fn shape_text(&self, shape: &'a p::Shape) -> TextChain<'a> {
        self.chain(self.shape_text_stages(shape))
    }

    /// The stages of [`Self::shape_text`], nearest first.
    pub(super) fn shape_text_stages(&self, shape: &'a p::Shape) -> Vec<Stage<'a>> {
        let node = Placed::Shape(shape);
        let ph = node.placeholder();
        let pairs = ph.map(|ph| self.pairs(ph)).unwrap_or_default();
        let ty = ph.map(|ph| pairs.ty.unwrap_or_else(|| super::placeholder_type(ph)));

        let mut stages = Vec::with_capacity(9);
        let mut push_node = |node: Placed<'a>, list: Source<'a>, font_ref: Source<'a>| {
            let body = node.text_body();
            if let Some(own) = body.and_then(|b| b.lst_style.as_deref()) {
                stages.push(Stage::List(list, own));
            }
            if let Some(reference) = node.style().and_then(|s| s.font_ref.as_deref()) {
                stages.push(Stage::FontRef(font_ref, reference));
            }
        };
        push_node(node, Source::ListStyle, Source::FontRef);
        match self.framed {
            Some(Framed::Chart) => {
                stages.push(Stage::List(
                    Source::Default(DefaultRule::Measured),
                    builtin::over_chart(),
                ));
                return stages;
            }
            Some(Framed::Drawing) => return stages,
            None => {}
        }
        if let Some((key, site)) = pairs.layout {
            push_node(site.node, stage::layout(key), stage::layout(key));
        }
        if let Some((key, site)) = pairs.master {
            push_node(site.node, stage::master(key), stage::master(key));
        }
        match super::master_text_style(ty).filter(|_| self.master.states_text_styles()) {
            Some(style) => stages.push(self.master_style(style)),
            None => stages.push(self.default_text_style()),
        }
        stages
    }

    /// The chain of the text body of a SmartArt's node before its shape is drawn, as
    /// [`Self::in_frame`] answers it for the shape.
    pub fn diagram_text(&self, body: &'a a::TextBody) -> TextChain<'a> {
        let own = body.lst_style.as_deref();
        self.chain(
            own.map(|own| Stage::List(Source::ListStyle, own))
                .into_iter()
                .collect(),
        )
    }

    /// The chain of a table cell's text body. A cell is not a placeholder: after its own
    /// list style come the text styles of the table style's parts covering the cell, the
    /// most specific first (`Scope::table_cell` answers them), the font every cell takes
    /// ([`builtin`]) and the master's `p:otherStyle`.
    pub fn cell_text(
        &self,
        body: Option<&'a a::TextBody>,
        regions: &[&'a a::TableStyleTextStyle],
    ) -> TextChain<'a> {
        let mut stages = Vec::with_capacity(3 + regions.len());
        if let Some(own) = body.and_then(|b| b.lst_style.as_deref()) {
            stages.push(Stage::List(Source::ListStyle, own));
        }
        stages.extend(regions.iter().map(|r| Stage::Cell(r)));
        stages.push(Stage::FontRef(
            Source::Default(DefaultRule::Measured),
            builtin::cell_font(),
        ));
        stages.push(self.master_style(MasterTextStyle::Other));
        self.chain(stages)
    }

    /// The master's text style `style`, or the built-in one where the master states none.
    fn master_style(&self, style: MasterTextStyle) -> Stage<'a> {
        match self.master.text_style(style) {
            Some(list) => Stage::List(stage::master_text_style(self.master.key(), style), list),
            None => Stage::List(
                Source::Default(DefaultRule::Measured),
                self.master.built_in_style(style),
            ),
        }
    }

    /// The presentation's default text style, or the built-in one where it states none.
    fn default_text_style(&self) -> Stage<'a> {
        match self.deck.presentation.default_text_style.as_deref() {
            Some(list) => Stage::List(stage::presentation_default(), list),
            None => Stage::List(
                Source::Default(DefaultRule::Measured),
                builtin::default_text(),
            ),
        }
    }

    fn chain(&self, stages: Vec<Stage<'a>>) -> TextChain<'a> {
        TextChain::new(stages, self.font_scheme())
    }
}
