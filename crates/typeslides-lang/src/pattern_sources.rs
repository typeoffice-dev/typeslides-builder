//! The slide patterns a query reads (`docs/design/component-model.md`, slide patterns): the
//! library's, from [`Registry::shared`], and the deck's own, the components of its
//! `components/` folder whose contract is of the slide level ([`DeckComponents`]). Both are read
//! into one [`PatternView`], so the search, the placement and the capacity of a pattern are
//! written once; the pairing of a pattern's roles with placeholders is read from its design
//! tree by one function ([`crate::pattern_roles`]) whichever kind of pattern it is.

use std::sync::Arc;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_model::assets::DocumentFiles;
use typeslides_registry::Registry;
use typeslides_registry::contract::files::{ContractFile, GroupName, RoleFile};
use typeslides_registry::contract::{
    ComponentContract, ContractRef, DeckComponents, DeckDesign, Drawn, Level, RoleKind, RoleMeta,
};
use typeslides_registry::meta::PropGroup;
use typeslides_registry::plan::PatternIntent;

use crate::pattern_roles::{RolePlaceholders, deck_role_placeholders, role_placeholders};
use typecore_lang::QueryError;

/// Where a slide pattern comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum PatternOrigin {
    /// `@typeslides/library`.
    Library,
    /// The deck's own `components/` folder.
    Deck,
}

/// A role of a pattern as the search and the placement read it, from a library contract or a
/// deck's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RoleView {
    pub name: String,
    pub kind: RoleKind,
    pub required: bool,
    /// The call writes the role as its children.
    pub children: bool,
    pub max: Option<u32>,
    pub chars: Option<u32>,
    pub items: Vec<RoleView>,
    pub accepts: Vec<String>,
}

impl RoleView {
    pub(crate) fn of_meta(r: &RoleMeta) -> RoleView {
        RoleView {
            name: r.name.to_string(),
            kind: r.kind,
            required: r.required,
            children: r.children,
            max: r.max,
            chars: r.chars,
            items: r.items.iter().map(RoleView::of_meta).collect(),
            accepts: r.accepts.iter().map(|a| (*a).to_string()).collect(),
        }
    }

    fn of_file(r: &RoleFile) -> RoleView {
        RoleView {
            name: r.name.clone(),
            kind: r.kind,
            required: r.required,
            children: r.children,
            max: r.max,
            chars: r.chars,
            items: r.items.iter().map(RoleView::of_file).collect(),
            accepts: r.accepts.clone(),
        }
    }
}

/// The roles of a contract, the library's or the deck's.
pub(crate) fn roles_of(contract: ContractRef<'_>) -> Vec<RoleView> {
    match contract {
        ContractRef::Library(c) => c.roles.iter().map(RoleView::of_meta).collect(),
        ContractRef::Deck(c) => c.roles.iter().map(RoleView::of_file).collect(),
    }
}

/// A slide pattern as the search and the placement read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PatternView {
    pub id: String,
    pub summary: String,
    pub intents: Vec<PatternIntent>,
    pub keywords: Vec<String>,
    pub roles: Vec<RoleView>,
    /// The settings its call has to state.
    pub required: Vec<String>,
    /// The placeholder types its designs fill (`placeholders.fills`).
    pub fills: Vec<String>,
    pub default_design: String,
    /// The slide layout type of the default design.
    pub layout_type: Option<String>,
    /// Its designs, the default first.
    pub designs: Vec<String>,
    pub origin: PatternOrigin,
}

impl PatternView {
    /// The pattern of a contract the library does not hold.
    #[cfg(test)]
    pub(crate) fn of_contract(c: &ComponentContract) -> PatternView {
        PatternView::of_library(Registry::shared(), None, c)
    }

    /// The role named `name`.
    pub(crate) fn role(&self, name: &str) -> Option<&RoleView> {
        self.roles.iter().find(|r| r.name == name)
    }

    fn of_library(
        registry: &Registry,
        deck: Option<&DeckComponents>,
        c: &ComponentContract,
    ) -> PatternView {
        PatternView {
            id: c.id.to_string(),
            summary: c.summary.to_string(),
            intents: c.intents.to_vec(),
            keywords: c.keywords.iter().map(|k| (*k).to_string()).collect(),
            roles: c.roles.iter().map(RoleView::of_meta).collect(),
            required: c
                .settings
                .iter()
                .filter(|p| p.group == PropGroup::Required)
                .map(|p| p.name.to_string())
                .collect(),
            fills: c
                .placeholders
                .map(|p| p.fills.iter().map(|f| (*f).to_string()).collect())
                .unwrap_or_default(),
            default_design: c.default_design.to_string(),
            layout_type: registry
                .design(c.id, c.default_design)
                .and_then(|d| d.layout_type)
                .map(str::to_string),
            // The designs a deck holds of the contract (a kit's copy among them) are offered
            // beside the library's.
            designs: match deck {
                Some(deck) => deck.design_ids(registry, c.id),
                None => registry
                    .designs(c.id)
                    .iter()
                    .map(|d| d.id.to_string())
                    .collect(),
            },
            origin: PatternOrigin::Library,
        }
    }

    fn of_deck(registry: &Registry, deck: &DeckComponents, c: &ContractFile) -> PatternView {
        PatternView {
            id: c.id.clone(),
            summary: c.summary.clone(),
            intents: c.intents.clone(),
            keywords: c.keywords.clone(),
            roles: c.roles.iter().map(RoleView::of_file).collect(),
            required: c
                .settings
                .iter()
                .filter(|p| p.group == Some(GroupName::Required))
                .map(|p| p.name.clone())
                .collect(),
            fills: c
                .placeholders
                .as_ref()
                .map(|p| p.fills.clone())
                .unwrap_or_default(),
            default_design: c.default_design.clone(),
            layout_type: deck
                .get(&c.id)
                .and_then(|f| f.designs.get(&c.default_design))
                .and_then(|d| d.record.layout_type.clone()),
            designs: deck.design_ids(registry, &c.id),
            origin: PatternOrigin::Deck,
        }
    }
}

