//! The layout plan of a build holds its parts' plans masters first, then slide layouts, then
//! slides, each in the order the deck holds it, after a full build and after a memoized build
//! that moves slides: the plans move with their slides, and a slide's plan is found by the
//! slide's position.

use crate::common;

use std::path::Path;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::{Changed, Files};
use typecore_font::AppFonts;
use typeslides_doc::{DeckModel, ENTRY, Memo, build, read_folder};
use typeslides_registry::kinds::SLIDE;
use typeslides_registry::layout::PartRef;
use typeslides_registry::part_at;

/// A shape-tree `Box` keyed `key`, holding one rectangle.
fn boxed(key: &str) -> String {
    format!(
        "<Box key=\"{key}\" position=\"absolute\" inset=\"1cm auto auto 1cm\" width=\"8cm\" \
         flexDirection=\"row\"><Shape key=\"{key}-r\" geometry=\"rect\" flexGrow={{1}} \
         flexBasis=\"0cm\" /></Box>"
    )
}

/// The quarterly deck's master with a boxed layout, a second master with a box of its own and
/// a boxed layout, and three boxed slides, the second on the second master's layout.
fn files() -> Files {
    let base =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let mut files: Files = base
        .into_iter()
        .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
        .collect();
    let corporate = String::from_utf8(files["masters/corporate.tsx"].clone()).unwrap();
    let corporate = corporate.replacen(
        "      </Layout>\n",
        &format!("        {}\n      </Layout>\n", boxed("corporate-box")),
        1,
    );
    files.insert("masters/corporate.tsx".into(), corporate.into_bytes());
    files.insert(
        "masters/second.tsx".into(),
        format!(
            "import {{ Box, Layout, Master, Shape, Theme }} from \"@typeslides/components\";\n\
             import {{ corporateTheme }} from \"../theme\";\n\n\
             export function SecondMaster() {{\n  return (\n    <Master id=\"second\">\n      \
             <Theme {{...corporateTheme}} />\n      {}\n      <Layout id=\"plain\" name=\"빈\" type=\"blank\">\n        \
             {}\n      </Layout>\n    </Master>\n  );\n}}\n",
            boxed("master-box"),
            boxed("plain-box")
        )
        .into_bytes(),
    );
    for (i, layout) in [(0, "title-content"), (1, "plain"), (2, "title-content")] {
        files.insert(
            format!("slides/s{i}.tsx"),
            format!(
                "import {{ Box, Shape, Slide }} from \"@typeslides/components\";\n\n\
                 export default function Slide{i}() {{\n  return (\n    <Slide layout=\"{layout}\" key=\"s{i}\">\n      \
                 {}\n    </Slide>\n  );\n}}\n",
                boxed(&format!("slide-box-{i}"))
            )
            .into_bytes(),
        );
    }
    files.insert(
        ENTRY.into(),
        "import { Presentation } from \"@typeslides/components\";\n\
         import { CorporateMaster } from \"./masters/corporate\";\n\
         import { SecondMaster } from \"./masters/second\";\n\
         import Slide0 from \"./slides/s0\";\nimport Slide1 from \"./slides/s1\";\nimport Slide2 from \"./slides/s2\";\n\n\
         export default (\n  <Presentation slideSize={{ width: \"33.867cm\", height: \"19.05cm\" }}>\n    \
         <CorporateMaster />\n    <SecondMaster />\n    <Slide0 />\n    <Slide1 />\n    <Slide2 />\n  </Presentation>\n);\n"
            .as_bytes()
            .to_vec(),
    );
    files
}

/// Each plan's part, as its position in the deck, with the key of the part's own element.
fn plans(built: &Built) -> Vec<(PartRef, String)> {
    let deck_model = DeckModel::of(built);
    built
        .plan
        .parts
        .iter()
        .map(|p| {
            let part = part_at(&built.sites, &deck_model.deck, &p.part).expect("the plan's part");
            let key = match part {
                PartRef::Slide(s) => deck_model.deck.slides[s].key.clone(),
                PartRef::Master(m) => deck_model.deck.masters[m].key.clone(),
                PartRef::Layout { master, layout } => {
                    deck_model.deck.masters[master].layouts[layout].key.clone()
                }
                PartRef::NotesMaster | PartRef::HandoutMaster => {
                    unreachable!("the build lays out no notes or handout master")
                }
            };
            (part, key)
        })
        .collect()
}

/// The unit at each slide's position is that slide, and every slide's plan, found by the
/// slide's position in the build's part order, is the plan the build holds for that slide; a
/// key no slide has finds none.
fn found_by_position(built: &Built) {
    for (at, slide) in DeckModel::of(built).deck.slides.iter().enumerate() {
        assert_eq!(
            built.parts.get(at).map(|unit| &*unit.key),
            Some(slide.key.as_str()),
            "the unit at the slide's position is the slide"
        );
        let by_position = built.plan.part(built.parts.order(), SLIDE, &slide.key);
        let held = built.plan.parts.iter().find(|p| p.of(SLIDE, &slide.key));
        assert!(
            match (by_position, held) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            },
            "the plan of slide {} found by its position",
            slide.key
        );
    }
    assert!(
        built
            .plan
            .part(built.parts.order(), SLIDE, "no-such-slide")
            .is_none()
    );
}

fn memo_build(memo: &mut Memo, files: &Files, fonts: &Arc<AppFonts>, changed: &[&str]) -> Built {
    let changed = Changed::Files(changed.iter().map(|p| (*p).to_string()).collect());
    let kept = memo
        .build(files, ENTRY, Some(fonts), &changed)
        .expect("the deck builds");
    let full = build(files, ENTRY, Some(fonts)).expect("the deck builds");
    assert!(
        kept == full,
        "the memoized build differs from the full build"
    );
    kept
}

#[test]
fn the_plans_stand_masters_layouts_slides_and_move_with_their_slides() {
    let fonts = common::app_fonts();
    let mut files = files();
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the deck builds");
    let layout = |master, layout| PartRef::Layout { master, layout };
    let parts = |slides: [&str; 3]| {
        vec![
            (PartRef::Master(1), "second".to_owned()),
            (layout(0, 0), "title-content".to_owned()),
            (layout(1, 0), "plain".to_owned()),
            (PartRef::Slide(0), slides[0].to_owned()),
            (PartRef::Slide(1), slides[1].to_owned()),
            (PartRef::Slide(2), slides[2].to_owned()),
        ]
    };
    assert_eq!(plans(&first), parts(["s0", "s1", "s2"]));
    found_by_position(&first);
    let deck = String::from_utf8(files[ENTRY].clone()).unwrap();
    files.insert(
        ENTRY.into(),
        deck.replacen(
            "    <Slide0 />\n    <Slide1 />\n    <Slide2 />\n",
            "    <Slide2 />\n    <Slide0 />\n    <Slide1 />\n",
            1,
        )
        .into_bytes(),
    );
    let moved = memo_build(&mut memo, &files, &fonts, &[ENTRY]);
    assert_eq!(plans(&moved), parts(["s2", "s0", "s1"]));
    found_by_position(&moved);
}
