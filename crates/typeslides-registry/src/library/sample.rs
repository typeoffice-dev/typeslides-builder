//! The sample calls the conformance checks and the previews call a design with
//! (`docs/design/component-model.md`, conformance checks): made from a [`Subject`], every role
//! holds a marker of its own (a unique string, number or color) or, for a person to read, its
//! text.

use std::collections::{BTreeMap, BTreeSet};

use super::subject::{Accepted, COLUMNS, Insert, SampleRole, SampleSetting, Subject};
use crate::Registry;
use crate::contract::{ComponentContract, DESIGN_PROP, DesignMeta, RoleKind};
use crate::plan::Relation;
use typecore_registry::node::{Child, Node, Prop};

impl Subject {
    /// A call of the subject's design holding what `spec` says, as the node an author's call
    /// evaluates to: the `design` prop, the roles, and the settings every design takes at
    /// their defaults, or, for an example, those its contract's insert states with the size
    /// it states. Why none, where the contract has a role no sample value fits.
    pub fn sample_call(&self, spec: &SampleSpec) -> Result<Node, String> {
        let example = spec.values == SampleValues::Example;
        let items = |r: &SampleRole| self.items(r, spec);
        let wants = |r: &SampleRole| match &spec.roles {
            SampleRoles::All => true,
            SampleRoles::Required => false,
            SampleRoles::Named(names) => names.contains(&r.name),
        };
        let sample = self.sample_with(&wants, &items, Some(spec))?;
        let mut call = Node::new(self.component.as_str())
            .keyed("sample")
            .prop(DESIGN_PROP, Prop::String(self.design.clone()));
        if example {
            for (name, size) in [
                ("width", &self.insert.width),
                ("height", &self.insert.height),
            ] {
                if let Some(size) = size {
                    call = call.prop(name, Prop::String(size.clone()));
                }
            }
        }
        for (name, value) in sample.props {
            call = call.prop(&name, value);
        }
        for child in sample.children {
            call = call.child(child);
        }
        Ok(call)
    }

    /// How many items the list `role` holds in a sample of `spec`.
    fn items(&self, role: &SampleRole, spec: &SampleSpec) -> usize {
        let least = role.min.map_or(1, |m| m as usize).max(1);
        let most = role.max.map(|m| m as usize);
        // An example is a call its design draws whole.
        let drawn = self
            .limit(role)
            .filter(|_| spec.values == SampleValues::Example);
        let most = most.into_iter().chain(drawn).min().unwrap_or(usize::MAX);
        let asked = spec.items.unwrap_or_else(|| full_count(role));
        asked.clamp(least, most.max(least))
    }

    /// Every text a sample of `spec` may hold: those of the subject's own roles and of the
    /// roles of the components it nests, for a caller to read from the components' strings.
    pub fn sample_texts(&self, spec: &SampleSpec) -> Vec<SampleText> {
        let example = spec.values == SampleValues::Example;
        let mut out = Vec::new();
        let own = Shape::of(&self.parts(), example);
        for role in &self.roles {
            role_texts(role, &own, self.items(role, spec), &mut |role, numbered| {
                out.push(SampleText {
                    component: self.component.clone(),
                    key: role.clone(),
                    role,
                    numbered,
                });
            });
        }
        for (tag, contract) in &self.accepted {
            let shape = Shape::of(&contract.parts(), example);
            for role in &contract.roles {
                role_texts(role, &shape, NESTED_ITEMS, &mut |role, numbered| {
                    out.push(SampleText {
                        component: tag.clone(),
                        key: format!("{tag}/{role}"),
                        role,
                        numbered,
                    });
                });
            }
        }
        out
    }

