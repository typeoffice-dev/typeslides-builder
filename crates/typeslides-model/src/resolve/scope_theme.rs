//! The theme and the palette a scope draws with, from its inheritance, and the scopes of the
//! layout and the master a page shows under its own shapes, which draw in the page's theme.
//!
//! PowerPoint 16.114 drew the shapes of a master and a layout with the colours, the fonts, the
//! formats and the colour map of the page that shows them
//! (`testing/powerpoint-probes/theme-overrides`, `scope`).

use std::sync::Arc;

use super::above::Above;
use super::{ColorError, Framed, OwnPart, Palette, Scope, Theme, Typeface};
use typecore_model::parts::Chart;
use typecore_model::schema::a;

impl<'a> Scope<'a> {
    /// This scope for elements of its part drawn in `theme` in place of its own
    /// ([`Scope::theme`]).
    #[must_use]
    pub fn drawn_in(self, theme: Theme<'a>) -> Self {
        Scope {
            drawn_in: Some(theme),
            ..self
        }
    }

    /// This scope for the words of the shapes over `chart`, a chart its part shows: in the
    /// chart's theme override and colour map, and in no text style of the master, the
    /// presentation or the chart. PowerPoint 16.114 wrote words that state nothing at 11 pt, black
    /// and aligned left over charts whose master, presentation and chart state a text style each,
    /// and drew the fills, the lines and the effects of the same shapes in the theme of the slide
    /// (`testing/powerpoint-probes/theme-overrides`, `words` and `chart`).
    #[must_use]
    pub fn over_chart(self, chart: &'a Chart) -> Self {
        let theme = self.theme().overridden(chart.theme_override.as_ref());
        let color_map = chart.chart.clr_map_ovr.as_deref().or(theme.color_map);
        Scope {
            framed: Some(Framed::Chart),
            ..self.drawn_in(Theme { color_map, ..theme })
        }
    }

    /// This scope for the words of the shapes a SmartArt's drawing or a locked canvas on the part
    /// holds. They take no text style of the master or the presentation: they say what their own
    /// list style and the font reference of their shape say. PowerPoint 16.114 drew them alike
    /// whether the presentation's default text style and the master's other style each state a look
    /// or neither is there: neither bold nor slanted, at no margin, with their Latin words kept
    /// whole, those of a canvas at 18 pt in black Arial, unkerned
    /// (`testing/powerpoint-probes/text-styles`, `diagram` and `canvas`).
    #[must_use]
    pub fn in_frame(self) -> Self {
        Scope {
            framed: Some(Framed::Drawing),
            ..self
        }
    }

    /// The scope of the shapes this slide shows of its layout, under its own. `None` for a page
    /// that is made from no layout.
    #[must_use]
    pub fn layout_under(&self) -> Option<Self> {
        self.slide?;
        let layout = Scope {
            layout: Some(self.layout?),
            above: Arc::new(Above::of(None, self.master.c_sld())),
            ..self.master_under()
        };
        Some(layout)
    }

    /// The scope of the shapes this page shows of its master, under its own.
    #[must_use]
    pub fn master_under(&self) -> Self {
        Scope {
            deck: self.deck,
            master: self.master,
            layout: None,
            slide: None,
            above: Arc::default(),
            drawn_in: Some(self.theme()),
            framed: None,
        }
    }

    /// The theme this scope draws with: the master's theme under the layout's override and
    /// that under the slide's, scheme by scheme ([`Theme::overridden`]), and the colour map
    /// ([`Scope::color_map`]); for elements drawn in another theme, that one
    /// ([`Scope::drawn_in`]).
    pub fn theme(&self) -> Theme<'a> {
        if let Some(theme) = self.drawn_in {
            return theme;
        }
        let master = Theme::of(
            self.master.theme().theme_elements.as_deref(),
            self.master.theme_rels(),
        );
        let schemes = master
            .overridden(self.layout.and_then(|l| l.theme_override.as_ref()))
            .overridden(self.slide.and_then(OwnPart::theme_override));
        Theme {
            color_map: self.color_map().map(|m| m.value),
            ..schemes
        }
    }

    /// The theme colour scheme and colour map this scope resolves colours against: those of
    /// its theme ([`Scope::theme`]), the map the slide's override, its layout's, or the
    /// master's.
    pub fn palette(&self) -> Result<Palette, ColorError> {
        self.theme().palette()
    }

    /// The font scheme of the theme this scope draws with.
    pub fn font_scheme(&self) -> Option<&'a a::FontScheme> {
        self.theme().fonts
    }

    /// The colour scheme of the theme this scope draws with.
    pub fn color_scheme(&self) -> Option<&'a a::ColorScheme> {
        self.theme().colors
    }

    /// The format scheme of the theme this scope draws with.
    pub fn format_scheme(&self) -> Option<&'a a::StyleMatrix> {
        self.theme().formats
    }

    /// A stated face, a theme token resolved against this scope's theme for a run in
    /// `lang`.
    pub fn typeface(&self, font: &'a a::TextFont, lang: Option<&str>) -> Option<Typeface<'a>> {
        self.theme().typeface(font, lang)
    }
}
