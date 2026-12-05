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

/// The entry of a new deck.
const NEW_ENTRY: &str = r#"import { Presentation } from "@typeslides/components";
import { ExampleMaster } from "./masters/master";
import Cover from "./slides/cover";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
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
/// presentation it creates; the deck's default element names are written in it. Without one
/// the deck declares none.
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
            "<Presentation slideSize={{ width: \"33.867cm\", height: \"19.05cm\" }}>",
            &format!(
                "<Presentation\n    slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}\n    defaultTextStyle={{{{ defPPr: {{ defRPr: {{ lang: \"{tag}\" }} }} }}}}\n  >"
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
    use typecore_model::language::Language;
    use typeslides_doc::{DeckModel, ENTRY, build};
    use typeslides_model::names::deck_language;

    use super::*;

    fn entry(language: Option<&str>) -> String {
        let files = new_deck(language).expect("a new deck");
        String::from_utf8(files[ENTRY].clone()).expect("UTF-8")
    }

    /// Without a language the entry is written as it always was, byte for byte, and declares
    /// none.
    #[test]
    fn a_new_deck_without_a_language_declares_none() {
        assert_eq!(
            entry(None),
            "import { Presentation } from \"@typeslides/components\";\nimport { ExampleMaster } from \"./masters/master\";\nimport Cover from \"./slides/cover\";\n\nexport default (\n  <Presentation slideSize={{ width: \"33.867cm\", height: \"19.05cm\" }}>\n    <ExampleMaster />\n    <Cover />\n  </Presentation>\n);\n"
        );
        let built = build(&new_deck(None).expect("a new deck"), ENTRY, None).expect("builds");
        let deck_model = DeckModel::of(&built);
        assert!(deck_model.deck.presentation.default_text_style.is_none());
    }

    /// A language is declared as the deck's text language, which names its elements.
    #[test]
    fn a_new_deck_declares_the_language_it_is_made_in() {
        for (tag, language) in [("ko-KR", Language::Korean), ("en-US", Language::English)] {
            let files = new_deck(Some(tag)).expect("a new deck");
            assert!(entry(Some(tag)).contains(&format!("lang: \"{tag}\"")));
            let built = build(&files, ENTRY, None).expect("builds");
            let deck_model = DeckModel::of(&built);
            let lang = deck_model
                .deck
                .presentation
                .default_text_style
                .as_deref()
                .and_then(|s| s.def_p_pr.as_deref())
                .and_then(|p| p.def_r_pr.as_deref())
                .and_then(|r| r.lang.clone());
            assert_eq!(lang.as_deref(), Some(tag));
            assert_eq!(deck_language(&deck_model.deck), language);
        }
        assert!(matches!(
            new_deck(Some("korean language")),
            Err(QueryError::LanguageTag { .. })
        ));
    }
}
