//! A preview (`Memo::build_preview_stepping`) shows one slide before the deck is built: it has
//! the slides, keys, layouts and sections of the whole, builds only the slide it is for, and
//! is followed by the build of the whole from the same memo, which makes what a build at once
//! makes and is what an edit is made from.

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typeslides_doc::steps::{block_on, step};
use typeslides_doc::{
    BuildProgress, DeckModel, DocumentFiles, ENTRY, Memo, VariantSelection, build, read_folder,
};

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

/// How many times a repeated edit is made.
const K: usize = 10;

/// A preview of the slide at `start` made with stand-ins wherever there is one.
fn preview_with_stand_ins(
    memo: &mut Memo,
    files: &dyn DocumentFiles,
    fonts: &Arc<AppFonts>,
    start: usize,
) -> Result<Built, DocError> {
    memo.set_stub_min_bytes(0);
    preview(memo, files, fonts, start)
}

fn preview(
    memo: &mut Memo,
    files: &dyn DocumentFiles,
    fonts: &Arc<AppFonts>,
    start: usize,
) -> Result<Built, DocError> {
    preview_of(memo, files, fonts, &[start], true)
}

/// A preview of the slides at `wanted`, with stand-in slide modules when `stand_ins`.
fn preview_of(
    memo: &mut Memo,
    files: &dyn DocumentFiles,
    fonts: &Arc<AppFonts>,
    wanted: &[usize],
    stand_ins: bool,
) -> Result<Built, DocError> {
    block_on(memo.build_preview_stepping(
        files,
        ENTRY,
        Some(fonts),
        &Changed::All,
        &VariantSelection::default(),
        wanted,
        stand_ins,
    ))
}

/// The build of the whole that follows a preview, run in steps; and how many steps it took.
fn rest(
    memo: &mut Memo,
    files: &dyn DocumentFiles,
    fonts: &Arc<AppFonts>,
) -> (Result<Built, DocError>, usize) {
    let none = Changed::Files(BTreeSet::new());
    let selection = VariantSelection::default();
    let mut build = pin!(memo.build_variant_stepping(files, ENTRY, Some(fonts), &none, &selection));
    let mut steps = 0;
    loop {
        steps += 1;
        if let Some(out) = step(build.as_mut()) {
            return (out, steps);
        }
    }
}

fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

#[test]
fn a_preview_holds_the_deck_it_is_for_and_builds_one_slide() {
    let fonts = common::app_fonts();
    let files = quarterly();
    let whole = build(&files, ENTRY, Some(&fonts)).unwrap();
    let whole_model = DeckModel::of(&whole);
    let count = whole_model.deck.slides.len();
    assert!(count > 3, "the deck has {count} slides");
    for start in 0..count {
        let mut memo = Memo::default();
        let progress = Arc::new(BuildProgress::default());
        memo.set_progress(Some(Arc::clone(&progress)));
        let shown = preview(&mut memo, &files, &fonts, start).unwrap();
        let shown_model = DeckModel::of(&shown);
        assert_eq!(shown_model.deck.slides.len(), count, "start {start}");
        assert_eq!(
            shown_model.deck.sections, whole_model.deck.sections,
            "start {start}"
        );
        assert_eq!(
            shown_model.deck.masters, whole_model.deck.masters,
            "start {start}"
        );
        for (at, (a, b)) in shown_model
            .deck
            .slides
            .iter()
            .zip(&whole_model.deck.slides)
            .enumerate()
        {
            assert_eq!(a.key, b.key, "start {start}, slide {at}");
            assert_eq!(a.layout, b.layout, "start {start}, slide {at}");
            if at == start {
                assert_eq!(a.slide, b.slide, "start {start}: the slide it is for");
            } else {
                assert_ne!(
                    a.slide, b.slide,
                    "start {start}, slide {at} holds no content"
                );
            }
        }
        assert_eq!(
            memo.work().parts.parts_built,
            1,
            "the slide it is for is the one slide built"
        );
        let (full, _) = rest(&mut memo, &files, &fonts);
        let full = full.unwrap();
        assert!(
            full == whole,
            "start {start}: the build after the preview differs"
        );
        assert_eq!(
            memo.work().parts.parts_built,
            count as u64,
            "start {start}: the others are built"
        );
        assert_eq!(
            memo.work().parts.parts_reused,
            1,
            "start {start}: the slide it was for is taken back"
        );
    }
}

