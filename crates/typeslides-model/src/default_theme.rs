//! PowerPoint's default theme: the theme of a slide master its repair makes again or an insert
//! adds, and of the notes master and the handout master their views write into a deck that has
//! none, whatever theme the deck's slide masters have (PowerPoint 16.114, measured).
//!
//! The theme's name and its two Latin faces are in the language of the application; everything
//! else is the same in every language. The words are resources under `strings/<tag>/theme.ftl`.

use typecore_model::language::{Catalog, Language};
use typecore_model::schema::a;
use typecore_ooxml::ReadError;

use crate::read_part;

static CATALOG: Catalog = Catalog::new(
    &[include_str!("../strings/en/theme.ftl")],
    &[include_str!("../strings/ko/theme.ftl")],
);

/// The default theme in `language` as the text of a theme part, named `name`, or as PowerPoint
/// names it in that language when none is given.
#[must_use]
pub fn default_theme_part(language: Language, name: Option<&str>) -> String {
    let word = |key: &str| CATALOG.text(language, key).unwrap_or_default();
    include_str!("default-theme.xml")
        .replace("{theme-major-font}", word("theme-major-font"))
        .replace("{theme-minor-font}", word("theme-minor-font"))
        .replace(
            "{theme-name}",
            &escaped(name.unwrap_or_else(|| word("theme-name"))),
        )
}

/// The default theme in `language`, under the name PowerPoint gives it there.
///
/// # Errors
///
/// a [`ReadError`] when the theme does not read back, which its own text never causes.
pub fn default_theme(language: Language) -> Result<a::OfficeStyleSheet, ReadError> {
    read_part(default_theme_part(language, None).as_bytes())
}

/// `text` as the text of an element or the value of an attribute.
pub(crate) fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_a_theme_of_its_own() {
        let english = CATALOG.keys(Language::English);
        assert!(!english.is_empty());
        for language in Language::ALL {
            assert_eq!(CATALOG.keys(language), english, "{}", language.tag());
            let part = default_theme_part(language, None);
            assert!(!part.contains("{theme-"), "{part}");
            let theme = default_theme(language).expect("reads back");
            assert_eq!(theme.name.as_deref(), CATALOG.text(language, "theme-name"));
            assert!(theme.theme_elements.is_some());
        }
        assert_ne!(
            default_theme_part(Language::English, None),
            default_theme_part(Language::Korean, None)
        );
    }

    #[test]
    fn a_name_is_written_as_the_value_of_an_attribute() {
        let part = default_theme_part(Language::English, Some("Q&A \"2026\""));
        let theme: a::OfficeStyleSheet = read_part(part.as_bytes()).expect("reads back");
        assert_eq!(theme.name.as_deref(), Some("Q&A \"2026\""));
    }
}
