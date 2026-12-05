//! What opening a PPTX holds, imported in the literal form and built as the viewer opens one:
//! read with its binary parts left in the package, a video is held by nothing, inflated by
//! no build and no edit.

mod common;

use std::collections::BTreeSet;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use typecore_alloc_count::{Counting, bytes_alive, peak_bytes, reset_peak};
use typecore_doc::Changed;
use typecore_doc::Sources;
use typecore_font::AppFonts;
use typecore_package::deferred::PackageOrigin;
use typeslides_doc::evaluate;
use typeslides_doc::{
    DeckModel, ENTRY, ImportForm, ImportMetrics, ImportOptions, Memo, import_pptx_deferred,
    import_pptx_with_options,
};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// One test at a time, so a measured peak is that test's open alone.
static ONE: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

const MIB: usize = 1 << 20;

/// What `f` returns, the time it took, the most bytes it held allocated at once and the
/// bytes still held when it returned, over what was held before it.
fn measured<T>(f: impl FnOnce() -> T) -> (T, Duration, usize, usize) {
    let base = bytes_alive();
    reset_peak();
    let start = Instant::now();
    let out = f();
    let took = start.elapsed();
    let held = bytes_alive().saturating_sub(base);
    (out, took, peak_bytes().saturating_sub(base), held)
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing")
            .join(name),
    )
    .unwrap()
}

/// `len` bytes that do not deflate, as a video's do not.
fn noise(len: usize) -> Vec<u8> {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut out = Vec::with_capacity(len);
    while out.len() < len {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        out.extend_from_slice(&state.to_le_bytes());
    }
    out.truncate(len);
    out
}

/// The video of `embedded-objects.pptx`, on its second slide.
const VIDEO: &str = "media/clip.mp4";
/// The slide that shows it.
const VIDEO_SLIDE: &str = "slides/slide2.tsx";

/// `embedded-objects.pptx` with its video `len` bytes long, stored.
fn video_deck(len: usize) -> Vec<u8> {
    let bytes = fixture("fixtures/embedded-objects.pptx");
    let mut zip = ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let video = name == format!("ppt/{VIDEO}");
        let method = if video {
            CompressionMethod::Stored
        } else {
            CompressionMethod::Deflated
        };
        out.start_file(
            name.as_str(),
            SimpleFileOptions::default().compression_method(method),
        )
        .unwrap();
        if video {
            out.write_all(&noise(len)).unwrap();
        } else {
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            out.write_all(&data).unwrap();
        }
    }
    out.finish().unwrap().into_inner()
}

fn literal() -> ImportOptions {
    ImportOptions {
        form: ImportForm::Literal,
        ..ImportOptions::default()
    }
}

/// Imports `bytes` with its binary parts left in the package and builds the deck, as the
/// viewer opens a PPTX.
fn open_deferred(bytes: Vec<u8>, fonts: &Arc<AppFonts>) -> (Sources, Memo) {
    let origin = PackageOrigin::Memory(bytes.into());
    let sources = import_pptx_deferred(origin, &literal()).unwrap().files;
    let mut memo = Memo::default();
    memo.build(&sources, ENTRY, Some(fonts), &Changed::All)
        .unwrap();
    (sources, memo)
}

/// Imports `bytes` read whole and builds the deck from the files.
fn open_whole(bytes: &[u8], fonts: &Arc<AppFonts>) -> (Sources, Memo) {
    let imported = import_pptx_with_options(bytes, &literal()).unwrap();
    let sources = Sources::from_files(imported.files);
    let mut memo = Memo::default();
    memo.build(&sources, ENTRY, Some(fonts), &Changed::All)
        .unwrap();
    (sources, memo)
}

#[test]
fn opening_a_deck_with_a_video_holds_none_of_its_bytes() {
    let _one = one_at_a_time();
    let fonts = common::app_fonts();
    let bytes = video_deck(32 * MIB);
    // Warm: the faces the deck is measured in stay loaded in the app font set.
    drop(open_deferred(bytes.clone(), &fonts));
    // The package is the caller's, held before the measurement.
    let ((sources, memo), _, peak, held) = measured(|| open_deferred(bytes, &fonts));
    // The package itself is the caller's; opening holds a fraction of the video more.
    assert!(
        peak < 16 * MIB,
        "{peak} bytes at the peak, opening a 32 MiB video"
    );
    assert!(held < 8 * MIB, "{held} bytes held after opening");
    let files = sources.files();
    assert_eq!(files.file_len(VIDEO), Some(32 * MIB));
    assert!(files.get(VIDEO).is_none(), "the video is not held");
    assert_eq!(files.source_reads(VIDEO), Some(0), "never inflated");
    drop(memo);
}

