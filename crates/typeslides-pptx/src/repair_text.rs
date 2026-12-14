//! The text PowerPoint writes into what its repair makes again, in its interface language.
//!
//! The prompts and names of the placeholders of a slide layout or slide master it makes again,
//! and the default theme it gives a master, are in the language of the application, as PowerPoint
//! writes them. The caller names that language in [`Unlocking::language`](typecore_package::Unlocking::language); nothing here
//! reads the environment. The texts are resources, one Fluent-syntax file a language under
//! `strings/<tag>/repair.ftl` (each message keyed by a stable identifier), embedded and read once;
//! the theme is `strings/default-theme.xml` with the three messages of a language filled in.

use typecore_model::language::{Catalog, Language};
use typecore_package::RepairDate;

/// A language the repair's own text is provided in: the builder's [`Language`].
pub type RepairLanguage = Language;

static CATALOG: Catalog = Catalog::new(
    &[include_str!("../strings/en/repair.ftl")],
    &[include_str!("../strings/ko/repair.ftl")],
);

/// The repair's text in a language.
pub(crate) trait RepairText {
    /// The text of the message `key`; empty when the language holds none.
    fn text(self, key: &str) -> &'static str;

    /// `date` as PowerPoint writes the text of its date field in this language: the numbers of
    /// `date-format`, whose `{yyyy}`, `{yy}`, `{M}` and `{d}` stand for the year in four and
    /// two digits and the month and day without a leading zero.
    fn date_text(self, date: RepairDate) -> String;

    /// The theme PowerPoint gives a master it makes again, as a part's text: its default theme
    /// with the name and the two Latin faces of the language (the rest is the same in both).
    fn default_theme(self) -> String;

    /// The default theme of [`RepairText::default_theme`] named `name`.
    fn theme_named(self, name: &str) -> String;
}

impl RepairText for RepairLanguage {
    fn text(self, key: &str) -> &'static str {
        CATALOG.text(self, key).unwrap_or_default()
    }

    fn date_text(self, date: RepairDate) -> String {
        self.text("date-format")
            .replace("{yyyy}", &date.year.to_string())
            .replace("{yy}", &format!("{:02}", date.year.rem_euclid(100)))
            .replace("{M}", &date.month.to_string())
            .replace("{d}", &date.day.to_string())
    }

    fn default_theme(self) -> String {
        self.theme_named(self.text("theme-name"))
    }

    fn theme_named(self, name: &str) -> String {
        include_str!("../strings/default-theme.xml")
            .replace("{theme-name}", name)
            .replace("{theme-major-font}", self.text("theme-major-font"))
            .replace("{theme-minor-font}", self.text("theme-minor-font"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_is_written_as_the_languages_field_writes_it() {
        let date = RepairDate {
            year: 2026,
            month: 11,
            day: 2,
        };
        assert_eq!(RepairLanguage::Korean.date_text(date), "2026. 11. 2.");
        assert_eq!(RepairLanguage::English.date_text(date), "11/2/26");
    }

    #[test]
    fn every_language_holds_the_same_messages_and_a_theme_of_its_own() {
        let english = CATALOG.keys(RepairLanguage::English);
        assert!(!english.is_empty());
        for language in RepairLanguage::ALL {
            assert_eq!(CATALOG.keys(language), english, "{}", language.tag());
            assert!(
                CATALOG
                    .keys(language)
                    .iter()
                    .all(|k| !language.text(k).is_empty()),
                "{}",
                language.tag()
            );
            let theme = language.default_theme();
            assert!(
                theme.contains("<a:themeElements>") && !theme.contains("{theme-"),
                "{theme}"
            );
        }
        assert_ne!(
            RepairLanguage::English.default_theme(),
            RepairLanguage::Korean.default_theme()
        );
    }
}
