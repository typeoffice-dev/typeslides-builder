//! What a slide writes that names a shape of it by its key, written so that the slide still
//! builds once shapes leave it: an effect of `Animate` with its target and the shape whose click
//! starts it, the two ends of a connector, a timing kept as it was imported, and the events a
//! recording kept of a shape (`docs/design/components.md`, 「효과 컴포넌트」).

use std::collections::{BTreeMap, BTreeSet};
use std::slice;

use typecore_model::relationship::{RelTarget, Relationship};
use typecore_ooxml::write_fragment;
use typecore_registry::keys::is_shape_number;
use typecore_registry::write::Writer;
use typecore_registry::{Child, Node, Prop, rels};
use typeslides_model::read_part;
use typeslides_model::schema::p;
use typeslides_model::timing_shapes;

use crate::Registry;
use crate::narration::StandIns;

const ANIMATE: &str = "Animate";
const CONNECTOR: &str = "Connector";
const TARGET: &str = "target";
const TRIGGER: &str = "trigger";
/// The ends of a connector, each an object that names its shape under [`SHAPE`].
const ENDS: [&str; 2] = ["from", "to"];
const SHAPE: &str = "shape";
/// Where an element's schema props state the number of its shape, as `id`.
const SHAPE_PROPERTIES: &str = "cNvPr";
/// What names the media of a bookmark that starts an effect.
const MEDIA: &str = "media";
/// What names the shape in the time node of an effect kept as imported.
const SHAPE_ID: &str = "spid";
/// The ends of a connector kept as it was imported, by the way to them, each naming its shape as `id`.
const KEPT_ENDS: [&str; 2] = ["stCxn", "endCxn"];
const CONNECTOR_PROPERTIES: &str = "nvCxnSpPr";
const CONNECTIONS: &str = "cNvCxnSpPr";
/// The slide's timing as its schema prop, and the type it is read with.
const TIMING: &str = "timing";
const TIMING_TYPE: &str = "p:CT_SlideTiming";
/// What a timing names shapes in: its time nodes and its build entries.
const TIMING_PARTS: [&str; 2] = ["tnLst", "bldLst"];
/// Where a slide holds the events of a recording: its extensions, or its `Narration`.
const EXTENSIONS: &str = "extLst";
const EXTENSION: &str = "ext";
const EVENT_RECORDS: &str = "showEvtLst";
const EVENT_SHAPE: &str = "objId";
const NARRATION: &str = "Narration";
const EVENTS: &str = "events";

fn elements(node: &Node) -> impl Iterator<Item = &Node> {
    node.children.iter().filter_map(|c| match c {
        Child::Node(n) => Some(&**n),
        Child::Text(_) => None,
    })
}

/// The keys of `node` and of what stands in it.
pub fn keys_in(node: &Node) -> BTreeSet<&str> {
    let mut keys: BTreeSet<&str> = node.key.as_deref().into_iter().collect();
    keys.extend(elements(node).flat_map(keys_in));
    keys
}

/// Whether `value` names a shape of `keys`: by its key, or by its number where that is its key.
fn is_one(value: Option<&Prop>, keys: &BTreeSet<&str>) -> bool {
    match value {
        Some(Prop::String(key)) => keys.contains(key.as_str()),
        Some(Prop::Number(number)) => keys.contains(number.to_string().as_str()),
        _ => false,
    }
}

/// Whether `value`, what starts an effect, is a shape of `keys` or a bookmark of one.
fn started_by(value: Option<&Prop>, keys: &BTreeSet<&str>) -> bool {
    is_one(value, keys)
        || matches!(value, Some(Prop::Object(bookmark)) if is_one(bookmark.get(MEDIA), keys))
}

/// Whether a time node in `value` plays on a shape of `keys`.
fn plays_on(value: &Prop, keys: &BTreeSet<&str>) -> bool {
    match value {
        Prop::Object(entries) => {
            is_one(entries.get(SHAPE_ID), keys) || entries.values().any(|v| plays_on(v, keys))
        }
        Prop::List(items) => items.iter().any(|v| plays_on(v, keys)),
        _ => false,
    }
}

