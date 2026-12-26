//! What a swap to another component carries of a call and what it leaves: the call it starts
//! from ([`Origin`]), what the role mapping of its contract carries to one target
//! ([`Carried`]), and the target's call drawn through one of its designs ([`Arrived`]). The
//! edits of the source and the call a preview draws are read from the same [`Changes`].

use typecore_doc::Files;
use typecore_lang::ast::{AstEdit, LibraryPin, Target};
use typecore_lang::{QueryError, rekey_edits};
use typecore_model::assets::DocumentFiles;
use typecore_registry::{Child, Node, Prop};
use typeslides_author::print_value;
use typeslides_registry::Registry;
use typeslides_registry::contract::{
    ContractMapping, ContractRef, ContractRole, DESIGN_PROP, DeckComponents, Insert,
};
use typeslides_registry::pins::Pins;

use super::ComponentSwap;
use crate::ast::SLIDES_LANG;
use crate::calls::{authored, contract_entering};
use crate::designs::{Callee, Drawn, callee, put_in};
use crate::frames::FRAME;
use crate::previews::SampleDeck;

/// The call a swap makes another component's.
pub(super) struct Origin<'t> {
    pub(super) callee: Callee<'t>,
    pub(super) contract: ContractRef<'t>,
    /// The roles the call states, in the contract's order.
    roles: Vec<ContractRole<'t>>,
}

/// What a swap to one component carries, whichever of its designs draws it.
pub(super) struct Carried<'t> {
    pub(super) target: ContractRef<'t>,
    /// The version of the target the edits pin.
    pin: Option<LibraryPin>,
    mapping: ContractMapping<'t>,
    /// The roles carried, by their names in the call and in the target.
    pub(super) roles: Vec<(&'t str, &'t str)>,
    /// The roles carried nowhere.
    pub(super) dropped: Vec<&'t str>,
}

/// The call of the target drawn through one of its designs.
pub(super) struct Arrived<'t> {
    pub(super) by: Drawn<'t>,
    changes: Changes,
    /// The call as the edits leave it, the children its author wrote apart.
    pub(super) call: Node,
    pub(super) pins: Vec<LibraryPin>,
    pub(super) hidden: Vec<String>,
    pub(super) removed: Vec<String>,
    written: Vec<String>,
}

/// What a swap changes in the props of its call: the edits of the source and the call a preview
/// draws both come from it.
#[derive(Default)]
struct Changes {
    renamed: Vec<(String, String)>,
    removed: Vec<String>,
    set: Vec<(String, Prop)>,
}

impl Changes {
    fn lay(&self, call: &mut Node) {
        let taken = |(from, to): &(String, String)| Some((to.clone(), call.props.remove(from)?));
        let moved: Vec<(String, Prop)> = self.renamed.iter().filter_map(taken).collect();
        for prop in &self.removed {
            call.props.remove(prop);
        }
        call.props.extend(moved);
        call.props.extend(self.set.iter().cloned());
    }

    fn edits(&self, target: &Target) -> impl Iterator<Item = AstEdit> {
        let renamed = self.renamed.iter().map(|(from, to)| AstEdit::RenameProp {
            target: target.clone(),
            from: from.clone(),
            to: to.clone(),
        });
        let removed = self.removed.iter().map(|prop| AstEdit::RemoveProp {
            target: target.clone(),
            prop: prop.clone(),
        });
        let set = self.set.iter().map(|(prop, value)| AstEdit::SetProp {
            target: target.clone(),
            prop: prop.clone(),
            value: print_value(value),
        });
        renamed.chain(removed).chain(set)
    }
}

/// The props that place an item of a container at a box of its own.
const PLACES_AN_ITEM: [&str; 4] = ["position", "inset", "width", "height"];

/// The box a `frame` states, as the props that place an item of a container.
struct AsItem {
    props: Vec<(String, Prop)>,
    /// What the frame states beside its box, a turn or a flip, which no such prop says.
    lost: Vec<String>,
}

/// `frame` as the props that place an item where it stands, its height only where `height`;
/// `None` for a frame whose corner or width is no length.
fn as_item(frame: &Prop, height: bool) -> Option<AsItem> {
    let Prop::Object(frame) = frame else {
        return None;
    };
    let length = |name: &str| match frame.get(name)? {
        Prop::String(length) => Some(length.clone()),
        Prop::Number(emu) => Some(format!("{emu}emu")),
        _ => None,
    };
    let (x, y, width) = (length("x")?, length("y")?, length("width")?);
    let mut props = vec![
        ("position".to_string(), Prop::String("absolute".into())),
        (
            "inset".to_string(),
            Prop::String(format!("{y} auto auto {x}")),
        ),
        ("width".to_string(), Prop::String(width)),
    ];
    let high = length("height").filter(|_| height);
    props.extend(high.map(|h| ("height".to_string(), Prop::String(h))));
    let boxed = ["x", "y", "width", "height"];
    let beside = frame.keys().filter(|k| !boxed.contains(&k.as_str()));
    Some(AsItem {
        props,
        lost: beside.map(|k| format!("{FRAME}.{k}")).collect(),
    })
}

