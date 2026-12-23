//! The text the command-line tool provides itself, as opposed to text a deck states: one
//! Fluent-syntax file per language and command under `strings/<tag>/`, each message keyed by
//! a stable identifier. The files are embedded and read once per language. A diagnostic
//! record's own `message` is for the agent that reads it and stays English; the tool's
//! headings, status words, option help and errors are the resources here.

use std::collections::HashMap;
use std::sync::OnceLock;

use typecore_model::language::Language as CatalogLanguage;

/// A language the tool's own text is provided in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Korean,
}

/// The messages of one language: key to text.
type Messages = HashMap<&'static str, &'static str>;

impl Language {
    /// Every language, for the check that each one holds every message.
    #[cfg(test)]
    pub const ALL: [Language; 2] = [Language::English, Language::Korean];

    /// The language a BCP 47 tag names (`ko`, `ko-KR`), or `None` for one the tool holds no
    /// text in.
    pub fn from_tag(tag: &str) -> Option<Self> {
        let primary = tag.split(['-', '_']).next()?.to_ascii_lowercase();
        match primary.as_str() {
            "en" => Some(Self::English),
            "ko" => Some(Self::Korean),
            _ => None,
        }
    }

    /// The same language for text a crate's catalog holds (a fix's title).
    pub fn of_catalog(self) -> CatalogLanguage {
        match self {
            Self::English => CatalogLanguage::English,
            Self::Korean => CatalogLanguage::Korean,
        }
    }

    /// The language `--ui-language` names among a command's arguments, English without one;
    /// the tag itself when the tool holds no text in it.
    pub fn of_args(args: &[String]) -> Result<Self, String> {
        match args.iter().position(|a| a == "--ui-language") {
            None => Ok(Self::default()),
            Some(at) => {
                let tag = args.get(at + 1).map_or("", String::as_str);
                Self::from_tag(tag).ok_or_else(|| tag.to_string())
            }
        }
    }

    /// The text of the message `key`, its `{name}` placeholders filled from `values`. A key
    /// the language lacks reads as the key itself, which the coverage test keeps from
    /// shipping.
    pub fn say(self, key: &str, values: &[(&str, &str)]) -> String {
        let mut text = self.messages().get(key).map_or(key, |t| *t).to_string();
        for (name, value) in values {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }

    /// Every message key of this language, sorted.
    #[cfg(test)]
    pub fn keys(self) -> Vec<&'static str> {
        let mut keys: Vec<_> = self.messages().keys().copied().collect();
        keys.sort_unstable();
        keys
    }

    fn messages(self) -> &'static Messages {
        static ENGLISH: OnceLock<Messages> = OnceLock::new();
        static KOREAN: OnceLock<Messages> = OnceLock::new();
        match self {
            Self::English => ENGLISH.get_or_init(|| {
                parse(&[
                    include_str!("../strings/en/batch.ftl"),
                    include_str!("../strings/en/edit.ftl"),
                    include_str!("../strings/en/kit.ftl"),
                    include_str!("../strings/en/migrate.ftl"),
                    include_str!("../strings/en/paginate.ftl"),
                    include_str!("../strings/en/render.ftl"),
                    include_str!("../strings/en/versions.ftl"),
                ])
            }),
            Self::Korean => KOREAN.get_or_init(|| {
                parse(&[
                    include_str!("../strings/ko/batch.ftl"),
                    include_str!("../strings/ko/edit.ftl"),
                    include_str!("../strings/ko/kit.ftl"),
                    include_str!("../strings/ko/migrate.ftl"),
                    include_str!("../strings/ko/paginate.ftl"),
                    include_str!("../strings/ko/render.ftl"),
                    include_str!("../strings/ko/versions.ftl"),
                ])
            }),
        }
    }
}

/// The messages of a language's resource files: one `key = text` per line, `#` lines and
/// blank lines skipped, the one space after `=` dropped and the rest of the text kept as
/// written. The files hold no other Fluent construct (no attribute, variable block or select).
fn parse(sources: &[&'static str]) -> Messages {
    sources
        .iter()
        .flat_map(|source| source.lines())
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(key, text)| (key.trim(), text.strip_prefix(' ').unwrap_or(text)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_names_its_language_whatever_the_region() {
        assert_eq!(Language::from_tag("ko-KR"), Some(Language::Korean));
        assert_eq!(Language::from_tag("en_GB"), Some(Language::English));
        assert_eq!(Language::from_tag("fr"), None);
    }

    #[test]
    fn every_language_holds_the_same_messages() {
        let english = Language::English.keys();
        assert!(english.len() > 40);
        for language in Language::ALL {
            assert_eq!(language.keys(), english, "{language:?}");
        }
    }

    #[test]
    fn every_language_fills_the_same_placeholders() {
        let names = |text: &str| -> Vec<String> {
            let mut out: Vec<String> = text
                .split('{')
                .skip(1)
                .filter_map(|rest| rest.split_once('}').map(|(name, _)| name.to_string()))
                .collect();
            out.sort();
            out
        };
        for key in Language::English.keys() {
            let english = Language::English.say(key, &[]);
            let korean = Language::Korean.say(key, &[]);
            assert_eq!(names(&english), names(&korean), "{key}");
        }
    }

    #[test]
    fn placeholders_are_filled_and_the_text_is_kept_as_written() {
        let text = Language::English.say(
            "batch-row",
            &[
                ("row", "3"),
                ("key", "A"),
                ("variant", "v"),
                ("status", "ok"),
            ],
        );
        assert_eq!(text, "row 3 A (v): ok");
        assert!(
            Language::English
                .say("batch-help-5", &[])
                .starts_with("  --check")
        );
    }
}
