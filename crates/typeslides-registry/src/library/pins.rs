//! The versions a deck pins (`docs/design/deck-inputs.md`, the versions of library
//! components): the `library` object of `.typeslides/config.json`. A key is a component
//! (`KpiTile`) for its contract or a component and a design (`KpiTile/headline`) for the
//! design; a value is the version, or `{ "team": "<library>", "version": <n> }` for a team
//! component, which the build does not read: it evaluates the deck's copy.
//!
//! A contract or design that is not pinned builds at version 1.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize};
use typecore_model::assets::DocumentFiles;

/// Where the deck config is among a deck's files.
pub const CONFIG: &str = ".typeslides/config.json";

/// The version pinned when a key is not pinned.
pub const UNPINNED: u32 = 1;

/// One pin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Pin {
    /// A library component's version.
    Version(u32),
    /// A team component's version, with the team library it came from.
    Team { team: String, version: u32 },
}

impl Pin {
    pub fn version(&self) -> u32 {
        match self {
            Pin::Version(v) | Pin::Team { version: v, .. } => *v,
        }
    }
}

/// The pins of a deck, by key, in key order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(transparent)]
pub struct Pins {
    entries: BTreeMap<String, Pin>,
}

/// The key that pins `component`'s contract.
pub fn contract_key(component: &str) -> String {
    component.to_string()
}

/// The key that pins `design` of `component`.
pub fn design_key(component: &str, design: &str) -> String {
    format!("{component}/{design}")
}

/// Why a `library` object is not a set of pins.
fn problem(key: &str, pin: &Pin) -> Option<String> {
    let mut parts = key.split('/');
    let (component, design, rest) = (parts.next(), parts.next(), parts.next());
    if component.is_none_or(str::is_empty) || design.is_some_and(str::is_empty) || rest.is_some() {
        return Some(format!(
            "`{key}` is no key of a pin: write `<component>` or `<component>/<design>`"
        ));
    }
    if pin.version() == 0 {
        return Some(format!("`{key}` pins version 0: versions start at 1"));
    }
    None
}

impl Pins {
    /// Pins from `(key, pin)` entries, or the first entry that is not one.
    pub fn from_entries(entries: impl IntoIterator<Item = (String, Pin)>) -> Result<Pins, String> {
        let mut out = BTreeMap::new();
        for (key, pin) in entries {
            if let Some(message) = problem(&key, &pin) {
                return Err(message);
            }
            out.insert(key, pin);
        }
        Ok(Pins { entries: out })
    }

    /// The pins of a deck as its files state them: none for a deck without a config, with no
    /// `library`, or whose config is not readable (the config's own reader reports that).
    pub fn of_files(files: &dyn DocumentFiles) -> Pins {
        files
            .read(CONFIG)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes.to_vec()).ok())
            .map(|text| Pins::of_config(&text))
            .unwrap_or_default()
    }

    /// The pins `config`, the text of a deck config, states: none when it has no `library` or
    /// is not readable.
    pub fn of_config(config: &str) -> Pins {
        serde_json::from_str::<serde_json::Value>(config)
            .ok()
            .and_then(|config| config.get("library").cloned())
            .and_then(|library| serde_json::from_value::<Pins>(library).ok())
            .unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Every pin, by key.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Pin)> {
        self.entries.iter().map(|(k, p)| (k.as_str(), p))
    }

    /// The pin of `key`.
    pub fn get(&self, key: &str) -> Option<&Pin> {
        self.entries.get(key)
    }

    /// The version `component`'s contract is pinned at, `None` when it is not pinned or is a
    /// team component.
    pub fn pinned_contract(&self, component: &str) -> Option<u32> {
        match self.entries.get(component)? {
            Pin::Version(v) => Some(*v),
            Pin::Team { .. } => None,
        }
    }

    /// The version `design` of `component` is pinned at, `None` when it is not pinned or is a
    /// team design.
    pub fn pinned_design(&self, component: &str, design: &str) -> Option<u32> {
        match self.entries.get(&design_key(component, design))? {
            Pin::Version(v) => Some(*v),
            Pin::Team { .. } => None,
        }
    }

    /// The version `component`'s contract builds at.
    pub fn contract(&self, component: &str) -> u32 {
        self.pinned_contract(component).unwrap_or(UNPINNED)
    }

    /// The version `design` of `component` builds at.
    pub fn design(&self, component: &str, design: &str) -> u32 {
        self.pinned_design(component, design).unwrap_or(UNPINNED)
    }

    /// The pins as the `library` object of a deck config, `{}` when there are none.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into())
    }

    /// The version a contract or design key builds at: its pin, or version 1.
    pub fn version_of(&self, key: &str) -> u32 {
        match self.entries.get(key) {
            Some(Pin::Version(v)) => *v,
            _ => UNPINNED,
        }
    }

    /// These pins with `key` pinned to `pin`.
    pub fn with(mut self, key: &str, pin: Pin) -> Pins {
        self.entries.insert(key.to_string(), pin);
        self
    }
}

impl<'de> Deserialize<'de> for Pins {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let entries = BTreeMap::<String, Pin>::deserialize(deserializer)?;
        Pins::from_entries(entries).map_err(de::Error::custom)
    }
}