/// Whether the pair of role paths gives a part of the items of `role` another name.
fn renames_a_part((from, to): &(&str, &str), role: &str) -> bool {
    match (from.split_once('-'), to.split_once('-')) {
        (Some((of, part)), Some((_, there))) => of == role && part != there,
        (Some((of, _)), None) => of == role,
        (None, _) => false,
    }
}

/// Whether the drawing of `contract` takes its height from the box it is given, as an insert
/// that states one does; any other is as high as its content.
pub(super) fn takes_its_height(contract: ContractRef<'_>) -> bool {
    Insert::of_contract(contract).height.is_some()
}

impl<'t> Origin<'t> {
    /// The call `callee`, `children` what its author wrote in it.
    pub(super) fn of(
        registry: &Registry,
        components: &'t DeckComponents,
        callee: Callee<'t>,
        children: &[Child],
    ) -> Result<Origin<'t>, QueryError> {
        let contract = callee
            .contract
            .map(ContractRef::Library)
            .or_else(|| components.contract_of(registry, &callee.component))
            .ok_or_else(|| {
                QueryError::edit(format!(
                    "{} is no component with a contract",
                    callee.component
                ))
            })?;
        let mut roles = contract.roles();
        roles.retain(|role| match role.children {
            true => !children.is_empty(),
            false => callee.node.props.contains_key(role.name),
        });
        Ok(Origin {
            callee,
            contract,
            roles,
        })
    }

    /// The call at `element` of `tree`, the deck of `files` evaluated.
    pub(super) fn at(
        registry: &Registry,
        components: &'t DeckComponents,
        files: &dyn DocumentFiles,
        tree: &'t Node,
        element: &str,
        pins: &Pins,
    ) -> Result<Origin<'t>, QueryError> {
        let callee = callee(registry, Some(components), tree, element, pins)?;
        let children = authored(registry, components, files, &callee)?;
        Origin::of(registry, components, callee, &children)
    }

    /// What a swap to `target` carries.
    ///
    /// # Errors
    ///
    /// A target that is no component with a contract or the call's own, one the call's
    /// contract declares no role mapping to (`mapping-missing`), and a mapping that cannot
    /// carry this call: the target has to stand at the level of the call's component, a role
    /// written as children has to arrive as children and one written as a prop as a prop, a
    /// part of a list's items has to keep its name, and every required role of the target has
    /// to be carried to.
    pub(super) fn carried(
        &self,
        registry: &Registry,
        components: &'t DeckComponents,
        pins: &Pins,
        tree: &Node,
        target: &str,
    ) -> Result<Carried<'t>, QueryError> {
        let goal = contract_entering(registry, components, pins, tree, target);
        let (goal, pin) = goal.ok_or_else(|| {
            let metas = registry.metas();
            QueryError::unknown_component(metas.iter().map(|m| m.name.as_ref()), target)
        })?;
        let own = self.contract.id();
        if goal.id() == own {
            return Err(QueryError::edit(format!(
                "{} is a call of {target} already: swap its design instead",
                self.callee.node.path
            )));
        }
        let mapping = self.contract.mapping(goal.id());
        let mapping = mapping.ok_or_else(|| {
            let targets = self.contract.mapping_targets().into_iter();
            QueryError::MappingMissing {
                component: own.to_string(),
                target: goal.id().to_string(),
                targets: targets.map(str::to_string).collect(),
            }
        })?;
        let refused = |why: String| {
            let to = goal.id();
            QueryError::edit(format!("{own}'s mapping to {to} {why}"))
        };
        if goal.level() != self.contract.level() {
            let why = "is between a block of a slide and a slide pattern";
            return Err(refused(why.to_string()));
        }
        let (mut roles, mut dropped) = (Vec::new(), Vec::new());
        for role in &self.roles {
            let name = role.name;
            let to = mapping.pairs.iter().find(|(from, _)| *from == name);
            match to.map(|(_, to)| (*to, goal.role(to))) {
                Some((to, Some(there))) if there.children == role.children => {
                    roles.push((name, to));
                }
                Some((to, _)) => {
                    return Err(refused(format!(
                        "carries {name} to {to}, which the target takes another way"
                    )));
                }
                None if role.children => {
                    return Err(refused(format!(
                        "carries {name} nowhere, which the call writes as its children"
                    )));
                }
                None => dropped.push(name),
            }
            if let Some((from, to)) = mapping.pairs.iter().find(|p| renames_a_part(p, name)) {
                return Err(refused(format!(
                    "carries {from} to {to}, which writes the items of {name} anew"
                )));
            }
        }
        let carried_to = |name: &str| roles.iter().any(|(_, to)| *to == name);
        let missed = goal
            .roles()
            .into_iter()
            .find(|r| r.required && !carried_to(r.name));
        if let Some(missed) = missed {
            return Err(refused(format!(
                "carries nothing of this call to {}, which the target requires",
                missed.name
            )));
        }
        Ok(Carried {
            target: goal,
            pin,
            mapping,
            roles,
            dropped,
        })
    }
}

