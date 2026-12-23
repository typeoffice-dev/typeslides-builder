//! Notes pages drawn from the notes probe decks of SlideGlance 1
//! (`testing/corpus/probes/notes.py`, copied to `testing/fixtures/notes/`), checked
//! against what PowerPoint 16.113 for Mac prints for them as `typeslides-render`'s
//! notes module records it: a page draws the placeholders it holds and no others, a
//! slide with no notes page takes the master's slide image and number, a long note goes
//! on to further pages that hold no slide image, the slide image takes the page's own
//! box, and the master's own shapes are drawn on every page. Then `typeslides render --notes`
//! writes those pages.

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use common::quarterly_copy;
use typecore_doc::Files;
use typecore_draw::{Affine, Item};
use typecore_font::{AppFonts, CjkPlatform, DirectorySource, default_font_mapping};
use typecore_ooxml::Value;
use typeslides_doc::text_resolver;
use typeslides_model::deck::Deck;
use typeslides_model::schema::p;
use typeslides_render::{
    NotesTextOptions, RenderOptions, Rendered, TextFonts, notes_text, render_notes_page,
    render_notes_text,
};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn probe(name: &str) -> PathBuf {
    repo().join("testing/fixtures/notes").join(name)
}

fn deck(name: &str) -> Deck {
    let bytes = std::fs::read(probe(name)).expect("the probe deck");
    let package = typeslides_pptx::read(&bytes).expect("the package reads");
    typeslides_pptx::disassemble(&package)
        .expect("the package has a deck")
        .deck
}

fn app_fonts() -> Arc<AppFonts> {
    let dir = typecore_font::env::FONTS
        .get()
        .map_or_else(|| repo().join("target/fonts"), PathBuf::from);
    Arc::new(
        AppFonts::checked(DirectorySource::new(dir))
            .unwrap_or_else(|e| panic!("run TypeCORE's scripts/fetch-fonts.py: {e}")),
    )
}