/// `source` with the first shape offset on the slide moved by `by` EMU.
fn moved(source: &[u8], by: u64) -> Vec<u8> {
    let text = String::from_utf8(source.to_vec()).unwrap();
    let key = "off: { x: ";
    let at = text.find(key).unwrap() + key.len();
    let end = at + text[at..].find(|c: char| !c.is_ascii_digit()).unwrap();
    let x: u64 = text[at..end].parse().unwrap();
    format!("{}{}{}", &text[..at], x + by, &text[end..]).into_bytes()
}

/// Builds `sources` after `k` edits of the video's slide, each moving its first shape, through
/// the memo as the session does, releasing past `budget` after each build.
fn edit(sources: &mut Sources, memo: &mut Memo, fonts: &Arc<AppFonts>, k: u64, budget: usize) {
    sources.set_budget(budget);
    let original = sources.read(VIDEO_SLIDE).unwrap().to_vec();
    for i in 1..=k {
        sources.insert(VIDEO_SLIDE, moved(&original, i)).unwrap();
        let changed = Changed::Files(BTreeSet::from([VIDEO_SLIDE.to_string()]));
        memo.build(&*sources, ENTRY, Some(fonts), &changed).unwrap();
        sources.release();
    }
}

#[test]
fn edits_never_inflate_the_video() {
    let _one = one_at_a_time();
    let fonts = common::app_fonts();
    for budget in [usize::MAX, 0] {
        let (mut sources, mut memo) = open_deferred(video_deck(2 * MIB), &fonts);
        let before = memo.work();
        let k = 6;
        edit(&mut sources, &mut memo, &fonts, k, budget);
        let work = memo.work();
        assert_eq!(work.builds - before.builds, k, "each edit built the deck");
        assert!(
            work.parts.parts_built - before.parts.parts_built >= k,
            "each edit built the slide again"
        );
        let files = sources.files();
        assert_eq!(files.source_reads(VIDEO), Some(0), "budget {budget}");
        assert!(files.get(VIDEO).is_none(), "budget {budget}");
    }
}

#[test]
fn a_deck_opened_deferred_builds_as_the_deck_read_whole() {
    let _one = one_at_a_time();
    let fonts = common::app_fonts();
    for name in [
        "fixtures/embedded-objects.pptx",
        "feature-deck/feature-deck.pptx",
    ] {
        let bytes = fixture(name);
        let (whole, mut whole_memo) = open_whole(&bytes, &fonts);
        let (deferred, mut deferred_memo) = open_deferred(bytes, &fonts);
        assert_eq!(
            whole.to_files().unwrap(),
            deferred.to_files().unwrap(),
            "{name}: the files differ"
        );
        let a = whole_memo
            .build(&whole, ENTRY, Some(&fonts), &Changed::All)
            .unwrap();
        let b = deferred_memo
            .build(&deferred, ENTRY, Some(&fonts), &Changed::All)
            .unwrap();
        assert!(
            format!("{a:?}") == format!("{b:?}"),
            "{name}: the builds differ"
        );
    }
}

/// A viewer reads no import report, so the metrics of one (a walk of every slide's tree and
/// printed module) are left unmeasured when a deck is opened deferred, and the files are the
/// ones an import that measures writes.
#[test]
fn a_deck_opened_deferred_leaves_the_import_metrics_unmeasured() {
    let _one = one_at_a_time();
    let bytes = fixture("feature-deck/feature-deck.pptx");
    let whole = import_pptx_with_options(&bytes, &literal()).unwrap();
    assert!(
        whole.report.metrics.frame_elements > 0,
        "the whole import measures"
    );
    let origin = PackageOrigin::Memory(bytes.into());
    let deferred = import_pptx_deferred(origin, &literal()).unwrap();
    assert_eq!(deferred.report.metrics, ImportMetrics::default());
    assert_eq!(deferred.files.to_files().unwrap(), whole.files);
}

