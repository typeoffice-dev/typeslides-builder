//! `--at <locator>` of `typeslides layout`, `typeslides describe` and `typeslides watch` (`docs/design/agent-authoring.md`,
//! 「요소 위치 지정자」): the element a locator a person copied from a viewer names, found in
//! the deck as it is now, with which of the locator's fields found it.

use crate::SlidesQueryError;
use schemars::JsonSchema;
use serde::Serialize;
use typecore_doc::Built;
use typeslides_doc::{DeckModel, DeckOrigin, Locator, LocatorError, element_text, locate, resolve};

use crate::{ElementReport, LayoutReport, SlideInfo};
use typecore_lang::QueryError;

/// What a locator found.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Located {
    /// The locator as it was given, read back to its text form.
    pub given: String,
    /// The locator of what was found, as the deck is now: the one to use from here on.
    pub found: String,
    /// The slide's number, from 1, and its key.
    pub slide: usize,
    pub key: String,
    /// What found the slide: `key-and-hash`, `hash` (the slide moved or its key changed),
    /// `key` or `number`.
    pub slide_by: String,
    /// Whether the slide's content is what it was when the locator was made; `None` for a
    /// locator stating no hash. False means the element may have changed since.
    pub same_content: Option<bool>,
    /// What found the element: `key`, `path`, `source`, `shape`, `name` or `location`; `None`
    /// for a locator that names a slide alone.
    pub element_by: Option<String>,
    /// The element's place in the slide's shape tree.
    pub location: Vec<usize>,
    /// The element's text, paragraphs one a line and a table's cells separated by tabs.
    pub text: Option<String>,
    /// The element's layout (`typeslides layout --at`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<ElementReport>,
    /// The slide's context (`typeslides describe --at`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<SlideInfo>,
}

/// The query error of a locator that is not one or names nothing.
fn locator(e: LocatorError) -> QueryError {
    SlidesQueryError::Locator {
        message: e.to_string(),
    }
    .error()
}

/// Reads the locator `text`.
///
/// # Errors
///
/// [`SlidesQueryError::Locator`] when it is not one.
pub fn read_locator(text: &str) -> Result<Locator, QueryError> {
    text.parse::<Locator>().map_err(locator)
}

/// What `locator` names in `built`, read from `origin`; the locator found is written in the
/// form of that origin, as a viewer copying from the deck writes it.
///
/// # Errors
///
/// [`SlidesQueryError::Locator`] when nothing matches.
pub fn located(
    built: &Built,
    locator: &Locator,
    origin: &DeckOrigin<'_>,
) -> Result<Located, QueryError> {
    let found = resolve(built, locator, origin).map_err(self::locator)?;
    let location = found
        .element
        .as_ref()
        .map(|(l, _)| l.clone())
        .unwrap_or_default();
    let now = locate(built, found.slide, &location, origin).unwrap_or_default();
    let deck_model = DeckModel::of(built);
    Ok(Located {
        given: locator.to_string(),
        found: now.to_string(),
        slide: found.slide + 1,
        key: deck_model.deck.slides[found.slide].key.clone(),
        slide_by: found.slide_by.as_str().to_string(),
        same_content: found.same_content,
        element_by: found
            .element
            .as_ref()
            .map(|(_, by)| by.as_str().to_string()),
        text: element_text(&deck_model.deck, found.slide, &location),
        location,
        layout: None,
        context: None,
    })
}

impl Located {
    /// With the element's entry of `report`.
    #[must_use]
    pub fn with_layout(mut self, report: &LayoutReport) -> Self {
        self.layout = report
            .slides
            .iter()
            .find(|s| s.key == self.key)
            .and_then(|s| s.elements.iter().find(|e| e.location == self.location))
            .cloned();
        self
    }

    /// With the slide's entry of `slides`.
    #[must_use]
    pub fn with_context(mut self, slides: &[SlideInfo]) -> Self {
        self.context = slides.iter().find(|s| s.key == self.key).cloned();
        self
    }
}
