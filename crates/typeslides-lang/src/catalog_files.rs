//! The files of `@typeslides/components/catalog` and `@typeslides/library/catalog`, by the
//! path a card, a pattern hit or the authoring guide names them with
//! (`docs/design/agent-authoring.md`, 「질의 경로」): an agent that has only `typeslides` reads a
//! pattern's example and schema, a card's example or the plan schema here. A new deck starts
//! from the master every example and pattern is built with.

use typecore_doc::Files;
use typeslides_doc::ENTRY;
use typeslides_registry::{Registry, presentation_library, presentation_package};
// The shared lookups are named as the deck's own, which read the presentation's catalog, are.
use typecore_lang::{CatalogFiles, QueryError};
use typecore_lang::{
    catalog_file as core_catalog_file, catalog_paths as core_catalog_paths,
    new_document as core_new_document,
};

include!(concat!(env!("OUT_DIR"), "/catalog_files.rs"));

/// The folder of the master the examples and the patterns share.
const SHARED: &str = "catalog/examples/_shared";

/// The entry of a new deck, which declares no language.
const NEW_ENTRY: &str = r#"import { Presentation } from "@typeslides/components";
import { ExampleMaster } from "./masters/master";
import { exampleTextLevels } from "./masters/theme";
import Cover from "./slides/cover";

export default (
  <Presentation
    slideSize={{ width: "33.867cm", height: "19.05cm" }}
    defaultTextStyle={exampleTextLevels}
  >
    <ExampleMaster />
    <Cover />
  </Presentation>
);
"#;

/// The one slide of a new deck: a title slide written as its elements, which an agent edits
/// in place.
const NEW_COVER: &str = r#"import { CenteredTitle, Slide, Subtitle } from "@typeslides/components";

export default function Cover() {
  return (
    <Slide layout="title" key="cover">
      <CenteredTitle>Quarterly business review</CenteredTitle>
      <Subtitle>Third quarter, 2026</Subtitle>
    </Slide>
  );
}
"#;

/// The presentation's catalog: the files of its two packages and a new deck.
pub struct SlidesCatalog;

impl CatalogFiles for SlidesCatalog {
    fn files(&self) -> &'static [(&'static str, &'static [u8])] {
        CATALOG_FILES
    }

    fn packages(&self) -> &'static [&'static str] {
        &[presentation_package!(), presentation_library!()]
    }

    fn new_document(&self, language: Option<&str>) -> Result<Files, QueryError> {
        new_deck_files(language)
    }
}

/// The path of every catalog file, sorted.
pub fn catalog_paths() -> Vec<&'static str> {
    core_catalog_paths(&SlidesCatalog)
}

/// The catalog file at `path` (`catalog/examples/Cover.tsx`, with or without the package
/// name before it): its path in the package and its bytes.
pub fn catalog_file(path: &str) -> Result<(&'static str, &'static [u8]), QueryError> {
    core_catalog_file(&SlidesCatalog, path)
}

/// The `.gitignore` of a new deck: the text measurements (`.typeslides/measures.json`, and
/// `.typeslides/measures/` for its variants) and the pagination cache (`.typeslides/paginate/`)
/// that typeslides keeps between runs, and the socket folder of a served watch (`.typeslides/watch/`).
pub const NEW_GITIGNORE: &str =
    ".typeslides/measures.json\n.typeslides/measures/\n.typeslides/paginate/\n.typeslides/watch/\n";

/// The files of a new deck: the `.gitignore` ([`NEW_GITIGNORE`]), the shared master and its
/// theme under `masters/`, a title slide as its one slide, and the entry that puts them in a
/// 16:9 presentation. Its slide layouts
/// are named after their type, so every pattern's example is a slide of it as it is.
///
/// `language`, a BCP 47 tag (`ko-KR`), is the language the deck declares for its text
/// (`p:defaultTextStyle/a:defPPr/a:defRPr@lang`), as PowerPoint declares its own language in a
/// presentation it creates; the deck's default element names are written in it. Without one the
/// deck declares none.
///
/// The deck states the text styles of its master and of its plain text whole: PowerPoint breaks a
/// Latin word at any character under a style a presentation leaves out.
///
/// # Errors
///
/// [`QueryError::LanguageTag`] for a `language` that is no language tag; what reading the
/// shared master's files refuses.
pub fn new_deck(language: Option<&str>) -> Result<Files, QueryError> {
    core_new_document(&SlidesCatalog, language)
}