/// `draw` over the render options that measure and draw text in the app font set.
fn with_fonts<T>(deck: &Deck, draw: impl FnOnce(&RenderOptions<'_>) -> T) -> T {
    let app = app_fonts();
    let resolver = text_resolver(deck, &Files::new(), &app).expect("a resolver");
    let mapping = default_font_mapping();
    let options = RenderOptions {
        text: Some(TextFonts {
            resolver: resolver.as_ref(),
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        ..RenderOptions::default()
    };
    draw(&options)
}

/// Every notes page of every slide of `deck`, measured and drawn in the app font set.
fn pages(deck: &Deck) -> Vec<Vec<Rendered>> {
    with_fonts(deck, |options| {
        (0..deck.slides.len())
            .map(|i| render_notes_page(deck, i, options).expect("the notes page"))
            .collect()
    })
}

/// Every group key of a page, at any depth, with the group's transform from the page.
fn keyed(page: &Rendered) -> Vec<(String, Affine)> {
    fn walk(items: &[Item], at: Affine, out: &mut Vec<(String, Affine)>) {
        for item in items {
            if let Item::Group(g) = item {
                let here = at.then(g.transform);
                if let Some(k) = &g.key {
                    out.push((k.as_str().to_owned(), here));
                }
                walk(&g.items, here, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(&page.list.items, Affine::IDENTITY, &mut out);
    out
}

fn has_key(page: &Rendered, key: &str) -> bool {
    keyed(page).iter().any(|(k, _)| k == key)
}

/// The placeholder type of each element of a shape tree, by its index.
fn placeholder_types(tree: Option<&p::GroupShape>) -> Vec<Option<String>> {
    tree.map_or_else(Vec::new, |t| {
        t.choice
            .iter()
            .map(|c| match c {
                p::GroupShapeChoiceChoice::Sp(s) => s
                    .nv_sp_pr
                    .as_deref()
                    .and_then(|n| n.nv_pr.as_deref())
                    .and_then(|n| n.ph.as_deref())
                    .map(|ph| {
                        ph.type_
                            .as_ref()
                            .map_or_else(|| "obj".to_string(), |t| t.format())
                    }),
                _ => None,
            })
            .collect()
    })
}

fn notes_tree(deck: &Deck, slide: usize) -> Option<&p::GroupShape> {
    deck.slides[slide]
        .notes
        .as_ref()
        .and_then(|n| n.notes.c_sld.as_deref())
        .and_then(|c| c.sp_tree.as_deref())
}

fn master_tree(deck: &Deck) -> Option<&p::GroupShape> {
    deck.notes_master
        .as_ref()
        .and_then(|m| m.master.c_sld.as_deref())
        .and_then(|c| c.sp_tree.as_deref())
}

/// The placeholder types a page draws from the slide's own notes page.
fn drawn_types(deck: &Deck, slide: usize, page: &Rendered) -> BTreeSet<String> {
    let prefix = format!("notes:{}/", deck.slides[slide].key);
    let types = placeholder_types(notes_tree(deck, slide));
    keyed(page)
        .iter()
        .filter_map(|(k, _)| k.strip_prefix(&prefix)?.parse::<usize>().ok())
        .filter_map(|i| types.get(i).cloned().flatten())
        .collect()
}

/// Every character a page's words draw that is not whitespace, leaving out the words of
/// the slide drawn in its slide image.
fn inked(page: &Rendered) -> String {
    fn walk(items: &[Item], out: &mut String) {
        for item in items {
            match item {
                Item::Glyphs(run) => out.extend(run.text().chars().filter(|c| !c.is_whitespace())),
                Item::Group(g)
                    if g.key
                        .as_ref()
                        .is_some_and(|k| k.as_str().ends_with("/slide")) => {}
                Item::Group(g) => walk(&g.items, out),
                Item::Path(_) | Item::Picture(_) | Item::Warp(_) => {}
            }
        }
    }
    let mut out = String::new();
    walk(&page.list.items, &mut out);
    out
}

fn types(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| n.to_string()).collect()
}

#[test]
fn a_page_draws_the_placeholders_it_holds_and_no_others() {
    let deck = deck("notes.pptx");
    let pages = pages(&deck);
    // Slide 1 holds the slide image, the body and the number: the master's header,
    // date and footer are not printed.
    assert_eq!(pages[0].len(), 1);
    assert_eq!(
        drawn_types(&deck, 0, &pages[0][0]),
        types(&["body", "sldImg", "sldNum"])
    );
    // Slide 3 holds all six.
    assert_eq!(
        drawn_types(&deck, 2, &pages[2][0]),
        types(&["body", "dt", "ftr", "hdr", "sldImg", "sldNum"])
    );
}

#[test]
fn a_slide_with_no_notes_page_takes_the_masters_image_and_number() {
    let deck = deck("notes.pptx");
    assert!(deck.slides[4].notes.is_none(), "slide 5 has no notes page");
    let pages = pages(&deck);
    assert_eq!(pages[4].len(), 1);
    let master = placeholder_types(master_tree(&deck));
    let drawn: BTreeSet<String> = keyed(&pages[4][0])
        .iter()
        .filter_map(|(k, _)| k.strip_prefix("notesMaster/")?.parse::<usize>().ok())
        .filter_map(|i| master.get(i).cloned().flatten())
        .collect();
    assert_eq!(drawn, types(&["sldImg", "sldNum"]));
}

#[test]
fn a_long_note_goes_on_to_pages_without_the_slide_image_and_loses_nothing() {
    let deck = deck("notes.pptx");
    let pages = pages(&deck);
    let long = &pages[1];
    assert!(long.len() > 1, "slide 2's note takes {} pages", long.len());
    let image = format!("notes:{}/0/slide", deck.slides[1].key);
    assert!(has_key(&long[0], &image));
    for later in &long[1..] {
        assert!(
            !has_key(later, &image),
            "a further page holds no slide image"
        );
        assert!(!drawn_types(&deck, 1, later).contains("sldImg"));
    }
    // The note's words, dealt out once over its pages, beside the slide's number on each
    // page: the characters drawn are the note's and one "2" a page, none lost or repeated.
    assert_eq!(
        sorted(long.iter().map(inked).collect()),
        sorted(numbered(&deck, 1, long.len()))
    );
}

/// The characters of slide `slide`'s note and of its number once on each of `pages`,
/// whitespace left out, sorted.
fn numbered(deck: &Deck, slide: usize, pages: usize) -> String {
    let note = notes_text(
        &deck.slides[slide]
            .notes
            .as_ref()
            .expect("a notes page")
            .notes,
    )
    .expect("a note");
    format!("{note}{}", (slide + 1).to_string().repeat(pages))
}

fn sorted(text: String) -> Vec<char> {
    let mut chars: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    chars.sort_unstable();
    chars
}

/// The text pages of a note, the notes alone, keep the same promise on the long note:
/// every page the notes page's size, the words dealt out once, the number on each.
#[test]
fn the_text_pages_deal_a_long_note_out_once_at_the_notes_pages_size() {
    let deck = deck("notes.pptx");
    let pages = with_fonts(&deck, |options| {
        render_notes_text(&deck, 1, &NotesTextOptions::default(), options).expect("the pages")
    });
    assert!(pages.len() > 1, "{} pages", pages.len());
    for page in &pages {
        let bounds = page.list.bounds();
        // `p:notesSz` 6858000 by 9144000 EMU.
        assert_eq!((bounds.width, bounds.height), (720.0, 960.0));
    }
    assert_eq!(
        sorted(pages.iter().map(inked).collect()),
        sorted(numbered(&deck, 1, pages.len()))
    );
}

#[test]
fn the_slide_image_takes_the_box_the_page_gives_it() {
    let deck = deck("notes.pptx");
    let pages = pages(&deck);
    let image = format!("notes:{}/0/slide", deck.slides[3].key);
    let (_, at) = keyed(&pages[3][0])
        .into_iter()
        .find(|(k, _)| *k == image)
        .expect("the slide image");
    // The page's own box: 457200 EMU in, 3200400 wide, holding the 12192000-wide slide.
    let [sx, _, _, _, tx, ty] = at.matrix();
    assert_eq!((tx, ty), (48.0, 48.0));
    assert!((sx - 3_200_400.0 / 12_192_000.0).abs() < 1e-9, "{sx}");
}

#[test]
fn the_masters_own_shapes_are_drawn_on_every_page() {
    let deck = deck("notes-master.pptx");
    let master = placeholder_types(master_tree(&deck));
    let band = master
        .iter()
        .position(Option::is_none)
        .expect("the master's band");
    let key = format!("notesMaster/{band}");
    for (slide, slide_pages) in pages(&deck).iter().enumerate() {
        for page in slide_pages {
            assert!(has_key(page, &key), "slide {} lacks the band", slide + 1);
        }
    }
}

/// What `typeslides render --notes <what>` writes for `deck` as SVG, by file name.
fn rendered_notes(deck: &Path, what: &str, tag: &str) -> BTreeSet<String> {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(tag);
    // A run's leftovers from an earlier test run, named for this test.
    let _ = std::fs::remove_dir_all(&out);
    let status = Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .arg("render")
        .arg(deck)
        .arg("--out")
        .arg(&out)
        .args(["--format", "svg", "--notes", what])
        .env("TYPECORE_FONTS", app_fonts_dir())
        .status()
        .expect("typeslides runs");
    assert!(
        status.success(),
        "typeslides render --notes {what}: {status}"
    );
    std::fs::read_dir(&out)
        .expect("the output folder")
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

fn app_fonts_dir() -> PathBuf {
    typecore_font::env::FONTS
        .get()
        .map_or_else(|| repo().join("target/fonts"), PathBuf::from)
}

/// The names `typeslides render --notes` writes: one file a page, the pages each slide's notes
/// take, numbered by slide and page.
fn names(pages: &[usize]) -> BTreeSet<String> {
    pages
        .iter()
        .enumerate()
        .flat_map(|(slide, count)| {
            (1..=*count).map(move |p| format!("notes-{}-{p}.svg", slide + 1))
        })
        .collect()
}

#[test]
fn typeslides_render_writes_every_notes_page_of_a_read_deck() {
    let deck = deck("notes.pptx");
    let counts: Vec<usize> = pages(&deck).iter().map(Vec::len).collect();
    assert_eq!(
        rendered_notes(&probe("notes.pptx"), "page", "notes-page"),
        names(&counts)
    );
}

#[test]
fn typeslides_render_writes_the_text_pages_of_an_authored_decks_notes() {
    // The quarterly deck with a notes master and a note on its plan slide.
    let dir = quarterly_copy("notes-authored-deck");
    let edit = |file: &str, from: &str, to: &str| {
        let path = dir.join(file);
        let text = std::fs::read_to_string(&path).expect("the source");
        assert!(text.contains(from), "{from} in {file}");
        std::fs::write(&path, text.replacen(from, to, 1)).expect("the source is written");
    };
    edit(
        "deck.tsx",
        "import { CustomShow, Presentation, Section }",
        "import { CustomShow, NotesMaster, Presentation, Section, Theme }",
    );
    edit(
        "deck.tsx",
        "    <CorporateMaster />\n",
        "    <CorporateMaster />\n    <NotesMaster>\n      <Theme {...corporateTheme} />\n    </NotesMaster>\n",
    );
    edit(
        "deck.tsx",
        "import { CorporateMaster } from \"./masters/corporate\";",
        "import { CorporateMaster } from \"./masters/corporate\";\nimport { corporateTheme } from \"./theme\";",
    );
    edit(
        "slides/plan.tsx",
        "import { SmartArt,",
        "import { Notes, P, SmartArt,",
    );
    edit(
        "slides/plan.tsx",
        "<Title>다음 분기 계획</Title>",
        "<Title>다음 분기 계획</Title>\n      <Notes><P>시장 조사부터 이야기한다.</P></Notes>",
    );
    // Every slide's notes take one text page, a slide without notes its number alone.
    assert_eq!(
        rendered_notes(&dir, "text", "notes-authored-text"),
        names(&[1; 7])
    );
}
