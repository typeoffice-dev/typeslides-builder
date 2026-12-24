//! What the conformance checks read of a design and its contract
//! (`docs/design/component-model.md`, conformance checks): a [`Subject`], the roles, settings,
//! renders, limits and values of a design, read from the library's records or a deck's files.

use std::collections::{BTreeMap, BTreeSet};

use super::pins::Pins;
use super::raise::json_prop;
use crate::Registry;
use crate::contract::files::{GroupName, InsertFile, PropFile, RoleFile, TypeFile};
use crate::contract::{
    ComponentContract, DesignForm, DesignMeta, InsertMeta, Level, RoleKind, RoleMeta,
};
use crate::deck_components::{ContractRef, DeckComponents, Drawing, Drawn};
use crate::meta::{PropGroup, PropMeta, TsType};
use crate::plan::Relation;
use typecore_registry::node::Prop;

/// A role as the checks sample it: a library [`RoleMeta`] or a deck contract's [`RoleFile`].
#[derive(Debug, Clone, PartialEq)]
pub struct SampleRole {
    pub name: String,
    pub kind: RoleKind,
    pub required: bool,
    pub children: bool,
    /// The roles of a list item: one unnamed role for a plain item.
    pub items: Vec<SampleRole>,
    pub min: Option<u32>,
    pub max: Option<u32>,
    /// The states of a state role, in their order.
    pub states: Vec<String>,
    /// The components a component role accepts; its sample calls the first.
    pub accepts: Vec<String>,
    /// Whether an item of the list may hold items of its own.
    pub nests: bool,
}

/// The type of a list item that may hold items of its own.
const NESTING_ITEM: &str = "ListItem";

impl SampleRole {
    pub fn of_meta(r: &RoleMeta) -> SampleRole {
        SampleRole {
            name: r.name.to_string(),
            kind: r.kind,
            required: r.required,
            children: r.children,
            items: r.items.iter().map(SampleRole::of_meta).collect(),
            min: r.min,
            max: r.max,
            states: match r.prop.ts {
                TsType::Literals(values) => values.iter().map(|v| (*v).to_string()).collect(),
                _ => Vec::new(),
            },
            accepts: r.accepts.iter().map(|a| (*a).to_string()).collect(),
            nests: matches!(r.prop.ts, TsType::Array(item) if *item == TsType::Name(NESTING_ITEM)),
        }
    }

    pub fn of_file(r: &RoleFile) -> SampleRole {
        SampleRole {
            name: r.name.clone(),
            kind: r.kind,
            required: r.required,
            children: r.children,
            items: r.items.iter().map(SampleRole::of_file).collect(),
            min: r.min,
            max: r.max,
            states: match &r.ty {
                Some(TypeFile::Literals { literals }) => literals.clone(),
                _ => Vec::new(),
            },
            accepts: r.accepts.clone(),
            nests: matches!(
                &r.ty,
                Some(TypeFile::Array { array }) if **array == TypeFile::Name(NESTING_ITEM.into())
            ),
        }
    }
}

/// A setting as the checks sample it: a library [`PropMeta`] or a deck's [`PropFile`].
#[derive(Debug, Clone, PartialEq)]
pub struct SampleSetting {
    pub name: String,
    pub required: bool,
    /// Whether it takes a color: the sample holds a marker of its own there, so a color the
    /// design writes as a literal equal to the setting's default is told apart from it.
    pub color: bool,
    /// Its value in a sample: its default, else, for a required setting, a value of its type;
    /// `None` for an optional setting without a default, which a sample leaves out. Why none,
    /// where the default does not read or a required setting's type has no sample value.
    pub value: Result<Option<Prop>, String>,
}

impl SampleSetting {
    pub fn of_meta(p: &PropMeta) -> SampleSetting {
        let value = match p.default {
            Some(json) => serde_json::from_str::<serde_json::Value>(json)
                .map(|v| Some(json_prop(&v)))
                .map_err(|e| format!("setting {}: {e}", p.name)),
            None if p.group == PropGroup::Required => setting_value(&p.ts, COLUMNS)
                .map(Some)
                .ok_or_else(|| format!("required setting {} takes no sample value", p.name)),
            None => Ok(None),
        };
        SampleSetting {
            name: p.name.to_string(),
            required: p.group == PropGroup::Required,
            color: p.ts == TsType::Name("Color"),
            value,
        }
    }

