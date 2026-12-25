//! A slide pattern on a deck (`docs/design/component-model.md`, slide patterns): the pattern
//! is placed on the deck's slide layout that holds the placeholders it fills, the capacity of
//! a slot that fills a placeholder is what the placeholder takes, and a deck without such a
//! slide layout is told so with the closest one.

use crate::common;

use std::path::Path;

use common::app_fonts;
use typecore_doc::Files;
use typecore_registry::{Child, Node};
use typeslides_doc::{ENTRY, read_folder};
use typeslides_lang::{
    DeckContext, DeckLayouts, LayoutHolds, PatternRole, Placement, built, describe_deck,
    layouts_lacking, pattern_layout, run, search_patterns, search_patterns_in,
};

const ENTRY_TEXT: &str = r#"import { Presentation } from "@typeslides/components";
import { ExampleMaster } from "./masters/master";
import Cover from "./slides/cover";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Cover />
  </Presentation>
);
"#;

fn package() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/components")
}

/// A deck on the master every example and pattern is built with.
fn shared() -> Files {
    let mut files = Files::new();
    for name in ["master.tsx", "theme.ts"] {
        let bytes = std::fs::read(package().join("catalog/examples/_shared").join(name))
            .expect("the shared master");
        files.insert(format!("masters/{name}"), bytes);
    }
    files.insert(
        "slides/cover.tsx".into(),
        std::fs::read(package().join("catalog/examples/Cover.tsx")).expect("the cover pattern"),
    );
    files.insert(ENTRY.into(), ENTRY_TEXT.as_bytes().to_vec());
    files
}

/// The quarterly deck: its one master has one slide layout, title and content.
fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

fn context(files: &Files) -> DeckContext {
    let fonts = app_fonts();
    let (built, tree) = built(run(files, ENTRY, Some(&fonts))).expect("the deck builds");
    describe_deck(&built, &tree, files, Some(&fonts))
}

#[test]
fn every_pattern_is_placed_on_the_slide_layout_of_its_type_on_the_shared_master() {
    let files = shared();
    let context = context(&files);
    let hits = search_patterns_in(&context, &files, "", None, usize::MAX);
    let all = search_patterns("", None, usize::MAX);
    assert_eq!(hits.len(), all.len());
    for hit in &hits {
        let fit = hit.deck.as_ref().expect("a hit against a deck");
        assert_eq!(fit.layout.placement, Placement::Placed, "{}", hit.id);
        assert_eq!(
            fit.layout.layout.as_deref(),
            Some(hit.layout.as_str()),
            "{}",
            hit.id
        );
        assert!(fit.layout.missing.is_empty());
        assert_eq!(fit.slots.len(), hit.roles.len());
    }
    // Without a deck there is no fit.
    assert!(all.iter().all(|h| h.deck.is_none()));
}

/// The slide `key` under the evaluated `node`; the component that returns it stands above it.
fn slide<'t>(node: &'t Node, key: &str) -> Option<&'t Node> {
    if node.component == "Slide" && node.key.as_deref() == Some(key) {
        return Some(node);
    }
    node.children.iter().find_map(|child| match child {
        Child::Node(child) => slide(child, key),
        Child::Text(_) => None,
    })
}

/// A slide that calls a pattern stands only on the layouts that hold what the pattern fills; one
/// that calls none stands on any.
#[test]
fn a_layout_tells_what_it_lacks_for_the_pattern_of_a_slide() {
    let files = shared();
    let fonts = app_fonts();
    let (deck, tree) = built(run(&files, ENTRY, Some(&fonts))).expect("the deck builds");
    let cover = slide(&tree, "cover").expect("the cover");
    let lacking = layouts_lacking(&deck, &files, cover);
    assert!(!lacking.contains_key("title"), "{lacking:?}");
    assert!(!lacking["blank"].is_empty(), "{lacking:?}");

    let files = quarterly();
    let (deck, tree) = built(run(&files, ENTRY, Some(&fonts))).expect("the deck builds");
    let none = slide(&tree, "results").expect("a slide that calls no pattern");
    assert!(layouts_lacking(&deck, &files, none).is_empty());
}

/// A role's own capacity, as a slot states it: the most items of a list (one for any other
/// role) and the most characters of a text or of a list's plain items.
struct Own {
    items: u32,
    chars: Option<u32>,
}

