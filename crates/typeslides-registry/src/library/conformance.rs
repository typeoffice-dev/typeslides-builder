//! The conformance checks of a design (`docs/design/component-model.md`, conformance
//! checks): the design is expanded with a sample whose every role holds a marker of its own
//! (a unique string, number or color), and the tree it draws shows whether it draws every
//! role it must, draws no optional role it does not declare, draws each role as its kind,
//! draws as many items as its limits say, reads no prop outside its contract and design
//! settings, and writes no color that neither the theme nor a setting gives.
//!
//! The checks run the design's expansion on the whole sample, not on the props a call hands
//! it, so they measure what the design itself draws. A slide pattern's design is also held
//! to the placement rule (`design-placement`). The registry's tests run them on every
//! design of the library; a failure is reported as `library-invalid` with the check's name.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::sample::{Mark, Sample, full_count};
use super::subject::Subject;
use super::{Call, NATIVES, js};
use crate::Registry;
use crate::contract::{ComponentContract, DesignForm, DesignMeta, Level, RoleKind};
use typecore_registry::node::{Child, Node, Prop};
use typecore_registry::{Code, Diagnostic};

/// One conformance check, by the name the design gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum Check {
    /// A required or declared role is not drawn.
    RoleMissing,
    /// An optional role the design does not declare is drawn.
    RendersMismatch,
    /// A role is drawn as another kind of value.
    KindMismatch,
    /// A list draws another count of items than its limit.
    LimitInvalid,
    /// The design reads a prop neither the contract nor its design settings declare.
    PropExtra,
    /// The design writes a color neither the theme nor a setting gives.
    ColorLiteral,
    /// A slide pattern's design lays its body out other than in its area, or fills other
    /// placeholders than its contract names.
    Placement,
    /// The sample does not expand.
    Build,
}

impl Check {
    pub const ALL: &'static [Check] = &[
        Check::RoleMissing,
        Check::RendersMismatch,
        Check::KindMismatch,
        Check::LimitInvalid,
        Check::PropExtra,
        Check::ColorLiteral,
        Check::Placement,
        Check::Build,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Check::RoleMissing => "design-role-missing",
            Check::RendersMismatch => "design-renders-mismatch",
            Check::KindMismatch => "design-kind-mismatch",
            Check::LimitInvalid => "design-limit-invalid",
            Check::PropExtra => "design-prop-extra",
            Check::ColorLiteral => "design-color-literal",
            Check::Placement => "design-placement",
            Check::Build => "build",
        }
    }
}

/// A check a design fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub check: Check,
    pub message: String,
    /// The code of the diagnostic the failure is: the sample's authoring-profile build gave
    /// an error of this code. `None` for the failures the registry finds itself, which
    /// are `library-invalid` with the check's name.
    pub code: Option<Code>,
}

impl Failure {
    /// The failure as a diagnostic: the build's own code where the failure has one, else
    /// `library-invalid` with the check's name as the value found.
    pub fn diagnostic(&self, design: &DesignMeta) -> Diagnostic {
        self.diagnostic_of(design.component, design.id)
    }

    /// [`diagnostic`](Self::diagnostic) for the design `design` of `component`, which may be
    /// a deck's.
    pub fn diagnostic_of(&self, component: &str, design: &str) -> Diagnostic {
        let message = format!("design {design} of {component}: {}", self.message);
        match self.code {
            Some(code) => Diagnostic::new(code, message),
            None => Diagnostic::new(Code::LibraryInvalid, message).actual(self.check.as_str()),
        }
    }
}

/// Where a marker was found in an expansion.
#[derive(Debug, Default, Clone)]
struct Found {
    /// As text a run or paragraph holds.
    text: bool,
    /// As a prop's value.
    prop: bool,
    /// The components it was found under.
    under: BTreeSet<String>,
}

fn matches(mark: &Mark, prop: &Prop) -> bool {
    match (mark, prop) {
        (Mark::Text(m), Prop::String(s)) => s.contains(m.as_str()),
        (Mark::Color(m), Prop::String(s)) => s.eq_ignore_ascii_case(m),
        (Mark::Number(m), Prop::Number(n)) => (m - n).abs() < 1e-9,
        (Mark::Number(m), Prop::String(s)) => *s == js::string(&Prop::Number(*m)),
        _ => false,
    }
}

