//! Transitions as PowerPoint saves them (testing/powerpoint-probes/transitions, "Fallbacks").
//!
//! A `p14` transition, `p15:prstTrans` or `p159:morph` goes in an `mc:AlternateContent` whose
//! `mc:Choice` requires the transition's namespace and whose `mc:Fallback` holds the
//! `p:transition` PowerPoint writes in its place: the same transition with a fade for the
//! extension and no `p14:dur`. A standard transition with `p14:dur` goes in one whose choice
//! requires `p14` and whose fallback is the transition without `p14:dur`. In both, PowerPoint
//! sets `spd` from `p14:dur`, leaves out a duration that is its speed's own and leaves out
//! `spd="fast"`, the default.
//!
//! The writer turns a part's `transition` prop into that form, and the reader turns alternate
//! content of exactly that form back into the prop, so a deck reads the same whichever form it
//! holds.

use std::collections::BTreeMap;

use typecore_ooxml::{Bound, FieldKind, TypeBinding};
use typeslides_model::schema::p;

use typecore_registry::node::{Child, Node, Prop};
use typecore_registry::write::{
    ALTERNATE_CONTENT, CHOICE, FALLBACK, Target, prop_name, prop_names,
};

/// The namespaces whose transitions PowerPoint saves in alternate content.
const EXTENSIONS: [&str; 3] = ["p14", "p15", "p159"];

/// The prop of `p:transition`'s `p14:dur`.
const DURATION: &str = "dur";

/// The prop of `p:transition`'s `spd`.
const SPEED: &str = "spd";

/// Each speed with the longest duration PowerPoint gives it, in milliseconds, which is also
/// the duration it stands for: a longer duration than the last is slow.
const SPEEDS: [(&str, u64); 3] = [("fast", 500), ("med", 750), ("slow", 1000)];

/// The speed `p:transition` takes when it states none.
const DEFAULT_SPEED: &str = "fast";

/// The presets of `p15:prstTrans` PowerPoint keeps. It saves another preset as a fade and asks
/// to repair a deck whose `p15:prstTrans` has no preset.
pub(crate) const PRESETS: [&str; 12] = [
    "fallOver",
    "drape",
    "curtains",
    "wind",
    "prestige",
    "fracture",
    "crush",
    "peelOff",
    "pageCurlDouble",
    "pageCurlSingle",
    "airplane",
    "origami",
];

/// The prop of a part of type `ty` that holds its `p:transition`.
pub(crate) fn field(ty: &TypeBinding) -> Option<String> {
    ty.fields
        .iter()
        .find(|f| {
            f.kind == FieldKind::Child
                && f.element.is_some_and(|e| e().ct == "p:CT_SlideTransition")
        })
        .map(|f| prop_name(f.field))
}

/// The prop of the extension transition `transition` names and its namespace prefix, if it
/// names one.
fn extension(transition: &BTreeMap<String, Prop>) -> Option<(&String, &'static str)> {
    let ty = <p::SlideTransition as Bound>::binding();
    let names = prop_names(&ty);
    transition.keys().find_map(|key| {
        let (_, Target::Variant(i, j)) = names.iter().find(|(n, _)| n == key)? else {
            return None;
        };
        let xml = ty.fields[*i].choice?().variants[*j].xml;
        let prefix = xml.split_once(':')?.0;
        EXTENSIONS.contains(&prefix).then_some((key, prefix))
    })
}

/// A `p14:dur` prop in milliseconds.
fn milliseconds(value: &Prop) -> Option<u64> {
    match value {
        Prop::String(s) => s.trim().parse().ok(),
        Prop::Number(n) if *n >= 0.0 && n.fract() == 0.0 => Some(*n as u64),
        _ => None,
    }
}

/// `transition` with the speed PowerPoint sets from its duration, without a duration that is
/// its speed's own and without the default speed.
fn normalized(transition: &BTreeMap<String, Prop>) -> BTreeMap<String, Prop> {
    let mut out = transition.clone();
    if let Some(ms) = out.get(DURATION).and_then(milliseconds) {
        let (speed, own) = SPEEDS
            .iter()
            .find(|(_, longest)| ms <= *longest)
            .unwrap_or(&SPEEDS[SPEEDS.len() - 1]);
        out.insert(SPEED.into(), Prop::String((*speed).into()));
        if ms == *own {
            out.remove(DURATION);
        }
    }
    if out.get(SPEED) == Some(&Prop::String(DEFAULT_SPEED.into())) {
        out.remove(SPEED);
    }
    out
}