/// A name of a shape that is taken out where it is written.
#[derive(Debug, Clone, PartialEq)]
pub enum NameTaken<'n> {
    /// This element goes: an effect, or an `Animate` no effect stays in.
    Element(&'n Node),
    /// This prop of the element goes.
    Prop(&'n Node, &'static str),
    /// This prop of the element is written as this value, which names the shape no more.
    Value(&'n Node, &'static str, Prop),
}

/// What is taken out so that nothing `slide` keeps names a shape of `gone`, the keys that leave it.
/// `leaves` tells the elements that are taken out themselves. Reads `slide` alone.
///
/// # Errors
///
/// Why a timing kept as it was imported could not be read.
pub fn without_shapes<'n>(
    slide: &'n Node,
    gone: &BTreeSet<&str>,
    leaves: &dyn Fn(&Node) -> bool,
) -> Result<Vec<NameTaken<'n>>, String> {
    let mut numbers = BTreeSet::new();
    stated_numbers(slide, leaves, false, &mut numbers);
    let gone = &gone
        .iter()
        .copied()
        .chain(numbers.iter().map(String::as_str))
        .collect();
    let mut taken = Vec::new();
    if let Some(Prop::Object(timing)) = slide.props.get(TIMING) {
        taken.extend(timing_left(timing, gone)?.taken(slide, TIMING));
    }
    if let Some(Prop::Object(extensions)) = slide.props.get(EXTENSIONS) {
        taken.extend(extensions_left(extensions, gone).taken(slide, EXTENSIONS));
    }
    in_elements(slide, gone, leaves, &mut taken)?;
    Ok(taken)
}

/// Adds to `numbers` the shape numbers (`cNvPr` `id`) the elements that leave state, `inside` one
/// of them or not: a slide may name a shape by its number.
fn stated_numbers(
    node: &Node,
    leaves: &dyn Fn(&Node) -> bool,
    inside: bool,
    numbers: &mut BTreeSet<String>,
) {
    let inside = inside || leaves(node);
    if inside {
        let stated = node.props.values().filter_map(|prop| match prop {
            Prop::Object(properties) => match properties.get(SHAPE_PROPERTIES)? {
                Prop::Object(shape) => shape.get("id"),
                _ => None,
            },
            _ => None,
        });
        numbers.extend(stated.filter_map(|id| match id {
            Prop::Number(number) => Some(number.to_string()),
            Prop::String(number) => Some(number.clone()),
            _ => None,
        }));
    }
    for child in elements(node) {
        stated_numbers(child, leaves, inside, numbers);
    }
}

/// Adds to `taken` what the elements inside `node` name.
fn in_elements<'n>(
    node: &'n Node,
    gone: &BTreeSet<&str>,
    leaves: &dyn Fn(&Node) -> bool,
    taken: &mut Vec<NameTaken<'n>>,
) -> Result<(), String> {
    let timing = Registry::shared().component_name(TIMING_TYPE);
    for node in elements(node).filter(|n| !leaves(n)) {
        match node.component.as_str() {
            ANIMATE => effects_taken(node, gone, taken),
            CONNECTOR => ends_taken(node, gone, taken),
            NARRATION => {
                if let Some(events) = node.props.get(EVENTS) {
                    taken.extend(events_left(members(events), gone).taken(node, EVENTS));
                }
            }
            name if name == timing => timing_element_taken(node, gone, taken)?,
            _ => in_elements(node, gone, leaves, taken)?,
        }
    }
    Ok(())
}

/// What leaves `timing`, a timing written as an element: one a slide states in a branch of its
/// alternate content.
fn timing_element_taken<'n>(
    timing: &'n Node,
    gone: &BTreeSet<&str>,
    taken: &mut Vec<NameTaken<'n>>,
) -> Result<(), String> {
    let mut left = match timing_left(&timing.props, gone)? {
        Left::AsItIs => return Ok(()),
        Left::Value(Prop::Object(left)) => left,
        Left::Nothing | Left::Value(_) => {
            taken.push(NameTaken::Element(timing));
            return Ok(());
        }
    };
    for part in TIMING_PARTS {
        match (timing.props.get(part), left.remove(part)) {
            (Some(_), None) => taken.push(NameTaken::Prop(timing, part)),
            (Some(stated), Some(value)) if *stated != value => {
                taken.push(NameTaken::Value(timing, part, value));
            }
            _ => {}
        }
    }
    Ok(())
}