/// The picture a package holds for a picture bullet is read from the package when the text is
/// converted: a deck opened as the viewer opens one holds its pictures unread, so a bullet that
/// asked for resident bytes found nothing and its slide could never be drawn.
#[test]
fn a_picture_bullet_of_a_deck_opened_deferred_is_read_from_the_package() {
    use typecore_font::text_model::BulletType;
    use typeslides_model::resolve::Scope;
    use typeslides_model::schema::p;
    use typeslides_text::applied::shape_text_body;

    let _one = one_at_a_time();
    let fonts = common::app_fonts();
    let (_, memo) = open_deferred(fixture("feature-deck/feature-deck.pptx"), &fonts);
    let built = memo.kept().expect("a build");
    let swatch = DeckModel::of(built)
        .deck
        .assets
        .paths()
        .find(|path| path.ends_with("text-swatch.png"))
        .expect("the deck names the bullet's picture")
        .to_owned();
    let deck_model = DeckModel::of(built);
    assert!(
        deck_model.deck.assets.get(&swatch).is_none(),
        "the package leaves the picture unread when the deck is opened"
    );
    // Slide 8 of the feature deck is `text/picture-bullets`.
    let scope = Scope::slide(&deck_model.deck, 7).expect("a slide");
    let tree = deck_model.deck.slides[7]
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
        .expect("a shape tree");
    let bulleted = tree
        .choice
        .iter()
        .find_map(|child| match child {
            p::GroupShapeChoiceChoice::Sp(shape)
                if shape
                    .nv_sp_pr
                    .as_deref()
                    .and_then(|n| n.c_nv_pr.as_deref())
                    .and_then(|c| c.name.as_deref())
                    == Some("Picture bullets") =>
            {
                Some(shape)
            }
            _ => None,
        })
        .expect("the slide's shape of picture bullets");
    let body = shape_text_body(&scope, bulleted)
        .unwrap_or_else(|e| panic!("the picture bullet is not read: {e}"))
        .expect("a text body");
    let bytes = body
        .paragraphs
        .iter()
        .find_map(|para| match &para.properties.bullet {
            Some(BulletType::Picture { bytes, .. }) => Some(bytes),
            _ => None,
        })
        .expect("a picture bullet");
    assert_eq!(&bytes[..4], b"\x89PNG");
}

#[test]
fn the_memo_holds_the_evaluated_tree_once_beside_its_expansion() {
    let _one = one_at_a_time();
    let fonts = common::app_fonts();
    let imported =
        import_pptx_with_options(&fixture("feature-deck/feature-deck.pptx"), &literal()).unwrap();
    let sources = Sources::from_files(imported.files);
    let mut memo = Memo::default();
    memo.build(&sources, ENTRY, Some(&fonts), &Changed::All)
        .unwrap();
    let (evaluated, _, _, tree) = measured(|| evaluate(&sources, ENTRY).unwrap());
    drop(evaluated);
    // What the memo holds: the evaluated tree, the expanded tree the slides were built from,
    // the parts built, the transformed modules and the engine. The trees it keeps for the next
    // build (the evaluated grandchildren, their expansions, each slide's node) share the
    // evaluated and the expanded tree instead of copying them.
    let before = typecore_alloc_count::bytes_alive();
    drop(memo);
    let held = before - typecore_alloc_count::bytes_alive();
    assert!(
        held < 9 * tree / 2,
        "the memo holds {held} bytes, {:.2} times the evaluated tree's {tree}",
        held as f64 / tree as f64
    );
}

#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn measure_opening() {
    let _one = one_at_a_time();
    let fonts = common::app_fonts();
    for (name, bytes) in [
        ("feature-deck", fixture("feature-deck/feature-deck.pptx")),
        ("video 300 MiB", video_deck(300 * MIB)),
    ] {
        let len = bytes.len();
        drop(open_whole(&bytes, &fonts));
        let (opened, took, peak, held) = measured(|| open_whole(&bytes, &fonts));
        println!(
            "{name}: package {len} B; read whole: peak {peak} B ({:.2}x), held {held} B, {took:?}",
            peak as f64 / len as f64,
        );
        drop(opened);
        // The package is the caller's in both: copied before the measurement.
        let package = bytes.clone();
        let (opened, took, peak, held) = measured(|| open_deferred(package, &fonts));
        println!(
            "{name}: deferred: peak {peak} B ({:.2}x), held {held} B, {took:?}",
            peak as f64 / len as f64,
        );
        drop(opened);
    }
}