impl<'t> Carried<'t> {
    /// The message that says how the meaning changes, where the mapping warns.
    pub(super) fn warning(&self) -> Option<String> {
        self.mapping
            .warns
            .then(|| format!("mapping-{}", self.target.id()))
    }

    /// The call of `origin` as one of the target drawn through `design`, `deck` holding it.
    pub(super) fn through(
        &self,
        registry: &Registry,
        components: &'t DeckComponents,
        pins: &Pins,
        deck: &SampleDeck<'_>,
        origin: &Origin<'_>,
        design: &str,
    ) -> Result<Arrived<'t>, QueryError> {
        let target = self.target;
        let (by, brought) = put_in(
            registry,
            Some(components),
            pins,
            deck,
            (target.id(), target.library(), target.version()),
            design,
        )?;
        let takes = by.call_props(registry, components, target, pins)?;
        let takes = |prop: &str| takes.iter().any(|t| t == prop);
        let node = origin.callee.node;
        let mut changes = Changes {
            renamed: self
                .roles
                .iter()
                .filter(|(from, to)| from != to && node.props.contains_key(*from))
                .map(|(from, to)| ((*from).to_string(), (*to).to_string()))
                .collect(),
            removed: self
                .dropped
                .iter()
                .map(|role| (*role).to_string())
                .collect(),
            set: Vec::new(),
        };
        // A setting stays where the target takes one of its name, which a role of it is not.
        let settings = node
            .props
            .keys()
            .filter(|prop| *prop != DESIGN_PROP && origin.contract.role(prop).is_none());
        let mut removed: Vec<String> = settings
            .filter(|prop| !takes(prop) || target.role(prop).is_some())
            .cloned()
            .collect();
        changes.removed.extend(removed.iter().cloned());
        let frame = node.props.get(FRAME).filter(|_| {
            removed.iter().any(|prop| prop == FRAME) && PLACES_AN_ITEM.iter().all(|p| takes(p))
        });
        if let Some(item) = frame.and_then(|frame| as_item(frame, takes_its_height(target))) {
            removed.retain(|prop| prop != FRAME);
            removed.extend(item.lost);
            changes.set.extend(item.props);
        }
        let mut call = node.clone();
        call.component = target.id().to_string();
        changes.lay(&mut call);
        let mut written = Vec::new();
        for (name, value) in &self.mapping.settings {
            if !call.props.contains_key(*name) {
                written.push((*name).to_string());
                let value = Prop::String((*value).to_string());
                changes.set.push(((*name).to_string(), value));
            }
        }
        changes
            .set
            .push((DESIGN_PROP.to_string(), Prop::String(by.id())));
        call.props.extend(changes.set.iter().cloned());
        Ok(Arrived {
            hidden: by.hidden(registry, Some(components), &call, target.library(), pins),
            pins: self.pin.iter().cloned().chain(brought).collect(),
            by,
            changes,
            call,
            removed,
            written,
        })
    }

    /// The swap of `origin`, at `element` of `tree`, that `arrived` leaves, `files` holding the
    /// variant files whose keys name the call.
    pub(super) fn swap(
        &self,
        origin: &Origin<'_>,
        arrived: Arrived<'_>,
        files: &Files,
        tree: &Node,
        element: &str,
    ) -> Result<ComponentSwap, QueryError> {
        let target = self.target.id();
        let at = Target::Path {
            element: element.to_string(),
        };
        let mut edits = vec![AstEdit::RenameTag {
            target: at.clone(),
            to: target.to_string(),
        }];
        edits.extend(arrived.changes.edits(&at));
        if !arrived.pins.is_empty() {
            edits.push(AstEdit::SetLibraryPins { pins: arrived.pins });
        }
        let pairs = self.mapping.pairs.iter().copied();
        let renamed: Vec<(&str, &str)> = pairs.filter(|(from, to)| from != to).collect();
        let (rekeys, rekeyed) = rekey_edits(&SLIDES_LANG, files, tree, element, target, &renamed)?;
        Ok(ComponentSwap {
            component: origin.contract.id().to_string(),
            from: origin.callee.current.id(),
            target: target.to_string(),
            design: arrived.by.id(),
            edits,
            rekeys,
            rekeyed,
            warning: self.warning(),
            hidden: arrived.hidden,
            dropped: self
                .dropped
                .iter()
                .map(|role| (*role).to_string())
                .collect(),
            removed: arrived.removed,
            written: arrived.written,
        })
    }
}