/// How the transition prop `name` holding `value` is written.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Written {
    /// As the prop, bare in `p:transition`.
    Prop(Prop),
    /// As alternate content.
    Alternate(Node),
}

/// How PowerPoint saves the transition prop `name` holding `value`: alternate content for an
/// extension transition or one with `p14:dur`, normalized; anything else as it is.
pub(crate) fn written(name: &str, value: &Prop) -> Written {
    let Prop::Object(given) = value else {
        return Written::Prop(value.clone());
    };
    if extension(given).is_none() && !given.contains_key(DURATION) {
        return Written::Prop(value.clone());
    }
    let transition = normalized(given);
    let mut fallback = transition.clone();
    fallback.remove(DURATION);
    let requires = match extension(&transition) {
        Some((key, prefix)) => {
            fallback.remove(key);
            fallback.insert("fade".into(), Prop::Bool(true));
            prefix
        }
        None if transition.contains_key(DURATION) => "p14",
        None => return Written::Prop(Prop::Object(transition)),
    };
    let choice = Node::new(CHOICE)
        .prop("requires", Prop::String(requires.into()))
        .prop(name, Prop::Object(transition));
    // An empty element is `true`, as the reader reads it.
    let fallback = Node::new(FALLBACK).prop(
        name,
        if fallback.is_empty() {
            Prop::Bool(true)
        } else {
            Prop::Object(fallback)
        },
    );
    Written::Alternate(Node::new(ALTERNATE_CONTENT).child(choice).child(fallback))
}

/// The duration of a transition with no kind, advance or sound that PowerPoint saves as no
/// transition at all: the duration of its "None" transition, in milliseconds.
const DROPPED_DURATION: u64 = 2000;

/// Why PowerPoint would not keep the transition `value` as written: one holding nothing but
/// `p14:dur` of [`DROPPED_DURATION`] and a speed, which PowerPoint drops, or a `p15:prstTrans`
/// with no preset or with one PowerPoint does not keep.
pub(crate) fn refused(value: &Prop) -> Option<String> {
    let Prop::Object(transition) = value else {
        return None;
    };
    if transition.get(DURATION).and_then(milliseconds) == Some(DROPPED_DURATION)
        && transition.keys().all(|k| k == DURATION || k == SPEED)
    {
        return Some(format!(
            "a transition with no kind, advance or sound and p14:dur {DROPPED_DURATION} is \
             one PowerPoint saves as no transition"
        ));
    }
    let preset = match transition.get("prstTrans")? {
        Prop::Object(o) => o.get("prst"),
        _ => None,
    };
    match preset {
        None => Some(
            "p15:prstTrans states no prst; PowerPoint asks to repair a deck holding one".into(),
        ),
        Some(Prop::String(p)) if PRESETS.contains(&p.as_str()) => None,
        Some(other) => Some(format!(
            "p15:prstTrans prst {other:?} is none of {}; PowerPoint saves it as a fade",
            PRESETS.join(", ")
        )),
    }
}