/// The files of a new deck declaring `language`, a language tag the shared check read.
fn new_deck_files(language: Option<&str>) -> Result<Files, QueryError> {
    let entry = match language {
        None => NEW_ENTRY.to_string(),
        Some(tag) => NEW_ENTRY.replacen(
            "defaultTextStyle={exampleTextLevels}",
            &format!(
                "defaultTextStyle={{{{ defPPr: {{ defRPr: {{ lang: \"{tag}\" }} }}, ...exampleTextLevels }}}}"
            ),
            1,
        ),
    };
    let mut files = Files::new();
    for name in ["master.tsx", "theme.ts"] {
        let (_, bytes) = catalog_file(&format!("{SHARED}/{name}"))?;
        files.insert(format!("masters/{name}"), bytes.to_vec());
    }
    files.insert("slides/cover.tsx".into(), NEW_COVER.as_bytes().to_vec());
    files.insert(ENTRY.into(), entry.into_bytes());
    // What typeslides keeps in the folder between runs is the machine's, not the deck's.
    files.insert(".gitignore".into(), NEW_GITIGNORE.as_bytes().to_vec());
    // A new deck pins the newest versions of the library, so it builds what the library
    // draws now.
    files.insert(
        typeslides_registry::pins::CONFIG.into(),
        format!(
            "{{\n  \"library\": {}\n}}\n",
            Registry::shared()
                .newest_pins()
                .to_json()
                .replace('\n', "\n  ")
        )
        .into_bytes(),
    );
    Ok(files)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use typecore_model::language::Language;
    use typecore_model::schema::a;
    use typecore_ooxml::read_fragment;
    use typeslides_doc::{DeckModel, ENTRY, build};
    use typeslides_model::deck::Deck;
    use typeslides_model::names::deck_language;
    use typeslides_model::resolve::{body_style_levels, plain_levels, title_style_levels};

    use super::*;

    fn entry(language: Option<&str>) -> String {
        let files = new_deck(language).expect("a new deck");
        String::from_utf8(files[ENTRY].clone()).expect("UTF-8")
    }

    /// The model of a new deck made in `language`.
    fn made(language: Option<&str>) -> Arc<Deck> {
        let files = new_deck(language).expect("a new deck");
        let built = build(&files, ENTRY, None).expect("builds");
        Arc::clone(&DeckModel::of(&built).deck)
    }

    /// The language the default text style of `deck` declares.
    fn declared(deck: &Deck) -> Option<String> {
        let style = deck.presentation.default_text_style.as_deref()?;
        let run = style.def_p_pr.as_deref()?.def_r_pr.as_deref()?;
        run.lang.clone()
    }

    #[test]
    fn a_new_deck_without_a_language_declares_none() {
        assert_eq!(
            entry(None),
            "import { Presentation } from \"@typeslides/components\";\nimport { ExampleMaster } from \"./masters/master\";\nimport { exampleTextLevels } from \"./masters/theme\";\nimport Cover from \"./slides/cover\";\n\nexport default (\n  <Presentation\n    slideSize={{ width: \"33.867cm\", height: \"19.05cm\" }}\n    defaultTextStyle={exampleTextLevels}\n  >\n    <ExampleMaster />\n    <Cover />\n  </Presentation>\n);\n"
        );
        assert_eq!(declared(&made(None)), None);
    }

    /// A language is declared as the deck's text language, which names its elements.
    #[test]
    fn a_new_deck_declares_the_language_it_is_made_in() {
        for (tag, language) in [("ko-KR", Language::Korean), ("en-US", Language::English)] {
            assert!(entry(Some(tag)).contains(&format!("lang: \"{tag}\"")));
            let deck = made(Some(tag));
            assert_eq!(declared(&deck).as_deref(), Some(tag));
            assert_eq!(deck_language(&deck), language);
        }
        assert!(matches!(
            new_deck(Some("korean language")),
            Err(QueryError::LanguageTag { .. })
        ));
    }

    /// The text of a new deck stands in the styles PowerPoint draws a presentation without any
    /// in, but for a Latin word, which it keeps whole.
    #[test]
    fn a_new_deck_states_the_built_in_text_styles_with_whole_words() {
        let whole_words = |levels: String| -> a::TextListStyle {
            let levels = levels.replace("latinLnBrk=\"1\"", "latinLnBrk=\"0\"");
            let xml = format!(
                "<a:lstStyle xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\">{levels}</a:lstStyle>"
            );
            read_fragment(xml.as_bytes()).expect("a list style")
        };
        for language in [None, Some("ko-KR")] {
            let deck = made(language);
            let mut plain = deck
                .presentation
                .default_text_style
                .as_deref()
                .expect("a default text style")
                .clone();
            plain.def_p_pr = None;
            assert_eq!(plain, whole_words(plain_levels(1800, false)));
            let styles = deck.masters[0].master.tx_styles.as_deref();
            let styles = styles.expect("the master's text styles");
            assert_eq!(
                styles.title_style.as_deref(),
                Some(&whole_words(title_style_levels()))
            );
            assert_eq!(
                styles.body_style.as_deref(),
                Some(&whole_words(body_style_levels()))
            );
            assert_eq!(styles.other_style.as_deref(), Some(&plain));
        }
    }
}