/// The effects of `animate` on a shape of `gone`, or the whole element when no other stays.
fn effects_taken<'n>(animate: &'n Node, gone: &BTreeSet<&str>, taken: &mut Vec<NameTaken<'n>>) {
    let on_gone = |effect: &&Node| {
        is_one(effect.props.get(TARGET), gone) || effect.props.values().any(|v| plays_on(v, gone))
    };
    let (leaving, staying): (Vec<&Node>, Vec<&Node>) = elements(animate).partition(on_gone);
    if staying.is_empty() && !leaving.is_empty() {
        taken.push(NameTaken::Element(animate));
        return;
    }
    taken.extend(leaving.into_iter().map(NameTaken::Element));
    let started = staying
        .iter()
        .filter(|e| started_by(e.props.get(TRIGGER), gone));
    taken.extend(started.map(|e| NameTaken::Prop(e, TRIGGER)));
}

/// The ends of `connector` that hold a shape of `gone`. The connector stays where it stands.
fn ends_taken<'n>(connector: &'n Node, gone: &BTreeSet<&str>, taken: &mut Vec<NameTaken<'n>>) {
    let held = ENDS.iter().filter(|end| match connector.props.get(**end) {
        Some(Prop::Object(end)) => is_one(end.get(SHAPE), gone),
        _ => false,
    });
    taken.extend(held.map(|end| NameTaken::Prop(connector, end)));
    let Some(Prop::Object(properties)) = connector.props.get(CONNECTOR_PROPERTIES) else {
        return;
    };
    let Some(Prop::Object(connections)) = properties.get(CONNECTIONS) else {
        return;
    };
    let mut left = connections.clone();
    left.retain(|name, end| {
        let names = matches!(end, Prop::Object(end) if is_one(end.get("id"), gone));
        !(KEPT_ENDS.contains(&name.as_str()) && names)
    });
    if left.len() < connections.len() {
        let mut properties = properties.clone();
        properties.insert(CONNECTIONS.to_string(), Prop::Object(left));
        let properties = Prop::Object(properties);
        taken.push(NameTaken::Value(
            connector,
            CONNECTOR_PROPERTIES,
            properties,
        ));
    }
}

/// What a prop says once the shapes are gone.
enum Left {
    AsItIs,
    Nothing,
    Value(Prop),
}

impl Left {
    /// What is taken out of the prop `prop` of `node`, which said more.
    fn taken<'n>(self, node: &'n Node, prop: &'static str) -> Option<NameTaken<'n>> {
        match self {
            Left::AsItIs => None,
            Left::Nothing => Some(NameTaken::Prop(node, prop)),
            Left::Value(value) => Some(NameTaken::Value(node, prop, value)),
        }
    }
}

/// What stays of `events`, the events of a `Narration`: those of a shape of `gone` leave.
fn events_left(events: &[Prop], gone: &BTreeSet<&str>) -> Left {
    let mut left = events.to_vec();
    left.retain(|event| !matches!(event, Prop::Object(e) if is_one(e.get(TARGET), gone)));
    match left.len() {
        n if n == events.len() => Left::AsItIs,
        0 => Left::Nothing,
        _ => Left::Value(Prop::List(left)),
    }
}

