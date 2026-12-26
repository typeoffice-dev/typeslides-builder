//! Shape properties, the color map, the background and the master-shape switch through
//! their inheritance (`docs/design/model.md`, inheritance).
//!
//! A shape's, a picture's or a connector's geometry, fill and effects come from the nearest
//! of the node, its paired layout placeholder and its paired master placeholder that states
//! them, and for fill, line and effects then from the theme format its `p:style` reference
//! names. A line is resolved one property at a time: a shape stating only a width keeps the
//! line fill its style gives. A fill of `a:grpFill` is the fill of the group the node is in
//! ([`Scope::group_fill`]).

use super::{
    Applied, AppliedLine, AppliedShape, DefaultRule, DrawingDefaults, Effects, Fill, LineJoin,
    Pairs, Placed, Scope, Site, Source, Theme, Themed, stage,
};
use crate::schema::p;
use typecore_model::schema::a;

/// A presentation's defaults. The join of a line no stage states is round: PowerPoint's PDF
/// export draws such a line with round joins (`lines` probe deck, slide 1: line join 1 on
/// every unstated outline).
pub const PRESENTATION_DRAWING_DEFAULTS: DrawingDefaults = DrawingDefaults {
    line_join: LineJoin::Round,
};

impl<'a> From<&'a p::BackgroundPropertiesFillPropertiesChoice> for Fill<'a> {
    fn from(c: &'a p::BackgroundPropertiesFillPropertiesChoice) -> Self {
        type C = p::BackgroundPropertiesFillPropertiesChoice;
        match c {
            C::NoFill(_) => Fill::None,
            C::SolidFill(f) => Fill::Solid(f),
            C::GradFill(f) => Fill::Gradient(f),
            C::BlipFill(f) => Fill::Picture(f),
            C::PattFill(f) => Fill::Pattern(f),
            C::GrpFill(_) => Fill::Group,
        }
    }
}

/// A slide's background: its own properties, or a theme fill through `p:bgRef`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Background<'a> {
    Properties(&'a p::BackgroundProperties),
    Themed(Themed<'a, Fill<'a>>),
}