    pub fn of_file(p: &PropFile) -> SampleSetting {
        let required = p.group == Some(GroupName::Required);
        let value = match &p.default {
            Some(v) => Ok(Some(json_prop(v))),
            None if required => file_setting_value(&p.ty, COLUMNS)
                .map(Some)
                .ok_or_else(|| format!("required setting {} takes no sample value", p.name)),
            None => Ok(None),
        };
        SampleSetting {
            name: p.name.clone(),
            required,
            color: p.ty == TypeFile::Name("Color".into()),
            value,
        }
    }
}

/// What a call inserted from a gallery states besides its design and its roles: a library
/// [`InsertMeta`] or a deck contract's [`InsertFile`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Insert {
    /// The size the block stands at, in each direction its content does not set.
    pub width: Option<String>,
    pub height: Option<String>,
    pub settings: BTreeMap<String, Prop>,
}

impl Insert {
    /// What `contract` states of an insert: nothing for a contract of the deck that states
    /// none.
    pub fn of_contract(contract: ContractRef<'_>) -> Insert {
        match contract {
            ContractRef::Deck(c) => c.insert.as_ref().map(Insert::of_file).unwrap_or_default(),
            ContractRef::Library(c) => Insert::of_meta(&c.insert),
        }
    }

    pub fn of_meta(i: &InsertMeta) -> Insert {
        Insert {
            width: i.width.map(str::to_string),
            height: i.height.map(str::to_string),
            settings: i
                .settings
                .iter()
                .filter_map(|(name, json)| {
                    let value = serde_json::from_str::<serde_json::Value>(json).ok()?;
                    Some(((*name).to_string(), json_prop(&value)))
                })
                .collect(),
        }
    }

    pub fn of_file(i: &InsertFile) -> Insert {
        Insert {
            width: i.width.clone(),
            height: i.height.clone(),
            settings: i
                .settings
                .iter()
                .map(|(name, value)| (name.clone(), json_prop(value)))
                .collect(),
        }
    }
}

/// What a slide pattern needs of its slide layout, as the placement check reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceholderNeeds {
    /// The placeholder types its designs fill, each as often as they fill it.
    pub fills: Vec<String>,
    /// The placeholder whose placed frame is the body area, `(type, idx)`.
    pub area: Option<(String, u32)>,
}

/// The contract a component role's sample calls, with what its sample holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Accepted {
    pub roles: Vec<SampleRole>,
    pub settings: Vec<SampleSetting>,
    pub insert: Insert,
    pub relations: Vec<Relation>,
}

impl Accepted {
    fn of_library(c: &ComponentContract) -> Accepted {
        Accepted {
            roles: c.roles.iter().map(SampleRole::of_meta).collect(),
            settings: c.settings.iter().map(SampleSetting::of_meta).collect(),
            insert: Insert::of_meta(&c.insert),
            relations: c.relations.to_vec(),
        }
    }

    fn of_contract(contract: ContractRef<'_>) -> Accepted {
        match contract {
            ContractRef::Deck(c) => Accepted {
                roles: c.roles.iter().map(SampleRole::of_file).collect(),
                settings: c.settings.iter().map(SampleSetting::of_file).collect(),
                insert: Insert::of_contract(contract),
                relations: c.relations.clone(),
            },
            ContractRef::Library(c) => Accepted::of_library(c),
        }
    }
}

/// What the conformance checks read of a design and its contract: the library's records
/// ([`Subject::of_library`]) or a deck's files ([`Subject::of_deck`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Subject {
    pub component: String,
    /// The design checked.
    pub design: String,
    pub level: Level,
    pub roles: Vec<SampleRole>,
    /// The contract's settings, then the drawing design's.
    pub settings: Vec<SampleSetting>,
    /// What a call inserted from a gallery states.
    pub insert: Insert,
    /// How the contract says its units relate.
    pub relations: Vec<Relation>,
    /// The optional roles the drawing design draws.
    pub renders: Vec<String>,
    /// The drawing design's lowered most counts, `(role, count)`.
    pub limits: Vec<(String, u32)>,
    /// The values the values designs on the way lay under a call, nearest first.
    pub values: Vec<(String, Prop)>,
    /// A slide pattern's placeholders; `None` for a block component.
    pub placeholders: Option<PlaceholderNeeds>,
    /// The contracts the component roles accept, at any depth, by tag: those `accepted`
    /// knew when the subject was made. A role whose first accepted tag is missing here has no
    /// sample.
    pub accepted: BTreeMap<String, Accepted>,
}

