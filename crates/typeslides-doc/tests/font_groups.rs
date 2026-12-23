//! A slide whose text asks for a face of a group the app has not fetched waits for it: it is
//! drawn as waiting rather than in another face, the deck names the group with its slides,
//! and fetching the group lays out and draws again only the slides that waited for it.

use crate::common;

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_font::{
    AppFontSource, AppFonts, CjkPlatform, DirectorySource, DocumentFontUse, FontMapping,
    FontResolver, FontStep, app_font_files, app_font_groups, default_font_mapping,
};
use typecore_render::RenderError;
use typeslides_doc::{DeckModel, ENTRY, Memo, build, read_folder, text_resolver};
use typeslides_render::{RenderOptions, SlideDrawing, TextFonts, draw_slide, render_slide};

/// The slide in Japanese and the slide in Latin text the deck gains after the quarterly
/// deck's seven.
const JAPANESE: usize = 7;
const LATIN: usize = 8;

/// The app set as the apps hold it: the essential groups shipped, every other group's files
/// answering `WouldBlock` until fetched.
struct Shipped {
    dir: DirectorySource,
    /// The files that ship or were fetched.
    held: Mutex<BTreeSet<String>>,
    arrivals: AtomicU64,
}

impl Shipped {
    fn new() -> Arc<Self> {
        let dir = typecore_font::env::FONTS.get().map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
            PathBuf::from,
        );
        let held = app_font_files()
            .expect("the lock reads")
            .into_iter()
            .filter(|f| f.essential)
            .map(|f| f.file)
            .collect();
        Arc::new(Self {
            dir: DirectorySource::new(dir),
            held: Mutex::new(held),
            arrivals: AtomicU64::new(0),
        })
    }

    /// Fetches every file of `group`.
    fn fetch(&self, group: &str) {
        let groups = app_font_groups().expect("the lock reads");
        let files = &groups
            .iter()
            .find(|g| g.id == group)
            .expect("the group")
            .files;
        self.held.lock().unwrap().extend(files.iter().cloned());
        self.arrivals.fetch_add(1, Ordering::Release);
    }
}

/// The shared source, read through the set.
struct Through(Arc<Shipped>);

impl AppFontSource for Through {
    fn read(&self, file: &str) -> io::Result<Arc<Vec<u8>>> {
        if !self.0.held.lock().unwrap().contains(file) {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                format!("{file} is not fetched"),
            ));
        }
        self.0.dir.read(file)
    }

    fn generation(&self) -> u64 {
        self.0.arrivals.load(Ordering::Acquire)
    }

    fn has_arrived(&self, file: &str) -> bool {
        self.0.held.lock().unwrap().contains(file)
    }
}

fn shipped() -> (Arc<Shipped>, Arc<AppFonts>) {
    shipped_without(&[])
}

/// [`shipped`] whose files starting with one of `away` have not arrived either: the set is
/// made after they are taken away, since reading a face keeps it.
fn shipped_without(away: &[&str]) -> (Arc<Shipped>, Arc<AppFonts>) {
    let source = Shipped::new();
    source
        .held
        .lock()
        .unwrap()
        .retain(|file| !away.iter().any(|a| file.starts_with(a)));
    let fonts = AppFonts::new(Through(Arc::clone(&source))).expect("the lock reads");
    assert!(fonts.reads_a_face(), "{:?}", fonts.failures());
    (source, Arc::new(fonts))
}

/// The index of the slide `key` of `files` built with `fonts`.
fn index_of(files: &Files, fonts: &Arc<AppFonts>, key: &str) -> usize {
    let built = build(files, ENTRY, Some(fonts)).unwrap_or_else(|e| panic!("{e}"));
    let deck_model = DeckModel::of(&built);
    deck_model
        .deck
        .slides
        .iter()
        .position(|s| s.key == key)
        .unwrap_or_else(|| panic!("no slide {key}"))
}

