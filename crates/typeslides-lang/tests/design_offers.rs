//! What a gallery offers a call of the deck to be swapped to (`docs/design/component-model.md`,
//! 「바꾸기」): the call an element belongs to, what each design would leave of the call, and one
//! swap as the edits of the files it is written in.

use std::collections::BTreeMap;

use crate::common::applied;
use crate::swap_edits::{SUMMARY, deck_with_components, path_of, replaced, tree};
use crate::versions;
use typecore_doc::Files;
use typecore_lang::ast::node_at;
use typecore_model::assets::{AssetError, DocumentFiles, FileBytes};
use typecore_registry::node::ElementPath;
use typecore_registry::{Child, Node, Prop};
use typeslides_doc::{ENTRY, build};
use typeslides_lang::{
    DesignOffer, DesignOffers, design_call, design_offers, design_swap_sources, swap_design_edits,
};
use typeslides_registry::Registry;
use typeslides_registry::contract::{DeckComponents, Level};
use typeslides_registry::pins::CONFIG;

/// The deck's files, of which the listed ones alone may be read.
pub struct Only<'a> {
    pub files: &'a Files,
    pub read: &'a [&'a str],
}

impl DocumentFiles for Only<'_> {
    fn paths(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        self.files.paths()
    }

    fn contains(&self, path: &str) -> bool {
        self.files.contains(path)
    }

    fn read(&self, path: &str) -> Result<FileBytes<'_>, AssetError> {
        assert!(self.read.contains(&path), "{path} is read");
        self.files.read(path)
    }
}

/// The node at the end of `path` below `node`.
fn first_drawn(node: &Node) -> &Node {
    let below = node.children.iter().find_map(|c| match c {
        Child::Node(n) => Some(&**n),
        Child::Text(_) => None,
    });
    below.map_or(node, first_drawn)
}

fn offers(files: &Files, component: &str, key: &str) -> DesignOffers {
    let registry = Registry::shared();
    let components = DeckComponents::of_files(registry, files);
    let root = tree(files);
    let call = path_of(&root, component, key);
    design_offers(registry, &components, files, &root, &call).expect("the call's designs")
}

fn offer(design: &str, hidden: &[&str], removed: &[&str]) -> DesignOffer {
    let owned = |names: &[&str]| names.iter().map(ToString::to_string).collect();
    DesignOffer {
        design: design.to_string(),
        hidden: owned(hidden),
        removed: owned(removed),
        needs_update: false,
    }
}

#[test]
fn an_element_belongs_to_the_outermost_call_that_draws_it() {
    let registry = Registry::shared();
    let files = replaced(
        deck_with_components(),
        SUMMARY,
        "      <DateTime key=\"date\" />",
        "      <Box key=\"row\" position=\"absolute\" inset=\"1cm auto auto 1cm\"><KpiTile key=\"held\" label=\"재고\" value=\"7\" /></Box>\n      <DateTime key=\"date\" />",
    );
    let files = replaced(
        files,
        SUMMARY,
        "import { BulletList,",
        "import { Box, BulletList,",
    );
    let components = DeckComponents::of_files(registry, &files);
    let root = tree(&files);
    let of = |path: &ElementPath| design_call(registry, &components, path);
    let call = |component: &str, key: &str| {
        let path = path_of(&root, component, key);
        of(&node_at(&root, &path).expect("the call").path)
            .map(|c| (c.element.to_string() == path, c.component, c.level))
    };

    // A call of the library, one by an alias, and one inside a layout.
    let block = |component: &str| Some((true, component.to_string(), Level::Block));
    assert_eq!(call("KpiTile", "kpi"), block("KpiTile"));
    assert_eq!(call("TakeawayBand", "band"), block("KeyMessage"));
    assert_eq!(call("KpiTile", "held"), block("KpiTile"));

    // What the design of the deck's own component drew belongs to the component's call.
    let card = path_of(&root, "Card", "card");
    let node = node_at(&root, &card).expect("the card");
    let drawn = first_drawn(node);
    assert_ne!(
        drawn.path, node.path,
        "the design drew an element of its own"
    );
    let found = of(&drawn.path).expect("the card's call");
    assert_eq!(
        (found.element.to_string(), found.component.as_str()),
        (card, "Card")
    );

    // An element no component with designs drew belongs to none.
    let row = path_of(&root, "Box", "row");
    let row = &node_at(&root, &row).expect("the box").path;
    assert_eq!(of(row), None);
}

#[test]
fn each_design_says_what_a_swap_to_it_hides_and_takes_out() {
    let files = deck_with_components();
    let kpi = offers(&files, "KpiTile", "kpi");
    assert_eq!(
        (kpi.component.as_str(), kpi.design.as_str()),
        ("KpiTile", "basic")
    );
    assert_eq!(
        kpi.offers,
        [
            offer("basic", &[], &[]),
            offer("headline", &["delta"], &["upColor"]),
            offer("boxed", &["delta"], &["upColor"]),
        ]
    );
    let card = offers(&files, "Card", "card");
    assert_eq!(card.design, "basic");
    assert_eq!(
        card.offers,
        [
            offer("basic", &["note"], &[]),
            offer("wide", &[], &["ring"])
        ]
    );
    // A call by an alias is offered its component's designs.
    let band = offers(&files, "TakeawayBand", "band");
    assert_eq!(
        (band.component.as_str(), band.design.as_str()),
        ("KeyMessage", "band")
    );
    assert!(band.offers.iter().any(|o| o.design == "subtle"));
}

