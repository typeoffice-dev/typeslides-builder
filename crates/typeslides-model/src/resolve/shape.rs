//! Shape properties, the color map, the background and the master-shape switch through
//! their inheritance (`docs/design/model.md`, inheritance).
//!
//! A shape's, a picture's or a connector's geometry, fill and effects come from the nearest
//! of the node, its paired layout placeholder and its paired master placeholder that states
//! them. Each of the three states a fill, a line and effects twice: in its `p:spPr`, and below
//! that in the theme formats its `p:style` references name, so a node's own style stands above
//! what its paired placeholders state in their `p:spPr`. A reference of index 0 names no
//! format, and hides the fill, the line fill or the effects of what stands above it
//! (PowerPoint 16.114, `testing/powerpoint-probes/theme-overrides`, `held` and `order`). A line
//! is resolved one property at a time: a shape stating only a width keeps the line fill its
//! style gives. A fill of `a:grpFill` is the fill of the group the node is in
//! ([`Scope::group_fill`]).

use super::above::Site;
use super::{
    Applied, AppliedLine, AppliedShape, DefaultRule, DrawingDefaults, Effects, Fill, LineJoin,
    Placed, Scope, Source, Themed, stage,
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

/// What one of the elements a node takes its shape properties from states: the node itself,
/// its paired layout placeholder or its paired master placeholder.
#[derive(Debug, Clone, Copy)]
pub(super) struct Stated<'a> {
    pub source: Source<'a>,
    /// Its `p:spPr`.
    pub props: Option<&'a a::ShapeProperties>,
    /// Its `p:style`, below its `p:spPr`.
    pub style: Option<&'a a::ShapeStyle>,
}

impl<'a> Stated<'a> {
    fn of(source: Source<'a>, node: Placed<'a>) -> Self {
        Stated {
            source,
            props: node.properties(),
            style: node.style(),
        }
    }

    /// `value`, which its `p:spPr` states.
    fn stated<T>(&self, value: T) -> Applied<'a, Themed<'a, T>> {
        let value = Themed {
            value,
            placeholder_color: None,
        };
        Applied::new(value, self.source)
    }
}

/// Whether a style reference names no format.
pub(super) fn names_none(r: &a::StyleMatrixReference) -> bool {
    r.idx == Some(0)
}

/// A line one of a node's stages states, in its `a:ln` or through its style's `a:lnRef`.
#[derive(Clone, Copy)]
struct StatedLine<'a> {
    source: Source<'a>,
    line: &'a a::LineProperties,
    /// The color of the reference, which a theme line's `phClr` stands for.
    placeholder_color: Option<&'a a::StyleMatrixReferenceChoiceChoice>,
}