    fn parts(&self) -> Parts<'_> {
        Parts {
            roles: &self.roles,
            settings: &self.settings,
            insert: &self.insert,
            relations: &self.relations,
            limits: &self.limits,
        }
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
    /// always held) and, given `spec`, a call to read: each text role holds its text there,
    /// by role path, and the rest what the spec's values say.
    fn sample_with(
        &self,
        wants: &dyn Fn(&SampleRole) -> bool,
        count: &dyn Fn(&SampleRole) -> usize,
        spec: Option<&SampleSpec>,
    ) -> Result<Sample, String> {
        let mut s = Sample {
            props: BTreeMap::new(),
            children: Vec::new(),
            markers: Vec::new(),
            counter: 0,
            reading: spec.map(|spec| Reading {
                texts: spec.texts.clone(),
                within: None,
                example: spec.values == SampleValues::Example,
            }),
        };
        fill(
            &mut s,
            &self.parts(),
            &self.accepted,
            &mut vec![self.component.clone()],
            wants,
            count,
        )?;
        Ok(s)
    }
}

impl Accepted {
    fn parts(&self) -> Parts<'_> {
        Parts {
            roles: &self.roles,
            settings: &self.settings,
            insert: &self.insert,
            relations: &self.relations,
            limits: &[],
        }
    }
}