/// The slide patterns of the library, and of a deck where its files are given.
pub(crate) struct PatternSources<'f> {
    registry: &'f Registry,
    deck: Option<(Arc<DeckComponents>, &'f dyn DocumentFiles)>,
}

impl<'f> PatternSources<'f> {
    /// The library's patterns alone.
    pub(crate) fn library() -> PatternSources<'static> {
        PatternSources {
            registry: Registry::shared(),
            deck: None,
        }
    }

    /// The library's patterns and the slide components of the deck of `files`. A deck pattern
    /// with the id of a library pattern is the one a call of that tag draws through, so it
    /// stands in the library's place.
    pub(crate) fn of_deck(
        registry: &'f Registry,
        files: &'f dyn DocumentFiles,
    ) -> PatternSources<'f> {
        PatternSources {
            registry,
            deck: Some((DeckComponents::of_files(registry, files), files)),
        }
    }

    fn deck_contracts(&self) -> impl Iterator<Item = &ContractFile> {
        self.deck
            .iter()
            .flat_map(|(deck, _)| deck.iter())
            .filter_map(|c| c.contract.as_ref())
            .filter(|c| c.level == Level::Slide)
    }

    /// The name of the role that holds the table of `component`, a component of the library or
    /// of the deck.
    pub(crate) fn table_role(&self, component: &str) -> Option<String> {
        let contract = match &self.deck {
            Some((deck, _)) => deck.contract_of(self.registry, component),
            None => self.registry.contract(component).map(ContractRef::Library),
        };
        let mut roles = roles_of(contract?).into_iter();
        roles
            .find(|r| r.kind == RoleKind::Table)
            .map(|table| table.name)
    }

    /// Every pattern: the library's in its order, then the deck's by tag.
    pub(crate) fn views(&self) -> Vec<PatternView> {
        let deck_ids: Vec<&str> = self.deck_contracts().map(|c| c.id.as_str()).collect();
        let mut out: Vec<PatternView> = self
            .registry
            .contracts()
            .filter(|c| c.level == Level::Slide && !deck_ids.contains(&c.id))
            .map(|c| {
                PatternView::of_library(self.registry, self.deck.as_ref().map(|(d, _)| &**d), c)
            })
            .collect();
        if let Some((deck, _)) = &self.deck {
            out.extend(
                self.deck_contracts()
                    .map(|c| PatternView::of_deck(self.registry, deck, c)),
            );
        }
        out
    }

    /// The pattern named `id`.
    pub(crate) fn view(&self, id: &str) -> Result<PatternView, QueryError> {
        let mut all = self.views();
        match all.iter().position(|p| p.id == id) {
            Some(at) => Ok(all.swap_remove(at)),
            None => Err(QueryError::edit(format!(
                "no slide pattern is named {id:?}: the patterns are {}",
                all.iter()
                    .map(|p| p.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))),
        }
    }

    /// The design of `pattern` named `design` (its default without one).
    pub(crate) fn design_of(
        &self,
        pattern: &PatternView,
        design: Option<&str>,
    ) -> Result<String, QueryError> {
        let id = design.unwrap_or(&pattern.default_design);
        if pattern.designs.iter().any(|d| d == id) {
            Ok(id.to_string())
        } else {
            Err(QueryError::edit(format!(
                "{} has no design {id:?}",
                pattern.id
            )))
        }
    }

    /// The deck's design `design` of the pattern, where the deck holds one.
    fn deck_design(&self, pattern: &PatternView, design: &str) -> Option<&DeckDesign> {
        self.deck.as_ref()?.0.get(&pattern.id)?.designs.get(design)
    }

    /// The slide layout type of `design` of `pattern`: a deck design states it, else the
    /// library design it draws through does.
    pub(crate) fn layout_type(
        &self,
        pattern: &PatternView,
        design: &str,
    ) -> Result<Option<String>, QueryError> {
        if let Some(own) = self.deck_design(pattern, design) {
            if own.record.layout_type.is_some() {
                return Ok(own.record.layout_type.clone());
            }
            let Some((deck, _)) = &self.deck else {
                return Ok(None);
            };
            return Ok(match deck.drawing(self.registry, &pattern.id, design) {
                Some(Ok(drawing)) => match drawing.drawn {
                    Drawn::Library { design: base } => self
                        .registry
                        .design(&pattern.id, base)
                        .and_then(|d| d.layout_type)
                        .map(str::to_string),
                    Drawn::Tree { .. } => drawing.record.and_then(|r| r.layout_type.clone()),
                },
                _ => None,
            });
        }
        self.registry
            .design(&pattern.id, design)
            .map(|d| d.layout_type.map(str::to_string))
            .ok_or_else(|| QueryError::edit(format!("{} has no design {design:?}", pattern.id)))
    }

    /// The placeholder each role of `design` of `pattern` fills, read from the design's tree.
    /// A design that does not draw pairs no role, so its slots keep the contract's capacity.
    pub(crate) fn pairing(&self, pattern: &PatternView, design: &str) -> Arc<RolePlaceholders> {
        match (&self.deck, self.deck_design(pattern, design)) {
            (Some((deck, files)), Some(_)) => {
                deck_role_placeholders(self.registry, deck, files, &pattern.id, design)
            }
            _ => self
                .registry
                .contract(&pattern.id)
                .zip(self.registry.design(&pattern.id, design))
                .and_then(|(c, d)| role_placeholders(self.registry, c, d).ok())
                .unwrap_or_default(),
        }
    }
}
