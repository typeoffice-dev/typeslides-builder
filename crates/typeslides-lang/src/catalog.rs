//! `search_components`, `search_patterns` and `typeslides catalog`: the deck's components found by
//! what they are for and the relations their contracts draw, and the slide patterns
//! (`docs/design/agent-authoring.md`, authoring guide, catalog, slide patterns).

use std::cmp::Reverse;
use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::Serialize;
use typeslides_registry::Registry;
use typeslides_registry::plan::{PatternIntent, Relation};
// The shared search is named as the deck's own, which narrows by the deck's relations, is.
use typecore_lang::search_components as core_search_components;
use typecore_lang::{ComponentHit, score, words};

use crate::DeckContext;
use crate::pattern_fit::{DeckFit, fit};
use crate::pattern_sources::{PatternOrigin, PatternSources, PatternView, RoleView};
use typecore_doc::Files;

/// The components that answer `query` best, best first, at most `limit` of them: the
/// authoring tier, or every tier where `all_tiers` is set, without the alias tags, whose
/// components answer for them; only the components that draw `relation`, where it is given
/// (`typecore_lang::search_components`).
pub fn search_components(
    registry: &Registry,
    query: &str,
    relation: Option<Relation>,
    all_tiers: bool,
    limit: usize,
) -> Vec<ComponentHit> {
    core_search_components(
        registry,
        query,
        relation.map(Relation::as_str),
        all_tiers,
        limit,
    )
}

/// A text file of `@typeslides/components/catalog`, by its path there: what `typeslides catalog
/// file --json` prints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CatalogFile {
    pub path: String,
    pub text: String,
}

/// One role of a slide pattern and how much of it fits: the most items of a list, the most
/// characters of a text, and a list item's roles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct PatternRole {
    pub name: String,
    pub kind: String,
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chars: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<PatternRole>,
    /// A component role: the components it takes as the call's child.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accepts: Vec<String>,
}

impl PatternRole {
    fn of(r: &RoleView) -> Self {
        PatternRole {
            name: r.name.clone(),
            kind: r.kind.as_str().to_string(),
            required: r.required,
            max: r.max,
            chars: r.chars,
            items: r.items.iter().map(PatternRole::of).collect(),
            accepts: r.accepts.clone(),
        }
    }
}

/// A slide pattern a search found: a contract of the slide level, the library's or the deck's
/// own (`docs/design/component-model.md`, 「슬라이드 패턴」).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct PatternHit {
    /// The pattern's tag, called once in a `Slide`.
    pub id: String,
    /// Whether the library or the deck declares it.
    pub origin: PatternOrigin,
    pub summary: String,
    pub intents: Vec<PatternIntent>,
    /// The `ST_SlideLayoutType` token of the default design's slide layout.
    pub layout: String,
    /// The placeholder types its designs fill.
    pub fills: Vec<String>,
    pub roles: Vec<PatternRole>,
    /// Its designs, the default first.
    pub designs: Vec<String>,
    /// Its example slide module in `@typeslides/components`; a deck pattern has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
    /// Its structured-output schema in `@typeslides/library`; a deck pattern has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub score: u32,
    /// The slide layout of the deck it is placed on and what its slots take there; present
    /// when the search was made against a deck ([`search_patterns_in`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deck: Option<DeckFit>,
}