/// What stays of a slide's `extensions`, whose recorded events of a shape of `gone` leave; an
/// extension left with no event leaves too.
fn extensions_left(extensions: &BTreeMap<String, Prop>, gone: &BTreeSet<&str>) -> Left {
    let Some(listed) = extensions.get(EXTENSION) else {
        return Left::AsItIs;
    };
    let mut listed = members(listed).to_vec();
    let mut changed = false;
    listed.retain_mut(|extension| {
        let Prop::Object(extension) = extension else {
            return true;
        };
        let Some(Prop::Object(records)) = extension.get_mut(EVENT_RECORDS) else {
            return true;
        };
        // Records of one kind stand in that kind's list, records of several in one list of
        // single entries.
        let mut fewer = false;
        records.retain(|_, held| {
            let stated = members(held);
            let of_others = |record: &&Prop| !records_one(record, gone);
            let left: Vec<Prop> = stated.iter().filter(of_others).cloned().collect();
            if left.len() == stated.len() {
                return true;
            }
            fewer = true;
            let any = !left.is_empty();
            *held = Prop::List(left);
            any
        });
        changed |= fewer;
        !fewer || !records.is_empty()
    });
    if !changed {
        return Left::AsItIs;
    }
    let mut extensions = extensions.clone();
    if listed.is_empty() {
        extensions.remove(EXTENSION);
    } else {
        extensions.insert(EXTENSION.to_string(), Prop::List(listed));
    }
    match extensions.is_empty() {
        true => Left::Nothing,
        false => Left::Value(Prop::Object(extensions)),
    }
}

/// The members of `value`, a list, or one member written alone.
fn members(value: &Prop) -> &[Prop] {
    match value {
        Prop::List(items) => items,
        one => slice::from_ref(one),
    }
}

/// Whether `record`, of a list of recorded events, is of a shape of `gone`.
fn records_one(record: &Prop, gone: &BTreeSet<&str>) -> bool {
    let Prop::Object(record) = record else {
        return false;
    };
    let of_one = |record: &Prop| match record {
        Prop::Object(record) => is_one(record.get(EVENT_SHAPE), gone),
        _ => false,
    };
    is_one(record.get(EVENT_SHAPE), gone) || record.values().any(of_one)
}

/// What stays of `timing`, a slide's timing in its schema's props ([`timing_shapes`]).
fn timing_left(timing: &BTreeMap<String, Prop>, gone: &BTreeSet<&str>) -> Result<Left, String> {
    if !timing.values().any(|v| plays_on(v, gone)) {
        return Ok(Left::AsItIs);
    }
    let registry = Registry::shared();
    let mut node = Node::new(registry.component_name(TIMING_TYPE));
    node.props = timing.clone();
    let (numbered, mut stand_ins) = StandIns::numbering(&node);
    let mut writer = Writer::new(registry, registry);
    let xml = writer
        .part(TIMING_TYPE, "p:timing", &numbered, TIMING)
        .ok_or_else(|| "the slide's timing does not write".to_string())?;
    let mut model: p::SlideTiming = read_part(xml.as_bytes()).map_err(|e| e.0)?;
    let numbers: Vec<String> = gone
        .iter()
        .map(|key| match is_shape_number(key) {
            true => (*key).to_string(),
            false => stand_ins.number(key),
        })
        .collect();
    let numbers = numbers.iter().map(String::as_str).collect();
    if !timing_shapes::without_shapes(&mut model, &numbers) {
        return Ok(Left::AsItIs);
    }
    if timing_shapes::is_empty(&model) {
        return Ok(Left::Nothing);
    }
    let xml = write_fragment(&model, "p:timing");
    let sounds = sounds(registry, &writer.rels);
    let (mut node, unread) = registry.node_from_xml(TIMING_TYPE, &xml, &sounds)?;
    if let Some(problem) = unread.into_iter().next() {
        return Err(problem);
    }
    stand_ins.name(&mut node);
    if node.props.values().any(|v| plays_on(v, gone)) {
        return Err("the slide's timing names the shape where no edit takes it out".to_string());
    }
    Ok(Left::Value(Prop::Object(node.props)))
}

