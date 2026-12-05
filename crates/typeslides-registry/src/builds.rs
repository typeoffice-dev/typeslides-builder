//! What a slide timing gains from the slide's shapes: the build list of the shapes its
//! effects target, and the time nodes that play its media.
//!
//! PowerPoint gives an effect a build group (`grpId`) and lists the group in `p:bldLst`
//! only when the effect's target is built: a shape that has a text body (`p:bldP`, with
//! `animBg` when the shape has a fill, a line or a style of its own) or a graphic frame
//! (`p:bldGraphic`, built as one). A text body is built whatever it holds: runs, a field,
//! a break, an empty run or only an empty paragraph (testing/powerpoint-probes/build-text).
//! A shape without a text body, a picture and a group take neither. The list runs in shape
//! tree order, each shape's groups in order (testing/powerpoint-probes/effects).

use std::collections::{BTreeMap, BTreeSet};

use typecore_model::ids::{UNSIGNED_INT_MAX, next_free};

use crate::Registry;
use typecore_registry::diagnostic::{Code, Diagnostic, Problem};
use typecore_registry::node::{Child, Node, Prop, object};

/// How a shape is built.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Build {
    Text { background: bool },
    Graphic,
}

/// Whether a shape writes a text body: children, which it writes as paragraphs, or a schema
/// text body (`txBody`, as an imported shape states it), whatever its paragraphs hold.
fn has_text(node: &Node) -> bool {
    !node.children.is_empty() || matches!(node.props.get("txBody"), Some(Prop::Object(_)))
}

/// Whether a shape draws a background of its own: a fill, a line or a shape style.
fn has_background(node: &Node) -> bool {
    if ["fill", "line", "style"]
        .iter()
        .any(|k| node.props.contains_key(*k))
    {
        return true;
    }
    match node.props.get("spPr") {
        Some(Prop::Object(sp)) => [
            "solidFill",
            "gradFill",
            "blipFill",
            "pattFill",
            "grpFill",
            "ln",
        ]
        .iter()
        .any(|k| sp.contains_key(*k)),
        _ => false,
    }
}

/// The build of every keyed shape among `shapes` and inside their groups, with its place
/// in the shape tree.
fn builds(registry: &Registry, shapes: &[Child], out: &mut BTreeMap<String, (usize, Build)>) {
    let shape = registry.component_name("p:CT_Shape");
    let frame = registry.component_name("p:CT_GraphicalObjectFrame");
    let group = registry.component_name("p:CT_GroupShape");
    for child in shapes {
        let Child::Node(n) = child else { continue };
        if n.component == group {
            builds(registry, &n.children, out);
            continue;
        }
        let build = if n.component == shape && has_text(n) {
            Some(Build::Text {
                background: has_background(n),
            })
        } else if n.component == frame
            || ["Chart", "ExtendedChart", "SmartArt"].contains(&n.component.as_str())
        {
            Some(Build::Graphic)
        } else {
            None
        };
        if let (Some(key), Some(build)) = (&n.key, build) {
            let place = out.len();
            out.insert(key.clone(), (place, build));
        }
    }
}

/// The first shape a time node's behaviours target.
fn target(value: &Prop) -> Option<String> {
    match value {
        Prop::Object(o) => {
            if let Some(Prop::Object(sp)) = o.get("spTgt")
                && let Some(Prop::String(id)) = sp.get("spid")
            {
                return Some(id.clone());
            }
            o.values().find_map(target)
        }
        Prop::List(items) => items.iter().find_map(target),
        _ => None,
    }
}

/// Visits every object under `value`, outer first, in document order.
fn visit(value: &mut Prop, f: &mut impl FnMut(&mut BTreeMap<String, Prop>)) {
    match value {
        Prop::Object(o) => {
            f(o);
            for v in o.values_mut() {
                visit(v, f);
            }
        }
        Prop::List(items) => {
            for v in items {
                visit(v, f);
            }
        }
        _ => {}
    }
}

