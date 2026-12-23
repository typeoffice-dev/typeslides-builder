//! A picture bullet (`a:buBlip`) states its file by path, as every picture does, and the deck
//! it builds names that file through a relationship.

use crate::common;

use std::collections::BTreeMap;

use common::{list, n, theme};
use typecore_doc::Built;
use typecore_model::relationship::RelTarget;
use typecore_model::schema::a;
use typecore_registry::{Node, Prop, object};
use typeslides_doc::{DeckModel, lay_out};
use typeslides_model::schema::p;
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};

const SWATCH: &[u8] = include_bytes!("../../../testing/feature-deck/deck/media/text-swatch.png");
const PATH: &str = "media/text-swatch.png";

fn deck() -> Node {
    let master = Node::new("Master")
        .prop("id", "m".into())
        .child(theme())
        .child(Node::new("Layout").prop("id", "l".into()));
    let paragraph = |text: &str| {
        object([
            (
                "pPr",
                object([
                    (
                        "buBlip",
                        object([("blip", object([("rEmbed", PATH.into())]))]),
                    ),
                    ("indent", n(-266_700.0)),
                    ("marL", n(266_700.0)),
                ]),
            ),
            (
                "r",
                list(vec![object([
                    ("rPr", object([("lang", "en-US".into())])),
                    ("t", text.into()),
                ])]),
            ),
        ])
    };
    let frame = object([
        ("x", n(571_500.0)),
        ("y", n(571_500.0)),
        ("width", n(5_715_000.0)),
        ("height", n(2_476_500.0)),
    ]);
    let shape = Node::new("Shape")
        .keyed("bullets")
        .prop("frame", frame)
        .prop("geometry", "rect".into())
        .prop(
            "txBody",
            object([
                ("bodyPr", object([("wrap", "square".into())])),
                ("lstStyle", Prop::Bool(true)),
                ("p", list(vec![paragraph("first"), paragraph("second")])),
            ]),
        );
    Node::new("Presentation")
        .child(master)
        .child(Node::new("Slide").prop("layout", "l".into()).child(shape))
}

fn built() -> Built {
    let mut files = BTreeMap::new();
    files.insert(PATH.to_owned(), SWATCH.to_vec());
    let built = build_deck(&Registry::new(&PRESENTATION_COMPONENTS), &deck(), &files)
        .unwrap_or_else(|f| panic!("{f:?}"));
    lay_out(built, &files, None).unwrap_or_else(|e| panic!("{e}"))
}

/// The `r:embed` of each paragraph's bullet picture on the slide's one shape.
fn bullet_ids(built: &Built) -> Vec<String> {
    let deck_model = DeckModel::of(built);
    let tree = deck_model.deck.slides[0]
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
        .expect("the slide has a shape tree");
    let [p::GroupShapeChoiceChoice::Sp(shape)] = tree.choice.as_slice() else {
        panic!("{:?} is not one shape", tree.choice);
    };
    shape
        .tx_body
        .as_deref()
        .expect("a text body")
        .p
        .iter()
        .map(|para| {
            let Some(a::TextParagraphPropertiesChoice4Choice::BuBlip(bullet)) =
                para.p_pr.as_deref().and_then(|p| p.choice_4.as_ref())
            else {
                panic!("{para:?} has no picture bullet");
            };
            bullet
                .blip
                .as_deref()
                .and_then(|b| b.r_embed.clone())
                .expect("a picture bullet names a file")
        })
        .collect()
}

#[test]
fn a_picture_bullet_names_its_file_through_a_relationship() {
    let built = built();
    let ids = bullet_ids(&built);
    assert_eq!(ids.len(), 2);
    assert_eq!(ids[0], ids[1], "one file, one relationship");
    let deck_model = DeckModel::of(&built);
    let rel = deck_model.deck.slides[0]
        .rels
        .iter()
        .find(|r| r.id == ids[0])
        .unwrap_or_else(|| {
            panic!(
                "no relationship {:?} in {:?}",
                ids[0], deck_model.deck.slides[0].rels
            )
        });
    assert_eq!(rel.target, RelTarget::Asset(PATH.to_owned()));
}
