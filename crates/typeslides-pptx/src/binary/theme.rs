//! The theme of a master of the older format: its design's name, its colours, the further colour
//! schemes it offers, and the fonts of its text styles.
//!
//! The older format has eight colours where a theme has twelve. PowerPoint 16.114 derives the
//! other four from them, and names every scheme by the design and its place in the list.

use std::fmt::Write;
use std::sync::Arc;

use super::DECL;
use super::font::Fonts;
use super::record::{Record, kind};
use super::sheet::Scheme;
use super::text::MasterStyle;
use super::xml::esc;

/// The most further schemes a master is read with: PowerPoint's own designs offer a dozen.
const SCHEMES: usize = 64;

/// The most UTF-16 units of a design's name ([MS-PPT] 2.5.18 allows 4168 bytes).
const NAME: usize = 2084;

/// The name of a design that states none.
const UNNAMED: &str = "Office Theme";

/// What a main master states of its design ([MS-PPT] 2.5.3 `rgSchemeListElementColorScheme` and
/// `templateNameAtom`).
#[derive(Debug, Clone, Default)]
pub(crate) struct Design {
    name: Option<String>,
    schemes: Vec<Scheme>,
}

impl Design {
    pub fn read(master: &Record<'_>) -> Design {
        let name = master
            .children()
            .find(|r| r.kind == kind::CSTRING && r.instance == 2)
            .filter(|r| r.data.len() <= NAME * 2)
            .map(|r| r.string())
            .filter(|name| !name.is_empty());
        let schemes = master
            .children()
            .filter(|r| r.kind == kind::COLOR_SCHEME_ATOM && r.instance == 6)
            .filter_map(|r| scheme(&r))
            .take(SCHEMES)
            .collect();
        Design { name, schemes }
    }
}

/// The eight colours a `ColorSchemeAtom` states; none where it is too short.
pub(crate) fn scheme(atom: &Record<'_>) -> Option<Scheme> {
    let mut colors = [[0u8; 3]; 8];
    for (i, color) in colors.iter_mut().enumerate() {
        color.copy_from_slice(atom.data.get(i * 4..i * 4 + 3)?);
    }
    Some(colors)
}

/// How much light a colour gives, in thousandths of a channel's step.
fn light([r, g, b]: [u8; 3]) -> u32 {
    299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b)
}

/// The attributes of the colour map under which the colours of `scheme` are those of the older
/// format. A theme's dark and light colours are what they say, so a scheme whose background is
/// darker than its text stands with the two exchanged.
pub(crate) fn color_map(scheme: &Scheme) -> String {
    let [bg1, tx1, bg2, tx2] = if light(scheme[0]) < light(scheme[1]) {
        ["dk2", "lt1", "dk1", "lt2"]
    } else {
        ["lt1", "dk1", "lt2", "dk2"]
    };
    format!(
        "bg1=\"{bg1}\" tx1=\"{tx1}\" bg2=\"{bg2}\" tx2=\"{tx2}\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\""
    )
}

/// The `a:clrScheme` of `scheme`.
fn scheme_xml(scheme: &Scheme, name: &str) -> String {
    let [ground, text, shadow, title, fill, accent, link, followed] = *scheme;
    let [dark, light, second_dark, second_light] = if light(ground) < light(text) {
        [shadow, text, ground, title]
    } else {
        [text, ground, title, shadow]
    };
    let mut out = format!("<a:clrScheme name=\"{name}\">");
    for (tag, [r, g, b]) in [
        ("dk1", dark),
        ("lt1", light),
        ("dk2", second_dark),
        ("lt2", second_light),
        ("accent1", fill),
        ("accent2", accent),
        ("accent3", toward_white(ground)),
        ("accent4", darker(text, 0.7)),
        ("accent5", toward_white(fill)),
        ("accent6", darker(accent, 0.8)),
        ("hlink", link),
        ("folHlink", followed),
    ] {
        let _ = write!(
            out,
            "<a:{tag}><a:srgbClr val=\"{r:02X}{g:02X}{b:02X}\"/></a:{tag}>"
        );
    }
    out + "</a:clrScheme>"
}

/// A colour channel in linear light.
fn linear(c: u8) -> f64 {
    let v = f64::from(c) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        libm::pow((v + 0.055) / 1.055, 2.4)
    }
}

/// A linear-light channel back in sRGB.
fn encoded(v: f64) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * libm::pow(v, 1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

/// The accents PowerPoint derives from the background and the fill colour: 40% of the way to white
/// in linear light.
fn toward_white(c: [u8; 3]) -> [u8; 3] {
    c.map(|v| encoded(linear(v) + 0.4 * (1.0 - linear(v))))
}

/// The accents it derives from the text (70%) and the accent colour (80%): that much of the colour
/// in linear light.
fn darker(c: [u8; 3], part: f64) -> [u8; 3] {
    c.map(|v| encoded(linear(v) * part))
}

/// The theme of a master whose colours are `own`, with the title and body fonts of its text styles.
pub(crate) fn theme_xml(
    design: &Design,
    own: &Scheme,
    fonts: &Fonts,
    styles: &[(u16, Arc<MasterStyle>)],
) -> String {
    let face = |ty: u16| {
        styles
            .iter()
            .find(|(t, _)| *t == ty)
            .and_then(|(_, s)| s.levels.first())
            .and_then(|(_, ch)| ch.font)
            .and_then(|f| fonts.own(f))
            .filter(|f| !f.typeface.is_empty())
            .map_or_else(|| "Arial".to_string(), |f| esc(&f.typeface))
    };
    let (major, minor) = (face(0), face(1));
    let name = esc(design.name.as_deref().unwrap_or(UNNAMED));
    // PowerPoint 16.114 leaves the name of a scheme empty that the master's list does not hold.
    let place = design.schemes.iter().position(|scheme| scheme == own);
    let own = match place {
        Some(i) => scheme_xml(own, &format!("{name} {}", i + 1)),
        None => scheme_xml(own, ""),
    };
    let mut further = String::new();
    for (i, scheme) in design.schemes.iter().enumerate() {
        let _ = write!(
            further,
            "<a:extraClrScheme>{}<a:clrMap {}/></a:extraClrScheme>",
            scheme_xml(scheme, &format!("{name} {}", i + 1)),
            color_map(scheme),
        );
    }
    format!(
        "{DECL}<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"{name}\"><a:themeElements>{own}<a:fontScheme name=\"{name}\"><a:majorFont><a:latin typeface=\"{major}\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:majorFont><a:minorFont><a:latin typeface=\"{minor}\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:minorFont></a:fontScheme><a:fmtScheme name=\"Office\"><a:fillStyleLst><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w=\"9525\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln><a:ln w=\"25400\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln><a:ln w=\"38100\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme></a:themeElements><a:objectDefaults/><a:extraClrSchemeLst>{further}</a:extraClrSchemeLst></a:theme>"
    )
}

#[cfg(test)]
mod tests;
