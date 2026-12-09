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

use crate::show::ShowKind;

/// Which slides the show plays (`p:sldAll`, `p:sldRg`, `p:custShow`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowSlides {
    /// Every slide.
    All,
    /// The slides from number `start` to number `end`, counted from 1.
    Range { start: u32, end: u32 },
    /// The custom show whose `id` this is.
    Custom(u32),
}

/// The show settings as they apply to the deck, each value read with the default that holds
/// where the deck does not state it: the values the 「쇼 설정」 dialog and the slide show tab's
/// checkboxes show, and the ones the show runs by. A deck without `p:showPr` runs as
/// PowerPoint's own settings (PowerPoint 16.114, measured): a speaker's show of every slide,
/// not looping, with narrations, animations, timings and media controls. Stated settings that
/// leave out `showNarration` play no narrations (ECMA-376 pml.xsd, CT_ShowProperties).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShowSetup {
    /// Whether the deck states the settings (`p:showPr`).
    pub stated: bool,
    pub kind: ShowKind,
    /// Whether the settings ask the show to loop (`loop`); a kiosk show loops whatever this
    /// says.
    pub looping: bool,
    pub narrations: bool,
    pub animations: bool,
    pub use_timings: bool,
    pub media_controls: bool,
    pub slides: ShowSlides,
}

impl ShowSetup {
    /// The settings of `deck`.
    #[must_use]
    pub fn of(deck: &Deck) -> Self {
        let show = deck
            .presentation_properties
            .as_ref()
            .and_then(|p| p.show_pr.as_deref());
        let Some(show) = show else {
            return Self {
                stated: false,
                kind: ShowKind::Present,
                looping: false,
                narrations: true,
                animations: true,
                use_timings: true,
                media_controls: true,
                slides: ShowSlides::All,
            };
        };
        let kind = match show.choice.as_ref() {
            Some(p::ShowPropertiesChoiceChoice::Kiosk(k)) => ShowKind::Kiosk {
                restart: k.restart.and_then(|r| u32::try_from(r).ok()),
            },
            Some(p::ShowPropertiesChoiceChoice::Browse(_)) => ShowKind::Browse,
            Some(p::ShowPropertiesChoiceChoice::Present(_)) | None => ShowKind::Present,
        };
        let slides = match show.choice_2.as_ref() {
            Some(p::ShowPropertiesChoice2Choice::SldRg(r)) => ShowSlides::Range {
                start: r.st.and_then(|v| u32::try_from(v).ok()).unwrap_or(1),
                end: r
                    .end
                    .and_then(|v| u32::try_from(v).ok())
                    .unwrap_or_else(|| u32::try_from(deck.slides.len()).unwrap_or(u32::MAX)),
            },
            Some(p::ShowPropertiesChoice2Choice::CustShow(c)) => {
                ShowSlides::Custom(c.id.and_then(|v| u32::try_from(v).ok()).unwrap_or(0))
            }
            Some(p::ShowPropertiesChoice2Choice::SldAll(_)) | None => ShowSlides::All,
        };
        let media_controls = show
            .ext_lst
            .as_deref()
            .and_then(|l| l.ext.iter().find_map(|e| e.show_media_ctrls.as_deref()))
            .is_none_or(|c| c.val.unwrap_or(true));
        Self {
            stated: true,
            kind,
            looping: show.loop_.unwrap_or(false),
            narrations: show.show_narration.unwrap_or(false),
            animations: show.show_animation.unwrap_or(true),
            use_timings: show.use_timings.unwrap_or(true),
            media_controls,
            slides,
        }
    }
}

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
        let setup = ShowSetup::of(deck);
        let show = deck
            .presentation_properties
            .as_ref()
            .and_then(|p| p.show_pr.as_deref());
        let laser = show
            .and_then(|s| s.ext_lst.as_deref())
            .and_then(|l| l.ext.iter().find_map(|e| e.laser_clr.as_deref()))
            .cloned();
        // ECMA-376 pml.xsd, CT_ShowInfoBrowse: showScrollbar defaults to true.
        let scrollbar = match show.and_then(|s| s.choice.as_ref()) {
            Some(p::ShowPropertiesChoiceChoice::Browse(b)) => b.show_scrollbar.unwrap_or(true),
            _ => true,
        };
        Self {
            pen: show.and_then(|s| s.pen_clr.as_deref()).cloned(),
            laser,
            scrollbar,
            media_controls: setup.media_controls,
            narrations: setup.narrations,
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