/// Gives each effect of `timing` its build group and the timing its build list, unless
/// the timing writes its own.
pub(crate) fn add_build_list(registry: &Registry, timing: &mut Node, shapes: &[Child]) {
    if timing.props.contains_key("bldLst") {
        return;
    }
    let mut kinds = BTreeMap::new();
    builds(registry, shapes, &mut kinds);
    let Some(mut tn_lst) = timing.props.remove("tnLst") else {
        return;
    };
    let mut groups: BTreeMap<String, usize> = BTreeMap::new();
    let mut list: Vec<((usize, usize), Prop)> = Vec::new();
    visit(&mut tn_lst, &mut |o| {
        if !o.contains_key("presetClass") || o.contains_key("grpId") {
            return;
        }
        let Some(key) = o.get("childTnLst").and_then(target) else {
            return;
        };
        let Some((place, build)) = kinds.get(&key) else {
            return;
        };
        let n = groups.entry(key.clone()).or_default();
        let group = *n;
        *n += 1;
        o.insert("grpId".into(), Prop::Number(group as f64));
        let entry = match build {
            Build::Text { background } => {
                let mut entry = BTreeMap::new();
                entry.insert("spid".to_string(), Prop::String(key.clone()));
                entry.insert("grpId".to_string(), Prop::Number(group as f64));
                if *background {
                    entry.insert("animBg".to_string(), Prop::Bool(true));
                }
                object([("bldP", Prop::Object(entry))])
            }
            Build::Graphic => object([(
                "bldGraphic",
                object([
                    ("spid", Prop::String(key.clone())),
                    ("grpId", Prop::Number(group as f64)),
                    ("bldAsOne", Prop::Bool(true)),
                ]),
            )]),
        };
        list.push(((*place, group), entry));
    });
    list.sort_by_key(|(order, _)| *order);
    let list: Vec<Prop> = list.into_iter().map(|(_, entry)| entry).collect();
    timing.props.insert("tnLst".into(), tn_lst);
    if !list.is_empty() {
        timing.props.insert("bldLst".into(), build_list(list));
    }
}

/// A build list of `entries` (each `{ bldP: ... }` or `{ bldGraphic: ... }`) in the form an
/// import reads one in: a list of one kind under that kind's name, a list of both kinds as
/// choices. Both write the same `p:bldLst`.
fn build_list(entries: Vec<Prop>) -> Prop {
    let kind = |e: &Prop| match e {
        Prop::Object(o) if o.len() == 1 => o.keys().next().cloned(),
        _ => None,
    };
    let first = entries.first().and_then(kind);
    if first.is_some() && entries.iter().all(|e| kind(e) == first) {
        let name = first.unwrap_or_default();
        let values = entries
            .into_iter()
            .filter_map(|e| match e {
                Prop::Object(mut o) => o.remove(&name),
                _ => None,
            })
            .collect();
        return object([(name.as_str(), Prop::List(values))]);
    }
    object([("choice", Prop::List(entries))])
}

/// A picture that plays a media file: its key, whether it is a video, and the audio's
/// length in milliseconds when the source gives it.
struct Media {
    key: String,
    video: bool,
    duration: Option<i64>,
}

fn media(
    registry: &Registry,
    shapes: &[Child],
    out: &mut Vec<Media>,
    errors: &mut Vec<Diagnostic>,
) {
    let picture = registry.component_name("p:CT_Picture");
    let group = registry.component_name("p:CT_GroupShape");
    for child in shapes {
        let Child::Node(n) = child else { continue };
        if n.component == group {
            media(registry, &n.children, out, errors);
            continue;
        }
        if n.component != picture {
            continue;
        }
        let (video, value) = match (n.props.get("video"), n.props.get("audio")) {
            (Some(v), None) => (true, v),
            (None, Some(a)) => (false, a),
            (None, None) => continue,
            (Some(_), Some(_)) => {
                errors.push(
                    Problem::new(
                        Code::ValueInvalid,
                        "a picture plays a video or an audio, not both",
                    )
                    .at(n),
                );
                continue;
            }
        };
        let Some(key) = &n.key else {
            errors.push(
                Problem::new(
                    Code::RequiredMissing,
                    "a picture that plays media needs a key",
                )
                .at(n),
            );
            continue;
        };
        let duration = match value {
            Prop::Object(o) => match o.get("duration") {
                Some(Prop::Number(s)) if *s > 0.0 => Some((s * 1000.0).round() as i64),
                Some(_) => {
                    errors.push(
                        Problem::new(
                            Code::ValueInvalid,
                            format!("{key}: duration is a number of seconds"),
                        )
                        .prop("duration")
                        .at(n),
                    );
                    None
                }
                None => None,
            },
            _ => None,
        };
        out.push(Media {
            key: key.clone(),
            video,
            duration,
        });
    }
}