/// The transition prop of a part of type `ty` that alternate content `node` read from the
/// part stands for: its choice's transition, when `node` is exactly what [`written`] writes
/// for it and the writer does not refuse it. A transition the writer refuses (one another
/// producer wrote with `p14:dur` 2000 and nothing else) stays alternate content, written as
/// read.
pub(crate) fn fold(ty: &TypeBinding, node: &Node) -> Option<(String, Prop)> {
    let name = field(ty)?;
    let Some(Child::Node(choice)) = node.children.first() else {
        return None;
    };
    let value = choice.props.get(&name)?;
    (refused(value).is_none() && written(&name, value) == Written::Alternate(node.clone()))
        .then(|| (name, value.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(pairs: &[(&str, Prop)]) -> Prop {
        Prop::Object(
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
        )
    }

    fn alternate_of(value: &Prop) -> Option<Node> {
        match written("transition", value) {
            Written::Alternate(node) => Some(node),
            Written::Prop(_) => None,
        }
    }

    fn slide() -> TypeBinding {
        <p::Slide as Bound>::binding()
    }

    #[test]
    fn every_part_with_a_transition_holds_it_in_the_transition_prop() {
        for ty in [
            slide(),
            <p::SlideLayout as Bound>::binding(),
            <p::SlideMaster as Bound>::binding(),
        ] {
            assert_eq!(field(&ty).as_deref(), Some("transition"), "{}", ty.ct);
        }
    }

    #[test]
    fn an_extension_transition_takes_a_fade_fallback_and_reads_back_as_the_prop() {
        for (variant, prefix, kind) in [
            ("vortex", "p14", Prop::Bool(true)),
            (
                "prstTrans",
                "p15",
                object(&[("prst", Prop::String("curtains".into()))]),
            ),
            (
                "morph",
                "p159",
                object(&[("option", Prop::String("byWord".into()))]),
            ),
        ] {
            let value = object(&[
                ("spd", Prop::String("slow".into())),
                ("dur", Prop::String("1250".into())),
                (variant, kind),
            ]);
            let node = alternate_of(&value).expect(variant);
            let Child::Node(choice) = &node.children[0] else {
                panic!()
            };
            let Child::Node(fallback) = &node.children[1] else {
                panic!()
            };
            assert_eq!(choice.props["requires"], Prop::String(prefix.into()));
            assert_eq!(
                fallback.props["transition"],
                object(&[
                    ("fade", Prop::Bool(true)),
                    ("spd", Prop::String("slow".into()))
                ])
            );
            assert_eq!(
                fold(&slide(), &node),
                Some(("transition".to_string(), value))
            );
        }
    }

    #[test]
    fn a_standard_transition_stays_a_prop_unless_it_has_a_duration() {
        let value = object(&[("fade", Prop::Bool(true))]);
        assert_eq!(alternate_of(&value), None);
        let value = object(&[
            ("spd", Prop::String("med".into())),
            ("dur", Prop::String("700".into())),
            ("push", object(&[("dir", Prop::String("u".into()))])),
        ]);
        let node = alternate_of(&value).unwrap();
        let Child::Node(choice) = &node.children[0] else {
            panic!()
        };
        let Child::Node(fallback) = &node.children[1] else {
            panic!()
        };
        assert_eq!(choice.props["requires"], Prop::String("p14".into()));
        assert_eq!(
            fallback.props["transition"],
            object(&[
                ("spd", Prop::String("med".into())),
                ("push", object(&[("dir", Prop::String("u".into()))])),
            ])
        );
        assert_eq!(
            fold(&slide(), &node),
            Some(("transition".to_string(), value))
        );
    }

    #[test]
    fn the_fallback_carries_every_prop_but_the_duration() {
        let sound = object(&[("endSnd", Prop::Bool(true))]);
        let value = object(&[
            ("advClick", Prop::Bool(false)),
            ("advTm", Prop::String("2500".into())),
            ("dur", Prop::String("800".into())),
            (
                "morph",
                object(&[("option", Prop::String("byWord".into()))]),
            ),
            ("sndAc", sound.clone()),
            ("spd", Prop::String("slow".into())),
        ]);
        let node = alternate_of(&value).unwrap();
        let Child::Node(fallback) = &node.children[1] else {
            panic!()
        };
        assert_eq!(
            fallback.props["transition"],
            object(&[
                ("advClick", Prop::Bool(false)),
                ("advTm", Prop::String("2500".into())),
                ("fade", Prop::Bool(true)),
                ("sndAc", sound),
                ("spd", Prop::String("slow".into())),
            ])
        );
    }

    #[test]
    fn alternate_content_of_another_form_is_kept() {
        let flash = object(&[("flash", Prop::Bool(true))]);
        let mut node = alternate_of(&flash).unwrap();
        // A fallback other than PowerPoint's own (an authored push).
        let Child::Node(fallback) = &mut node.children[1] else {
            panic!()
        };
        fallback
            .props
            .insert("transition".into(), object(&[("push", Prop::Bool(true))]));
        assert_eq!(fold(&slide(), &node), None);
        // A choice that requires another namespace than the transition's.
        let mut node = alternate_of(&flash).unwrap();
        let Child::Node(choice) = &mut node.children[0] else {
            panic!()
        };
        choice
            .props
            .insert("requires".into(), Prop::String("p15".into()));
        assert_eq!(fold(&slide(), &node), None);
        // No fallback.
        let mut node = alternate_of(&flash).unwrap();
        node.children.pop();
        assert_eq!(fold(&slide(), &node), None);
    }

    #[test]
    fn the_speed_follows_the_duration_as_powerpoint_sets_it() {
        // (duration, the speed written, whether the duration is written), from the duration
        // sweep of the fallback probe.
        for (ms, speed, kept) in [
            ("0", None, true),
            ("300", None, true),
            ("500", None, false),
            ("525", Some("med"), true),
            ("750", Some("med"), false),
            ("775", Some("slow"), true),
            ("1000", Some("slow"), false),
            ("3000", Some("slow"), true),
        ] {
            let value = object(&[
                ("spd", Prop::String("fast".into())),
                ("dur", Prop::String(ms.into())),
                ("vortex", Prop::Bool(true)),
            ]);
            let node = alternate_of(&value).unwrap();
            let Child::Node(choice) = &node.children[0] else {
                panic!()
            };
            let Prop::Object(t) = &choice.props["transition"] else {
                panic!()
            };
            assert_eq!(
                t.get("spd"),
                speed.map(|s| Prop::String(s.into())).as_ref(),
                "{ms}"
            );
            assert_eq!(t.contains_key("dur"), kept, "{ms}");
        }
        // A standard transition whose duration is its speed's own is written bare.
        let value = object(&[
            ("dur", Prop::String("750".into())),
            ("push", Prop::Bool(true)),
        ]);
        assert_eq!(
            written("transition", &value),
            Written::Prop(object(&[
                ("push", Prop::Bool(true)),
                ("spd", Prop::String("med".into()))
            ]))
        );
    }

    #[test]
    fn a_preset_transition_powerpoint_does_not_keep_is_refused() {
        let preset = |p: Prop| object(&[("prstTrans", p)]);
        assert_eq!(
            refused(&preset(object(&[(
                "prst",
                Prop::String("curtains".into())
            )]))),
            None
        );
        assert!(
            refused(&preset(Prop::Bool(true)))
                .unwrap()
                .contains("states no prst")
        );
        assert!(
            refused(&preset(object(&[(
                "prst",
                Prop::String("unknownPreset".into())
            )])))
            .unwrap()
            .contains("saves it as a fade")
        );
        assert_eq!(refused(&object(&[("fade", Prop::Bool(true))])), None);
    }

    #[test]
    fn every_preset_the_authoring_type_lists_is_kept() {
        for preset in PRESETS {
            let value = object(&[(
                "prstTrans",
                object(&[("prst", Prop::String(preset.into()))]),
            )]);
            assert_eq!(refused(&value), None, "{preset}");
        }
    }

    #[test]
    fn alternate_content_holding_a_refused_transition_stays_alternate_content() {
        // tdf160487.pptx of the LibreOffice corpus: what the writer would write for it, were
        // it not refused.
        let dropped = object(&[
            ("dur", Prop::String("2000".into())),
            ("spd", Prop::String("slow".into())),
        ]);
        let Written::Alternate(node) = written("transition", &dropped) else {
            panic!()
        };
        assert_eq!(fold(&slide(), &node), None);
    }

    #[test]
    fn a_transition_powerpoint_drops_is_refused() {
        let dur = |ms: &str| ("dur", Prop::String(ms.into()));
        let slow = ("spd", Prop::String("slow".into()));
        assert!(
            refused(&object(&[dur("2000")]))
                .unwrap()
                .contains("saves as no transition")
        );
        assert!(refused(&object(&[dur("2000"), slow.clone()])).is_some());
        // Kept by PowerPoint (the no-child decks of the fallback probe).
        for kept in [
            object(&[dur("1999")]),
            object(&[dur("2001")]),
            object(&[dur("2000"), ("advTm", Prop::String("3000".into()))]),
            object(&[dur("2000"), ("advClick", Prop::Bool(false))]),
            object(&[dur("2000"), ("fade", Prop::Bool(true))]),
            object(&[
                dur("2000"),
                ("sndAc", object(&[("endSnd", Prop::Bool(true))])),
            ]),
            object(&[slow]),
        ] {
            assert_eq!(refused(&kept), None, "{kept:?}");
        }
    }
}
