//! New keys for the slides, slide layouts and masters of a deck, and all that names them.

use std::collections::BTreeMap;

use typecore_model::held::Held;
use typecore_model::parts::{Chart, ChartDrawing, Diagram, ExtendedChart, ThemeOverride};
use typecore_model::relationship::{ProductTarget, RelTarget, Relationship};
use typeslides_model::deck::{
    Deck, HandoutMaster, Layout, Master, Notes, NotesMaster, PreservedPart, PreservedRel,
    SLIDE_RELATIONSHIP, Section, Slide,
};

fn to_slide(key: &str) -> RelTarget {
    RelTarget::Product(ProductTarget::Unit(key.into()))
}

/// The slides `a` and `b` under the layouts `x` and `y` of the master `m`, with every list of
/// relationships of a deck holding one that leads to `a`.
fn deck() -> Deck {
    let rels = || {
        vec![Relationship {
            id: "rId1".into(),
            kind: SLIDE_RELATIONSHIP,
            target: to_slide("a"),
        }]
    };
    let theme_override = || {
        Some(ThemeOverride {
            rels: rels(),
            ..ThemeOverride::default()
        })
    };
    let layout = |key: &str| Layout {
        key: key.into(),
        rels: rels(),
        theme_override: theme_override(),
        ..Layout::default()
    };
    let slide = |key: &str, layout: &str| {
        Slide::shared(Slide {
            key: key.into(),
            layout: layout.into(),
            rels: rels(),
            theme_override: theme_override(),
            comment_rels: rels(),
            notes: Some(Notes {
                rels: rels(),
                theme_override: theme_override(),
                ..Notes::default()
            }),
            ..Slide::default()
        })
    };
    let kept = |from: &str| PreservedPart {
        from: from.into(),
        rels: vec![PreservedRel {
            id: "rId1".into(),
            rel_type: "slide".into(),
            target: to_slide("a"),
        }],
        ..PreservedPart::default()
    };
    Deck {
        presentation_rels: rels(),
        presentation_properties_rels: rels(),
        view_properties_rels: rels(),
        table_styles_rels: rels(),
        theme_variant_rels: rels(),
        masters: vec![Master {
            key: "m".into(),
            rels: rels(),
            theme_rels: rels(),
            layouts: vec![layout("x"), layout("y")],
            ..Master::default()
        }],
        notes_master: Some(NotesMaster {
            rels: rels(),
            theme_rels: rels(),
            ..NotesMaster::default()
        }),
        handout_master: Some(HandoutMaster {
            rels: rels(),
            theme_rels: rels(),
            ..HandoutMaster::default()
        }),
        slides: vec![slide("a", "x"), slide("b", "y")],
        sections: vec![Section {
            name: "All".into(),
            slides: vec!["a".into(), "b".into()],
        }],
        charts: vec![Held::new(Chart {
            rels: rels(),
            user_shapes: Some(ChartDrawing {
                rels: rels(),
                ..ChartDrawing::default()
            }),
            theme_override: theme_override(),
            ..Chart::default()
        })],
        extended_charts: vec![Held::new(ExtendedChart {
            rels: rels(),
            theme_override: theme_override(),
            ..ExtendedChart::default()
        })],
        diagrams: vec![Held::new(Diagram {
            data_rels: rels(),
            drawing_rels: rels(),
            ..Diagram::default()
        })],
        preserved_parts: [
            "slide:a",
            "notes:b",
            "layout:a",
            "layout:x",
            "master:m",
            "master:a",
            "presentation",
            "notesMaster",
        ]
        .map(kept)
        .to_vec(),
        ..Deck::default()
    }
}

fn keys(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    let owned = pairs.iter().map(|(from, to)| (from, to));
    owned
        .map(|(from, to)| ((*from).into(), (*to).into()))
        .collect()
}

fn from(deck: &Deck) -> Vec<&str> {
    let parts = deck.preserved_parts.iter();
    parts.map(|part| part.from.as_str()).collect()
}

#[test]
fn slides_that_change_keys_are_named_by_the_new_ones_everywhere() {
    let mut deck = deck();
    for rels in deck.all_rels() {
        assert_eq!(rels.len(), 1, "every list of the deck leads to a slide");
    }
    deck.rename_slides(&keys(&[("a", "b"), ("b", "a")]));

    let slides: Vec<&str> = deck.slides.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(slides, ["b", "a"]);
    assert_eq!(deck.sections[0].slides, ["b", "a"]);
    for (at, rels) in deck.all_rels().into_iter().enumerate() {
        assert_eq!(rels[0].target, to_slide("b"), "list {at}");
    }
    let kept = deck.preserved_parts.iter().flat_map(|part| &part.rels);
    assert!(kept.map(|rel| &rel.target).all(|to| *to == to_slide("b")));
    let others = ["layout:a", "layout:x", "master:m", "master:a"];
    let own = ["slide:b", "notes:a"].into_iter().chain(others);
    let expected: Vec<&str> = own.chain(["presentation", "notesMaster"]).collect();
    assert_eq!(from(&deck), expected);
}

#[test]
fn slide_layouts_and_masters_that_change_keys_are_named_by_the_new_ones() {
    let mut deck = deck();
    deck.rename_layouts(&keys(&[("x", "y"), ("y", "x"), ("a", "z")]));
    let layouts = deck.masters[0].layouts.iter().map(|l| l.key.as_str());
    assert_eq!(layouts.collect::<Vec<_>>(), ["y", "x"]);
    let followed = deck.slides.iter().map(|s| s.layout.as_str());
    assert_eq!(followed.collect::<Vec<_>>(), ["y", "x"]);
    assert_eq!(from(&deck)[2..4], ["layout:z", "layout:y"]);

    deck.rename_masters(&keys(&[("m", "main")]));
    assert_eq!(deck.masters[0].key, "main");
    assert_eq!(from(&deck)[4..6], ["master:main", "master:a"]);
    let slides: Vec<&str> = deck.slides.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(slides, ["a", "b"], "the slides keep theirs");
}
