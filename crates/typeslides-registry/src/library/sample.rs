//! The sample calls the conformance checks and the previews call a design with
//! (`docs/design/component-model.md`, conformance checks): made from a [`Subject`], every role
//! holds a marker of its own (a unique string, number or color) or, for a person to read, its
//! text.

use std::collections::{BTreeMap, BTreeSet};

use super::subject::{Accepted, COLUMNS, SampleRole, SampleSetting, Subject};
use crate::Registry;
use crate::contract::{ComponentContract, DESIGN_PROP, DesignMeta, RoleKind};
use typecore_registry::node::{Child, Node, Prop};

impl Subject {
    /// A call of the subject's design holding what `spec` says, as the node an author's call
    /// evaluates to: the `design` prop, the roles and the settings every design takes at
    /// their defaults. Why none, where the contract has a role no sample value fits.
    pub fn sample_call(&self, spec: &SampleSpec) -> Result<Node, String> {
        let items = |r: &SampleRole| {
            let most = full_count(r);
            let least = r.min.map_or(1, |m| m as usize).max(1);
            spec.items.map_or(most, |n| n.clamp(least, most.max(least)))
        };
        let wants = |r: &SampleRole| match &spec.roles {
            SampleRoles::All => true,
            SampleRoles::Required => false,
            SampleRoles::Named(names) => names.contains(&r.name),
        };
        let sample = self.sample_with(&wants, &items, Some(&spec.texts))?;
        let mut call = Node::new(self.component.as_str())
            .keyed("sample")
            .prop(DESIGN_PROP, Prop::String(self.design.clone()));
        for (name, value) in sample.props {
            call = call.prop(&name, value);
        }
        for child in sample.children {
            call = call.child(child);
        }
        Ok(call)
    }

    /// The sample of the checks: every required role, every optional role when `optional` is
    /// set, each list of `count(role)` items, every setting at its sample value.
    pub(crate) fn sample(
        &self,
        optional: bool,
        count: &dyn Fn(&SampleRole) -> usize,
    ) -> Result<Sample, String> {
        self.sample_with(&|r| optional || r.required, count, None)
    }

    /// [`sample`](Self::sample) with the roles it holds chosen by `wants` (a required role is
    /// always held) and, given `texts`, a call to read: each text role holds its text there,
    /// by role path.
    fn sample_with(
        &self,
        wants: &dyn Fn(&SampleRole) -> bool,
        count: &dyn Fn(&SampleRole) -> usize,
        texts: Option<&BTreeMap<String, String>>,
    ) -> Result<Sample, String> {
        let mut s = Sample {
            props: BTreeMap::new(),
            children: Vec::new(),
            markers: Vec::new(),
            counter: 0,
            readable: texts.is_some(),
            texts: texts.cloned().unwrap_or_default(),
        };
        fill(
            &mut s,
            &self.roles,
            &self.settings,
            &self.accepted,
            &mut vec![self.component.clone()],
            wants,
            count,
        )?;
        Ok(s)
    }
}

/// How many items a list holds in the full sample: its most, or four for a list with no most.
pub(crate) fn full_count(role: &SampleRole) -> usize {
    role.max.map_or(4, |m| m as usize)
}

/// What a marker stands for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Mark {
    Text(String),
    Number(f64),
    Color(String),
}

#[derive(Debug, Clone)]
pub(crate) struct Marker {
    /// The role path (`items`, `items-text`).
    pub role: String,
    /// The top-level role.
    pub top: String,
    pub item: Option<usize>,
    pub kind: RoleKind,
    pub mark: Mark,
}

/// A sample call and the markers it holds.
pub(crate) struct Sample {
    pub props: BTreeMap<String, Prop>,
    pub children: Vec<Child>,
    pub markers: Vec<Marker>,
    counter: usize,
    /// A call for a person to read (a preview) rather than for the checks: a text role
    /// holds its text from `texts` or its own name, not a marker.
    readable: bool,
    texts: BTreeMap<String, String>,
}

impl Sample {
    fn next(&mut self) -> usize {
        self.counter += 1;
        self.counter
    }

    fn mark(&mut self, kind: RoleKind) -> Mark {
        let n = self.next();
        match kind {
            RoleKind::Number => Mark::Number(7000.0 + n as f64 * 7.0),
            RoleKind::Color => Mark::Color(format!("#C0{:02X}{:02X}", n % 256, (n * 37) % 256)),
            _ => Mark::Text(format!("sgmark{n}x")),
        }
    }
}

fn mark_prop(mark: &Mark) -> Prop {
    match mark {
        Mark::Text(s) | Mark::Color(s) => Prop::String(s.clone()),
        Mark::Number(n) => Prop::Number(*n),
    }
}

/// The words of a role path for a person: `items-text` as `Items text`.
fn readable_name(path: &str) -> String {
    let mut words = path.replace('-', " ");
    if let Some(first) = words.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    words
}