impl Subject {
    /// The subject of `design` of the library contract `contract`: a values design is
    /// checked through its base, with its values laid under the sample. Why none, where a
    /// base is no design.
    pub fn of_library(
        registry: &Registry,
        contract: &ComponentContract,
        design: &DesignMeta,
    ) -> Result<Subject, String> {
        let (values, tree) = registry.drawing_chain(design, registry.newest_pins())?;
        let Accepted {
            roles,
            mut settings,
            insert,
            relations,
        } = Accepted::of_library(contract);
        settings.extend(tree.settings.iter().map(SampleSetting::of_meta));
        let accepted = accepted_by(&roles, &|tag| {
            registry.contract(tag).map(Accepted::of_library)
        });
        Ok(Subject {
            component: contract.id.to_string(),
            design: design.id.to_string(),
            level: contract.level,
            roles,
            settings,
            insert,
            relations,
            renders: tree.renders.iter().map(|r| (*r).to_string()).collect(),
            limits: tree
                .limits
                .iter()
                .map(|(r, n)| ((*r).to_string(), *n))
                .collect(),
            values: values
                .iter()
                .filter_map(|(name, json)| {
                    serde_json::from_str::<serde_json::Value>(json)
                        .ok()
                        .map(|v| ((*name).to_string(), json_prop(&v)))
                })
                .collect(),
            placeholders: contract.placeholders.map(|p| PlaceholderNeeds {
                fills: p.fills.iter().map(|t| (*t).to_string()).collect(),
                area: p.area.map(|(t, i)| (t.to_string(), i)),
            }),
            accepted,
        })
    }

    /// The subject of the deck design `drawing` resolves, of the deck `deck`: a deck
    /// component's contract or a library one, the drawing design's settings and renders, and
    /// the values the values designs on the way lay under a call.
    pub fn of_deck(registry: &Registry, deck: &DeckComponents, drawing: &Drawing<'_>) -> Subject {
        let Accepted {
            roles,
            mut settings,
            insert,
            relations,
        } = Accepted::of_contract(drawing.contract);
        match (&drawing.drawn, drawing.record) {
            (_, Some(record)) => {
                settings.extend(record.settings.iter().map(SampleSetting::of_file))
            }
            (Drawn::Library { design }, None) => {
                if let Some(d) = registry.design_drawing(drawing.contract.id(), design) {
                    settings.extend(d.settings.iter().map(SampleSetting::of_meta));
                }
            }
            (Drawn::Tree { .. }, None) => {}
        }
        let (level, placeholders) = match drawing.contract {
            ContractRef::Deck(c) => (
                c.level,
                c.placeholders.as_ref().map(|p| PlaceholderNeeds {
                    fills: p.fills.clone(),
                    area: p.area.clone(),
                }),
            ),
            ContractRef::Library(c) => (
                c.level,
                c.placeholders.map(|p| PlaceholderNeeds {
                    fills: p.fills.iter().map(|t| (*t).to_string()).collect(),
                    area: p.area.map(|(t, i)| (t.to_string(), i)),
                }),
            ),
        };
        let accepted = accepted_by(&roles, &|tag| {
            deck.contract_of(registry, tag).map(Accepted::of_contract)
        });
        Subject {
            component: drawing.contract.id().to_string(),
            design: drawing.design.to_string(),
            level,
            renders: roles
                .iter()
                .filter(|r| !r.required && !drawing.hidden.contains(&r.name.as_str()))
                .map(|r| r.name.clone())
                .collect(),
            roles,
            settings,
            insert,
            relations,
            limits: drawing
                .limits
                .iter()
                .map(|(r, n)| ((*r).to_string(), *n))
                .collect(),
            values: drawing
                .values
                .iter()
                .map(|(name, v)| ((*name).to_string(), json_prop(v)))
                .collect(),
            placeholders,
            accepted,
        }
    }

    /// The role named `name`.
    pub fn role(&self, name: &str) -> Option<&SampleRole> {
        self.roles.iter().find(|r| r.name == name)
    }

    /// Whether the drawing design draws `role`: a required role, or an optional one it renders.
    pub fn draws(&self, role: &SampleRole) -> bool {
        role.required || self.renders.contains(&role.name)
    }

    /// The drawing design's lowered most count of the list `role`.
    pub fn limit(&self, role: &SampleRole) -> Option<usize> {
        self.limits
            .iter()
            .find(|(p, _)| *p == role.name)
            .map(|(_, n)| *n as usize)
    }
}

/// The way back to `start` through the components the component roles accept, `accepts`
/// giving a tag's: `[start, …, start]`, the first such way found; `None` where none leads back.
/// A contract on such a way holds a call of itself, so no sample or call of it ends.
pub fn accepts_cycle(start: &str, accepts: &dyn Fn(&str) -> Vec<String>) -> Option<Vec<String>> {
    fn walk(
        at: &str,
        start: &str,
        accepts: &dyn Fn(&str) -> Vec<String>,
        path: &mut Vec<String>,
        seen: &mut BTreeSet<String>,
    ) -> bool {
        for next in accepts(at) {
            if next == start {
                path.push(next);
                return true;
            }
            if seen.insert(next.clone()) {
                path.push(next.clone());
                if walk(&next, start, accepts, path, seen) {
                    return true;
                }
                path.pop();
            }
        }
        false
    }
    let mut path = vec![start.to_string()];
    let mut seen = BTreeSet::new();
    walk(start, start, accepts, &mut path, &mut seen).then_some(path)
}

