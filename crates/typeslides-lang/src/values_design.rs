//! A design made of setting values (`docs/design/component-model.md`, 「디자인 레코드」): the
//! record of a values design of the deck, made of a design of a component and the settings
//! chosen over it. The values that design states itself stand under the new ones and the
//! record names the design that draws, so the new design keeps its look when the one it was
//! made of is changed.
//!
//! One edit: one file the deck did not have. No call of the deck names the new design yet, so
//! no slide changes.

use std::collections::BTreeMap;

use typecore_author::edit::is_identifier;
use typecore_lang::{QueryError, prop_json};
use typecore_registry::Prop;
use typeslides_registry::contract::files::{DesignFile, FormFile};
use typeslides_registry::contract::{DeckComponents, design_path};
use typeslides_registry::{Pins, Registry};

/// A design to make of the settings chosen over another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValuesDesign<'a> {
    pub component: &'a str,
    /// The design it is made of.
    pub design: &'a str,
    /// The settings chosen over it; one of no value ([`Prop::Null`]) takes out the value the
    /// design states, so a call keeps the component's own.
    pub settings: &'a BTreeMap<String, Prop>,
    /// The id a call names it by: an identifier.
    pub id: &'a str,
    /// The name shown for it.
    pub label: &'a str,
}

/// The record of a design, as the deck holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignRecord {
    pub file: String,
    pub text: String,
}

/// Whether a design of `component` may take the id `id`: none it has is told apart from it by
/// letter case alone, since a folder on some disks holds one file for both.
#[must_use]
pub fn design_id_free(
    registry: &Registry,
    components: &DeckComponents,
    component: &str,
    id: &str,
) -> bool {
    let id = id.to_lowercase();
    let taken = components.design_ids(registry, component);
    taken.iter().all(|t| t.to_lowercase() != id)
}

/// The record of the values design `made`, for a deck that declares `components` and builds the
/// library at `pins`.
///
/// # Errors
///
/// A component or a design there is none of, an id that is no identifier or that another
/// design of the component has, a setting neither the component nor the design that draws
/// takes, and a design that would state no value.
pub fn values_design(
    registry: &Registry,
    components: &DeckComponents,
    pins: &Pins,
    made: &ValuesDesign<'_>,
) -> Result<DesignRecord, QueryError> {
    let ValuesDesign { component, id, .. } = *made;
    let basis = registry
        .basis(components, pins, component, made.design)
        .map_err(QueryError::edit)?;
    if !is_identifier(id) {
        return Err(QueryError::edit(format!("`{id}` is not a design name")));
    }
    if !design_id_free(registry, components, component, id) {
        return Err(QueryError::edit(format!(
            "{component} has a design {id} already: a new design takes an id of its own"
        )));
    }
    if let Some(setting) = made.settings.keys().find(|s| !basis.has_setting(s)) {
        return Err(QueryError::edit(format!(
            "{component} has no setting {setting} that design {} takes",
            basis.base
        )));
    }
    let mut values = basis.values.clone();
    for (setting, value) in made.settings {
        match value {
            Prop::Null => values.remove(setting),
            value => values.insert(setting.clone(), prop_json(value)),
        };
    }
    if values.is_empty() {
        return Err(QueryError::edit(format!(
            "design {id} of {component} would state no value"
        )));
    }
    let stated: Vec<&str> = values.keys().map(String::as_str).collect();
    let record = DesignFile {
        schema: None,
        component: component.to_string(),
        id: id.to_string(),
        version: 1,
        label: Some(made.label.to_string()),
        requires_contract: basis.requires(registry, &stated),
        form: FormFile::Values {
            base: basis.base.clone(),
            values,
        },
        renders: Vec::new(),
        limits: BTreeMap::new(),
        settings: Vec::new(),
        layout_type: None,
        changes: None,
        replaces: Vec::new(),
    };
    let text =
        serde_json::to_string_pretty(&record).map_err(|e| QueryError::edit(e.to_string()))?;
    Ok(DesignRecord {
        file: design_path(component, id),
        text: format!("{text}\n"),
    })
}