impl<'a> Scope<'a> {
    /// The format scheme's styles as a theme, for a style reference's lookup.
    fn formats(&self) -> Theme<'a> {
        Theme {
            formats: self.format_scheme(),
            ..Theme::default()
        }
    }

    /// The theme fill a style reference names ([`Theme::fill_style`]).
    pub(super) fn theme_fill(
        &self,
        r: &'a a::StyleMatrixReference,
    ) -> Option<Themed<'a, Fill<'a>>> {
        self.formats().fill_style(r)
    }

    /// The theme line a style reference names ([`Theme::line_style`]).
    pub(super) fn theme_line(
        &self,
        r: &'a a::StyleMatrixReference,
    ) -> Option<&'a a::LineProperties> {
        self.formats().line_style(r)
    }

    /// The theme effects a style reference names ([`Theme::effect_style`]).
    pub(super) fn theme_effects(&self, r: &'a a::StyleMatrixReference) -> Option<Effects<'a>> {
        self.formats().effect_style(r)
    }

    /// A shape's effective shape properties.
    pub fn shape_properties(&self, shape: &'a p::Shape) -> AppliedShape<'a> {
        self.properties(
            Placed::Shape(shape),
            shape.sp_pr.as_deref(),
            shape.style.as_deref(),
        )
    }

    /// A picture's effective shape properties: what its `p:spPr` and `p:style` give, the
    /// picture itself (`p:blipFill`) aside.
    pub fn picture_properties(&self, picture: &'a p::Picture) -> AppliedShape<'a> {
        self.properties(
            Placed::Picture(picture),
            picture.sp_pr.as_deref(),
            picture.style.as_deref(),
        )
    }

    /// A connector's effective shape properties: its line with its arrow ends, its
    /// effects, and its geometry.
    pub fn connector_properties(&self, connector: &'a p::Connector) -> AppliedShape<'a> {
        self.properties(
            Placed::Connector(connector),
            connector.sp_pr.as_deref(),
            connector.style.as_deref(),
        )
    }

    fn properties(
        &self,
        node: Placed<'a>,
        own: Option<&'a a::ShapeProperties>,
        style: Option<&'a a::ShapeStyle>,
    ) -> AppliedShape<'a> {
        let chain = self.properties_chain(node, own);
        let theme = Source::Theme(self.master.key());

        let geometry = nearest(&chain, |sp| sp.choice.as_ref());
        let fill = nearest(&chain, |sp| {
            sp.choice_2.as_ref().map(|c| Themed {
                value: Fill::from(c),
                placeholder_color: None,
            })
        })
        .or_else(|| {
            let r = style?.fill_ref.as_deref()?;
            self.theme_fill(r).map(|t| Applied::new(t, theme))
        });
        let effects = nearest(&chain, |sp| {
            sp.choice_3.as_ref().map(|c| Themed {
                value: match c {
                    a::ShapePropertiesChoice3Choice::EffectLst(l) => Effects::List(l),
                    a::ShapePropertiesChoice3Choice::EffectDag(d) => Effects::Container(d),
                },
                placeholder_color: None,
            })
        })
        .or_else(|| {
            let r = style?.effect_ref.as_deref()?;
            self.theme_effects(r).map(|e| {
                Applied::new(
                    Themed {
                        value: e,
                        placeholder_color: r.choice.as_ref(),
                    },
                    theme,
                )
            })
        });

        // A line property by property: each stage's `a:ln`, then the theme line style.
        let line_ref = style.and_then(|s| s.ln_ref.as_deref());
        let theme_ln = line_ref.and_then(|r| self.theme_line(r));
        let mut lines: Vec<(Source<'a>, &'a a::LineProperties)> = chain
            .iter()
            .filter_map(|&(source, sp)| sp.ln.as_deref().map(|l| (source, l)))
            .collect();
        if let Some(l) = theme_ln {
            lines.push((theme, l));
        }
        let placeholder_color = line_ref.and_then(|r| r.choice.as_ref());
        let line = AppliedLine {
            width: nearest(&lines, |l| l.w.map(|w| w.0)),
            fill: nearest(&lines, |l| l.choice.as_ref().map(Fill::from)).map(|f| {
                let from_theme = f.source == theme;
                f.map(|value| Themed {
                    value,
                    placeholder_color: if from_theme { placeholder_color } else { None },
                })
            }),
            dash: nearest(&lines, |l| l.choice_2.as_ref()),
            join: nearest(&lines, |l| l.choice_3.as_ref()),
            cap: nearest(&lines, |l| l.cap.as_ref()),
            compound: nearest(&lines, |l| l.cmpd.as_ref()),
            alignment: nearest(&lines, |l| l.algn.as_ref()),
            head_end: nearest(&lines, |l| l.head_end.as_deref()),
            tail_end: nearest(&lines, |l| l.tail_end.as_deref()),
        };
        AppliedShape {
            geometry,
            fill,
            line,
            effects,
        }
    }

    /// The shape properties `node` takes, its `own` first, then its paired placeholders'.
    ///
    /// A slide placeholder whose layout holds no placeholder to pair with takes no shape
    /// properties from the master's: PowerPoint 16.113.4 for Mac drew a slide title stating
    /// no geometry under a layout holding no title as its words alone, though the master's
    /// title was an ellipse (`testing/powerpoint-probes/ppt-findings`,
    /// `placeholder-master-ellipse`).
    pub(super) fn properties_chain(
        &self,
        node: Placed<'a>,
        own: Option<&'a a::ShapeProperties>,
    ) -> Vec<(Source<'a>, &'a a::ShapeProperties)> {
        let mut pairs = node
            .placeholder()
            .map(|ph| self.pairs(ph))
            .unwrap_or_default();
        if self.slide.is_some() && self.layout.is_some() && pairs.layout.is_none() {
            pairs.master = None;
        }
        sp_pr_chain(own, &pairs)
    }

    /// The color map: the slide's override, then its layout's, then the master's map.
    pub fn color_map(&self) -> Option<Applied<'a, &'a a::ColorMapping>> {
        let over = |o: Option<&'a a::ColorMappingOverride>| match o?.choice.as_ref()? {
            a::ColorMappingOverrideChoiceChoice::OverrideClrMapping(m) => Some(&**m),
            a::ColorMappingOverrideChoiceChoice::MasterClrMapping(_) => None,
        };
        let slide = self.slide.and_then(|s| over(s.clr_map_ovr()));
        let layout = self
            .layout
            .and_then(|l| over(l.layout.clr_map_ovr.as_deref()));
        slide
            .map(|m| Applied::new(m, Source::Own))
            .or_else(|| {
                layout.zip(self.layout).map(|(m, l)| {
                    let source = if self.slide.is_some() {
                        stage::layout(&l.key)
                    } else {
                        Source::Own
                    };
                    Applied::new(m, source)
                })
            })
            .or_else(|| {
                let source = if self.slide.is_some() || self.layout.is_some() {
                    stage::master(self.master.key())
                } else {
                    Source::Own
                };
                self.master.clr_map().map(|m| Applied::new(m, source))
            })
    }

    /// The black-and-white mode of the background [`Scope::background`] takes the first
    /// `p:bg` of (`p:bg@bwMode`): the slide's, then its layout's, then its master's.
    pub fn background_bw_mode(&self) -> Option<&'a a::BlackWhiteMode> {
        let bg = |c: Option<&'a p::CommonSlideData>| c?.bg.as_deref();
        self.slide
            .and_then(|s| bg(s.c_sld()))
            .or_else(|| self.layout.and_then(|l| bg(l.layout.c_sld.as_deref())))
            .or_else(|| bg(self.master.c_sld()))?
            .bw_mode
            .as_ref()
    }

    /// The background: the slide's, then its layout's, then its master's.
    pub fn background(&self) -> Option<Applied<'a, Background<'a>>> {
        let bg = |c: Option<&'a p::CommonSlideData>| c?.bg.as_deref();
        let mut stages: Vec<(Source<'a>, &'a p::Background)> = Vec::new();
        if let Some(b) = self.slide.and_then(|s| bg(s.c_sld())) {
            stages.push((Source::Own, b));
        }
        if let Some(l) = self.layout
            && let Some(b) = bg(l.layout.c_sld.as_deref())
        {
            let source = if self.slide.is_some() {
                stage::layout(&l.key)
            } else {
                Source::Own
            };
            stages.push((source, b));
        }
        if let Some(b) = bg(self.master.c_sld()) {
            let source = if self.slide.is_some() || self.layout.is_some() {
                stage::master(self.master.key())
            } else {
                Source::Own
            };
            stages.push((source, b));
        }
        stages.into_iter().find_map(|(source, b)| {
            let value = match b.choice.as_ref()? {
                p::BackgroundChoiceChoice::BgPr(props) => Background::Properties(props),
                p::BackgroundChoiceChoice::BgRef(r) => Background::Themed(self.theme_fill(r)?),
            };
            Some(Applied::new(value, source))
        })
    }

    /// Whether the master's shapes are drawn: the slide's `showMasterSp`, then its
    /// layout's, true where neither states it.
    pub fn shows_master_shapes(&self) -> Applied<'a, bool> {
        let slide = self.slide.and_then(|s| s.show_master_sp());
        let layout = self
            .layout
            .and_then(|l| l.layout.show_master_sp.map(|v| (v, &l.key)));
        match (slide, layout) {
            (Some(v), _) => Applied::new(v, Source::Own),
            (None, Some((v, key))) => Applied::new(
                v,
                if self.slide.is_some() {
                    stage::layout(key)
                } else {
                    Source::Own
                },
            ),
            (None, None) => Applied::new(true, Source::Default(DefaultRule::Schema)),
        }
    }
}