#[test]
fn a_preview_past_the_last_slide_is_of_the_last() {
    let fonts = common::app_fonts();
    let files = quarterly();
    let whole = build(&files, ENTRY, Some(&fonts)).unwrap();
    let whole_model = DeckModel::of(&whole);
    let count = whole_model.deck.slides.len();
    let mut memo = Memo::default();
    let shown = preview(&mut memo, &files, &fonts, count + 5).unwrap();
    let last = count - 1;
    let shown_model = DeckModel::of(&shown);
    assert_eq!(
        shown_model.deck.slides[last].slide,
        whole_model.deck.slides[last].slide
    );
    assert_ne!(
        shown_model.deck.slides[0].slide,
        whole_model.deck.slides[0].slide
    );
}

#[test]
fn a_build_after_a_preview_is_the_build_an_edit_is_made_from() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let mut memo = Memo::default();
    preview(&mut memo, &files, &fonts, 2).unwrap();
    let (first, _) = rest(&mut memo, &files, &fonts);
    assert!(first.unwrap() == build(&files, ENTRY, Some(&fonts)).unwrap());
    for k in 0..K {
        let (from, to) = match k % 2 {
            0 => ("요약</Title>", "요약 정리</Title>"),
            _ => ("요약 정리</Title>", "요약</Title>"),
        };
        edit(&mut files, "slides/summary.tsx", from, to);
        let edited = Changed::Files(BTreeSet::from(["slides/summary.tsx".to_string()]));
        let before = memo.work();
        let made = memo.build(&files, ENTRY, Some(&fonts), &edited).unwrap();
        assert!(
            made == build(&files, ENTRY, Some(&fonts)).unwrap(),
            "edit {k}"
        );
        let work = memo.work();
        assert_eq!(
            work.parts.parts_built - before.parts.parts_built,
            1,
            "edit {k} builds the slide it changed alone"
        );
    }
}

/// Every `.pptx` below `dir`, in path order.
fn decks(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            decks(&path, out);
        } else if path.extension().is_some_and(|e| e == "pptx") {
            out.push(path);
        }
    }
}

/// A preview of one slide of every corpus deck that builds is made and is followed by the build of the whole, which is the build at once.
#[test]
fn a_preview_of_a_corpus_deck_is_followed_by_the_deck_the_build_at_once_makes() {
    use typecore_package::ReadLimits;
    use typecore_package::deferred::PackageOrigin;
    use typeslides_doc::{ImportForm, ImportOptions, import_pptx_deferred};

    let fonts = common::app_fonts();
    let mut paths = Vec::new();
    decks(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/decks"),
        &mut paths,
    );
    assert!(paths.len() > 100, "{} corpus decks", paths.len());
    let options = ImportOptions {
        form: ImportForm::Literal,
        limits: ReadLimits::default(),
        ..ImportOptions::default()
    };
    let (mut previewed, mut stubbed, mut slides_stubbed) = (0, 0, 0);
    for path in paths {
        let Ok(imported) = import_pptx_deferred(PackageOrigin::File(path.clone()), &options) else {
            continue;
        };
        let files = imported.files;
        let Ok(whole) = build(&files, ENTRY, Some(&fonts)) else {
            continue;
        };
        let whole_model = DeckModel::of(&whole);
        let count = whole_model.deck.slides.len();
        // Each deck is previewed at one of its slides, the first, a middle one or the last in
        // turn, so the three are tried over the corpus.
        let starts = [0, count / 2, count.saturating_sub(1)];
        {
            let start = starts[previewed % 3];
            let mut memo = Memo::default();
            let name = path.display();
            let shown = preview_with_stand_ins(&mut memo, &files, &fonts, start)
                .unwrap_or_else(|e| panic!("{name}, start {start}: the preview fails: {e:?}"));
            let shown_model = DeckModel::of(&shown);
            assert_eq!(
                shown_model.deck.slides.len(),
                count,
                "{name}, start {start}"
            );
            // The slide shown is written as it is: at most the others are stand-ins.
            let stubs = memo.work().modules_stubbed as usize;
            assert!(
                stubs < count.max(1),
                "{name}, start {start}: {stubs} stand-ins of {count} slides"
            );
            slides_stubbed += stubs;
            stubbed += usize::from(stubs > 0);
            let (full, _) = rest(&mut memo, &files, &fonts);
            assert!(
                full.unwrap() == whole,
                "{name}, start {start}: the build after the preview differs"
            );
            previewed += 1;
        }
    }
    assert!(previewed > 100, "{previewed} previews");
    assert!(
        stubbed > 50 && slides_stubbed > 200,
        "{stubbed} previews with stand-ins, {slides_stubbed} stand-ins"
    );
}

