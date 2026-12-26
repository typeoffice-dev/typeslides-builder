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
fn a_transition_to_a_side_states_it() {
    for (variant, side) in SIDES {
        let other = if side == "l" { "r" } else { "l" };
        let to = |side: &str| object(&[("dir", Prop::String(side.into()))]);
        for (given, stands) in [
            (Prop::Bool(true), side),
            (object(&[]), side),
            (to(side), side),
            (to(other), other),
        ] {
            let node = alternate_of(&object(&[(variant, given)])).expect(variant);
            let Child::Node(choice) = &node.children[0] else {
                panic!()
            };
            assert_eq!(
                choice.props["transition"],
                object(&[(variant, to(stands))]),
                "{variant}"
            );
        }
        // A file that leaves the side out is written as it was read.
        let mut read = alternate_of(&object(&[(variant, to(side))])).expect(variant);
        let Child::Node(choice) = &mut read.children[0] else {
            panic!()
        };
        let bare = object(&[(variant, Prop::Bool(true))]);
        choice.props.insert("transition".into(), bare);
        assert_eq!(fold(&slide(), &read), None, "{variant}");
    }
    let bare = object(&[("warp", Prop::Bool(true))]);
    let node = alternate_of(&bare).expect("alternate content");
    assert_eq!(
        fold(&slide(), &node),
        Some(("transition".to_string(), bare))
    );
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
