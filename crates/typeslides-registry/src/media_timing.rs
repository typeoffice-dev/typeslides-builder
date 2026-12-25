//! The time nodes that play a slide's media: a video's or an audio's click sequence and the media
//! node that holds its volume.

use std::collections::{BTreeMap, BTreeSet};

use typecore_model::ids::{UNSIGNED_INT_MAX, next_free};

use crate::Registry;
use crate::library::{Trigger, hold, number_nodes, triggered_sequence};
use typecore_registry::diagnostic::{Code, Diagnostic, Problem};
use typecore_registry::node::{Child, Node, Prop, object};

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

/// The sequence a click on the picture of `m` plays: a video toggles between playing and
/// paused, an audio plays from the start for its length. Its time nodes are not numbered yet.
fn interactive(m: &Media, duration: Option<i64>) -> Prop {
    let (preset, command, length) = if m.video {
        (2, "togglePause", 1)
    } else {
        (1, "playFrom(0.0)", duration.unwrap_or(1))
    };
    let command = object([(
        "cmd",
        object([
            ("type", "call".into()),
            ("cmd", command.into()),
            (
                "cBhvr",
                object([
                    ("cTn", object([("dur", n(length)), ("fill", "hold".into())])),
                    ("tgtEl", shape_target(&m.key)),
                ]),
            ),
        ]),
    )]);
    let at_once = || object([("cond", object([("delay", n(0))]))]);
    let effect = object([(
        "cTn",
        object([
            ("presetId", n(preset)),
            ("presetClass", "mediacall".into()),
            ("presetSubtype", n(0)),
            ("fill", "hold".into()),
            ("nodeType", "clickEffect".into()),
            ("stCondLst", at_once()),
            ("childTnLst", command),
        ]),
    )]);
    let step = hold(at_once(), vec![hold(at_once(), vec![effect])]);
    object([(
        "seq",
        triggered_sequence(&Trigger::Click(m.key.clone()), vec![step]),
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
            let mut sequence = interactive(m, m.duration);
            number_nodes(&mut sequence, &mut || id() as f64);
            nodes.push(sequence);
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