/// The quarterly deck with four slide modules more, in a section of their own: one written as a
/// single `Slide` element, one with a second export, one a function component and one whose key
/// is no string.
fn deck_with_each_form_of_slide_module() -> Files {
    let mut files = quarterly();
    let slide = |extra: &str, key: &str| {
        format!(
            "import {{ Slide, Title }} from \"@typeslides/components\";\n{extra}\nexport default (\n  <Slide layout=\"title-content\" key={key}>\n    <Title>form</Title>\n  </Slide>\n);\n"
        )
    };
    let modules = [
        ("slides/form_plain.tsx", slide("", "\"form-plain\"")),
        (
            "slides/form_export.tsx",
            slide("export const note = 1;", "\"form-export\""),
        ),
        (
            "slides/form_function.tsx",
            "import { Slide, Title } from \"@typeslides/components\";\n\nexport default function FormFunction() {\n  return (\n    <Slide layout=\"title-content\" key=\"form-function\">\n      <Title>function</Title>\n    </Slide>\n  );\n}\n".to_string(),
        ),
        (
            "slides/form_key.tsx",
            slide("const name = \"form-key\";", "{name}"),
        ),
    ];
    for (path, text) in modules {
        files.insert(path.into(), text.into_bytes());
    }
    let deck = String::from_utf8(files["deck.tsx"].clone()).unwrap();
    let deck = deck
        .replace(
            "import Summary from \"./slides/summary\";",
            "import Summary from \"./slides/summary\";\nimport FormPlain from \"./slides/form_plain\";\nimport FormExport from \"./slides/form_export\";\nimport FormFunction from \"./slides/form_function\";\nimport FormKey from \"./slides/form_key\";",
        )
        .replace(
            "    <CustomShow",
            "    <Section name=\"Forms\">\n      {FormPlain}\n      {FormExport}\n      <FormFunction />\n      {FormKey}\n    </Section>\n    <CustomShow",
        );
    files.insert("deck.tsx".into(), deck.into_bytes());
    files
}

/// Only the module that is a single `Slide` element is evaluated as its stand-in; the module with a
/// second export, the function component and the module with a key that is no string are
/// evaluated as written, and the build that follows the preview is the build at once.
#[test]
fn a_slide_module_of_another_form_is_evaluated_as_written() {
    let fonts = common::app_fonts();
    let files = deck_with_each_form_of_slide_module();
    let whole = build(&files, ENTRY, Some(&fonts)).unwrap();
    let whole_model = DeckModel::of(&whole);
    let count = whole_model.deck.slides.len();
    for start in [0, count - 1] {
        let mut memo = Memo::default();
        preview_with_stand_ins(&mut memo, &files, &fonts, start).unwrap();
        assert_eq!(
            memo.work().modules_stubbed,
            1,
            "start {start}: only form_plain is a stand-in"
        );
        let (full, _) = rest(&mut memo, &files, &fonts);
        assert!(full.unwrap() == whole, "start {start}");
    }
    // The module of the slide shown is written as it is.
    let mut memo = Memo::default();
    let plain = whole_model
        .deck
        .slides
        .iter()
        .position(|s| s.key == "form-plain")
        .unwrap();
    let shown = preview_with_stand_ins(&mut memo, &files, &fonts, plain).unwrap();
    assert_eq!(memo.work().modules_stubbed, 0);
    let shown_model = DeckModel::of(&shown);
    assert_eq!(
        shown_model.deck.slides[plain].slide,
        whole_model.deck.slides[plain].slide
    );
}