/// The quarterly deck with two slides laid out by a `Box`: one in Yu Gothic, which the
/// substitution table answers with the Japanese sans, and one in a Latin family nothing
/// answers.
fn deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    for (name, typeface, words) in [
        ("japanese", "Yu Gothic", "四半期の売上は北で伸びた"),
        ("latin", "Nonesuch Display", "Revenue rose in the north"),
    ] {
        files.insert(
            format!("slides/{name}.tsx"),
            boxed_slide(name, typeface, words),
        );
    }
    edit(
        &mut files,
        "deck.tsx",
        "import Summary from \"./slides/summary\";\n",
        "import Summary from \"./slides/summary\";\nimport Japanese from \"./slides/japanese\";\nimport Latin from \"./slides/latin\";\n",
    );
    edit(
        &mut files,
        "deck.tsx",
        "      <Summary />\n",
        "      <Summary />\n      <Japanese />\n      <Latin />\n",
    );
    files
}

fn boxed_slide(key: &str, typeface: &str, words: &str) -> Vec<u8> {
    format!(
        r#"// typecore: imported
import {{ Box, Shape, Slide }} from "@typeslides/components";

export default function Boxed() {{
  return (
    <Slide layout="title-content" key="{key}">
      <Box display="flex" padding="1cm">
        <Shape key="words" geometry="rect" flexGrow={{1}}
               txBody={{{{ bodyPr: {{ wrap: "square" }}, p: [{{ r: [{{ rPr: {{ latin: {{ typeface: "{typeface}" }}, ea: {{ typeface: "{typeface}" }}, sz: 2000 }}, t: "{words}" }}] }}] }}}} />
      </Box>
    </Slide>
  );
}}
"#
    )
    .into_bytes()
}

/// `files` with `from` replaced by `to` in `path`, once.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

/// Every slide of `files` built with `fonts` drawn as the apps draw it, through one chain.
fn drawings(files: &Files, fonts: &Arc<AppFonts>) -> Vec<SlideDrawing> {
    let built = build(files, ENTRY, Some(fonts)).unwrap_or_else(|e| panic!("{e}"));
    let deck_model = DeckModel::of(&built);
    let resolver = text_resolver(&deck_model.deck, files, fonts).unwrap_or_else(|e| panic!("{e}"));
    let mapping = default_font_mapping();
    let options = options_of(resolver.as_ref(), &mapping);
    (0..deck_model.deck.slides.len())
        .map(|i| {
            draw_slide(&deck_model.deck, i, &options).unwrap_or_else(|e| panic!("slide {i}: {e}"))
        })
        .collect()
}

fn deck_use(drawings: &[SlideDrawing]) -> DocumentFontUse {
    DocumentFontUse::of(
        drawings.iter().map(SlideDrawing::fonts).enumerate(),
        &app_font_groups().expect("the lock reads"),
    )
}

#[test]
fn a_slide_needing_a_group_not_fetched_waits_and_the_deck_names_it() {
    let (source, fonts) = shipped();
    let files = deck();
    let drawn = drawings(&files, &fonts);
    match &drawn[JAPANESE] {
        SlideDrawing::Waiting(waiting) => assert_eq!(waiting.groups(), ["sans-jp"]),
        SlideDrawing::Drawn { fonts, .. } => {
            panic!("the Japanese slide was drawn in another face: {fonts:?}")
        }
    }
    let waiting: Vec<usize> = (0..drawn.len())
        .filter(|&i| matches!(drawn[i], SlideDrawing::Waiting(_)))
        .collect();
    assert_eq!(waiting, [JAPANESE]);
    let deck = deck_use(&drawn);
    assert_eq!(deck.waiting.len(), 1, "{:?}", deck.waiting);
    assert_eq!(deck.waiting[0].group, "sans-jp");
    assert_eq!(deck.waiting[0].pages, [JAPANESE]);
    assert_eq!((deck.waiting[0].bytes + 50_000) / 100_000, 335);

    source.fetch("sans-jp");
    let drawn = drawings(&files, &fonts);
    let SlideDrawing::Drawn {
        fonts: japanese, ..
    } = &drawn[JAPANESE]
    else {
        panic!("the Japanese slide still waits after its group arrived");
    };
    assert!(
        japanese
            .substituted
            .iter()
            .any(|s| s.requested == "Yu Gothic"
                && s.step == FontStep::Mapped
                && s.used.as_deref() == Some("Noto Sans JP"))
    );
    assert!(deck_use(&drawn).waiting.is_empty());
}