/// The time node IDs under `value`.
fn used_ids(value: &Prop, out: &mut BTreeSet<u64>) {
    match value {
        Prop::Object(o) => {
            for (k, v) in o {
                match (k.as_str(), v) {
                    ("id", Prop::Number(n)) if *n >= 0.0 => {
                        out.insert(*n as u64);
                    }
                    _ => used_ids(v, out),
                }
            }
        }
        Prop::List(items) => items.iter().for_each(|v| used_ids(v, out)),
        _ => {}
    }
}

fn n(v: i64) -> Prop {
    Prop::Number(v as f64)
}

fn shape_target(key: &str) -> Prop {
    object([("spTgt", object([("spid", Prop::String(key.to_string()))]))])
}

/// The interactive sequence that plays `m` when its picture is clicked: a video toggles
/// between playing and paused, an audio plays from the start for its length.
fn interactive(m: &Media, duration: Option<i64>, id: &mut impl FnMut() -> i64) -> Prop {
    let click = || {
        object([
            ("evt", "onClick".into()),
            ("delay", n(0)),
            ("tgtEl", shape_target(&m.key)),
        ])
    };
    let seq_id = id();
    let outer = id();
    let inner = id();
    let effect = id();
    let (preset, command, length) = if m.video {
        (2, "togglePause", 1)
    } else {
        (1, "playFrom(0.0)", duration.unwrap_or(1))
    };
    let behaviour = id();
    let command = object([(
        "cmd",
        object([
            ("type", "call".into()),
            ("cmd", command.into()),
            (
                "cBhvr",
                object([
                    (
                        "cTn",
                        object([
                            ("id", n(behaviour)),
                            ("dur", n(length)),
                            ("fill", "hold".into()),
                        ]),
                    ),
                    ("tgtEl", shape_target(&m.key)),
                ]),
            ),
        ]),
    )]);
    let at_once = || object([("cond", object([("delay", n(0))]))]);
    let effect = object([(
        "cTn",
        object([
            ("id", n(effect)),
            ("presetId", n(preset)),
            ("presetClass", "mediacall".into()),
            ("presetSubtype", n(0)),
            ("fill", "hold".into()),
            ("nodeType", "clickEffect".into()),
            ("stCondLst", at_once()),
            ("childTnLst", command),
        ]),
    )]);
    let group = |gid: i64, child: Prop| {
        object([(
            "cTn",
            object([
                ("id", n(gid)),
                ("fill", "hold".into()),
                ("stCondLst", at_once()),
                ("childTnLst", object([("par", child)])),
            ]),
        )])
    };
    let groups = group(outer, group(inner, effect));
    object([(
        "seq",
        object([
            ("concurrent", Prop::Bool(true)),
            ("nextAc", "seek".into()),
            (
                "cTn",
                object([
                    ("id", n(seq_id)),
                    ("restart", "whenNotActive".into()),
                    ("fill", "hold".into()),
                    ("evtFilter", "cancelBubble".into()),
                    ("nodeType", "interactiveSeq".into()),
                    ("stCondLst", object([("cond", click())])),
                    (
                        "endSync",
                        object([
                            ("evt", "end".into()),
                            ("delay", n(0)),
                            ("rtn", object([("val", "all".into())])),
                        ]),
                    ),
                    ("childTnLst", object([("par", groups)])),
                ]),
            ),
            ("nextCondLst", object([("cond", click())])),
        ]),
    )])
}

/// The media node that holds `m`'s volume and keeps its picture shown.
fn media_node(m: &Media, id: i64) -> Prop {
    let mut ctn = BTreeMap::new();
    ctn.insert("id".to_string(), n(id));
    ctn.insert("fill".to_string(), "hold".into());
    ctn.insert("display".to_string(), Prop::Bool(false));
    ctn.insert(
        "stCondLst".to_string(),
        object([("cond", object([("delay", "indefinite".into())]))]),
    );
    if !m.video {
        ctn.insert(
            "endCondLst".to_string(),
            object([(
                "cond",
                object([
                    ("evt", "onStopAudio".into()),
                    ("delay", n(0)),
                    ("tgtEl", object([("sldTgt", Prop::Bool(true))])),
                ]),
            )]),
        );
    }
    let node = object([(
        "cMediaNode",
        object([
            ("vol", n(80_000)),
            ("cTn", Prop::Object(ctn)),
            ("tgtEl", shape_target(&m.key)),
        ]),
    )]);
    object([(if m.video { "video" } else { "audio" }, node)])
}

