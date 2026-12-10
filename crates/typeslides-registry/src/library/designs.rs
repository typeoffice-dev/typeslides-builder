//! A call of a library contract's tag, or of an alias tag, resolved to the design that draws
//! it (`docs/design/component-model.md`, expansion and evaluation): the design its `design`
//! prop names, the contract's default design without one, the alias's own design for an
//! alias. A values design lays its values under the call's props and expands through its
//! base. The expansion is handed only what the design draws: the optional roles it does not
//! draw and the list items past its limits stay in the source as hidden content. A tree
//! design is run by the JSX runtime, which hands its function the same props and gives the
//! call what the function drew as its children.

use std::collections::BTreeMap;

use super::pins::Pins;
use super::{Expand, NATIVES};
use crate::Registry;
use crate::contract::{ComponentContract, DESIGN_PROP, DesignForm, DesignMeta};
use typecore_registry::node::{Node, Prop};
use typecore_registry::{Code, Diagnostic};

/// The design a call resolves to.
pub(crate) struct Chosen {
    pub contract: &'static ComponentContract,
    /// The design the call names.
    pub design: &'static DesignMeta,
    /// The design that draws it: `design` itself, or the base a values design rests on.
    pub tree: &'static DesignMeta,
    /// The values the values designs on the way lay under the call's props, nearest first.
    pub values: Vec<(&'static str, &'static str)>,
    /// The registry expansion of a native design; `None` for a tree design, which the JSX
    /// runtime drew as the call's children.
    pub expansion: Option<Expand>,
}

impl Chosen {
    /// The props this design takes: the roles written as props, the settings, `design` for a
    /// component tag, and the drawing design's settings.
    pub fn takes(&self, alias: bool) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = self
            .contract
            .roles
            .iter()
            .filter(|r| !r.children)
            .map(|r| r.name)
            .collect();
        out.extend(self.contract.settings.iter().map(|s| s.name));
        if !alias {
            out.push(DESIGN_PROP);
        }
        out.extend(self.tree.settings.iter().map(|s| s.name));
        out
    }

    /// The optional roles the design does not draw.
    pub fn hidden(&self) -> Vec<&'static str> {
        self.contract
            .roles
            .iter()
            .filter(|r| !r.required && !self.tree.renders.contains(&r.name))
            .map(|r| r.name)
            .collect()
    }

    /// The props handed to the expansion: `design` taken out, the roles the design does not
    /// draw taken out, each limited list cut to its limit, and the values designs' values
    /// laid under what the call states.
    pub fn handed(&self, mut props: BTreeMap<String, Prop>) -> BTreeMap<String, Prop> {
        props.remove(DESIGN_PROP);
        for role in self.hidden() {
            props.remove(role);
        }
        for (path, limit) in self.tree.limits {
            if let Some(Prop::List(items)) = props.get_mut(*path) {
                items.truncate(*limit as usize);
            }
        }
        for (name, json) in &self.values {
            if !props.contains_key(*name)
                && let Ok(value) = serde_json::from_str::<serde_json::Value>(json)
            {
                props.insert((*name).to_string(), super::raise::json_prop(&value));
            }
        }
        props
    }
}