/// Gives `add` the role path of each text of the top-level role `role` in a sample of the shape
/// `shape` whose lists hold `items` items, with how many texts of its own it takes.
fn role_texts(role: &SampleRole, shape: &Shape, items: usize, add: &mut dyn FnMut(String, usize)) {
    let worded = |kind: RoleKind| {
        !matches!(
            kind,
            RoleKind::Component | RoleKind::Number | RoleKind::Picture
        )
    };
    match (role.kind, role.items.as_slice()) {
        (kind, _) if !worded(kind) => {}
        (RoleKind::List, named) if named.iter().any(|r| !r.name.is_empty()) => {
            for item in named.iter().filter(|r| worded(r.kind)) {
                add(format!("{}-{}", role.name, item.name), items);
            }
        }
        (RoleKind::List, _) => add(role.name.clone(), items),
        (RoleKind::Table, _) => add(role.name.clone(), shape.rows * shape.columns),
        (RoleKind::Chart, _) => add(role.name.clone(), shape.series),
        _ => add(role.name.clone(), 0),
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
    /// For a call a person reads (a preview, an insert) rather than the checks.
    reading: Option<Reading>,
}

/// What a sample a person reads holds in place of markers.
#[derive(Clone)]
struct Reading {
    /// The texts by role path ([`SampleSpec::texts`]).
    texts: BTreeMap<String, String>,
    /// The component whose roles are being filled, for one nested in a component role.
    within: Option<String>,
    /// Whether the values are an example's ([`SampleValues::Example`]).
    example: bool,
}

impl Reading {
    /// The text given for the role at `path`, for the list item or cell `item` of it where it
    /// is in one.
    fn given(&self, path: &str, item: Option<usize>) -> Option<&String> {
        let at = match &self.within {
            Some(tag) => format!("{tag}/{path}"),
            None => path.to_string(),
        };
        match item {
            Some(i) => self.texts.get(&format!("{at}.{}", i + 1)),
            None => self.texts.get(&at),
        }
    }

    /// The text of the role at `path`: the one given for its very item, else the one given for
    /// the role, else the role's name, the last two followed by the item's number.
    fn text(&self, path: &str, item: Option<usize>) -> String {
        if let Some(own) = item.and_then(|i| self.given(path, Some(i))) {
            return own.clone();
        }
        let base = self
            .given(path, None)
            .cloned()
            .unwrap_or_else(|| readable_name(path));
        match item {
            Some(i) => format!("{base} {}", i + 1),
            None => base,
        }
    }
}

/// The numbers an example's chart shows, a series after another.
const EXAMPLE_NUMBERS: [f64; 8] = [42.0, 58.0, 35.0, 67.0, 28.0, 51.0, 46.0, 39.0];

/// The columns and rows an example's table has, where the contract's insert states no columns.
const EXAMPLE_TABLE: (usize, usize) = (3, 3);

/// How many series an example's chart has, where its design draws no fewer.
const EXAMPLE_SERIES: usize = 2;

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

    /// Whether the sample is an example a call is started from.
    fn example(&self) -> bool {
        self.reading.as_ref().is_some_and(|r| r.example)
    }

    /// The state the role at `path` holds: the one its text names in an example, else its
    /// first.
    fn state(&self, role: &SampleRole, path: &str) -> Option<String> {
        self.reading
            .as_ref()
            .filter(|r| r.example)
            .and_then(|r| r.given(path, None))
            .filter(|state| role.states.contains(state))
            .or_else(|| role.states.first())
            .cloned()
    }

    /// The value of the role at `path` of the top-level role `top`, for the item or cell
    /// `item` of it: a text to read or an example's value where the sample is for a person,
    /// else a value of its own, which it is told by.
    fn marked(&mut self, kind: RoleKind, path: &str, top: &str, item: Option<usize>) -> Prop {
        let own = self.mark(kind);
        let (mark, value) = match (&self.reading, kind) {
            (Some(r), RoleKind::Text) => (Mark::Text(r.text(path, item)), None),
            (Some(r), RoleKind::Color) if r.example => match r.given(path, item) {
                Some(color) => (Mark::Color(color.clone()), None),
                None => (own, Some(accent())),
            },
            (Some(r), RoleKind::Number) if r.example => {
                let at = item.unwrap_or(0) % EXAMPLE_NUMBERS.len();
                (Mark::Number(EXAMPLE_NUMBERS[at]), None)
            }
            _ => (own, None),
        };
        let value = value.unwrap_or_else(|| mark_prop(&mark));
        self.markers.push(Marker {
            role: path.to_string(),
            top: top.to_string(),
            item,
            kind,
            mark,
        });
        value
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
    shape: Shape,
) -> Option<Prop> {
    Some(match (role.kind, item) {
        (RoleKind::State, _) => Prop::String(sample.state(role, path)?),
        // A number among the named roles of a list item is the item's place, which the
        // other lists of the call are indexed by (a lane, a step).
        (RoleKind::Number, Some(i)) if !role.name.is_empty() => Prop::Number(i as f64),
        // The numbers of an example's list count from one.
        (RoleKind::Number, Some(i)) if sample.example() => Prop::Number((i + 1) as f64),
        (RoleKind::List, _) => {
            let mut items = Vec::new();
            for i in 0..count {
                items.push(match role.items.as_slice() {
                    [plain] if plain.name.is_empty() => {
                        role_value(sample, plain, path, top, Some(i), count, shape)?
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
                                shape,
                            )?;
                            entry.insert(r.name.clone(), value);
                        }
                        Prop::Object(entry)
                    }
                });
            }
            Prop::List(items)
        }
        (RoleKind::Chart, _) => {
            // Each series of an example starts further along its numbers than the one before.
            let values_from = |series: usize, i: usize| series * 3 + i;
            Prop::List(
                (0..shape.series)
                    .map(|s| {
                        let of = |sample: &Sample, at: usize| sample.example().then_some(at);
                        let named = of(sample, s);
                        let name = sample.marked(RoleKind::Text, path, top, named);
                        let values = (0..count)
                            .map(|i| {
                                let at = of(sample, values_from(s, i));
                                sample.marked(RoleKind::Number, path, top, at)
                            })
                            .collect();
                        Prop::Object(BTreeMap::from([
                            ("name".to_string(), name),
                            ("values".to_string(), Prop::List(values)),
                        ]))
                    })
                    .collect(),
            )
        }
        (RoleKind::Table, _) => Prop::List(
            (0..shape.rows)
                .map(|row| {
                    Prop::List(
                        (0..shape.columns)
                            .map(|column| {
                                let cell = sample.example().then_some(row * shape.columns + column);
                                sample.marked(RoleKind::Text, path, top, cell)
                            })
                            .collect(),
                    )
                })
                .collect(),
        ),
        (kind, _) => sample.marked(kind, path, top, item),
    })
}

/// How large the chart and table roles of a sample are.
#[derive(Debug, Clone, Copy)]
struct Shape {
    series: usize,
    rows: usize,
    columns: usize,
}

