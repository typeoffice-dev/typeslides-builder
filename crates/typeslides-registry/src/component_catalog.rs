//! The registry as the shared catalog queries read it ([`ComponentCatalog`]): its components'
//! records with their library contracts, the generated cards, and the accepted children.

use serde_json::{Map, Value};
use typecore_registry::catalog::{ComponentCatalog, ComponentEntry, ContractEntry};
use typecore_registry::queries::Accepted;

use crate::Registry;
use crate::emit::{CARD_CHARS, generated};
use crate::meta::Tier;

/// The generated file holding, by component and prop, the full entries a card folds.
const CARD_DETAILS: &str = "catalog/card-details.json";

impl ComponentCatalog for Registry {
    fn components(&self) -> Vec<ComponentEntry> {
        self.metas()
            .iter()
            .map(|m| ComponentEntry {
                name: m.name.to_string(),
                tier: m.tier.as_str(),
                authoring: m.tier == Tier::Authoring,
                category: m.category.as_str(),
                summary: m.summary.to_string(),
                use_when: m.guidance.map(|g| g.use_when),
                alias: m.alias_of.is_some(),
                contract: m
                    .contract
                    .and_then(|c| self.contract(c))
                    .map(|c| ContractEntry {
                        keywords: c.keywords.to_vec(),
                        gallery: c.gallery.as_str(),
                        relations: c.relations.iter().map(|r| r.as_str()).collect(),
                    }),
            })
            .collect()
    }

    fn card(&self, name: &str) -> Option<Value> {
        Registry::card(self, name)
    }

    fn card_details(&self, name: &str) -> Map<String, Value> {
        generated(self)
            .into_iter()
            .find(|(path, _)| path == CARD_DETAILS)
            .and_then(|(_, text)| serde_json::from_str::<Value>(&text).ok())
            .and_then(|mut all| all.get_mut(name).map(Value::take))
            .and_then(|v| match v {
                Value::Object(entries) => Some(entries),
                _ => None,
            })
            .unwrap_or_default()
    }

    fn card_chars(&self) -> usize {
        CARD_CHARS
    }

    fn children(&self, name: &str) -> Option<Accepted> {
        self.accepted(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PRESENTATION_COMPONENTS;

    /// Every registered component's view is what its record, its library contract, its card
    /// and its child rules say.
    #[test]
    fn every_component_is_viewed_as_its_record_says() {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        let metas = registry.metas();
        let entries = ComponentCatalog::components(&registry);
        assert_eq!(entries.len(), metas.len());
        for (entry, m) in entries.iter().zip(&metas) {
            assert_eq!(entry.name, m.name);
            assert_eq!(entry.tier, m.tier.as_str());
            assert_eq!(entry.authoring, m.tier == Tier::Authoring);
            assert_eq!(entry.category, m.category.as_str());
            assert_eq!(entry.summary, m.summary);
            assert_eq!(entry.use_when, m.guidance.map(|g| g.use_when));
            assert_eq!(entry.alias, m.alias_of.is_some());
            let contract = m.contract.and_then(|c| registry.contract(c));
            assert_eq!(entry.contract.is_some(), contract.is_some(), "{}", m.name);
            if let (Some(view), Some(c)) = (&entry.contract, contract) {
                assert_eq!(view.keywords, c.keywords);
                assert_eq!(view.gallery, c.gallery.as_str());
                let relations: Vec<&str> = c.relations.iter().map(|r| r.as_str()).collect();
                assert_eq!(view.relations, relations);
            }
            assert_eq!(
                ComponentCatalog::children(&registry, &m.name),
                registry.accepted(&m.name)
            );
            assert_eq!(
                ComponentCatalog::card(&registry, &m.name),
                Registry::card(&registry, &m.name)
            );
        }
        assert_eq!(
            ComponentCatalog::children(&registry, "NoSuchComponent"),
            None
        );
    }
}
