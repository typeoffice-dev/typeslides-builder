//! The lookups over a build's sites read one part and answer what a walk over every site
//! answers: on a full build, on memoized builds after edits of a slide and of the slide list,
//! and on a preview. One text edit takes the slide table of the build before and one lookup
//! reads one part's sites, at 20 slides and at 200; edits made again and again keep one run
//! per part and one table entry per slide.

use crate::common;

use std::collections::BTreeSet;
use std::iter;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_registry::diagnostic::Code;
use typecore_registry::part::PartId;
use typecore_registry::sites::{Sites, listed_at, sites_work};
use typeslides_doc::steps::block_on;
use typeslides_doc::{DeckModel, ENTRY, Memo, VariantSelection, build, read_folder};
use typeslides_registry::kinds::{LAYOUT, MASTER, PageMaster, SLIDE, layout_id};
use typeslides_registry::layout::PartRef;
use typeslides_registry::{
    part_at, part_id, part_sites, shape_at, states_page_master, written_at, written_through,
};

fn folder(path: &str) -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).expect("the deck reads")
}

/// `files` with `from` replaced by `to` in `path`, once.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

/// Checks every lookup of `built` against a walk over all of its sites.
fn lookups_answer_as_a_walk(built: &Built, what: &str) {
    let sites: &Sites = &built.sites;
    let all: Vec<_> = sites.shapes.iter().collect();
    let deck_model = DeckModel::of(built);
    assert_eq!(
        sites.parts.units.len(),
        deck_model.deck.slides.len(),
        "{what}: one run per slide"
    );
    let deck = &deck_model.deck;
    // One run per master, held under the master and under each of its layouts.
    let mut outside = 0;
    for master in &deck.masters {
        let run = sites.parts.outside.get(&PartId::new(MASTER, &master.key));
        for layout in &master.layouts {
            let held = sites
                .parts
                .outside
                .get(&layout_id(&master.key, &layout.key));
            assert!(
                matches!((run, held), (Some(a), Some(b)) if Arc::ptr_eq(a, b))
                    || (run.is_none() && held.is_none()),
                "{what}: one run per master"
            );
        }
        outside += run.map_or(0, |_| 1 + master.layouts.len());
    }
    // The notes master's and the handout master's runs, one entry for each the deck writes.
    let page_masters: Vec<PartRef> = [PartRef::NotesMaster, PartRef::HandoutMaster]
        .into_iter()
        .filter(|part| part_id(deck, *part).is_some_and(|id| sites.parts.outside.contains_key(&id)))
        .collect();
    outside += page_masters.len();
    assert_eq!(
        sites.parts.outside.len(),
        outside,
        "{what}: one run per master"
    );
    let parts = (0..deck.slides.len())
        .map(PartRef::Slide)
        .chain((0..deck.masters.len()).map(PartRef::Master))
        .chain(deck.masters.iter().enumerate().flat_map(|(master, m)| {
            (0..m.layouts.len()).map(move |layout| PartRef::Layout { master, layout })
        }))
        .chain(page_masters);
    for part in parts {
        let id = part_id(deck, part).expect("every part of the build has a unit");
        assert_eq!(part_at(sites, deck, &id), Some(part), "{what}: {id:?}");
        for s in part_sites(sites, deck, part)
            .iter()
            .filter(|s| s.part == id)
        {
            assert_eq!(
                shape_at(sites, deck, part, &s.location),
                Some(s),
                "{what}: {part:?} {:?}",
                s.location
            );
            if let Some(source) = &s.site.source {
                assert_eq!(
                    written_at(sites, deck, part, source),
                    sites.written_at(id.kind, &id.key, source),
                    "{what}: {part:?} {source:?}"
                );
                assert_eq!(
                    written_through(sites, deck, part, source, &s.site.call_stack),
                    sites.written_through(id.kind, &id.key, source, &s.site.call_stack),
                    "{what}: {part:?} {source:?}"
                );
            }
        }
    }
    for s in &all {
        let walked = all
            .iter()
            .find(|o| o.part == s.part && o.location == s.location)
            .copied();
        assert_eq!(
            sites.shape_at(s.part.kind, &s.part.key, &s.location),
            walked,
            "{what}: {:?} {:?}",
            s.part,
            s.location
        );
        if let Some(source) = &s.site.source {
            let walked = all
                .iter()
                .filter(|o| o.part == s.part && o.site.source.as_ref() == Some(source))
                .count();
            assert_eq!(
                sites.written_at(s.part.kind, &s.part.key, source),
                walked,
                "{what}: {source:?}"
            );
            let walked = all
                .iter()
                .filter(|o| {
                    o.part == s.part
                        && o.site.source.as_ref() == Some(source)
                        && o.site.call_stack == s.site.call_stack
                })
                .count();
            assert_eq!(
                sites.written_through(s.part.kind, &s.part.key, source, &s.site.call_stack),
                walked,
                "{what}: {source:?} through {:?}",
                s.site.call_stack
            );
        }
    }
    // A place no element stands at is no element.
    assert_eq!(sites.unit_shape_at(0, &[9999]), None, "{what}");
    assert_eq!(
        sites.shape_at(LAYOUT, "no-such-layout", &[0]),
        None,
        "{what}"
    );
    for (i, slide) in deck_model.deck.slides.iter().enumerate() {
        let first = deck_model
            .deck
            .slides
            .iter()
            .position(|s| s.key == slide.key);
        assert_eq!(
            sites.unit_keyed(SLIDE, &slide.key),
            first,
            "{what}: slide {i}"
        );
        let at = listed_at(&sites.units[i]).cloned();
        assert_eq!(sites.listed_source(i), at.as_ref(), "{what}: slide {i}");
        if let Some(at) = at {
            let walked = sites
                .units
                .iter()
                .filter(|s| listed_at(s) == Some(&at))
                .count();
            assert_eq!(sites.units_listed_at(&at), walked, "{what}: slide {i}");
        }
    }
    assert_eq!(sites.unit_keyed(SLIDE, "no-such-slide"), None, "{what}");
    assert_eq!(
        sites.listed_source(deck_model.deck.slides.len()),
        None,
        "{what}"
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
fn the_lookups_answer_as_a_walk_over_every_site() {
    let fonts = common::app_fonts();
    for deck in [
        "../../testing/feature-deck/deck",
        "../../testing/decks/quarterly",
    ] {
        let files = folder(deck);
        let full = build(&files, ENTRY, Some(&fonts)).expect("the deck builds");
        lookups_answer_as_a_walk(&full, &format!("{deck}, full build"));
    }
    let mut files = folder("../../testing/decks/quarterly");
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the deck builds");
    edit(&mut files, "slides/results.tsx", "증가</P>", "늘었다</P>");
    let built = memo_build(&mut memo, &files, &fonts, &["slides/results.tsx"]);
    lookups_answer_as_a_walk(&built, "a slide's text edited");
    edit(
        &mut files,
        "deck.tsx",
        "      <Results />\n      <Charts />\n",
        "      <Charts />\n      <Results />\n",
    );
    let built = memo_build(&mut memo, &files, &fonts, &["deck.tsx"]);
    lookups_answer_as_a_walk(&built, "two slides swapped");
    edit(&mut files, "deck.tsx", "      <Media />\n", "");
    let built = memo_build(&mut memo, &files, &fonts, &["deck.tsx"]);
    lookups_answer_as_a_walk(&built, "a slide removed");
    let shown = block_on(Memo::default().build_preview_stepping(
        &files,
        ENTRY,
        Some(&fonts),
        &Changed::All,
        &VariantSelection::default(),
        &[2],
        false,
    ))
    .expect("the preview builds");
    lookups_answer_as_a_walk(&shown, "a preview");
}

#[test]
fn the_notes_and_handout_masters_shapes_are_found_by_their_parts() {
    let fonts = common::app_fonts();
    let mut files = synthetic(2);
    let deck = String::from_utf8(files[ENTRY].clone()).unwrap();
    let pages = r#"    <NotesMaster>
      <Shape key="note-mark" geometry="rect" frame={{ x: "1cm", y: "1cm", width: "2cm", height: "1cm" }}>
        <P>Notes mark</P>
      </Shape>
    </NotesMaster>
    <HandoutMaster>
      <Shape key="hand-mark" geometry="rect" frame={{ x: "1cm", y: "1cm", width: "2cm", height: "1cm" }}>
        <P>Handout mark</P>
      </Shape>
    </HandoutMaster>
"#;
    let deck = deck
        .replace(
            "import { Presentation }",
            "import { HandoutMaster, NotesMaster, P, Presentation, Shape }",
        )
        .replace(
            "    <CorporateMaster />\n",
            &format!("    <CorporateMaster />\n{pages}"),
        );
    files.insert(ENTRY.into(), deck.into_bytes());
    let built = build(&files, ENTRY, Some(&fonts)).expect("the deck builds");
    lookups_answer_as_a_walk(&built, "notes and handout masters");
    let deck_model = DeckModel::of(&built);
    for part in [PartRef::NotesMaster, PartRef::HandoutMaster] {
        let id = part_id(&deck_model.deck, part).expect("the page master's unit");
        assert_eq!(part_at(&built.sites, &deck_model.deck, &id), Some(part));
        let site = shape_at(&built.sites, &deck_model.deck, part, &[0]).expect("its shape's site");
        assert_eq!(site.part, id);
        assert_eq!(site.component, "Shape");
        assert!(
            site.site.source.is_some(),
            "{part:?}: written in the deck module"
        );
    }
}

/// A page master the sources write is told from the notes master the build makes for a deck that
/// writes notes and none, and one written without a shape is a written one.
#[test]
fn a_written_page_master_is_told_from_the_one_the_build_makes() {
    let fonts = common::app_fonts();
    let built_with = |pages: &str, notes: &str| {
        let mut files = synthetic(1);
        let deck = String::from_utf8(files[ENTRY].clone()).unwrap();
        let deck = deck
            .replace(
                "import { Presentation }",
                "import { HandoutMaster, NotesMaster, Presentation }",
            )
            .replace(
                "    <CorporateMaster />\n",
                &format!("    <CorporateMaster />\n{pages}"),
            );
        files.insert(ENTRY.into(), deck.into_bytes());
        let slide = slide(0, "first")
            .replace("{ P, Placeholder", "{ Notes, P, Placeholder")
            .replace("    </Slide>", &format!("{notes}    </Slide>"));
        files.insert("slides/s0.tsx".into(), slide.into_bytes());
        build(&files, ENTRY, Some(&fonts)).expect("the deck builds")
    };
    let stated = |built: &Built| PageMaster::ALL.map(|page| states_page_master(&built.sites, page));

    let made = built_with("", "      <Notes><P>Say it</P></Notes>\n");
    assert!(DeckModel::of(&made).deck.notes_master.is_some());
    assert_eq!(stated(&made), [false, false]);
    let empty = built_with("    <HandoutMaster />\n", "");
    assert_eq!(stated(&empty), [false, true]);
    let both = built_with("    <NotesMaster />\n    <HandoutMaster />\n", "");
    assert_eq!(stated(&both), [true, true]);
}

/// A synthetic deck of `count` slides, each in its own module.
fn synthetic(count: usize) -> Files {
    let base = folder("../../testing/decks/quarterly");
    let mut files: Files = base
        .into_iter()
        .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
        .collect();
    let mut imports = String::new();
    let mut calls = String::new();
    for i in 0..count {
        imports.push_str(&format!("import Slide{i} from \"./slides/s{i}\";\n"));
        calls.push_str(&format!("    <Slide{i} />\n"));
        files.insert(format!("slides/s{i}.tsx"), slide(i, "first").into_bytes());
    }
    let deck = format!(
        "import {{ Presentation }} from \"@typeslides/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n{imports}\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n{calls}  </Presentation>\n);\n"
    );
    files.insert(ENTRY.into(), deck.into_bytes());
    files
}

fn slide(i: usize, word: &str) -> String {
    format!(
        r#"import {{ P, Placeholder, Shape, Slide, Title }} from "@typeslides/components";

export default function Slide{i}() {{
  return (
    <Slide layout="title-content" key="s{i}">
      <Title>Slide {i}</Title>
      <Placeholder key="body" type="body" idx={{1}}>
        <P>Point of slide {i}: {word}</P>
      </Placeholder>
      <Shape key="a" geometry="rect" frame={{{{ x: "2cm", y: "12cm", width: "8cm", height: "3cm" }}}}>
        <P>Box {i}</P>
      </Shape>
    </Slide>
  );
}}
"#
    )
}

/// What one text edit of the middle slide cost the lookups: the slide tables made by its
/// build, and the sites one lookup of an element of that slide read.
fn one_edit(count: usize, fonts: &Arc<AppFonts>) -> (u64, u64) {
    let mut files = synthetic(count);
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(fonts), &Changed::All)
        .expect("the deck builds");
    let middle = count / 2;
    let path = format!("slides/s{middle}.tsx");
    files.insert(path.clone(), slide(middle, "second").into_bytes());
    let changed = Changed::Files(BTreeSet::from([path]));
    let before = sites_work();
    let built = memo
        .build(&files, ENTRY, Some(fonts), &changed)
        .expect("the deck builds");
    let tables = sites_work().tables_built - before.tables_built;
    let full = build(&files, ENTRY, Some(fonts)).expect("the deck builds");
    assert!(
        built == full,
        "the memoized build differs from the full build"
    );
    let at = built
        .sites
        .unit_keyed(SLIDE, &format!("s{middle}"))
        .expect("the slide is keyed");
    let first = &built.sites.unit_run(at)[0];
    let location = first.location.clone();
    let before = sites_work();
    assert!(built.sites.unit_shape_at(at, &location).is_some());
    let read = sites_work().sites_read - before.sites_read;
    // Counting an element's copies reads its part's sites, and finding where the slide is
    // listed reads none.
    let source = first.site.source.clone().expect("the element has a source");
    let before = sites_work();
    assert_eq!(
        built
            .sites
            .unit_written_through(at, &source, &first.site.call_stack),
        1
    );
    assert!(built.sites.listed_source(middle).is_some());
    let copies = sites_work().sites_read - before.sites_read;
    assert_eq!(copies, built.sites.unit_run(at).len() as u64);
    (tables, read + copies)
}

#[test]
fn one_text_edit_takes_the_slide_table_and_one_lookup_reads_one_part_at_20_and_200_slides() {
    let fonts = common::app_fonts();
    let small = one_edit(20, &fonts);
    let large = one_edit(200, &fonts);
    assert_eq!(small, large);
    assert_eq!(small.0, 0, "no slide table made again");
    assert!(small.1 <= 12, "the lookups read {} sites", small.1);
}

#[test]
fn edits_made_k_times_keep_one_run_per_part_and_one_table_entry_per_slide() {
    const K: usize = 12;
    let fonts = common::app_fonts();
    let count = 6;
    let mut files = synthetic(count);
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the deck builds");
    let mut table = Arc::clone(&first.sites.parts.table);
    let deck = String::from_utf8(files[ENTRY].clone()).unwrap();
    let mut held = BTreeSet::new();
    for k in 0..K {
        // A text edit, then a slide taken out of the list and put back.
        files.insert(
            "slides/s1.tsx".into(),
            slide(1, &format!("edit{k}")).into_bytes(),
        );
        let built = memo_build(&mut memo, &files, &fonts, &["slides/s1.tsx"]);
        assert!(
            Arc::ptr_eq(&built.sites.parts.table, &table),
            "round {k}: the text edit made a slide table"
        );
        edit(&mut files, ENTRY, "    <Slide3 />\n", "");
        let built = memo_build(&mut memo, &files, &fonts, &[ENTRY]);
        assert_eq!(built.sites.parts.table.order.len(), count - 1);
        files.insert(ENTRY.into(), deck.clone().into_bytes());
        let built = memo_build(&mut memo, &files, &fonts, &[ENTRY]);
        table = Arc::clone(&built.sites.parts.table);
        let parts = &built.sites.parts;
        let keyed = parts
            .table
            .order
            .iter()
            .enumerate()
            .filter(|(at, id)| parts.table.order.position(id.kind, &id.key) == Some(*at))
            .count();
        held.insert((
            parts.units.len(),
            parts.outside.len(),
            parts.table.order.len(),
            keyed,
            parts.table.listed.len(),
            built.sites.shapes.len(),
        ));
    }
    assert_eq!(held.len(), 1, "{held:?}");
    let (slides, _, order, keys, listed, _) = *held.iter().next().unwrap();
    assert_eq!((slides, order, keys, listed), (count, count, count, count));
}

/// An element of a function component written once and run five times on one slide: twice by
/// calls of its own and three times by one call in a `map`. Counted by its source alone it
/// stands five times; through the calls of one run, once for a call of its own and three
/// times for the call in the `map`.
#[test]
fn the_copies_of_an_element_are_counted_through_the_calls_it_was_built_in() {
    let fonts = common::app_fonts();
    let mut files = synthetic(1);
    files.insert(
        "slides/s0.tsx".into(),
        br#"import { Shape, Slide, Title } from "@typeslides/components";

const ITEMS = ["c", "d", "e"];

function Tile({ name }: { name: string }) {
  return <Shape key={name} geometry="rect" frame={{ x: "2cm", y: "12cm", width: "2cm", height: "1cm" }} />;
}

export default function Slide0() {
  return (
    <Slide layout="title-content" key="s0">
      <Title>Tiles</Title>
      <Tile name="a" />
      <Tile name="b" />
      {ITEMS.map((it) => (
        <Tile key={it} name={it} />
      ))}
    </Slide>
  );
}
"#
        .to_vec(),
    );
    let built = build(&files, ENTRY, Some(&fonts)).expect("the deck builds");
    lookups_answer_as_a_walk(&built, "five runs of one component");
    let tiles: Vec<_> = built
        .sites
        .unit_run(0)
        .iter()
        // Built in `Tile`, inside the slide's own function.
        .filter(|s| s.component == "Shape" && s.site.call_stack.len() == 2)
        .collect();
    assert_eq!(tiles.len(), 5);
    let source = tiles[0].site.source.clone().expect("the tile has a source");
    assert_eq!(built.sites.unit_written_at(0, &source), 5);
    let mut through: Vec<usize> = tiles
        .iter()
        .map(|t| {
            built
                .sites
                .unit_written_through(0, &source, &t.site.call_stack)
        })
        .collect();
    through.sort_unstable();
    assert_eq!(through, [1, 1, 3, 3, 3]);
}

/// A deck with two slides on one key, or two slide layouts of one master on one id, does not
/// build: the build reports the second part and makes no deck, so every part of a build is
/// its unit alone, by position and by key alike.
#[test]
fn a_deck_with_two_parts_on_one_key_makes_no_build() {
    let fonts = common::app_fonts();
    let layout = "      </Layout>\n      <Layout id=\"title-content\" name=\"둘째\" type=\"obj\">\n        \
         <Shape key=\"extra\" geometry=\"rect\" frame={{ x: \"1cm\", y: \"1cm\", width: \"2cm\", \
         height: \"2cm\" }} />\n      </Layout>\n";
    let cases: [(&str, &str, &str, &str); 2] = [
        (
            "slides/s3.tsx",
            r#"key="s3""#,
            r#"key="s1""#,
            "two slides have the key \"s1\"",
        ),
        (
            "masters/corporate.tsx",
            "      </Layout>\n",
            layout,
            "two layouts have the id \"title-content\"",
        ),
    ];
    for (path, from, to, message) in cases {
        let mut files = synthetic(4);
        edit(&mut files, path, from, to);
        for built in [
            build(&files, ENTRY, Some(&fonts)),
            Memo::default().build(&files, ENTRY, Some(&fonts), &Changed::All),
        ] {
            let Err(DocError::Model(found)) = built else {
                panic!("{path}: the deck built");
            };
            assert!(
                found
                    .iter()
                    .any(|d| d.code == Code::KeyDuplicate && d.message == message),
                "{path}: {found:?}"
            );
        }
    }
}

/// The slides' order is made once and shared, by the part index of the build and by the builds
/// after an edit that keeps every slide where it stands, even one that lists a slide from
/// another place and so makes the slide table again; the masters' parts are shared while no
/// master is built anew.
#[test]
fn the_order_of_the_slides_is_shared_while_they_stand_where_they_stood() {
    let fonts = common::app_fonts();
    let mut files = synthetic(6);
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the deck builds");
    let order = first.sites.parts.table.order.clone();
    assert!(first.parts.order().shares(&order));
    files.insert("slides/s1.tsx".into(), slide(1, "edited").into_bytes());
    let built = memo_build(&mut memo, &files, &fonts, &["slides/s1.tsx"]);
    assert!(Arc::ptr_eq(
        &built.sites.parts.table,
        &first.sites.parts.table
    ));
    assert!(built.parts.order().shares(&order));
    assert!(Arc::ptr_eq(
        &built.sites.parts.outside,
        &first.sites.parts.outside
    ));
    edit(&mut files, ENTRY, "    <Slide3 />\n", "      <Slide3 />\n");
    let built = memo_build(&mut memo, &files, &fonts, &[ENTRY]);
    assert!(!Arc::ptr_eq(
        &built.sites.parts.table,
        &first.sites.parts.table
    ));
    assert!(built.sites.parts.table.order.shares(&order));
    assert!(built.parts.order().shares(&order));
}

#[test]
fn every_master_and_layout_has_its_own_element_site_on_full_and_kept_builds() {
    let fonts = common::app_fonts();
    let mut files = folder("../../testing/decks/quarterly");
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, Some(&fonts), &Changed::All)
        .expect("the deck builds");
    let check = |built: &Built, what: &str| {
        let deck = &DeckModel::of(built).deck;
        assert!(!deck.masters.is_empty());
        for master in &deck.masters {
            let ids = iter::once(PartId::new(MASTER, &master.key)).chain(
                master
                    .layouts
                    .iter()
                    .map(|l| layout_id(&master.key, &l.key)),
            );
            for id in ids {
                let site = built
                    .sites
                    .root(id.kind, &id.key)
                    .unwrap_or_else(|| panic!("{what}: no site for {id:?}"));
                let element = site.element.as_ref().expect("the element");
                let tag = if id.kind == MASTER {
                    "Master"
                } else {
                    "Layout"
                };
                assert_eq!(element.component, tag, "{what}: {id:?}");
                assert!(site.source.is_some(), "{what}: {id:?} has its source");
            }
        }
        assert_eq!(
            built.sites.roots.len(),
            deck.masters
                .iter()
                .map(|m| 1 + m.layouts.len())
                .sum::<usize>(),
            "{what}: one site a master and a layout"
        );
    };
    let full = build(&files, ENTRY, Some(&fonts)).expect("the deck builds");
    check(&full, "full build");
    edit(&mut files, "slides/results.tsx", "증가</P>", "늘었다</P>");
    // The masters are kept from the build before: their sites are kept with them.
    let kept = memo_build(&mut memo, &files, &fonts, &["slides/results.tsx"]);
    check(&kept, "a slide's text edited");
}