impl Shape {
    /// The checks' samples hold one series and a table of two rows; an example's chart as many
    /// series as its design draws, up to [`EXAMPLE_SERIES`], and its table the columns its
    /// insert states, a list of them being the only list a setting of a table's contract takes.
    fn of(parts: &Parts<'_>, example: bool) -> Shape {
        if !example {
            return Shape {
                series: 1,
                rows: 2,
                columns: COLUMNS,
            };
        }
        let series = parts
            .roles
            .iter()
            .filter(|r| r.kind == RoleKind::Chart)
            .filter_map(|r| parts.limits.iter().find(|(name, _)| *name == r.name))
            .map(|(_, most)| *most as usize)
            .fold(EXAMPLE_SERIES, usize::min);
        let columns = parts.insert.settings.values().find_map(|v| match v {
            Prop::List(columns) => Some(columns.len()),
            _ => None,
        });
        Shape {
            series,
            rows: EXAMPLE_TABLE.1,
            columns: columns.unwrap_or(EXAMPLE_TABLE.0),
        }
    }
}

/// How many items the lists of a component nested in a component role hold.
const NESTED_ITEMS: usize = 3;

/// The most contracts a sample nests calls of, one inside another's component role: a
/// guard behind the cycle check, which the contract checks refuse first.
const NESTING: usize = 8;

/// What a sample of one contract is filled from.
struct Parts<'a> {
    roles: &'a [SampleRole],
    settings: &'a [SampleSetting],
    insert: &'a Insert,
    relations: &'a [Relation],
    /// The drawing design's lowered most counts, `(role, count)`.
    limits: &'a [(String, u32)],
}

/// The first accent of the deck's theme, which an example's color holds where nothing names
/// one.
fn accent() -> Prop {
    Prop::Object(BTreeMap::from([(
        "scheme".to_string(),
        Prop::String("accent1".into()),
    )]))
}

/// The items of a list with the first over the others: the least tree that shows what a
/// contract relating its units as parent and child is for.
fn under_the_first(list: Prop) -> Prop {
    let Prop::List(mut items) = list else {
        return list;
    };
    if items.len() < 2 {
        return Prop::List(items);
    }
    let below = items.split_off(1);
    Prop::List(
        items
            .into_iter()
            .map(|top| {
                Prop::Object(BTreeMap::from([
                    ("text".to_string(), top),
                    ("items".to_string(), Prop::List(below.clone())),
                ]))
            })
            .collect(),
    )
}

/// Fills `s` with the roles `wants` holds (a required role is always held) and every
/// setting at its sample value; an example states only the settings its contract's insert
/// states and those it requires. `chain` holds the contracts whose samples this one stands
/// inside, outermost first, ending with its own.
fn fill(
    s: &mut Sample,
    parts: &Parts<'_>,
    accepted: &BTreeMap<String, Accepted>,
    chain: &mut Vec<String>,
    wants: &dyn Fn(&SampleRole) -> bool,
    count: &dyn Fn(&SampleRole) -> usize,
) -> Result<(), String> {
    // The longest list gives the count every list of the sample takes, so a chart's values
    // follow its categories.
    let n = parts
        .roles
        .iter()
        .filter(|r| r.kind == RoleKind::List)
        .map(count)
        .max()
        .unwrap_or(4);
    let shape = Shape::of(parts, s.example());
    for role in parts.roles {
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
        let value = role_value(s, role, &role.name, &role.name, None, items, shape)
            .ok_or_else(|| format!("role {} takes no sample value", role.name))?;
        let value = if s.example() && role.nests && parts.relations.contains(&Relation::Parent) {
            under_the_first(value)
        } else {
            value
        };
        if role.children {
            let Prop::String(text) = value else {
                return Err(format!("role {} as children is not text", role.name));
            };
            s.children.push(Child::Text(text));
        } else {
            s.props.insert(role.name.clone(), value);
        }
    }
    for p in parts.settings {
        if s.example() {
            let value = match parts.insert.settings.get(&p.name) {
                Some(stated) => Some(stated.clone()),
                None if p.required && p.color => Some(accent()),
                None if p.required => p.value.clone()?,
                None => None,
            };
            if let Some(value) = value {
                s.props.insert(p.name.clone(), value);
            }
            continue;
        }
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
        reading: s.reading.clone().map(|r| Reading {
            within: Some(tag.clone()),
            ..r
        }),
    };
    chain.push(tag.clone());
    let filled = fill(
        &mut inner,
        &contract.parts(),
        accepted,
        chain,
        &|_| false,
        &|_| NESTED_ITEMS,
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

/// What the numbers, colors and settings of a sample call are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SampleValues {
    /// A value of its own for each number and color and every setting stated, so what a design
    /// draws of each is told apart.
    #[default]
    Apart,
    /// What a call an author goes on from holds: everyday numbers, the size and the settings
    /// the contract's insert states, and a value for each other setting it requires. Every
    /// setting it leaves out is the design's own.
    Example,
}

/// A text a sample call may hold ([`Subject::sample_texts`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleText {
    /// The component whose role it is, in whose strings `role-<role>`'s `.sample` gives it.
    pub component: String,
    /// The role path within the component (`title`, `items-text`).
    pub role: String,
    /// The key of the text in [`SampleSpec::texts`].
    pub key: String,
    /// How many texts of its own the role takes, one for each item, cell or series, each under
    /// the key and its number from 1 (`items.1`); 0 for a role with one text.
    pub numbered: usize,
}