fn search_prop(mark: &Mark, prop: &Prop, under: &[String], found: &mut Found) {
    if matches(mark, prop) {
        found.prop = true;
        found.under.extend(under.iter().cloned());
    }
    match prop {
        Prop::List(items) => items
            .iter()
            .for_each(|p| search_prop(mark, p, under, found)),
        Prop::Object(o) => o.values().for_each(|p| search_prop(mark, p, under, found)),
        _ => {}
    }
}

fn search(mark: &Mark, node: &Node, under: &mut Vec<String>, found: &mut Found) {
    under.push(node.component.clone());
    for p in node.props.values() {
        search_prop(mark, p, under, found);
    }
    for c in &node.children {
        match c {
            Child::Text(t) => {
                if matches(mark, &Prop::String(t.clone())) {
                    found.text = true;
                    found.under.extend(under.iter().cloned());
                }
            }
            Child::Node(n) => search(mark, n, under, found),
        }
    }
    under.pop();
}

fn found_in(mark: &Mark, tree: &Node) -> Option<Found> {
    let mut found = Found::default();
    search(mark, tree, &mut Vec::new(), &mut found);
    (found.text || found.prop).then_some(found)
}

/// Whether a marker found so is drawn as its kind.
fn as_kind(kind: RoleKind, found: &Found) -> bool {
    match kind {
        RoleKind::Text | RoleKind::Number | RoleKind::Date | RoleKind::State | RoleKind::List => {
            true
        }
        RoleKind::Color | RoleKind::Icon => found.prop,
        RoleKind::Picture => found.under.contains("Picture"),
        RoleKind::Chart => found.under.contains("Chart"),
        RoleKind::Table => found.under.contains("GraphicFrame") || found.under.contains("Table"),
        RoleKind::Component => true,
    }
}

/// Every `#RRGGBB` string an expansion writes.
fn colors(node: &Node, out: &mut BTreeSet<String>) {
    fn of(prop: &Prop, out: &mut BTreeSet<String>) {
        match prop {
            Prop::String(s) if is_hex(s) => {
                out.insert(s.to_ascii_uppercase());
            }
            Prop::List(items) => items.iter().for_each(|p| of(p, out)),
            Prop::Object(o) => o.values().for_each(|p| of(p, out)),
            _ => {}
        }
    }
    node.props.values().for_each(|p| of(p, out));
    for c in &node.children {
        if let Child::Node(n) = c {
            colors(n, out);
        }
    }
}

fn is_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn prop_colors(props: &BTreeMap<String, Prop>, out: &mut BTreeSet<String>) {
    let mut node = Node::new("Sample");
    node.props = props.clone();
    colors(&node, out);
}

/// What draws a design's sample for its checks: the props (the values designs' values laid
/// under) and the children of a call, to the tree the design drew and the props it read that
/// the contract and its design settings do not declare.
pub type Draw<'a> =
    dyn Fn(BTreeMap<String, Prop>, Vec<Child>) -> Result<(Node, Vec<String>), String> + 'a;

impl Registry {
    /// The checks `design` of `contract` fails; none for a design that conforms. A values
    /// design is checked through its base with its values laid under the sample. A tree design
    /// is drawn by the JSX runtime, which the registry does not run: it is checked with
    /// [`check_design_with`](Self::check_design_with) where the runtime runs
    /// (`typeslides_lang::check_tree_design`).
    pub fn check_design(&self, contract: &ComponentContract, design: &DesignMeta) -> Vec<Failure> {
        let tree = match self.drawing_chain(design, self.newest_pins()) {
            Ok((_, tree)) => tree,
            Err(message) => return vec![build(message)],
        };
        let DesignForm::Native { expansion } = tree.form else {
            return vec![build(
                "a tree design is drawn by the JSX runtime: check it with check_design_with".into(),
            )];
        };
        let Some((_, expand)) = NATIVES.iter().find(|(n, _)| *n == expansion) else {
            return vec![build(format!("names no expansion {expansion}"))];
        };
        let takes: Vec<&'static str> = contract
            .roles
            .iter()
            .filter(|r| !r.children)
            .map(|r| r.name)
            .chain(
                contract
                    .settings
                    .iter()
                    .chain(tree.settings)
                    .map(|s| s.name),
            )
            .collect();
        let draw = |props: BTreeMap<String, Prop>, children: Vec<Child>| {
            let undeclared = RefCell::new(Vec::new());
            // A diagram names its shapes from its key.
            let out = expand(Call {
                name: contract.id,
                key: Some("sample"),
                props,
                children: &children,
                declared: Some(takes.clone()),
                undeclared: &undeclared,
                palette: None,
                consulted: None,
                structure: None,
                here: None,
                reads: None,
            });
            out.map(|n| (n, undeclared.into_inner()))
        };
        self.check_design_with(contract, design, &draw)
    }