fn intent_text(intent: PatternIntent) -> String {
    serde_json::to_value(intent)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn pattern_fields(p: &PatternView) -> Vec<(u32, BTreeSet<String>)> {
    let intents: String = p
        .intents
        .iter()
        .map(|i| intent_text(*i))
        .collect::<Vec<_>>()
        .join(" ");
    let roles: String = p
        .roles
        .iter()
        .flat_map(|r| [r.name.as_str(), r.kind.as_str()])
        .collect::<Vec<_>>()
        .join(" ");
    vec![
        (3, words(&p.id)),
        (2, words(&p.summary)),
        (2, words(&intents)),
        (2, words(&p.keywords.join(" "))),
        (1, words(&roles)),
    ]
}

/// The slide patterns of the library that answer `query` best, best first, at most `limit` of
/// them; only those tagged `intent` where it is given. An empty query lists every pattern
/// (with that tag) in the catalog's order.
pub fn search_patterns(
    query: &str,
    intent: Option<PatternIntent>,
    limit: usize,
) -> Vec<PatternHit> {
    found(&PatternSources::library(), query, intent, limit)
        .into_iter()
        .map(|(_, hit)| hit)
        .collect()
}

fn found(
    sources: &PatternSources<'_>,
    query: &str,
    intent: Option<PatternIntent>,
    limit: usize,
) -> Vec<(PatternView, PatternHit)> {
    let query = words(query);
    let mut hits: Vec<(PatternView, PatternHit)> = sources
        .views()
        .into_iter()
        .filter(|p| intent.is_none_or(|i| p.intents.contains(&i)))
        .filter_map(|p| {
            let score = score(&query, &pattern_fields(&p));
            (query.is_empty() || score > 0).then(|| {
                let hit = PatternHit {
                    id: p.id.clone(),
                    origin: p.origin,
                    summary: p.summary.clone(),
                    intents: p.intents.clone(),
                    layout: p.layout_type.clone().unwrap_or_default(),
                    fills: p.fills.clone(),
                    roles: p.roles.iter().map(PatternRole::of).collect(),
                    designs: p.designs.clone(),
                    example: (p.origin == PatternOrigin::Library)
                        .then(|| format!("catalog/examples/{}.tsx", p.id)),
                    schema: (p.origin == PatternOrigin::Library)
                        .then(|| format!("catalog/{}.schema.json", p.id)),
                    score,
                    deck: None,
                };
                (p, hit)
            })
        })
        .collect();
    // A stable sort keeps the catalog's order among equal scores.
    hits.sort_by_key(|(_, h)| Reverse(h.score));
    hits.truncate(limit);
    hits
}

/// [`search_patterns`] against a deck: the patterns of the library and the slide components of
/// the deck's own `components/` folder (`files`), each hit also saying where the deck places
/// the pattern and what its slots take on that slide layout ([`DeckFit`]).
pub fn search_patterns_in(
    context: &DeckContext,
    files: &Files,
    query: &str,
    intent: Option<PatternIntent>,
    limit: usize,
) -> Vec<PatternHit> {
    let sources = PatternSources::of_deck(Registry::shared(), files);
    found(&sources, query, intent, limit)
        .into_iter()
        .map(|(pattern, mut hit)| {
            hit.deck = Some(fit(context, &sources, &pattern, &pattern.default_design));
            hit
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_lang::{QueryError, allowed_children, get_component};
    use typeslides_registry::PRESENTATION_COMPONENTS;
    use typeslides_registry::contract::Level;

    #[test]
    fn a_component_is_found_by_what_it_is_for() {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        let hits = search_components(&registry, "bullet list", None, false, 5);
        assert_eq!(
            hits.first().map(|h| h.name.as_str()),
            Some("BulletList"),
            "{hits:#?}"
        );
        assert!(hits.iter().all(|h| h.tier == "authoring"), "{hits:#?}");
        // A primitive is found only when every tier is asked for.
        let shape = |all| {
            search_components(&registry, "preset geometry", None, all, 50)
                .iter()
                .any(|h| h.tier == "primitive")
        };
        assert!(!shape(false));
        assert!(shape(true));
    }

    #[test]
    fn a_query_that_matches_nothing_finds_nothing() {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        assert_eq!(
            search_components(&registry, "zzzz qqqq", None, true, 5),
            Vec::new()
        );
    }

    #[test]
    fn a_card_is_the_catalogs_card() {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        let first = get_component(&registry, "BulletList", 1).expect("a card");
        assert_eq!(first.page, 1);
        assert_eq!(first.content["name"], "BulletList");
        assert!(first.content.get("props").is_some(), "{first:#?}");
        assert!(matches!(
            get_component(&registry, "BuletList", 1),
            Err(QueryError::UnknownComponent { .. })
        ));
        assert!(matches!(
            get_component(&registry, "BulletList", first.pages + 1),
            Err(QueryError::NoPage { .. })
        ));
    }

    #[test]
    fn components_are_narrowed_by_the_relation_their_contract_draws() {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        let names = |relation| -> Vec<String> {
            search_components(&registry, "", Some(relation), false, 50)
                .into_iter()
                .map(|h| h.name)
                .collect()
        };
        assert_eq!(names(Relation::Overlap), ["Venn"]);
        assert_eq!(names(Relation::Order), ["Cycle", "Lanes", "ProcessSteps"]);
        // The search words of a contract find it, and an alias tag is not among the hits.
        let hits = search_components(&registry, "chevron funnel", None, false, 50);
        assert!(hits.iter().any(|h| h.name == "Pyramid"), "{hits:?}");
        assert!(!hits.iter().any(|h| h.name == "TaperedStack"), "{hits:?}");
    }

    #[test]
    fn patterns_are_found_by_words_and_narrowed_by_intent() {
        let all = search_patterns("", None, usize::MAX);
        let slides = Registry::new(&PRESENTATION_COMPONENTS)
            .contracts()
            .filter(|c| c.level == Level::Slide)
            .count();
        assert_eq!(all.len(), slides);
        assert!(slides >= 21, "{slides} slide patterns");
        let timeline = search_patterns("timeline of milestones", None, 3);
        assert_eq!(timeline.first().map(|p| p.id.as_str()), Some("Timeline"));
        let compared = search_patterns("", Some(PatternIntent::EqualComparison), usize::MAX);
        assert!(!compared.is_empty());
        assert!(
            compared
                .iter()
                .all(|p| p.intents.contains(&PatternIntent::EqualComparison)),
            "{compared:#?}"
        );
        assert!(compared.len() < all.len());
    }

    #[test]
    fn a_slide_takes_its_shapes_and_no_text() {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        let slide = allowed_children(&registry, "Slide").expect("Slide is a component");
        assert!(slide.children.iter().any(|c| c == "TextBox"), "{slide:?}");
        assert!(!slide.text);
        let run = allowed_children(&registry, "R").expect("R is a component");
        assert!(run.text, "{run:?}");
    }

    #[test]
    fn an_unknown_component_names_the_nearest_ones() {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        let Err(QueryError::UnknownComponent { nearest, .. }) =
            allowed_children(&registry, "TextBx")
        else {
            panic!("TextBx is not a component");
        };
        assert_eq!(nearest.first().map(String::as_str), Some("TextBox"));
    }
}