/// What a sample call of a contract holds (`docs/design/component-model.md`, preview and
/// build check): the roles it states, how many items its lists hold, the text of its text
/// roles and what its other values are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SampleSpec {
    pub roles: SampleRoles,
    /// The count of every list, kept between the role's least and most count and, for an
    /// example, no more than its design draws; `None` is the role's most (four for a list with
    /// no most).
    pub items: Option<usize>,
    /// The text of a text role by role path (`title`, `items-text`); the caller reads it from
    /// the role's `.sample` message in the language it shows. A list item, a table cell or an
    /// example's series holds the text at its path and number (`items.1`, `rows.4`), else the
    /// role's text with the number after it; a role with no entry holds its own name. The
    /// roles of a component nested in a component role are under its name (`KpiTile/label`).
    pub texts: BTreeMap<String, String>,
    pub values: SampleValues,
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
    use crate::meta::PropGroup;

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

    fn example(component: &str, texts: &[(&str, &str)]) -> Node {
        let r = registry();
        let c = contract(component);
        let spec = SampleSpec {
            roles: SampleRoles::Required,
            texts: texts
                .iter()
                .map(|(path, text)| ((*path).to_string(), (*text).to_string()))
                .collect(),
            values: SampleValues::Example,
            ..SampleSpec::default()
        };
        r.sample_call(c, design(component, c.default_design), &spec)
            .expect("an example")
    }

    #[test]
    fn an_example_states_what_the_contract_requires_and_leaves_every_other_setting_out() {
        for c in registry().contracts() {
            let call = example(c.id, &[]);
            for p in c.settings {
                let stated = call.props.contains_key(p.name);
                let inserted = c.insert.settings.iter().any(|(name, _)| *name == p.name);
                let sized = (p.name == "width" && c.insert.width.is_some())
                    || (p.name == "height" && c.insert.height.is_some());
                assert_eq!(
                    stated,
                    p.group == PropGroup::Required || inserted || sized,
                    "{} {}: {:?}",
                    c.id,
                    p.name,
                    call.props
                );
            }
        }
    }

    #[test]
    fn an_examples_chart_holds_numbers_of_one_size_and_no_more_series_than_its_design_draws() {
        let series = |component: &str| {
            let call = example(
                component,
                &[("categories", "Quarter"), ("categories.2", "Q2")],
            );
            let Some(Prop::List(categories)) = call.props.get("categories") else {
                panic!("{component} has no categories: {:?}", call.props);
            };
            assert_eq!(categories.len(), 4);
            if component != "ScatterChart" {
                assert_eq!(categories[0], Prop::String("Quarter 1".into()));
                assert_eq!(categories[1], Prop::String("Q2".into()));
            }
            let Some(Prop::List(series)) = call.props.get("series") else {
                panic!("{component} has no series: {:?}", call.props);
            };
            for s in series {
                let Prop::Object(s) = s else {
                    panic!("a series is an object: {s:?}");
                };
                let Some(Prop::List(values)) = s.get("values") else {
                    panic!("a series has values: {s:?}");
                };
                assert_eq!(values.len(), 4);
                for v in values {
                    assert!(
                        matches!(v, Prop::Number(n) if (1.0..100.0).contains(n)),
                        "{v:?}"
                    );
                }
            }
            series.len()
        };
        assert_eq!(series("BarChart"), 2);
        assert_eq!(series("PieChart"), 1);
        assert_eq!(series("ScatterChart"), 2);
    }

    #[test]
    fn every_text_an_example_holds_is_told_with_how_many_it_takes() {
        let r = registry();
        let told = |component: &str, items: Option<usize>| -> Vec<(String, usize)> {
            let c = contract(component);
            let d = r.design(c.id, c.default_design).expect("default");
            let subject = Subject::of_library(&r, c, d).expect("a subject");
            subject
                .sample_texts(&SampleSpec {
                    items,
                    values: SampleValues::Example,
                    ..SampleSpec::default()
                })
                .into_iter()
                .map(|t| (t.key, t.numbered))
                .collect()
        };
        let has = |told: &[(String, usize)], key: &str, n: usize| {
            assert!(told.contains(&(key.to_string(), n)), "{key} {n}: {told:?}");
        };
        has(&told("ProcessSteps", Some(5)), "items", 5);
        has(&told("KeyMessage", None), "body", 0);
        has(&told("Lanes", None), "items-text", 4);
        let chart = told("BarChart", Some(3));
        has(&chart, "categories", 3);
        has(&chart, "series", 2);
        // The table's columns are those its insert states.
        has(&told("DataTable", None), "rows", 9);
        // A component role's texts are the accepted component's, under its name.
        let nested = told("ChartCommentary", None);
        has(&nested, "BarChart/categories", 3);
        has(&nested, "BarChart/series", 2);
    }

    #[test]
    fn a_list_with_no_most_holds_as_many_items_as_are_asked_for() {
        let r = registry();
        let count = |component: &str, role: &str, asked: usize| {
            let c = contract(component);
            let spec = SampleSpec {
                items: Some(asked),
                ..SampleSpec::default()
            };
            let call = r
                .sample_call(c, design(component, c.default_design), &spec)
                .expect("a sample");
            match call.props.get(role) {
                Some(Prop::List(items)) => items.len(),
                other => panic!("{component} {role}: {other:?}"),
            }
        };
        let most = |component: &str| {
            let c = contract(component);
            let of = |name: &str| c.roles.iter().find(|r| r.name == name).and_then(|r| r.max);
            of("items")
        };
        assert_eq!(most("ProcessSteps"), None);
        assert_eq!(count("ProcessSteps", "items", 9), 9);
        let four = most("Quadrant").expect("a quadrant has a most") as usize;
        assert_eq!(count("Quadrant", "items", four + 5), four);
    }

    #[test]
    fn an_example_of_parts_of_a_whole_stands_them_under_its_first_item() {
        let texts = [("items", "Part"), ("items.1", "Whole")];
        let call = example("Hierarchy", &texts);
        let part = |n: usize| Prop::String(format!("Part {n}"));
        let whole = Prop::Object(BTreeMap::from([
            ("text".to_string(), Prop::String("Whole".into())),
            ("items".to_string(), Prop::List((2..=4).map(part).collect())),
        ]));
        assert_eq!(call.props.get("items"), Some(&Prop::List(vec![whole])));
        // A list that relates nothing stays one, though its items could hold items.
        let list = example("BulletList", &texts);
        let Some(Prop::List(items)) = list.props.get("items") else {
            panic!("a list: {:?}", list.props);
        };
        assert_eq!(items.len(), 4);
    }

    #[test]
    fn an_examples_table_has_a_cell_for_every_column_its_insert_states() {
        let call = example("DataTable", &[("rows", "Cell")]);
        let (Some(Prop::List(columns)), Some(Prop::List(rows))) =
            (call.props.get("columns"), call.props.get("rows"))
        else {
            panic!("a table states its columns and rows: {:?}", call.props);
        };
        let mut n = 0;
        for row in rows {
            let Prop::List(cells) = row else {
                panic!("a row is a list: {row:?}");
            };
            assert_eq!(cells.len(), columns.len());
            for cell in cells {
                n += 1;
                assert_eq!(*cell, Prop::String(format!("Cell {n}")));
            }
        }
    }
}