/// Adds the time nodes that play the slide's media to `timing`, after the main sequence,
/// in shape order as PowerPoint adds them: each video's or audio's click sequence (an
/// audio's only when its length is given), then its media node. Returns the timing, made
/// when the slide had none, and what could not be added.
pub(crate) fn add_media_timing(
    registry: &Registry,
    timing: Option<Node>,
    shapes: &[Child],
    component: &str,
) -> (Option<Node>, Vec<Diagnostic>) {
    let mut found = Vec::new();
    let mut errors = Vec::new();
    media(registry, shapes, &mut found, &mut errors);
    if found.is_empty() {
        return (timing, errors);
    }
    let mut timing = timing.unwrap_or_else(|| Node::new(component));
    let mut tn_lst = timing.props.remove("tnLst").unwrap_or(Prop::Null);
    let mut used = BTreeSet::new();
    used_ids(&tn_lst, &mut used);
    // A time node ID is an unsigned 32-bit number, whatever the deck's own are, and the first
    // new one is 2.
    let mut id = || {
        let free = next_free(&used, 2, UNSIGNED_INT_MAX).unwrap_or(2);
        used.insert(free);
        i64::try_from(free).unwrap_or(2)
    };
    let mut nodes: Vec<Prop> = Vec::new();
    for m in &found {
        if m.video || m.duration.is_some() {
            nodes.push(interactive(m, m.duration, &mut id));
        }
        nodes.push(media_node(m, id()));
    }
    // The root's children: what the timing already plays, then the media.
    let root = match &mut tn_lst {
        Prop::Object(o) => match o.get_mut("par") {
            Some(Prop::Object(par)) => match par.get_mut("cTn") {
                Some(Prop::Object(ctn)) => Some(ctn),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    };
    match root {
        Some(ctn) => {
            let mut children: Vec<Prop> = Vec::new();
            if let Some(Prop::Object(existing)) = ctn.remove("childTnLst") {
                if let Some(Prop::List(list)) = existing.get("choice") {
                    children.extend(list.iter().cloned());
                } else {
                    for (variant, value) in existing {
                        match value {
                            Prop::List(items) => children
                                .extend(items.into_iter().map(|v| object([(variant.as_str(), v)]))),
                            v => children.push(object([(variant.as_str(), v)])),
                        }
                    }
                }
            }
            children.extend(nodes);
            ctn.insert(
                "childTnLst".into(),
                object([("choice", Prop::List(children))]),
            );
        }
        None => {
            tn_lst = object([(
                "par",
                object([(
                    "cTn",
                    object([
                        ("id", n(1)),
                        ("dur", "indefinite".into()),
                        ("restart", "never".into()),
                        ("nodeType", "tmRoot".into()),
                        ("childTnLst", object([("choice", Prop::List(nodes))])),
                    ]),
                )]),
            )]);
        }
    }
    timing.props.insert("tnLst".into(), tn_lst);
    (Some(timing), errors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PRESENTATION_COMPONENTS;

    /// A deck states any time node number its attribute can hold: the nodes added for a slide's
    /// media take numbers the type allows past the largest the timing states.
    #[test]
    fn media_nodes_take_numbers_the_type_allows_past_the_largest_the_timing_states() {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        let mut picture = Node::new(registry.component_name("p:CT_Picture"))
            .prop("audio", object([("duration", Prop::Number(2.0))]));
        picture.key = Some("clip".into());
        for largest in [
            9.223_372_036_854_775e18,
            4_294_967_295.0,
            18_446_744_073_709_551_615.0,
        ] {
            let root = object([(
                "par",
                object([(
                    "cTn",
                    object([
                        ("id", Prop::Number(largest)),
                        ("nodeType", Prop::String("tmRoot".into())),
                    ]),
                )]),
            )]);
            let mut timing = Node::new("Timing");
            timing.props.insert("tnLst".into(), root.clone());
            let (made, errors) = add_media_timing(
                &registry,
                Some(timing),
                &[Child::from(picture.clone())],
                "Timing",
            );
            assert!(errors.is_empty(), "{largest}: {errors:?}");
            let made = made.expect("a timing");
            let (mut before, mut after) = (BTreeSet::new(), BTreeSet::new());
            used_ids(&root, &mut before);
            used_ids(made.props.get("tnLst").expect("a node list"), &mut after);
            let new: Vec<u64> = after.difference(&before).copied().collect();
            assert!(!new.is_empty(), "{largest}");
            assert!(
                new.iter().all(|n| (2..=UNSIGNED_INT_MAX).contains(n)),
                "{largest}: {new:?}"
            );
        }
    }
}