#[test]
fn the_deck_names_each_family_drawn_in_another_face_with_its_slides() {
    let (_, fonts) = shipped();
    let drawn = drawings(&deck(), &fonts);
    let answer = deck_use(&drawn);
    let nonesuch: Vec<_> = answer
        .substituted
        .iter()
        .filter(|s| s.requested == "Nonesuch Display")
        .collect();
    assert_eq!(nonesuch.len(), 1, "{:?}", answer.substituted);
    assert_eq!(nonesuch[0].pages, [LATIN]);
    assert_eq!(nonesuch[0].used.as_deref(), Some("Carlito"));
    // The answers are the slides' own: a slide's answer names no family only another slide
    // draws.
    let SlideDrawing::Drawn { fonts: latin, .. } = &drawn[LATIN] else {
        panic!("the Latin slide waits");
    };
    assert!(latin.substituted.iter().all(|s| s.requested != "Yu Gothic"));
    // Two runs give the same answer.
    assert_eq!(deck_use(&drawings(&deck(), &fonts)), answer);
}

#[test]
fn fetching_a_group_lays_out_again_only_the_slides_that_waited_for_it() {
    let (source, fonts) = shipped();
    let files = deck();
    let mut memo = Memo::default();
    let first = memo
        .build(&files, ENTRY, Some(&fonts), &Changed::All)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(first, build(&files, ENTRY, Some(&fonts)).unwrap());
    let before = memo.work();
    let slides_before = common::slides_work(&memo);

    source.fetch("sans-jp");
    let kept = memo
        .build(
            &files,
            ENTRY,
            Some(&fonts),
            &Changed::Files(BTreeSet::new()),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let after = memo.work();
    let slides_after = common::slides_work(&memo);
    assert_eq!(after.parts.parts_laid_out - before.parts.parts_laid_out, 1);
    assert!(slides_after.slides_layout_reused > slides_before.slides_layout_reused);
    assert!(
        kept == build(&files, ENTRY, Some(&fonts)).unwrap(),
        "the builds differ"
    );
    let words = |b: &Built| {
        DeckModel::of(b)
            .layout
            .substitutions
            .iter()
            .any(|s| s.requested == "Yu Gothic" && s.used.as_deref() == Some("Noto Sans JP"))
    };
    let first_model = DeckModel::of(&first);
    assert!(!words(&first), "{:?}", first_model.layout.substitutions);
    let kept_model = DeckModel::of(&kept);
    assert!(words(&kept), "{:?}", kept_model.layout.substitutions);

    // Another group arriving lays out none of them.
    source.fetch("serif-sc");
    let before = memo.work();
    memo.build(
        &files,
        ENTRY,
        Some(&fonts),
        &Changed::Files(BTreeSet::new()),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        memo.work().parts.parts_laid_out - before.parts.parts_laid_out,
        0
    );
}

/// The options a slide is drawn with through `resolver`.
fn options_of<'a>(resolver: &'a dyn FontResolver, mapping: &'a FontMapping) -> RenderOptions<'a> {
    RenderOptions {
        text: Some(TextFonts {
            resolver,
            mapping,
            platform: CjkPlatform::MacOs,
        }),
        ..RenderOptions::default()
    }
}

#[test]
fn render_slide_draws_no_waiting_slide_in_another_face() {
    let (_, fonts) = shipped();
    let files = deck();
    let built = build(&files, ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}"));
    let deck_model = DeckModel::of(&built);
    let resolver =
        text_resolver(&deck_model.deck, &files, &fonts).unwrap_or_else(|e| panic!("{e}"));
    let mapping = default_font_mapping();
    let options = options_of(resolver.as_ref(), &mapping);
    assert_eq!(
        render_slide(&deck_model.deck, JAPANESE, &options).map(|_| ()),
        Err(RenderError::Waiting(vec!["sans-jp".to_owned()]))
    );
    assert!(render_slide(&deck_model.deck, LATIN, &options).is_ok());
}

#[test]
fn with_every_font_present_both_callers_draw_the_same_list_and_no_slide_waits() {
    let fonts = common::app_fonts();
    let files = deck();
    let built = build(&files, ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}"));
    let deck_model = DeckModel::of(&built);
    let resolver =
        text_resolver(&deck_model.deck, &files, &fonts).unwrap_or_else(|e| panic!("{e}"));
    let mapping = default_font_mapping();
    let options = options_of(resolver.as_ref(), &mapping);
    let mut first = Vec::new();
    for i in 0..deck_model.deck.slides.len() {
        let rendered =
            render_slide(&deck_model.deck, i, &options).unwrap_or_else(|e| panic!("{e}"));
        let SlideDrawing::Drawn {
            rendered: drawn,
            fonts,
        } = draw_slide(&deck_model.deck, i, &options).unwrap_or_else(|e| panic!("{e}"))
        else {
            panic!("slide {i} waits with every font present");
        };
        assert!(drawn.list == rendered.list, "slide {i} draws two lists");
        first.push(fonts);
    }
    // The chain drawn through again gives every slide the same answer.
    for (i, before) in first.iter().enumerate() {
        let again = draw_slide(&deck_model.deck, i, &options).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(again.fonts(), before, "slide {i}");
    }
}

/// The quarterly deck whose theme body font is Yu Gothic, which the substitution table
/// answers with the Japanese sans, with two more slides: one holding a chart alone and one a
/// SmartArt diagram alone, whose words take the body font.
fn parts_deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    edit(
        &mut files,
        "theme.ts",
        r#"minorFont: { latin: { typeface: "Calibri" }"#,
        r#"minorFont: { latin: { typeface: "Yu Gothic" }"#,
    );
    files.insert(
        "slides/parts.tsx".into(),
        br#"import { BarChart, SmartArt, Slide } from "@typeslides/components";

export function ChartAlone() {
  return (
    <Slide layout="title-content" key="chart-alone">
      <BarChart
        key="bars"
        frame={{ x: "1cm", y: "1cm", width: "12cm", height: "8cm" }}
        title="Revenue"
        categories={["Q1", "Q2"]}
        series={[{ name: "A", values: [1, 2] }]}
      />
    </Slide>
  );
}

export function DiagramAlone() {
  return (
    <Slide layout="title-content" key="diagram-alone">
      <SmartArt
        key="steps"
        frame={{ x: "1cm", y: "1cm", width: "12cm", height: "6cm" }}
        layout="process"
        items={["Plan", "Build", "Ship"]}
      />
    </Slide>
  );
}
"#
        .to_vec(),
    );
    edit(
        &mut files,
        "deck.tsx",
        "import Summary from \"./slides/summary\";\n",
        "import Summary from \"./slides/summary\";\nimport { ChartAlone, DiagramAlone } from \"./slides/parts\";\n",
    );
    edit(
        &mut files,
        "deck.tsx",
        "      <Summary />\n",
        "      <Summary />\n      <ChartAlone />\n      <DiagramAlone />\n",
    );
    files
}