/// The sounds the effects of a timing play, as the slide states them, by their relationships.
fn sounds(registry: &Registry, relationships: &[Relationship]) -> BTreeMap<String, Prop> {
    relationships
        .iter()
        .filter_map(|r| match &r.target {
            RelTarget::Asset(path) => {
                let kind = registry.product().stated_rel_prefix(r.kind);
                let value = format!("{}{path}", kind.unwrap_or_default());
                Some((r.id.clone(), Prop::String(value)))
            }
            RelTarget::External(address) => {
                let value = rels::external_value(address, None);
                Some((r.id.clone(), Prop::String(value)))
            }
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_effect_a_bookmark_of_a_shape_taken_out_starts_plays_in_the_slides_own_order() {
        let zoom = |media: &str| {
            let bookmark = [("media", text(media)), ("bookmark", text("chorus"))];
            let bookmark = bookmark.map(|(name, value)| (name.to_string(), value));
            let mut effect = Node::new("Zoom");
            effect.props.insert(TARGET.into(), text("box"));
            let trigger = Prop::Object(bookmark.into_iter().collect());
            effect.props.insert(TRIGGER.into(), trigger);
            effect
        };
        let mut animate = Node::new(ANIMATE);
        animate.children.push(zoom("song").into());
        animate.children.push(zoom("film").into());
        let mut slide = Node::new("Slide");
        slide.children.push(animate.into());
        let taken = without_shapes(&slide, &BTreeSet::from(["song"]), &|_| false).unwrap();
        let [NameTaken::Prop(effect, TRIGGER)] = &taken[..] else {
            panic!("{taken:?}");
        };
        assert_eq!(effect.props, zoom("song").props);
    }
    fn text(value: &str) -> Prop {
        Prop::String(value.to_string())
    }

    fn object<const N: usize>(entries: [(&str, Prop); N]) -> Prop {
        Prop::Object(
            entries
                .map(|(name, value)| (name.to_string(), value))
                .into(),
        )
    }

    /// The timing that plays the video `film` and appears each of `shapes`.
    fn timing(shapes: &[&str]) -> Prop {
        let on = |shape: &str| object([("spTgt", object([("spid", text(shape))]))]);
        let video = object([(
            "cMediaNode",
            object([
                ("cTn", object([("fill", text("hold"))])),
                ("tgtEl", on("film")),
            ]),
        )]);
        let effects = shapes.iter().map(|shape| {
            let behaviour = object([
                ("cTn", object([("dur", Prop::Number(1.0))])),
                ("tgtEl", on(shape)),
            ]);
            object([("set", object([("cBhvr", behaviour)]))])
        });
        let nodes: Vec<Prop> = [object([("video", video)])]
            .into_iter()
            .chain(effects)
            .collect();
        let root = object([
            ("nodeType", text("tmRoot")),
            ("childTnLst", object([("choice", Prop::List(nodes))])),
        ]);
        object([("tnLst", object([("par", object([("cTn", root)]))]))])
    }

    fn taken_of<'n>(slide: &'n Node, gone: &str) -> Vec<NameTaken<'n>> {
        without_shapes(slide, &BTreeSet::from([gone]), &|_| false).unwrap()
    }

    #[test]
    fn a_timing_kept_as_imported_names_the_shapes_left_by_their_keys() {
        let mut slide = Node::new("Slide");
        slide.props.insert(TIMING.into(), timing(&["box"]));
        assert_eq!(taken_of(&slide, "other"), []);
        let [NameTaken::Value(_, TIMING, left)] = &taken_of(&slide, "film")[..] else {
            panic!("the video's node leaves and the effect stays");
        };
        let names = |key: &str| {
            let keys = BTreeSet::from([key]);
            plays_on(left, &keys)
        };
        assert!(names("box") && !names("film"), "{left:?}");
        slide.props.insert(TIMING.into(), timing(&[]));
        let taken = taken_of(&slide, "film");
        assert_eq!(taken, [NameTaken::Prop(&slide, TIMING)]);
    }

    #[test]
    fn a_timing_in_alternate_content_leaves_as_an_element() {
        let registry = Registry::shared();
        let mut held = Node::new(registry.component_name(TIMING_TYPE));
        if let Prop::Object(props) = timing(&[]) {
            held.props = props;
        }
        let mut choice = Node::new("Choice");
        choice.children.push(held.clone().into());
        let mut slide = Node::new("Slide");
        slide.children.push(choice.into());
        assert_eq!(taken_of(&slide, "film"), [NameTaken::Element(&held)]);
    }

    #[test]
    fn an_end_of_a_connector_kept_as_imported_lets_go_of_its_shape() {
        let end = |shape: &str| object([("id", text(shape)), ("idx", Prop::Number(1.0))]);
        let connected = |ends: Prop| object([("cNvCxnSpPr", ends)]);
        let mut wire = Node::new(CONNECTOR);
        let both = object([("stCxn", end("box")), ("endCxn", end("disc"))]);
        wire.props
            .insert(CONNECTOR_PROPERTIES.into(), connected(both));
        let mut slide = Node::new("Slide");
        slide.children.push(wire.clone().into());
        let left = connected(object([("endCxn", end("disc"))]));
        let expected = NameTaken::Value(&wire, CONNECTOR_PROPERTIES, left);
        assert_eq!(taken_of(&slide, "box"), [expected]);
    }

    #[test]
    fn a_shape_that_leaves_is_known_by_the_number_it_states() {
        let mut button = Node::new("Shape");
        button.key = Some("button".into());
        let number = object([("cNvPr", object([("id", Prop::Number(3.0))]))]);
        button.props.insert("nvSpPr".into(), number);
        let mut wire = Node::new(CONNECTOR);
        let end = object([("id", Prop::Number(3.0)), ("idx", Prop::Number(1.0))]);
        let ends = object([("cNvCxnSpPr", object([("stCxn", end)]))]);
        wire.props.insert(CONNECTOR_PROPERTIES.into(), ends);
        let mut slide = Node::new("Slide");
        slide.children.push(button.into());
        slide.children.push(wire.clone().into());
        let leaves = |node: &Node| node.key.as_deref() == Some("button");
        let taken = without_shapes(&slide, &BTreeSet::from(["button"]), &leaves).unwrap();
        let left = object([("cNvCxnSpPr", object([]))]);
        let expected = NameTaken::Value(&wire, CONNECTOR_PROPERTIES, left);
        assert_eq!(taken, [expected]);
    }

    #[test]
    fn one_event_written_alone_leaves_with_its_shape() {
        let record = object([("objId", text("box"))]);
        let records = object([(EVENT_RECORDS, object([("nullEvt", record)]))]);
        let mut slide = Node::new("Slide");
        slide
            .props
            .insert(EXTENSIONS.into(), object([(EXTENSION, records)]));
        let taken = taken_of(&slide, "box");
        assert_eq!(taken, [NameTaken::Prop(&slide, EXTENSIONS)]);
    }

    #[test]
    fn the_events_recorded_of_a_shape_leave_with_it() {
        let event = |shape: &str| object([("kind", text("trigger")), ("target", text(shape))]);
        let mut narration = Node::new(NARRATION);
        let events = Prop::List(vec![event("box"), event("disc")]);
        narration.props.insert(EVENTS.into(), events);
        let click = |shape: &str| object([("triggerEvt", object([("objId", text(shape))]))]);
        let extensions = |records: Vec<Prop>| {
            let records = object([(EVENT_RECORDS, object([("choice", Prop::List(records))]))]);
            object([(EXTENSION, Prop::List(vec![records]))])
        };
        let mut slide = Node::new("Slide");
        let both = extensions(vec![click("box"), click("disc")]);
        slide.props.insert(EXTENSIONS.into(), both);
        slide.children.push(narration.clone().into());
        assert_eq!(
            taken_of(&slide, "box"),
            [
                NameTaken::Value(&slide, EXTENSIONS, extensions(vec![click("disc")])),
                NameTaken::Value(&narration, EVENTS, Prop::List(vec![event("disc")])),
            ]
        );
        slide
            .props
            .insert(EXTENSIONS.into(), extensions(vec![click("box")]));
        slide.children.clear();
        let taken = taken_of(&slide, "box");
        assert_eq!(taken, [NameTaken::Prop(&slide, EXTENSIONS)]);
    }
}