/// Every component the component roles among `roles` accept, items' roles included.
pub fn role_file_accepts(roles: &[RoleFile]) -> Vec<String> {
    let mut out = Vec::new();
    for r in roles {
        if r.kind == RoleKind::Component {
            out.extend(r.accepts.iter().cloned());
        }
        out.extend(role_file_accepts(&r.items));
    }
    out
}

/// [`role_file_accepts`] for a library contract's roles.
pub fn role_meta_accepts(roles: &[RoleMeta]) -> Vec<String> {
    let mut out = Vec::new();
    for r in roles {
        if r.kind == RoleKind::Component {
            out.extend(r.accepts.iter().map(|a| (*a).to_string()));
        }
        out.extend(role_meta_accepts(r.items));
    }
    out
}

/// The contracts `roles`' component roles accept first, at any depth, by tag, as `of` reads
/// them; a tag `of` does not know is left out.
pub fn accepted_by(
    roles: &[SampleRole],
    of: &dyn Fn(&str) -> Option<Accepted>,
) -> BTreeMap<String, Accepted> {
    let mut out: BTreeMap<String, Accepted> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut todo: Vec<String> = Vec::new();
    let wanted = |roles: &[SampleRole], todo: &mut Vec<String>| {
        for r in roles {
            if r.kind == RoleKind::Component
                && let Some(first) = r.accepts.first()
            {
                todo.push(first.clone());
            }
        }
    };
    wanted(roles, &mut todo);
    while let Some(tag) = todo.pop() {
        if !seen.insert(tag.clone()) {
            continue;
        }
        if let Some(a) = of(&tag) {
            wanted(&a.roles, &mut todo);
            out.insert(tag, a);
        }
    }
    out
}

/// A value of the type named `name` for a required setting with no default.
fn named_value(name: &str) -> Option<Prop> {
    Some(match name {
        "Length" => Prop::String("2cm".into()),
        "FontSize" => Prop::String("14pt".into()),
        "number" => Prop::Number(1.0),
        "boolean" => Prop::Bool(false),
        "string" => Prop::String("sgsetting".into()),
        _ => return None,
    })
}

/// A value of a library type for a required setting with no default.
fn setting_value(ts: &TsType, columns: usize) -> Option<Prop> {
    match ts {
        TsType::Name(name) => named_value(name),
        TsType::Array(inner) => Some(Prop::List(
            (0..columns)
                .map(|_| setting_value(inner, columns))
                .collect::<Option<_>>()?,
        )),
        TsType::Union(members) => members.iter().find_map(|m| setting_value(m, columns)),
        _ => None,
    }
}

/// [`setting_value`] for a type a deck's file states.
fn file_setting_value(ty: &TypeFile, columns: usize) -> Option<Prop> {
    match ty {
        TypeFile::Name(name) => named_value(name),
        TypeFile::Array { array } => Some(Prop::List(
            (0..columns)
                .map(|_| file_setting_value(array, columns))
                .collect::<Option<_>>()?,
        )),
        TypeFile::Union { union } => union.iter().find_map(|m| file_setting_value(m, columns)),
        _ => None,
    }
}

/// The table width of the samples.
pub(crate) const COLUMNS: usize = 2;

/// The `(prop, JSON value)` pairs a chain of values designs lays under a call.
type Values = Vec<(&'static str, &'static str)>;

impl Registry {
    /// The values a design lays under a call and the tree or native design that draws it: a
    /// values design rests on its base, through the bases that follow, each at the version
    /// `pins` pin it to. Why none, where a base is no design.
    pub(crate) fn drawing_chain<'a>(
        &self,
        design: &'a DesignMeta,
        pins: &Pins,
    ) -> Result<(Values, &'a DesignMeta), String> {
        let mut values = Vec::new();
        let mut tree = design;
        for _ in 0..=self.designs(design.component).len() {
            match tree.form {
                DesignForm::Values { base, values: v } => {
                    values.extend(v.iter().copied());
                    tree = self
                        .design_pinned(design.component, base, pins)
                        .ok_or_else(|| format!("its base {base} is no design"))?;
                }
                _ => break,
            }
        }
        Ok((values, tree))
    }
}