impl Registry {
    /// The contract `id` at the version `pins` pin it to, version 1 when it is not pinned. A
    /// version the library does not hold reads as the newest it holds, so a deck that pins a
    /// newer version than this builder knows still builds, and `library-version-unknown`
    /// says why it may not draw as written.
    pub fn contract_pinned(&self, id: &str, pins: &Pins) -> Option<&'static ComponentContract> {
        let current = self.contract(id)?;
        Some(
            self.contract_version(id, pins.contract(id))
                .unwrap_or(current),
        )
    }

    /// Design `id` of `component` at the version `pins` pin it to, version 1 when it is not
    /// pinned; a version the library does not hold reads as the newest it holds.
    pub fn design_pinned(
        &self,
        component: &str,
        id: &str,
        pins: &Pins,
    ) -> Option<&'static DesignMeta> {
        let current = self.design(component, id)?;
        Some(
            self.design_version(component, id, pins.design(component, id))
                .unwrap_or(current),
        )
    }

    /// The design a call of a contract or alias tag resolves to; `None` for any other tag.
    /// The contract and the design are the versions `pins` pin them to. A design the contract
    /// does not have is `design-unknown`, its fix the default design; a design that needs a
    /// newer contract than the one pinned is `design-needs-contract`.
    pub(crate) fn chosen(
        &self,
        call: &Node,
        pins: &Pins,
    ) -> Option<Result<Chosen, Box<Diagnostic>>> {
        let (contract, named) = match self.alias(&call.component) {
            Some(alias) => (
                self.contract_pinned(alias.component, pins)?,
                Some(alias.design.to_string()),
            ),
            None => {
                let contract = self.contract_pinned(&call.component, pins)?;
                let named = match call.props.get(DESIGN_PROP) {
                    None | Some(Prop::Null) => None,
                    Some(Prop::String(s)) => Some(s.clone()),
                    Some(_) => {
                        return Some(Err(Box::new(
                            Diagnostic::new(
                                Code::ValueInvalid,
                                format!("<{}> takes its design by name", call.component),
                            )
                            .prop(DESIGN_PROP)
                            .at(call),
                        )));
                    }
                };
                (contract, named)
            }
        };
        let id = named.unwrap_or_else(|| contract.default_design.to_string());
        let Some(design) = self.design_pinned(contract.id, &id, pins) else {
            return Some(Err(Box::new(self.design_unknown(call, contract, &id))));
        };
        if design.requires_contract > contract.version {
            return Some(Err(Box::new(
                Diagnostic::new(
                    Code::DesignNeedsContract,
                    format!(
                        "design {} of {} needs contract version {}, and the deck pins version {}",
                        design.id, contract.id, design.requires_contract, contract.version
                    ),
                )
                .prop(DESIGN_PROP)
                .actual(contract.version.to_string())
                .expected([design.requires_contract.to_string()])
                .at(call),
            )));
        }
        Some(self.drawing(call, contract, design, pins))
    }

    /// `design-unknown` at `call`: the designs `contract` has, the default design first, which
    /// the fix writes in the prop's place.
    fn design_unknown(
        &self,
        call: &Node,
        contract: &'static ComponentContract,
        id: &str,
    ) -> Diagnostic {
        Diagnostic::new(
            Code::DesignUnknown,
            format!("{} has no design {id:?}", contract.id),
        )
        .prop(DESIGN_PROP)
        .actual(id)
        .expected(self.designs(contract.id).iter().map(|d| d.id))
        .at(call)
    }

    /// The design that draws `design`, through the bases of values designs.
    fn drawing(
        &self,
        call: &Node,
        contract: &'static ComponentContract,
        design: &'static DesignMeta,
        pins: &Pins,
    ) -> Result<Chosen, Box<Diagnostic>> {
        let refused = |message: String| {
            Box::new(
                Diagnostic::new(
                    Code::LibraryInvalid,
                    format!("<{}> {message}", call.component),
                )
                .at(call),
            )
        };
        let mut values = Vec::new();
        let mut at = design;
        for _ in 0..=self.designs(contract.id).len() {
            match at.form {
                DesignForm::Values { base, values: v } => {
                    values.extend(v.iter().copied());
                    at = self
                        .design_pinned(contract.id, base, pins)
                        .ok_or_else(|| refused(format!("design {} has no base {base}", at.id)))?;
                }
                DesignForm::Native { expansion } => {
                    let (_, expansion) = NATIVES
                        .iter()
                        .find(|(n, _)| *n == expansion)
                        .ok_or_else(|| refused(format!("design {} names no expansion", at.id)))?;
                    return Ok(Chosen {
                        contract,
                        design,
                        tree: at,
                        values,
                        expansion: Some(*expansion),
                    });
                }
                DesignForm::Tree { .. } => {
                    return Ok(Chosen {
                        contract,
                        design,
                        tree: at,
                        values,
                        expansion: None,
                    });
                }
            }
        }
        Err(refused(format!(
            "design {} has a cycle of bases",
            design.id
        )))
    }

    /// The props the versions after the chosen contract's and design's declare: the roles
    /// written as props, the settings and the drawing design's settings.
    pub(crate) fn props_of_newer_versions(&self, chosen: &Chosen) -> Vec<&'static str> {
        let mut out = Vec::new();
        for c in self
            .library
            .contracts
            .iter()
            .filter(|c| c.id == chosen.contract.id && c.version > chosen.contract.version)
        {
            out.extend(c.roles.iter().filter(|r| !r.children).map(|r| r.name));
            out.extend(c.settings.iter().map(|s| s.name));
        }
        for d in self.library.designs.iter().filter(|d| {
            d.component == chosen.tree.component
                && d.id == chosen.tree.id
                && d.version > chosen.tree.version
        }) {
            out.extend(d.settings.iter().map(|s| s.name));
        }
        out
    }

    /// Another design of the call's contract whose design settings hold `prop`.
    pub(crate) fn design_taking(&self, chosen: &Chosen, prop: &str) -> Option<&'static str> {
        self.designs(chosen.contract.id)
            .into_iter()
            .find(|d| d.id != chosen.tree.id && d.settings.iter().any(|s| s.name == prop))
            .map(|d| d.id)
    }

    /// What a call that expanded is told about its design: `design-alias` for an alias tag,
    /// with the component and design to write instead, and `design-content-hidden` for the
    /// roles and list items it states that its design does not draw.
    pub(crate) fn design_notes(&self, call: &Node, pins: &Pins) -> Vec<Diagnostic> {
        let Some(Ok(chosen)) = self.chosen(call, pins) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if let Some(alias) = self.alias(&call.component) {
            out.push(
                Diagnostic::new(
                    Code::DesignAlias,
                    format!(
                        "<{}> is {} drawn as {}: write <{} design=\"{}\">",
                        alias.tag, alias.component, alias.design, alias.component, alias.design
                    ),
                )
                .actual(alias.tag)
                .expected([alias.component, alias.design])
                .at(call),
            );
        }
        let hidden = self.hidden_of_with(call, chosen.contract, chosen.design, pins);
        if !hidden.is_empty() {
            out.push(
                Diagnostic::new(
                    Code::DesignContentHidden,
                    format!(
                        "design {} of {} does not draw {}; it stays in the source",
                        chosen.design.id,
                        chosen.contract.id,
                        hidden.join(", ")
                    ),
                )
                .expected(hidden)
                .at(call),
            );
        }
        out
    }

    /// The roles `call` states that `design` of `contract` does not draw, and the items of
    /// its lists past the design's limits (`items[4]`), in role order: the content that stays
    /// in the source and is not drawn.
    pub fn hidden_of(
        &self,
        call: &Node,
        contract: &ComponentContract,
        design: &'static DesignMeta,
    ) -> Vec<String> {
        self.hidden_of_with(call, contract, design, &Pins::default())
    }

    /// [`hidden_of`](Self::hidden_of) with the bases of a values design at the versions
    /// `pins` pin them to.
    pub fn hidden_of_with(
        &self,
        call: &Node,
        contract: &ComponentContract,
        design: &'static DesignMeta,
        pins: &Pins,
    ) -> Vec<String> {
        let tree = self.design_drawing_of(design, pins).unwrap_or(design);
        let mut out = Vec::new();
        for role in contract.roles {
            let Some(value) = call.props.get(role.name).filter(|p| **p != Prop::Null) else {
                continue;
            };
            if !role.required && !tree.renders.contains(&role.name) {
                out.push(role.name.to_string());
                continue;
            }
            if let (Prop::List(items), Some((_, limit))) =
                (value, tree.limits.iter().find(|(p, _)| *p == role.name))
            {
                out.extend((*limit as usize..items.len()).map(|i| format!("{}[{i}]", role.name)));
            }
        }
        out
    }

    /// The contract and design a call of a contract's tag or an alias tag draws through:
    /// the design its `design` prop names, the default without one, an alias's own; `None`
    /// for any other tag and for a design the contract does not have.
    pub fn call_design(
        &self,
        call: &Node,
    ) -> Option<(&'static ComponentContract, &'static DesignMeta)> {
        self.call_design_with(call, &Pins::default())
    }

    /// [`call_design`](Self::call_design) at the versions `pins` pin.
    pub fn call_design_with(
        &self,
        call: &Node,
        pins: &Pins,
    ) -> Option<(&'static ComponentContract, &'static DesignMeta)> {
        match self.chosen(call, pins)? {
            Ok(c) => Some((c.contract, c.design)),
            Err(_) => None,
        }
    }
}