/// The value of one role in a sample: a marker by its kind, a list of `count` items, the
/// first state.
fn role_value(
    sample: &mut Sample,
    role: &SampleRole,
    path: &str,
    top: &str,
    item: Option<usize>,
    count: usize,
) -> Option<Prop> {
    let marked = |sample: &mut Sample, kind: RoleKind| {
        let mut mark = sample.mark(kind);
        if sample.readable && kind == RoleKind::Text {
            let base = sample
                .texts
                .get(path)
                .cloned()
                .unwrap_or_else(|| readable_name(path));
            mark = Mark::Text(match item {
                Some(i) => format!("{base} {}", i + 1),
                None => base,
            });
        }
        sample.markers.push(Marker {
            role: path.to_string(),
            top: top.to_string(),
            item,
            kind,
            mark: mark.clone(),
        });
        mark_prop(&mark)
    };
    Some(match role.kind {
        RoleKind::State => Prop::String(role.states.first()?.clone()),
        // A number among the named roles of a list item is the item's place, which the
        // other lists of the call are indexed by (a lane, a step).
        RoleKind::Number if !role.name.is_empty() && item.is_some() => {
            Prop::Number(item.unwrap_or(0) as f64)
        }
        RoleKind::List => {
            let mut items = Vec::new();
            for i in 0..count {
                items.push(match role.items.as_slice() {
                    [plain] if plain.name.is_empty() => {
                        role_value(sample, plain, path, top, Some(i), count)?
                    }
                    named => {
                        let mut entry = BTreeMap::new();
                        for r in named {
                            let value = role_value(
                                sample,
                                r,
                                &format!("{path}-{}", r.name),
                                top,
                                Some(i),
                                count,
                            )?;
                            entry.insert(r.name.clone(), value);
                        }
                        Prop::Object(entry)
                    }
                });
            }
            Prop::List(items)
        }
        RoleKind::Chart => {
            let name = marked(sample, RoleKind::Text);
            let values: Vec<Prop> = (0..count)
                .map(|_| marked(sample, RoleKind::Number))
                .collect();
            Prop::List(vec![Prop::Object(BTreeMap::from([
                ("name".to_string(), name),
                ("values".to_string(), Prop::List(values)),
            ]))])
        }
        RoleKind::Table => Prop::List(
            (0..2)
                .map(|_| {
                    Prop::List(
                        (0..COLUMNS)
                            .map(|_| marked(sample, RoleKind::Text))
                            .collect(),
                    )
                })
                .collect(),
        ),
        kind => marked(sample, kind),
    })
}

/// The most contracts a sample nests calls of, one inside another's component role: a
/// guard behind the cycle check, which the contract checks refuse first.
const NESTING: usize = 8;

/// Fills `s` with the roles `wants` holds (a required role is always held) and every
/// setting at its sample value. `chain` holds the contracts whose samples this one stands
/// inside, outermost first, ending with its own.
fn fill(
    s: &mut Sample,
    roles: &[SampleRole],
    settings: &[SampleSetting],
    accepted: &BTreeMap<String, Accepted>,
    chain: &mut Vec<String>,
    wants: &dyn Fn(&SampleRole) -> bool,
    count: &dyn Fn(&SampleRole) -> usize,
) -> Result<(), String> {
    // The longest list gives the count every list of the sample takes, so a chart's values
    // follow its categories.
    let n = roles
        .iter()
        .filter(|r| r.kind == RoleKind::List)
        .map(count)
        .max()
        .unwrap_or(4);
    for role in roles {
        if !role.required && !wants(role) {
            continue;
        }
        if role.kind == RoleKind::Component {
            let child = component_sample(s, role, accepted, chain)?;
            if !role.children {
                return Err(format!(
                    "component role {} is not written as children",
                    role.name
                ));
            }
            s.children.push(Child::from(child));
            continue;
        }
        let items = if role.kind == RoleKind::List {
            count(role)
        } else {
            n
        };
        let value = role_value(s, role, &role.name, &role.name, None, items)
            .ok_or_else(|| format!("role {} takes no sample value", role.name))?;
        if role.children {
            let Prop::String(text) = value else {
                return Err(format!("role {} as children is not text", role.name));
            };
            s.children.push(Child::Text(text));
        } else {
            s.props.insert(role.name.clone(), value);
        }
    }
    for p in settings {
        if p.color {
            let n = s.next();
            s.props.insert(
                p.name.clone(),
                Prop::String(format!("#A0{:02X}{:02X}", n % 256, (n * 53) % 256)),
            );
            continue;
        }
        if let Some(value) = p.value.clone()? {
            s.props.insert(p.name.clone(), value);
        }
    }
    Ok(())
}

