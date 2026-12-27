//! The colour of the shadow a text has by its own property, of which the older format says only
//! that there is one. PowerPoint 16.114 takes it from what stands behind the text and from the
//! colour of the letters.

use super::escher::{Color, Props, prop};
use super::text::TextColor;
use super::xml::Colors;

/// What a colour counts as where a shadow has to stand out from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    /// Every channel is 240 or more.
    White,
    /// Every channel is below 16.
    Black,
    Between,
}

impl Tone {
    fn of(channels: [u8; 3]) -> Tone {
        if channels.iter().all(|channel| *channel >= 0xF0) {
            Tone::White
        } else if channels.iter().all(|channel| *channel < 0x10) {
            Tone::Black
        } else {
            Tone::Between
        }
    }

    /// The tone of the fill `props` state, which stands where they say nothing of it when `filled`;
    /// none without a fill. A gradient and a picture count by the fill's own colour, a pattern by
    /// the colour behind its marks.
    pub fn of_fill(props: &Props, filled: bool, colors: &Colors<'_>) -> Option<Tone> {
        const PATTERN: u32 = 1;
        const OF_THE_PAGE: u32 = 9;
        let color = match props.get(prop::FILL_TYPE) {
            Some(OF_THE_PAGE) => return None,
            Some(PATTERN) => prop::FILL_BACK_COLOR,
            _ => prop::FILL_COLOR,
        };
        let color = Color::read(props.get(color).unwrap_or(0x00FF_FFFF));
        let filled = props.flag(prop::FILL_BOOLEANS, 4).unwrap_or(filled);
        filled.then(|| Tone::of(colors.channels(color)))
    }

    /// The tone of a page's ground: that of the scheme's background where `props` state none.
    pub fn of_page(props: Option<&Props>, colors: &Colors<'_>) -> Tone {
        props
            .and_then(|props| Tone::of_fill(props, true, colors))
            .unwrap_or_else(|| Tone::of(colors.channels(Color::Scheme(0))))
    }
}

/// What the shadow of a run stands out from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Backdrop {
    /// What stands behind the text.
    pub ground: Tone,
    /// The colour of letters that state none.
    pub letters: TextColor,
}

impl Backdrop {
    /// The effects of a run in shadow whose letters state the colour `own`.
    pub fn shadow(&self, own: Option<TextColor>, colors: &Colors<'_>) -> String {
        let letters = Tone::of(colors.letters(own.unwrap_or(self.letters)));
        let [r, g, b] = match (self.ground, letters) {
            (Tone::White, _) => [0xC0; 3],
            (Tone::Black, Tone::White) => colors.channels(Color::Scheme(2)),
            (Tone::Black, _) | (Tone::Between, Tone::Black) => [0xFF; 3],
            (Tone::Between, _) => [0; 3],
        };
        format!(
            "<a:effectLst><a:outerShdw blurRad=\"38100\" dist=\"38100\" dir=\"2700000\" algn=\"tl\"><a:srgbClr val=\"{r:02X}{g:02X}{b:02X}\"/></a:outerShdw></a:effectLst>"
        )
    }
}

#[cfg(test)]
mod tests;