/// A node's own `p:spPr`, then its paired layout placeholder's, then its paired master
/// placeholder's, nearest first.
fn sp_pr_chain<'a>(
    own: Option<&'a a::ShapeProperties>,
    pairs: &Pairs<'a>,
) -> Vec<(Source<'a>, &'a a::ShapeProperties)> {
    let site_sp_pr = |site: Option<(&'a str, Site<'a>)>| {
        let (key, site) = site?;
        let sp = match site.node {
            Placed::Shape(s) => s.sp_pr.as_deref(),
            Placed::Picture(s) => s.sp_pr.as_deref(),
            Placed::Connector(s) => s.sp_pr.as_deref(),
            Placed::Frame(_) => None,
        }?;
        Some((key, sp))
    };
    let mut out = Vec::with_capacity(3);
    if let Some(sp) = own {
        out.push((Source::Own, sp));
    }
    if let Some((key, sp)) = site_sp_pr(pairs.layout) {
        out.push((stage::layout(key), sp));
    }
    if let Some((key, sp)) = site_sp_pr(pairs.master) {
        out.push((stage::master(key), sp));
    }
    out
}

/// The nearest stage stating what `get` reads.
fn nearest<'a, X: ?Sized, T>(
    stages: &[(Source<'a>, &'a X)],
    get: impl Fn(&'a X) -> Option<T>,
) -> Option<Applied<'a, T>> {
    stages
        .iter()
        .find_map(|&(source, x)| get(x).map(|v| Applied::new(v, source)))
}