/// The sample of a component role: a call of the first component it accepts with that
/// contract's required roles, whose first marker stands for the role. A contract the chain of
/// samples already stands inside, or a chain past [`NESTING`], has no sample: its calls would
/// nest without end.
fn component_sample(
    s: &mut Sample,
    role: &SampleRole,
    accepted: &BTreeMap<String, Accepted>,
    chain: &mut Vec<String>,
) -> Result<Node, String> {
    let tag = role
        .accepts
        .first()
        .ok_or_else(|| format!("component role {} accepts no component", role.name))?;
    if chain.contains(tag) {
        return Err(format!(
            "component role {} accepts {tag}, whose sample holds a call of itself: {} → {tag}",
            role.name,
            chain.join(" → ")
        ));
    }
    if chain.len() >= NESTING {
        return Err(format!(
            "component role {} nests calls {NESTING} contracts deep: {} → {tag}",
            role.name,
            chain.join(" → ")
        ));
    }
    let contract = accepted
        .get(tag)
        .ok_or_else(|| format!("component role {} accepts {tag}, no contract", role.name))?;
    let mut inner = Sample {
        props: BTreeMap::new(),
        children: Vec::new(),
        markers: Vec::new(),
        counter: s.counter,
        readable: s.readable,
        texts: BTreeMap::new(),
    };
    chain.push(tag.clone());
    let filled = fill(
        &mut inner,
        &contract.roles,
        &contract.settings,
        accepted,
        chain,
        &|_| false,
        &|_| 3,
    );
    chain.pop();
    filled?;
    s.counter = inner.counter;
    if let Some(first) = inner.markers.first() {
        s.markers.push(Marker {
            role: role.name.clone(),
            top: role.name.clone(),
            item: None,
            kind: RoleKind::Component,
            mark: first.mark.clone(),
        });
    }
    let mut node = Node::new(tag.as_str());
    node.props = inner.props;
    node.children = inner.children.into();
    Ok(node)
}

/// Which optional roles a sample call states.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SampleRoles {
    /// Every role of the contract.
    #[default]
    All,
    /// The required roles only.
    Required,
    /// The required roles and the optional roles named (their top-level names).
    Named(BTreeSet<String>),
}

/// What a sample call of a contract holds (`docs/design/component-model.md`, preview and
/// build check): the roles it states, how many items its lists hold and the text of its
/// text roles.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SampleSpec {
    pub roles: SampleRoles,
    /// The count of every list, kept between the role's least and most count; `None` is the
    /// role's most (four for a list with no most).
    pub items: Option<usize>,
    /// The text of a text role by role path (`title`, `items-text`); the caller reads it from
    /// the role's `.sample` message in the language it shows. A role with no entry holds its
    /// own name, and a list item the item's number after the text.
    pub texts: BTreeMap<String, String>,
}

impl Registry {
    /// A call of `contract` through `design` holding what `spec` says
    /// ([`Subject::sample_call`]).
    pub fn sample_call(
        &self,
        contract: &ComponentContract,
        design: &DesignMeta,
        spec: &SampleSpec,
    ) -> Result<Node, String> {
        Subject::of_library(self, contract, design)?.sample_call(spec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PRESENTATION_COMPONENTS;

    fn registry() -> Registry {
        Registry::new(&PRESENTATION_COMPONENTS)
    }

    fn contract(id: &str) -> &'static ComponentContract {
        registry().contract(id).expect("the contract")
    }

    fn design(component: &str, id: &str) -> &'static DesignMeta {
        registry().design(component, id).expect("the design")
    }

    fn prop_text(node: &Node, name: &str) -> Option<String> {
        match node.props.get(name) {
            Some(Prop::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    #[test]
    fn a_sample_call_names_its_design_and_holds_the_roles_the_spec_asks_for() {
        let r = registry();
        let kpi = contract("KpiTile");
        let headline = design("KpiTile", "headline");
        let full = r
            .sample_call(kpi, headline, &SampleSpec::default())
            .expect("a sample");
        assert_eq!(full.component, "KpiTile");
        assert_eq!(prop_text(&full, DESIGN_PROP).as_deref(), Some("headline"));
        assert!(full.props.contains_key("delta"), "{:?}", full.props);
        let required = r
            .sample_call(
                kpi,
                headline,
                &SampleSpec {
                    roles: SampleRoles::Required,
                    ..SampleSpec::default()
                },
            )
            .expect("a sample");
        assert!(
            !required.props.contains_key("delta"),
            "{:?}",
            required.props
        );
        assert!(required.props.contains_key("value"));
        let named = r
            .sample_call(
                kpi,
                headline,
                &SampleSpec {
                    roles: SampleRoles::Named(BTreeSet::from(["delta".to_string()])),
                    ..SampleSpec::default()
                },
            )
            .expect("a sample");
        assert!(named.props.contains_key("delta"));
    }

    #[test]
    fn a_sample_call_reads_as_text_a_person_can_read_and_takes_the_text_it_is_given() {
        let r = registry();
        let steps = contract("ProcessSteps");
        let basic = r.design(steps.id, steps.default_design).expect("default");
        let plain = r
            .sample_call(steps, basic, &SampleSpec::default())
            .expect("a sample");
        let shown = format!("{:?}", plain.props);
        assert!(!shown.contains("sgmark"), "{shown}");
        let texts = BTreeMap::from([("items".to_string(), "Plan".to_string())]);
        let given = r
            .sample_call(
                steps,
                basic,
                &SampleSpec {
                    texts,
                    items: Some(3),
                    ..SampleSpec::default()
                },
            )
            .expect("a sample");
        let shown = format!("{:?}", given.props);
        assert!(
            shown.contains("Plan 1") && shown.contains("Plan 3"),
            "{shown}"
        );
        assert!(!shown.contains("Plan 4"), "{shown}");
    }
}
