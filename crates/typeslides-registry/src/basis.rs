//! What a values design made from another design of a component rests on
//! (`docs/design/component-model.md`, 「디자인 레코드」): the design that draws, which the new
//! record names as its base, the values laid under a call on the way to it, and the settings
//! its own values may state.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::Registry;
use crate::contract::{ContractRef, DeckComponents, Drawn};
use crate::library::pins::{Pins, UNPINNED};

/// What a design is, seen from a values design made of it: a values design names a design that
/// draws, so one made of another values design rests on what draws that one.
#[derive(Debug, Clone)]
pub struct Basis<'a> {
    pub contract: ContractRef<'a>,
    /// The design that draws, by the id a record's `base` writes: the deck's own, one of a kit
    /// the deck holds (`"<kit>/<design>"`), or the library's.
    pub base: String,
    /// The values the design lays under a call: of a setting stated more than once on the way
    /// to the design that draws, the value nearest the design.
    pub values: BTreeMap<String, Value>,
    /// The settings of the design that draws, which a call takes beside the contract's.
    pub settings: Vec<&'a str>,
    /// The least contract version the design that draws takes.
    takes: u32,
}

impl Basis<'_> {
    /// Whether a value may be stated for `setting`: one of the contract's, or of the design
    /// that draws.
    #[must_use]
    pub fn has_setting(&self, setting: &str) -> bool {
        self.settings.contains(&setting) || self.contract.settings().contains(&setting)
    }

    /// The least version of the contract that has every one of `settings` and that the design
    /// that draws takes; a deck component has the one version it states.
    #[must_use]
    pub fn requires(&self, registry: &Registry, settings: &[&str]) -> u32 {
        let ContractRef::Library(newest) = self.contract else {
            return self.contract.version();
        };
        let holds = |version: &u32| {
            registry
                .contract_version(newest.id, *version)
                .is_some_and(|c| {
                    settings
                        .iter()
                        .all(|s| self.settings.contains(s) || c.setting(s).is_some())
                })
        };
        (self.takes.max(UNPINNED)..=newest.version)
            .find(holds)
            .unwrap_or(newest.version)
    }
}

impl Registry {
    /// What `design` of `component` is to a values design made of it, the library's designs at
    /// the versions `pins` pin them to.
    ///
    /// # Errors
    ///
    /// What there is none of: the component, the design, or the base of one on the way.
    pub fn basis<'a>(
        &self,
        deck: &'a DeckComponents,
        pins: &Pins,
        component: &str,
        design: &'a str,
    ) -> Result<Basis<'a>, String> {
        let contract = deck
            .contract_of(self, component)
            .ok_or_else(|| format!("there is no component {component}"))?;
        let mut values = BTreeMap::new();
        let library = match deck.drawing(self, component, design) {
            None => design,
            Some(drawing) => {
                let drawing = drawing?;
                for (setting, value) in drawing.values {
                    values
                        .entry(setting.to_owned())
                        .or_insert_with(|| value.clone());
                }
                match drawing.drawn {
                    Drawn::Library { design } => design,
                    Drawn::Tree { .. } => {
                        return Ok(Basis {
                            contract,
                            base: drawing.drawn_by.to_owned(),
                            values,
                            settings: drawing.settings,
                            takes: drawing.record.map_or(UNPINNED, |r| r.requires_contract),
                        });
                    }
                }
            }
        };
        let library = contract
            .library()
            .and_then(|c| self.design_pinned(c.id, library, pins))
            .ok_or_else(|| format!("{component} has no design {library}"))?;
        let (under, drawn) = self.drawing_chain(library, pins)?;
        for (setting, value) in under {
            let value = serde_json::from_str(value)
                .map_err(|e| format!("the value of {setting} in {}: {e}", library.id))?;
            values.entry(setting.to_owned()).or_insert(value);
        }
        Ok(Basis {
            contract,
            base: drawn.id.to_owned(),
            values,
            settings: drawn.settings.iter().map(|s| s.name).collect(),
            takes: drawn.requires_contract,
        })
    }
}