/// A deck that pins no version builds the component at its first: a design published for the
/// second is offered as one the component is to be updated for, and the design the call draws
/// through is offered as it draws.
#[test]
fn a_design_of_a_newer_component_is_offered_as_needing_the_update() {
    let files = versions::deck(versions::TILE);
    let registry = versions::registry();
    let root = tree(&files);
    let call = path_of(&root, "KpiTile", "kpi");
    let found = design_offers(&registry, &DeckComponents::default(), &files, &root, &call)
        .expect("the call's designs");
    let needing: Vec<(&str, bool)> = found
        .offers
        .iter()
        .map(|o| (o.design.as_str(), o.needs_update))
        .collect();
    assert_eq!(needing, [("basic", false), ("headline", true)]);
}

/// The edits of a swap are those `typeslides edit` lowers over the whole deck, made from the
/// module the call is written in and the config alone, with the variant files for an alias's
/// call, whose keys the new tag writes anew.
#[test]
fn a_swap_reads_the_files_of_its_call_and_writes_the_settings_laid_over_it() {
    let registry = Registry::shared();
    let mut files = deck_with_components();
    let variant = "variants/audience/exec.json";
    files.insert(
        variant.into(),
        br#"{ "values": { "slides/summary.tsx#default/Slide[\"summary\"]/TakeawayBand[\"band\"]@frame.y": "14cm" } }"#
            .to_vec(),
    );
    // The deck's config goes on pinning its library.
    let axis = r#"{ "variants": { "audience": [{ "id": "exec", "label": "Executives" }] },"#;
    let files = replaced(files, CONFIG, "{", axis);
    let components = DeckComponents::of_files(registry, &files);
    let root = tree(&files);

    // A tile to another design, its number in another size.
    let tile = path_of(&root, "KpiTile", "kpi");
    let read = Only {
        files: &files,
        read: &[SUMMARY, CONFIG],
    };
    let settings = BTreeMap::from([("valueSize".to_string(), Prop::String("66pt".into()))]);
    let made = design_swap_sources(
        registry,
        &components,
        &read,
        &root,
        &tile,
        "headline",
        &settings,
    )
    .expect("the swap");
    let whole = swap_design_edits(
        registry,
        Some(&components),
        &files,
        &root,
        &tile,
        "headline",
    )
    .expect("the swap over the whole deck");
    assert_eq!(made.swap, whole);
    let swapped = applied(&files, &made.edits);
    let text = String::from_utf8_lossy(&swapped[SUMMARY]).into_owned();
    let call = text
        .lines()
        .find(|l| l.contains("key=\"kpi\""))
        .expect("the tile's call");
    assert!(
        call.contains("design=\"headline\"") && call.contains("valueSize=\"66pt\""),
        "{call}"
    );
    assert!(!call.contains("upColor"), "{call}");
    build(&swapped, ENTRY, None).expect("the swapped deck builds");

    // The design it draws through already: the setting is written, and nothing else.
    let made = design_swap_sources(
        registry,
        &components,
        &read,
        &root,
        &tile,
        "basic",
        &settings,
    )
    .expect("the setting");
    assert!(made.swap.edits.is_empty(), "{:?}", made.swap);
    let kept = String::from_utf8_lossy(&files[SUMMARY]).into_owned();
    let set = String::from_utf8_lossy(&applied(&files, &made.edits)[SUMMARY]).into_owned();
    assert_eq!(set.replacen(" valueSize=\"66pt\"", "", 1), kept);

    // A setting of no value is taken out of the call; of one the call does not state, nothing
    // is written.
    let none = BTreeMap::from(["upColor", "valueSize"].map(|s| (s.to_string(), Prop::Null)));
    let made = design_swap_sources(registry, &components, &read, &root, &tile, "basic", &none)
        .expect("the setting taken out");
    let without = String::from_utf8_lossy(&applied(&files, &made.edits)[SUMMARY]).into_owned();
    assert_eq!(
        without,
        kept.replacen(" upColor=\"#1B5E20\"", "", 1),
        "{:?}",
        made.edits
    );

    // An alias's call takes its component's tag, and its variant value the new key.
    let band = path_of(&root, "TakeawayBand", "band");
    let read = Only {
        files: &files,
        read: &[SUMMARY, CONFIG, variant],
    };
    let none = BTreeMap::new();
    let made = design_swap_sources(registry, &components, &read, &root, &band, "subtle", &none)
        .expect("the alias's swap");
    let swapped = applied(&files, &made.edits);
    let keys = String::from_utf8_lossy(&swapped[variant]).into_owned();
    assert!(keys.contains("KeyMessage[\\\"band\\\"]@frame.y"), "{keys}");
}
