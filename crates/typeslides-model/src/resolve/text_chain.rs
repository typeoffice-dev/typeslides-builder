//! The text inheritance chains of a presentation. A shape's chain is its own `a:lstStyle` and
//! its style's `a:fontRef`, the same two of the paired layout placeholder, then of the paired
//! master placeholder (PowerPoint 16.114, `testing/powerpoint-probes/theme-overrides`, `held`),
//! the master text style the shape takes, and the presentation's `p:defaultTextStyle` (which a
//! slide's title and body placeholders do not reach); a table cell's puts the table style's
//! cell text style after its own list style; a shape's over a chart ends in the built-in style
//! of such words after its own two ([`Scope::over_chart`]).

use super::{MasterTextStyle, Placed, Scope, Site, Source, builtin, stage};
use crate::schema::p;
use typecore_model::resolve::{Carrier, DefaultRule, Stage, TextChain};
use typecore_model::schema::a;

impl<'a> Scope<'a> {
    /// The chain of a shape's text body.
    ///
    /// A placeholder takes the master's text styles only when both its paired layout
    /// placeholder and its paired master placeholder have a text body: PowerPoint for
    /// macOS drew a slide title at the master title style's 40 pt only then, and at 18 pt
    /// when either lacked one (`testing/powerpoint-probes/placeholders`). A pair that is
    /// missing altogether was not measured, and keeps the master's text styles.
    pub fn shape_text(&self, shape: &'a p::Shape) -> TextChain<'a> {
        self.chain(self.shape_text_stages(shape), Carrier::Shape)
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
        if self.over_chart {
            stages.push(Stage::List(
                Source::Default(DefaultRule::Measured),
                builtin::over_chart(),
            ));
            return stages;
        }
        if let Some((key, site)) = pairs.layout {
            push_node(site.node, stage::layout(key), stage::layout(key));
        }
        if let Some((key, site)) = pairs.master {
            push_node(site.node, stage::master(key), stage::master(key));
        }
        let bodiless = |site: Option<(&'a str, Site<'a>)>| {
            site.is_some_and(|(_, s)| s.node.text_body().is_none())
        };
        let style = super::master_text_style(ty);
        let styled = !(bodiless(pairs.layout) || bodiless(pairs.master));
        if styled {
            self.push_master_style(&mut stages, style);
        }
        // A title or body placeholder under a slide master does not reach the presentation's
        // default text style: PowerPoint 16.114 drew level 2 of a body whose master states
        // level 1 only at 18 pt with no margin, under a default text style stating 13 pt and
        // 36 pt, and a title whose master title style is empty at 18 pt under one stating 16 pt.
        let placeholder_style = styled && style != MasterTextStyle::Other;
        if !(placeholder_style && self.master.is_slide_master()) {
            self.push_presentation_default(&mut stages);
        }
        if styled {
            self.push_builtin_other(&mut stages, style);
        }
        stages
    }

    /// The chain of a table cell's text body. A cell is not a placeholder: after its own
    /// list style come the text styles of the table style's parts covering the cell, the
    /// most specific first (`Scope::table_cell` answers them), the master's
    /// `p:otherStyle` and the presentation's default.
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
        self.push_master_style(&mut stages, MasterTextStyle::Other);
        self.push_presentation_default(&mut stages);
        self.chain(stages, Carrier::TableCell)
    }

    /// The master text style `style`. A slide master that states no title or body style takes
    /// PowerPoint's built-in one in its place, above the presentation's default text style
    /// (`builtin`).
    fn push_master_style(&self, stages: &mut Vec<Stage<'a>>, style: MasterTextStyle) {
        match self.master.text_style(style) {
            Some(list) => {
                let source = stage::master_text_style(self.master.key(), style);
                stages.push(Stage::List(source, list));
            }
            None if style != MasterTextStyle::Other && self.master.is_slide_master() => {
                stages.push(Stage::List(
                    Source::Default(DefaultRule::Measured),
                    builtin::style(style),
                ));
            }
            None => {}
        }
    }

    /// PowerPoint's built-in other style, below the presentation's default text style, for a
    /// shape taking the other style of a slide master that states none (`builtin`).
    fn push_builtin_other(&self, stages: &mut Vec<Stage<'a>>, style: MasterTextStyle) {
        if style == MasterTextStyle::Other
            && self.master.is_slide_master()
            && self.master.text_style(style).is_none()
        {
            stages.push(Stage::List(
                Source::Default(DefaultRule::Measured),
                builtin::style(style),
            ));
        }
    }

    fn push_presentation_default(&self, stages: &mut Vec<Stage<'a>>) {
        if let Some(list) = self.deck.presentation.default_text_style.as_deref() {
            stages.push(Stage::List(stage::presentation_default(), list));
        }
    }

    /// The chain of `stages`: the master's other style (`p:otherStyle`), the style a text
    /// box's paragraphs inherit from the master, does not say whether a word may break.
    fn chain(&self, stages: Vec<Stage<'a>>, carrier: Carrier) -> TextChain<'a> {
        TextChain::new(
            stages,
            self.font_scheme(),
            self.deck.presentation.default_text_style.is_some(),
            carrier,
            Some(stage::MASTER_OTHER_STYLE),
        )
    }
}