/// A chart's and a SmartArt diagram's words are drawn with the slide (no font lookup of a
/// slide leaves its drawing's thread): a slide holding one alone waits for the group its
/// words' face is in, and once it arrives names the face that drew them.
#[test]
fn a_slide_answers_for_the_words_of_its_chart_and_its_diagram() {
    let (source, fonts) = shipped();
    let files = parts_deck();
    let drawn = drawings(&files, &fonts);
    let (chart, diagram) = (drawn.len() - 2, drawn.len() - 1);
    for slide in [chart, diagram] {
        match &drawn[slide] {
            SlideDrawing::Waiting(waiting) => assert_eq!(waiting.groups(), ["sans-jp"]),
            SlideDrawing::Drawn { fonts, .. } => {
                panic!("slide {slide} was drawn in another face: {fonts:?}")
            }
        }
    }
    source.fetch("sans-jp");
    let drawn = drawings(&files, &fonts);
    for slide in [chart, diagram] {
        let SlideDrawing::Drawn { fonts, .. } = &drawn[slide] else {
            panic!("slide {slide} still waits");
        };
        assert!(
            fonts
                .substituted
                .iter()
                .any(|s| s.requested == "Yu Gothic" && s.used.as_deref() == Some("Noto Sans JP")),
            "slide {slide}: {fonts:?}"
        );
    }
}