fn capacity(role: &PatternRole) -> Own {
    if role.kind == "list" {
        Own {
            items: role.max.unwrap_or(1),
            chars: match role.items.as_slice() {
                [plain] if plain.name.is_empty() => plain.chars,
                _ => None,
            },
        }
    } else {
        Own {
            items: 1,
            chars: role.chars,
        }
    }
}

#[test]
fn a_slot_that_fills_a_placeholder_takes_what_the_placeholder_takes() {
    let files = shared();
    let context = context(&files);
    let hits = search_patterns_in(&context, &files, "", None, usize::MAX);
    let mut narrowed = 0;
    for hit in &hits {
        let fit = hit.deck.as_ref().expect("a hit against a deck");
        for (here, role) in fit.slots.iter().zip(&hit.roles) {
            assert_eq!(here.name, role.name);
            let own = capacity(role);
            // The deck never takes more than the pattern's own capacity.
            assert!(here.items <= own.items, "{} {}", hit.id, here.name);
            assert!(here.chars <= own.chars, "{} {}", hit.id, here.name);
            if here.placeholder.is_some() && (here.items, here.chars) != (own.items, own.chars) {
                narrowed += 1;
            }
            if here.placeholder.is_none() {
                assert_eq!((here.items, here.chars), (own.items, own.chars));
            }
        }
    }
    assert!(narrowed > 0, "no slot was narrowed by its placeholder");
    // Two content placeholders: the left and the right slot fill each its own.
    let two = hits
        .iter()
        .find(|h| h.id == "TwoOptions")
        .expect("two options");
    let slots = &two.deck.as_ref().expect("fit").slots;
    let by = |name: &str| slots.iter().find(|s| s.name == name).expect("slot");
    assert_eq!(by("left").placeholder.as_deref(), Some("body"));
    assert_eq!(by("right").placeholder.as_deref(), Some("body#2"));
    assert_eq!(by("title").placeholder.as_deref(), Some("title"));
    // The picture of a picture pattern fills the layout's picture placeholder, which no role name
    // says: the design's tree does.
    let caption = hits
        .iter()
        .find(|h| h.id == "PictureCaption")
        .expect("picture caption");
    let slots = &caption.deck.as_ref().expect("fit").slots;
    let picture = slots.iter().find(|s| s.name == "picture").expect("slot");
    assert_eq!(picture.placeholder.as_deref(), Some("pic"));
}

#[test]
fn a_deck_with_no_slide_layout_for_a_pattern_is_told_so_with_the_closest() {
    let context = context(&quarterly());
    // One master with one slide layout, title and content.
    let cover = pattern_layout(&context, "Cover", None).expect("the pattern");
    assert_eq!(cover.placement, Placement::PatternLayoutMissing);
    assert_eq!(cover.missing, ["ctrTitle", "subTitle"]);
    let two = pattern_layout(&context, "TwoOptions", None).expect("the pattern");
    assert_eq!(two.placement, Placement::PatternLayoutMissing);
    assert_eq!(two.layout.as_deref(), Some("title-content"));
    assert_eq!(two.missing, ["body"]);
    let timeline = pattern_layout(&context, "Timeline", None).expect("the pattern");
    assert_eq!(timeline.placement, Placement::Placed);
    assert!(pattern_layout(&context, "no-such-pattern", None).is_err());
}

/// Slide layouts as a deck states them.
struct Layouts(Vec<LayoutHolds>);

impl DeckLayouts for Layouts {
    fn layout_holds(&self) -> Vec<LayoutHolds> {
        self.0.clone()
    }
}

#[test]
fn a_content_placeholder_of_no_type_counts_as_a_body() {
    // PowerPoint's own two-content layout states its content placeholders with no type.
    let deck = Layouts(vec![LayoutHolds {
        id: "two".into(),
        kind: Some("twoObj".into()),
        types: ["title", "obj", "obj", "sldNum"].map(String::from).to_vec(),
    }]);
    let two = pattern_layout(&deck, "TwoOptions", None).expect("the pattern");
    assert_eq!(two.placement, Placement::Placed, "{two:?}");
    assert_eq!(two.layout.as_deref(), Some("two"));
}
