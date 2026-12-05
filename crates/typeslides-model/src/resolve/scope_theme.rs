//! The theme and the palette a scope draws with, from its inheritance.

use super::{ColorError, Palette, Scope, Theme};

impl<'a> Scope<'a> {
    /// The theme this scope draws with: each scheme from the nearest theme override that
    /// states it, else the master's theme ([`Scope::font_scheme`]), and the colour map
    /// ([`Scope::color_map`]).
    pub fn theme(&self) -> Theme<'a> {
        Theme {
            colors: self.color_scheme(),
            fonts: self.font_scheme(),
            formats: self.format_scheme(),
            color_map: self.color_map().map(|m| m.value),
        }
    }

    /// The theme colour scheme and colour map this scope resolves colours against: the
    /// nearest theme override's scheme or the master's theme's, and the slide's colour
    /// map override, its layout's, or the master's map ([`Scope::theme`]).
    pub fn palette(&self) -> Result<Palette, ColorError> {
        Theme {
            colors: self.color_scheme(),
            color_map: self.color_map().map(|m| m.value),
            ..Theme::default()
        }
        .palette()
    }
}