/// A deck whose slide modules hold less source than `STUB_MIN_BYTES` is previewed with every module
/// as written: the stand-ins would cost more than the evaluation they save.
#[test]
fn a_small_deck_is_previewed_with_no_stand_in() {
    let fonts = common::app_fonts();
    let files = deck_with_each_form_of_slide_module();
    let mut memo = Memo::default();
    preview(&mut memo, &files, &fonts, 0).unwrap();
    assert_eq!(memo.work().modules_stubbed, 0);
}

/// A preview of several slides holds each of them as the whole's build makes it and the others
/// without content, and is followed by the whole's build.
#[test]
fn a_preview_of_several_slides_holds_each_of_them() {
    let fonts = common::app_fonts();
    let files = quarterly();
    let whole = build(&files, ENTRY, Some(&fonts)).unwrap();
    let whole_model = DeckModel::of(&whole);
    let count = whole_model.deck.slides.len();
    let wanted = [0, 3, count - 1];
    for stand_ins in [true, false] {
        let mut memo = Memo::default();
        memo.set_stub_min_bytes(0);
        let shown = preview_of(&mut memo, &files, &fonts, &wanted, stand_ins).unwrap();
        let shown_model = DeckModel::of(&shown);
        for at in 0..count {
            let same = shown_model.deck.slides[at].slide == whole_model.deck.slides[at].slide;
            assert_eq!(
                same,
                wanted.contains(&at),
                "stand_ins {stand_ins}, slide {at}"
            );
        }
        let (full, _) = rest(&mut memo, &files, &fonts);
        assert!(full.unwrap() == whole, "stand_ins {stand_ins}");
    }
}

/// A build dropped after any number of its steps, a preview of other slides made after it and the
/// build of the whole after that make what the build at once makes, whatever it had half made; and an edit after them builds
/// the slide it changed alone.
#[test]
fn a_build_dropped_between_two_steps_leaves_the_next_builds_equal_to_the_build_at_once() {
    let fonts = common::app_fonts();
    let whole = build(&quarterly(), ENTRY, Some(&fonts)).unwrap();
    // How many steps the rest of the build takes: every point it can be dropped at is tried.
    let steps = {
        let files = quarterly();
        let mut memo = Memo::default();
        memo.set_stub_min_bytes(0);
        preview(&mut memo, &files, &fonts, 0).unwrap();
        rest(&mut memo, &files, &fonts).1
    };
    assert!(steps > 8, "{steps} steps");
    let whole_model = DeckModel::of(&whole);
    for dropped_after in 0..steps {
        let mut files = quarterly();
        let mut memo = Memo::default();
        memo.set_stub_min_bytes(0);
        preview(&mut memo, &files, &fonts, 0).unwrap();
        {
            let none = Changed::Files(BTreeSet::new());
            let selection = VariantSelection::default();
            let mut build =
                pin!(memo.build_variant_stepping(&files, ENTRY, Some(&fonts), &none, &selection));
            for _ in 0..dropped_after {
                assert!(step(build.as_mut()).is_none());
            }
        }
        let shown = preview_of(&mut memo, &files, &fonts, &[0, 4], false).unwrap();
        let shown_model = DeckModel::of(&shown);
        assert_eq!(
            shown_model.deck.slides[4].slide, whole_model.deck.slides[4].slide,
            "dropped after {dropped_after} steps"
        );
        let (full, _) = rest(&mut memo, &files, &fonts);
        assert!(
            full.unwrap() == whole,
            "dropped after {dropped_after} steps"
        );
        // An evaluation let go between its steps is gone on with in the engine it ran in.
        assert_eq!(
            memo.work().full_evaluations,
            1,
            "dropped after {dropped_after} steps"
        );
        edit(
            &mut files,
            "slides/summary.tsx",
            "요약</Title>",
            "요약 정리</Title>",
        );
        let edited = Changed::Files(BTreeSet::from(["slides/summary.tsx".to_string()]));
        let before = memo.work();
        let made = memo.build(&files, ENTRY, Some(&fonts), &edited).unwrap();
        assert!(
            made == build(&files, ENTRY, Some(&fonts)).unwrap(),
            "dropped after {dropped_after} steps"
        );
        assert_eq!(
            memo.work().parts.parts_built - before.parts.parts_built,
            1,
            "dropped after {dropped_after} steps"
        );
    }
}