impl<'a> Scope<'a> {
    /// The source of a value a style reference names in the theme.
    pub(super) fn theme_source(&self) -> Source<'a> {
        Source::Theme(self.master.key())
    }

    /// The theme fill a style reference names ([`Theme::fill_style`]).
    ///
    /// [`Theme::fill_style`]: typecore_model::resolve::Theme::fill_style
    pub(super) fn theme_fill(
        &self,
        r: &'a a::StyleMatrixReference,
    ) -> Option<Applied<'a, Themed<'a, Fill<'a>>>> {
        let fill = self.theme().fill_style(r)?;
        Some(Applied::new(fill, self.theme_source()))
    }

    /// The theme line a style reference names ([`Theme::line_style`]).
    ///
    /// [`Theme::line_style`]: typecore_model::resolve::Theme::line_style
    pub(super) fn theme_line(
        &self,
        r: &'a a::StyleMatrixReference,
    ) -> Option<&'a a::LineProperties> {
        self.theme().line_style(r)
    }

    /// The theme effects a style reference names ([`Theme::effect_style`]), with the
    /// reference's color for their `phClr`.
    ///
    /// [`Theme::effect_style`]: typecore_model::resolve::Theme::effect_style
    pub(super) fn theme_effects(
        &self,
        r: &'a a::StyleMatrixReference,
    ) -> Option<Applied<'a, Themed<'a, Effects<'a>>>> {
        let effects = Themed {
            value: self.theme().effect_style(r)?,
            placeholder_color: r.choice.as_ref(),
        };
        Some(Applied::new(effects, self.theme_source()))
    }

    /// A shape's effective shape properties.
    pub fn shape_properties(&self, shape: &'a p::Shape) -> AppliedShape<'a> {
        self.properties(Placed::Shape(shape))
    }

    /// A picture's effective shape properties: what its `p:spPr` and `p:style` give, the
    /// picture itself (`p:blipFill`) aside.
    pub fn picture_properties(&self, picture: &'a p::Picture) -> AppliedShape<'a> {
        self.properties(Placed::Picture(picture))
    }

    /// A connector's effective shape properties: its line with its arrow ends, its
    /// effects, and its geometry.
    pub fn connector_properties(&self, connector: &'a p::Connector) -> AppliedShape<'a> {
        self.properties(Placed::Connector(connector))
    }

    fn properties(&self, node: Placed<'a>) -> AppliedShape<'a> {
        self.properties_along(&self.properties_chain(node))
    }

    /// The shape properties `node` takes where its own `p:spPr` states none: what its `p:style`
    /// names, then what its paired placeholders give.
    pub fn inherited_properties(&self, node: Placed<'a>) -> AppliedShape<'a> {
        let mut chain = self.properties_chain(node);
        if let Some(own) = chain.first_mut() {
            own.props = None;
        }
        self.properties_along(&chain)
    }

    /// The shape properties the stages of `chain` give, the nearest first.
    fn properties_along(&self, chain: &[Stated<'a>]) -> AppliedShape<'a> {
        let geometry = chain.iter().find_map(|at| {
            let geometry = at.props?.choice.as_ref()?;
            Some(Applied::new(geometry, at.source))
        });
        let fill = chain.iter().find_map(|at| {
            if let Some(fill) = at.props.and_then(|sp| sp.choice_2.as_ref()) {
                return Some(at.stated(Fill::from(fill)));
            }
            self.theme_fill(at.style?.fill_ref.as_deref()?)
        });
        // The search ends at a reference that names no effects.
        let effects = chain.iter().find_map(|at| {
            if let Some(effects) = at.props.and_then(|sp| sp.choice_3.as_ref()) {
                let value = match effects {
                    a::ShapePropertiesChoice3Choice::EffectLst(l) => Effects::List(l),
                    a::ShapePropertiesChoice3Choice::EffectDag(d) => Effects::Container(d),
                };
                return Some(Some(at.stated(value)));
            }
            let r = at.style?.effect_ref.as_deref()?;
            if names_none(r) {
                return Some(None);
            }
            self.theme_effects(r).map(Some)
        });
        // The scene and the 3-D format come each by itself from the nearest stage that states
        // it, whatever that stage states of the other and of the effects.
        let scene = chain.iter().find_map(|at| {
            if let Some(scene) = at.props.and_then(|sp| sp.scene3d.as_deref()) {
                return Some(Applied::new(scene, at.source));
            }
            let scene = self.theme().scene_style(at.style?.effect_ref.as_deref()?)?;
            Some(Applied::new(scene, self.theme_source()))
        });
        let solid = chain.iter().find_map(|at| {
            if let Some(solid) = at.props.and_then(|sp| sp.sp3d.as_deref()) {
                return Some(at.stated(solid));
            }
            let solid = self.theme().solid_style(at.style?.effect_ref.as_deref()?)?;
            Some(Applied::new(solid, self.theme_source()))
        });
        AppliedShape {
            geometry,
            fill,
            line: self.line(chain),
            effects: effects.flatten(),
            scene,
            solid,
        }
    }

    /// The line of a node taking its shape properties along `chain`, property by property:
    /// each stage's `a:ln`, then the theme line its style names.
    fn line(&self, chain: &[Stated<'a>]) -> AppliedLine<'a> {
        let mut lines = Vec::with_capacity(2 * chain.len());
        // The stages above a style of no line give their widths and dashes and no fill.
        let mut painted = None;
        for at in chain {
            if let Some(line) = at.props.and_then(|sp| sp.ln.as_deref()) {
                lines.push(StatedLine {
                    source: at.source,
                    line,
                    placeholder_color: None,
                });
            }
            let Some(r) = at.style.and_then(|style| style.ln_ref.as_deref()) else {
                continue;
            };
            if names_none(r) {
                painted.get_or_insert(lines.len());
            } else if let Some(line) = self.theme_line(r) {
                lines.push(StatedLine {
                    source: self.theme_source(),
                    line,
                    placeholder_color: r.choice.as_ref(),
                });
            }
        }
        let fill = lines[..painted.unwrap_or(lines.len())]
            .iter()
            .find_map(|at| {
                let value = Fill::from(at.line.choice.as_ref()?);
                let placeholder_color = at.placeholder_color;
                Some(Applied::new(
                    Themed {
                        value,
                        placeholder_color,
                    },
                    at.source,
                ))
            });
        AppliedLine {
            width: nearest(&lines, |l| l.w.map(|w| w.0)),
            fill,
            dash: nearest(&lines, |l| l.choice_2.as_ref()),
            join: nearest(&lines, |l| l.choice_3.as_ref()),
            cap: nearest(&lines, |l| l.cap.as_ref()),
            compound: nearest(&lines, |l| l.cmpd.as_ref()),
            alignment: nearest(&lines, |l| l.algn.as_ref()),
            head_end: nearest(&lines, |l| l.head_end.as_deref()),
            tail_end: nearest(&lines, |l| l.tail_end.as_deref()),
        }
    }

    /// What `node` takes its shape properties from: itself, then its paired placeholders.
    pub(super) fn properties_chain(&self, node: Placed<'a>) -> Vec<Stated<'a>> {
        let pairs = node
            .placeholder()
            .map(|ph| self.pairs(ph))
            .unwrap_or_default();
        let paired = |(source, site): (Source<'a>, Site<'a>)| Stated::of(source, site.node);
        let layout = pairs.layout.map(|(key, site)| (stage::layout(key), site));
        let master = pairs.master.map(|(key, site)| (stage::master(key), site));
        let mut out = vec![Stated::of(Source::Own, node)];
        out.extend(layout.map(paired));
        out.extend(master.map(paired));
        out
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

    /// The background: the slide's, then its layout's, then its master's. A `p:bgRef` gives
    /// the fill of this scope's theme, whichever of the three states it.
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
        stages
            .into_iter()
            .find_map(|(source, b)| match b.choice.as_ref()? {
                p::BackgroundChoiceChoice::BgPr(props) => {
                    Some(Applied::new(Background::Properties(props), source))
                }
                p::BackgroundChoiceChoice::BgRef(r) => {
                    self.theme_fill(r).map(|fill| fill.map(Background::Themed))
                }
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

/// The nearest of `lines` stating what `get` reads.
fn nearest<'a, T>(
    lines: &[StatedLine<'a>],
    get: impl Fn(&'a a::LineProperties) -> Option<T>,
) -> Option<Applied<'a, T>> {
    lines
        .iter()
        .find_map(|at| get(at.line).map(|value| Applied::new(value, at.source)))
}
