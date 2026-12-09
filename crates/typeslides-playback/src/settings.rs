//! The show settings a viewer applies around the slides rather than in them
//! (`docs/design/playback.md`, 「슬라이드의 진행」): the pen colour (`p:showPr/p:penClr`), the
//! laser pointer colour (`p14:laserClr` in the show settings' extension list) and, for a show
//! browsed in a window, its scroll bar (`p:browse@showScrollbar`), the media controls
//! (`p14:showMediaCtrls`) and whether narrations play (`showNarration`).

use typecore_color::ResolvedColor;
use typecore_model::resolve::{ColorError, Palette, SchemaColor};
use typecore_model::schema::a;
use typeslides_model::deck::Deck;
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;

/// The settings, as the deck states them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShowSettings {
    pen: Option<a::Color>,
    laser: Option<a::Color>,
    scrollbar: bool,
    media_controls: bool,
    narrations: bool,
}

impl ShowSettings {
    /// The settings of `deck`.
    #[must_use]
    pub fn of(deck: &Deck) -> Self {
        let Some(show) = deck
            .presentation_properties
            .as_ref()
            .and_then(|p| p.show_pr.as_deref())
        else {
            // A deck without show settings plays as PowerPoint's own settings: narrations,
            // media controls and a browsed show's scroll bar on (PowerPoint 16.114, measured:
            // 「설명 재생」 and 「미디어 컨트롤 표시」 checked on such a deck).
            return Self {
                scrollbar: true,
                media_controls: true,
                narrations: true,
                ..Self::default()
            };
        };
        let laser = show
            .ext_lst
            .as_deref()
            .and_then(|l| l.ext.iter().find_map(|e| e.laser_clr.as_deref()))
            .cloned();
        // ECMA-376 pml.xsd, CT_ShowInfoBrowse: showScrollbar defaults to true.
        let scrollbar = match show.choice.as_ref() {
            Some(p::ShowPropertiesChoiceChoice::Browse(b)) => b.show_scrollbar.unwrap_or(true),
            _ => true,
        };
        let media_controls = show
            .ext_lst
            .as_deref()
            .and_then(|l| l.ext.iter().find_map(|e| e.show_media_ctrls.as_deref()))
            .is_none_or(|c| c.val.unwrap_or(true));
        Self {
            pen: show.pen_clr.as_deref().cloned(),
            laser,
            scrollbar,
            media_controls,
            // ECMA-376 pml.xsd, CT_ShowProperties: showNarration defaults to false.
            narrations: show.show_narration.unwrap_or(false),
        }
    }

    /// The pen colour on slide `index` of `deck` (a scheme colour resolves in that slide's
    /// scope); `None` when the deck states none and the viewer's own default applies.
    pub fn pen(&self, deck: &Deck, index: usize) -> Option<Result<ResolvedColor, ColorError>> {
        self.pen.as_ref().map(|c| resolve(c, deck, index))
    }

    /// The laser pointer colour on slide `index` of `deck`, as [`ShowSettings::pen`].
    pub fn laser(&self, deck: &Deck, index: usize) -> Option<Result<ResolvedColor, ColorError>> {
        self.laser.as_ref().map(|c| resolve(c, deck, index))
    }

    /// Whether the show draws the controls of the media it plays (`p14:showMediaCtrls`,
    /// [MS-PPTX] 2.3.1.27); a deck that does not state it shows them, as PowerPoint 16.114 does.
    #[must_use]
    pub fn media_controls(&self) -> bool {
        self.media_controls
    }

    /// Whether the show plays recorded narrations (`p:showPr@showNarration`, off when the show
    /// settings omit it); a deck without show settings plays them.
    #[must_use]
    pub fn narrations(&self) -> bool {
        self.narrations
    }

    /// Whether a show browsed in a window shows its scroll bar.
    #[must_use]
    pub fn scrollbar(&self) -> bool {
        self.scrollbar
    }
}

/// `color` resolved in the scope of slide `index`; a slide the deck does not hold resolves
/// only colours of their own, a scheme colour there being [`ColorError::NoColorScheme`].
fn resolve(color: &a::Color, deck: &Deck, index: usize) -> Result<ResolvedColor, ColorError> {
    let palette = match Scope::slide(deck, index) {
        Ok(scope) => scope.palette()?,
        Err(_) => Palette {
            scheme: None,
            map: None,
        },
    };
    palette.resolve(SchemaColor::of(color).ok_or(ColorError::NoColor)?)
}