    /// The checks `design` of `contract` fails, its sample drawn by `draw`.
    pub fn check_design_with(
        &self,
        contract: &ComponentContract,
        design: &DesignMeta,
        draw: &Draw<'_>,
    ) -> Vec<Failure> {
        match Subject::of_library(self, contract, design) {
            Ok(subject) => self.check_subject(&subject, draw),
            Err(message) => vec![build(message)],
        }
    }

    /// The checks the design of `subject` fails, its sample drawn by `draw`: the one
    /// function the library's designs and a deck's designs are checked by.
    pub fn check_subject(&self, subject: &Subject, draw: &Draw<'_>) -> Vec<Failure> {
        let run = |s: &Sample| -> Result<(Node, Vec<String>), String> {
            let mut props = s.props.clone();
            for (name, value) in &subject.values {
                if !props.contains_key(name) {
                    props.insert(name.clone(), value.clone());
                }
            }
            draw(props, s.children.clone())
        };
        let mut failures = Vec::new();
        let full = match subject.sample(true, &full_count) {
            Ok(s) => s,
            Err(e) => return vec![build(e)],
        };
        let (tree_out, undeclared) = match run(&full) {
            Ok(t) => t,
            Err(e) => return vec![build(format!("the sample does not expand: {e}"))],
        };
        if !undeclared.is_empty() {
            failures.push(Failure {
                code: None,
                check: Check::PropExtra,
                message: format!("reads {undeclared:?}, which neither the contract nor its design settings declare"),
            });
        }
        if subject.level == Level::Slide {
            failures.extend(
                super::drawn::placement(subject.placeholders.as_ref(), &tree_out)
                    .into_iter()
                    .map(|message| Failure {
                        code: None,
                        check: Check::Placement,
                        message,
                    }),
            );
        }
        let mut drawn_items: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
        for m in &full.markers {
            let Some(role) = subject.role(&m.top) else {
                continue;
            };
            let found = found_in(&m.mark, &tree_out);
            match (&found, subject.draws(role)) {
                (None, true) if m.item.is_none() => failures.push(Failure {
                    code: None,
                    check: Check::RoleMissing,
                    message: format!("does not draw {}", m.role),
                }),
                (Some(_), false) => failures.push(Failure {
                    code: None,
                    check: Check::RendersMismatch,
                    message: format!("draws {}, which its renders do not declare", m.role),
                }),
                _ => {}
            }
            if let Some(f) = &found {
                if !as_kind(m.kind, f) {
                    failures.push(Failure {
                        code: None,
                        check: Check::KindMismatch,
                        message: format!(
                            "draws {} as another kind than {}",
                            m.role,
                            m.kind.as_str()
                        ),
                    });
                }
                if let Some(i) = m.item {
                    drawn_items.entry(m.top.as_str()).or_default().insert(i);
                }
            }
        }
        for role in subject
            .roles
            .iter()
            .filter(|r| r.kind == RoleKind::List && subject.draws(r))
        {
            let held = full_count(role);
            let wanted = subject.limit(role).map_or(held, |l| l.min(held));
            let drawn = drawn_items.get(role.name.as_str()).map_or(0, BTreeSet::len);
            if drawn != wanted {
                failures.push(Failure {
                    code: None,
                    check: if drawn == 0 {
                        Check::RoleMissing
                    } else {
                        Check::LimitInvalid
                    },
                    message: format!(
                        "draws {drawn} of {held} items of {}, its limit {wanted}",
                        role.name
                    ),
                });
            }
        }
        // The least count draws every item.
        if let Ok(least) = subject.sample(true, &|r| r.min.map_or(1, |m| m as usize).max(1))
            && let Ok((out, _)) = run(&least)
        {
            for role in subject
                .roles
                .iter()
                .filter(|r| r.kind == RoleKind::List && subject.draws(r))
            {
                let items: BTreeSet<usize> = least
                    .markers
                    .iter()
                    .filter(|m| m.top == role.name)
                    .filter(|m| found_in(&m.mark, &out).is_some())
                    .filter_map(|m| m.item)
                    .collect();
                let wanted = role.min.map_or(1, |m| m as usize).max(1);
                if least.markers.iter().any(|m| m.top == role.name) && items.len() != wanted {
                    failures.push(Failure {
                        code: None,
                        check: Check::LimitInvalid,
                        message: format!(
                            "draws {} of the least {wanted} items of {}",
                            items.len(),
                            role.name
                        ),
                    });
                }
            }
        }
        // A state draws as a choice among looks: a design that draws it draws two states
        // apart, and one that does not draws them alike.
        for role in subject.roles.iter().filter(|r| r.kind == RoleKind::State) {
            let trees: Vec<Option<Node>> = role
                .states
                .iter()
                .map(|state| {
                    let mut s = subject.sample(true, &full_count).ok()?;
                    s.props
                        .insert(role.name.clone(), Prop::String(state.clone()));
                    run(&s).ok().map(|(n, _)| n)
                })
                .collect();
            let differ = trees.windows(2).any(|w| w[0] != w[1]);
            match (subject.draws(role), differ) {
                (true, false) => failures.push(Failure {
                    code: None,
                    check: Check::RoleMissing,
                    message: format!("draws every state of {} alike", role.name),
                }),
                (false, true) => failures.push(Failure {
                    code: None,
                    check: Check::RendersMismatch,
                    message: format!(
                        "draws the states of {} apart, which its renders do not declare",
                        role.name
                    ),
                }),
                _ => {}
            }
        }
        let mut allowed = BTreeSet::new();
        prop_colors(&full.props, &mut allowed);
        for (_, value) in &subject.values {
            prop_colors(
                &BTreeMap::from([(String::new(), value.clone())]),
                &mut allowed,
            );
        }
        let mut written = BTreeSet::new();
        colors(&tree_out, &mut written);
        let literal: Vec<&String> = written.difference(&allowed).collect();
        if !literal.is_empty() {
            failures.push(Failure {
                code: None,
                check: Check::ColorLiteral,
                message: format!(
                    "writes {literal:?}, which neither a theme color nor a setting gives"
                ),
            });
        }
        failures
    }
}