/// A run named in a Latin family whose words are Hangul, while the chain-end Korean face has
/// not arrived: no face present carries the Hangul, so the slide waits for the Korean file
/// rather than drawing `.notdef` boxes, the Latin slide beside it is drawn, and the slide is
/// drawn once the file arrives.
#[test]
fn hangul_in_a_latin_family_waits_for_the_korean_face_rather_than_drawing_boxes() {
    let (source, fonts) = shipped_without(&["NotoSansCJKkr-"]);
    let mut files = deck();
    files.insert(
        "slides/korean.tsx".into(),
        boxed_slide("korean", "Calibri", "가나 보고서"),
    );
    edit(
        &mut files,
        "deck.tsx",
        "import Summary from \"./slides/summary\";\n",
        "import Summary from \"./slides/summary\";\nimport Korean from \"./slides/korean\";\n",
    );
    edit(
        &mut files,
        "deck.tsx",
        "      <Summary />\n",
        "      <Summary />\n      <Korean />\n",
    );
    let korean = index_of(&files, &fonts, "korean");
    let latin = index_of(&files, &fonts, "latin");
    let drawn = drawings(&files, &fonts);
    match &drawn[korean] {
        SlideDrawing::Waiting(waiting) => assert_eq!(waiting.groups(), ["sans-kr"]),
        SlideDrawing::Drawn { .. } => panic!("the Hangul was drawn while its face was awaited"),
    }
    assert!(matches!(drawn[latin], SlideDrawing::Drawn { .. }));

    source.fetch("sans-kr");
    let drawn = drawings(&files, &fonts);
    assert!(
        matches!(drawn[korean], SlideDrawing::Drawn { .. }),
        "the Hangul slide still waits once the Korean face arrived"
    );
}

/// Thai in a Latin family while none of the chain-end faces but Liberation Sans has arrived:
/// the slide waits for the Thai face alone, not for the Korean face the chain tries first, so
/// the page asks only for the file the text's script needs.
#[test]
fn text_no_face_carries_waits_for_the_chain_end_face_of_its_script() {
    let (_source, fonts) = shipped_without(&["NotoSansCJKkr-", "NotoSansThai", "NotoSansArabic"]);
    let mut files = deck();
    files.insert(
        "slides/thai.tsx".into(),
        boxed_slide("thai", "Calibri", "รายงานไตรมาส"),
    );
    edit(
        &mut files,
        "deck.tsx",
        "import Summary from \"./slides/summary\";\n",
        "import Summary from \"./slides/summary\";\nimport Thai from \"./slides/thai\";\n",
    );
    edit(
        &mut files,
        "deck.tsx",
        "      <Summary />\n",
        "      <Summary />\n      <Thai />\n",
    );
    let drawn = drawings(&files, &fonts);
    match &drawn[index_of(&files, &fonts, "thai")] {
        SlideDrawing::Waiting(waiting) => {
            let files: Vec<&str> = waiting.waiting.iter().map(|w| w.file.as_str()).collect();
            assert!(
                files.iter().all(|f| f.starts_with("NotoSansThai")),
                "the Thai waits for {files:?}"
            );
        }
        SlideDrawing::Drawn { .. } => panic!("the Thai was drawn while its face was awaited"),
    }
}