fn build(message: String) -> Failure {
    Failure {
        code: None,
        check: Check::Build,
        message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PRESENTATION_COMPONENTS;
    use crate::contract::RoleMeta;

    fn registry() -> Registry {
        Registry::new(&PRESENTATION_COMPONENTS)
    }

    fn checks(failures: &[Failure]) -> BTreeSet<Check> {
        failures.iter().map(|f| f.check).collect()
    }

    #[test]
    fn every_native_design_of_the_library_conforms() {
        let r = registry();
        let mut checked = 0;
        let mut failed = Vec::new();
        for contract in r.contracts() {
            // A tree design is checked where the JSX runtime runs (typeslides-lang).
            for design in r.designs(contract.id).into_iter().filter(|d| {
                !matches!(
                    r.design_drawing(contract.id, d.id).map(|t| t.form),
                    Some(DesignForm::Tree { .. })
                )
            }) {
                let failures = r.check_design(contract, design);
                if !failures.is_empty() {
                    failed.push((contract.id, design.id, failures));
                }
                checked += 1;
            }
        }
        assert!(failed.is_empty(), "{failed:#?}");
        assert!(checked >= 25, "{checked} designs checked");
    }

    fn contract(id: &str) -> &'static ComponentContract {
        registry().contract(id).expect("the contract")
    }

    fn design(component: &str, id: &str) -> &'static DesignMeta {
        registry().design(component, id).expect("the design")
    }

    /// A copy of `contract` whose role `name` is changed by `change`.
    fn with_role(
        contract: &ComponentContract,
        name: &str,
        change: impl Fn(&mut RoleMeta),
    ) -> ComponentContract {
        let roles: Vec<RoleMeta> = contract
            .roles
            .iter()
            .map(|r| {
                let mut r = *r;
                if r.name == name {
                    change(&mut r);
                }
                r
            })
            .collect();
        ComponentContract {
            roles: Vec::leak(roles),
            ..*contract
        }
    }

    // The mistakes corpus of the checks: each broken record fails with its check, and the
    // record it was broken from passes.

    #[test]
    fn a_native_design_whose_role_kind_changed_fails_as_kind_mismatch() {
        let kpi = contract("KpiTile");
        let broken = with_role(kpi, "label", |r| r.kind = RoleKind::Color);
        let failures = registry().check_design(&broken, design("KpiTile", "basic"));
        assert_eq!(
            checks(&failures),
            BTreeSet::from([Check::KindMismatch]),
            "{failures:#?}"
        );
        assert!(
            registry()
                .check_design(kpi, design("KpiTile", "basic"))
                .is_empty()
        );
    }

    #[test]
    fn a_role_made_required_that_the_design_does_not_draw_fails_as_role_missing() {
        let kpi = contract("KpiTile");
        let broken = with_role(kpi, "delta", |r| r.required = true);
        let failures = registry().check_design(&broken, design("KpiTile", "headline"));
        assert!(
            checks(&failures).contains(&Check::RoleMissing),
            "{failures:#?}"
        );
        assert!(
            registry()
                .check_design(kpi, design("KpiTile", "headline"))
                .is_empty()
        );
    }

    #[test]
    fn a_design_that_draws_an_undeclared_role_fails_as_renders_mismatch() {
        let basic = design("KpiTile", "basic");
        let broken = DesignMeta {
            renders: &[],
            ..*basic
        };
        let failures = registry().check_design(contract("KpiTile"), &broken);
        assert_eq!(
            checks(&failures),
            BTreeSet::from([Check::RendersMismatch]),
            "{failures:#?}"
        );
    }

    #[test]
    fn a_design_that_declares_a_role_it_does_not_draw_fails_as_role_missing() {
        let headline = design("KpiTile", "headline");
        let broken = DesignMeta {
            renders: &["delta"],
            ..*headline
        };
        let failures = registry().check_design(contract("KpiTile"), &broken);
        assert_eq!(
            checks(&failures),
            BTreeSet::from([Check::RoleMissing]),
            "{failures:#?}"
        );
    }

    #[test]
    fn a_limit_the_design_does_not_keep_fails_as_limit_invalid() {
        let venn = design("Venn", "basic");
        let broken = DesignMeta {
            limits: &[("items", 2)],
            ..*venn
        };
        let failures = registry().check_design(contract("Venn"), &broken);
        assert_eq!(
            checks(&failures),
            BTreeSet::from([Check::LimitInvalid]),
            "{failures:#?}"
        );
        assert!(registry().check_design(contract("Venn"), venn).is_empty());
    }

    #[test]
    fn a_design_reading_an_undeclared_prop_fails_as_prop_extra() {
        let basic = design("KpiTile", "basic");
        // Without its design settings the expansion reads upColor and downColor undeclared.
        let broken = DesignMeta {
            settings: &[],
            ..*basic
        };
        let failures = registry().check_design(contract("KpiTile"), &broken);
        assert!(
            checks(&failures).contains(&Check::PropExtra),
            "{failures:#?}"
        );
    }

    #[test]
    fn a_color_no_setting_gives_fails_as_color_literal() {
        // Without its design settings the expansion falls back to its own change colors,
        // which neither the theme nor a setting gives, and reads the settings undeclared.
        let basic = design("KpiTile", "basic");
        let broken = DesignMeta {
            settings: &[],
            ..*basic
        };
        let failures = registry().check_design(contract("KpiTile"), &broken);
        assert_eq!(
            checks(&failures),
            BTreeSet::from([Check::PropExtra, Check::ColorLiteral]),
            "{failures:#?}"
        );
    }

    #[test]
    fn a_failure_travels_as_library_invalid_with_its_check() {
        let failure = Failure {
            code: None,
            check: Check::KindMismatch,
            message: "draws label as another kind than color".into(),
        };
        let d = failure.diagnostic(design("KpiTile", "basic"));
        assert_eq!(d.code, Code::LibraryInvalid);
        assert_eq!(d.actual.as_deref(), Some("design-kind-mismatch"));
    }
}
