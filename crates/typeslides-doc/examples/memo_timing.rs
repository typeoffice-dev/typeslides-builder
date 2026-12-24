//! One edit made again and again on an open deck, timed per build: the deck read into
//! [`Sources`] with a budget, every build made through one [`Memo`] and released after, as an
//! owner holds them. The edit alternates between two texts of one file, written to the folder
//! and to the sources, so a released file reads back as it now is.
//!
//! `cargo run --release -p typeslides-doc --example memo_timing -- <deck folder> <rounds>
//! <budget bytes> <file> <from> <to> [<from> <to> ...]`: each pair replaced once, in order.
//!
//! After the timed rounds, the last memoized build is compared with a full build of the same
//! files, and the run fails when they differ.
//!
//! The deck folder is changed while it runs and restored at the end; pass a copy.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use typecore_doc::Changed;
use typecore_doc::PartWork;
use typecore_doc::Work;
use typecore_doc::disk_path;
use typecore_font::{AppFonts, DirectorySource};
use typeslides_doc::{DeckModel, ENTRY, Memo, SlidesMemo, SlidesWork, build, read_sources};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = || -> ! {
        eprintln!(
            "usage: memo_timing <deck folder> <rounds> <budget> <file> <from> <to> [<from> <to> ...]"
        );
        std::process::exit(2);
    };
    let [root, rounds, budget, file, pairs @ ..] = args.as_slice() else {
        usage()
    };
    if pairs.is_empty() || pairs.len() % 2 != 0 {
        usage()
    }
    let root = Path::new(root);
    let rounds: usize = rounds.parse().expect("rounds is a number");
    let budget: usize = budget.parse().expect("budget is a number");
    let fonts_dir = typecore_font::env::FONTS
        .get()
        .expect("TYPECORE_FONTS names the app fonts");
    let fonts = Arc::new(
        AppFonts::checked(DirectorySource::new(fonts_dir)).expect("the app fonts read a face"),
    );
    let on_disk = disk_path(root, file);
    let original = std::fs::read_to_string(&on_disk).expect("the edited file reads");
    let mut edited = original.clone();
    for pair in pairs.chunks(2) {
        let (from, to) = (&pair[0], &pair[1]);
        assert!(edited.contains(from.as_str()), "{file} has no {from:?}");
        edited = edited.replacen(from.as_str(), to, 1);
    }

    let mut sources = read_sources(root, budget).expect("the deck reads");
    let mut memo = Memo::default();
    let started = Instant::now();
    memo.build(&sources, ENTRY, Some(&fonts), &Changed::All)
        .expect("the deck builds");
    sources.release();
    println!(
        "first build {:.1} ms",
        started.elapsed().as_secs_f64() * 1e3
    );
    let changed = Changed::Files([file.clone()].into_iter().collect());
    let mut times = Vec::with_capacity(rounds);
    for round in 0..rounds {
        let text = if round % 2 == 0 { &edited } else { &original };
        std::fs::write(&on_disk, text).expect("the edit writes");
        sources.replace(file, text.clone().into_bytes());
        let before = memo.work();
        let slides_before = slides_work(&memo);
        let started = Instant::now();
        let built = memo.build(&sources, ENTRY, Some(&fonts), &changed);
        let ms = started.elapsed().as_secs_f64() * 1e3;
        sources.release();
        let built = built.unwrap_or_else(|e| {
            std::fs::write(&on_disk, &original).expect("the file restores");
            panic!("the edited deck builds: {e:?}")
        });
        let deck_model = DeckModel::of(&built);
        let work = delta(before, memo.work());
        let slides = slides_delta(slides_before, slides_work(&memo));
        println!(
            "round {round}: {ms:.1} ms, modules {} run again, {} full evaluations, slides {} built {} reused ({} moved), masters {} built {} reused, subtrees {} expanded {} reused ({} moved), slide checks {} reused, {} held, layouts {} laid out {} reused, diagrams {} drawn {} reused, faces parsed {}, assets held {} bytes",
            work.modules_rerun,
            work.full_evaluations,
            work.parts.parts_built,
            work.parts.parts_reused,
            work.parts.parts_moved,
            slides.masters_built,
            slides.masters_reused,
            slides.subtrees_expanded,
            slides.subtrees_reused,
            slides.subtrees_moved,
            slides.slide_checks_reused,
            memo.held_slides(),
            work.parts.parts_laid_out,
            slides.slides_layout_reused,
            slides.diagrams_drawn,
            slides.diagrams_reused,
            work.faces_parsed,
            deck_model.deck.assets.store_held().1,
        );
        times.push(ms);
    }
    let full = build(&sources, ENTRY, Some(&fonts));
    sources.release();
    std::fs::write(&on_disk, &original).expect("the file restores");
    let full = full.unwrap_or_else(|e| panic!("the full build fails: {e:?}"));
    assert!(
        memo.kept() == Some(&full),
        "the last memoized build differs from the full build"
    );
    println!("the last memoized build equals the full build");
    times.sort_by(f64::total_cmp);
    if let (Some(low), Some(high)) = (times.first(), times.last()) {
        println!(
            "rounds {rounds}: min {low:.1} ms, median {:.1} ms, max {high:.1} ms",
            times[times.len() / 2]
        );
    }
}

fn delta(a: Work, b: Work) -> Work {
    Work {
        transforms: b.transforms - a.transforms,
        modules_compared: b.modules_compared - a.modules_compared,
        evaluations: b.evaluations - a.evaluations,
        modules_handed: b.modules_handed - a.modules_handed,
        modules_stubbed: b.modules_stubbed - a.modules_stubbed,
        full_evaluations: b.full_evaluations - a.full_evaluations,
        spares_taken: b.spares_taken - a.spares_taken,
        modules_rerun: b.modules_rerun - a.modules_rerun,
        relinked_evaluations: b.relinked_evaluations - a.relinked_evaluations,
        elements_read: b.elements_read - a.elements_read,
        elements_made: b.elements_made - a.elements_made,
        elements_walked: b.elements_walked - a.elements_walked,
        entries_scanned: b.entries_scanned - a.entries_scanned,
        builds: b.builds - a.builds,
        parts: PartWork {
            parts_built: b.parts.parts_built - a.parts.parts_built,
            parts_reused: b.parts.parts_reused - a.parts.parts_reused,
            parts_moved: b.parts.parts_moved - a.parts.parts_moved,
            parts_compared: b.parts.parts_compared - a.parts.parts_compared,
            parts_laid_out: b.parts.parts_laid_out - a.parts.parts_laid_out,
            parts_hashed: b.parts.parts_hashed - a.parts.parts_hashed,
        },
        faces_parsed: b.faces_parsed - a.faces_parsed,
        data_reads: b.data_reads - a.data_reads,
        pictures_corrected: b.pictures_corrected - a.pictures_corrected,
        pictures_previewed: b.pictures_previewed - a.pictures_previewed,
    }
}

/// The work the presentation's own step of `memo` did so far.
fn slides_work(memo: &Memo) -> SlidesWork {
    memo.part_memo::<SlidesMemo>()
        .expect("the memo keeps the presentation's step")
        .work()
}

fn slides_delta(a: SlidesWork, b: SlidesWork) -> SlidesWork {
    SlidesWork {
        masters_built: b.masters_built - a.masters_built,
        masters_reused: b.masters_reused - a.masters_reused,
        subtrees_expanded: b.subtrees_expanded - a.subtrees_expanded,
        subtrees_reused: b.subtrees_reused - a.subtrees_reused,
        subtrees_moved: b.subtrees_moved - a.subtrees_moved,
        subtrees_walked: b.subtrees_walked - a.subtrees_walked,
        subtrees_visited: b.subtrees_visited - a.subtrees_visited,
        children_compared: b.children_compared - a.children_compared,
        subtrees_repointed: b.subtrees_repointed - a.subtrees_repointed,
        children_sought: b.children_sought - a.children_sought,
        subtrees_linted: b.subtrees_linted - a.subtrees_linted,
        modules_linted: b.modules_linted - a.modules_linted,
        slide_checks_reused: b.slide_checks_reused - a.slide_checks_reused,
        authors_resolved: b.authors_resolved - a.authors_resolved,
        slides_layout_reused: b.slides_layout_reused - a.slides_layout_reused,
        diagrams_drawn: b.diagrams_drawn - a.diagrams_drawn,
        diagrams_reused: b.diagrams_reused - a.diagrams_reused,
        slides_visited: b.slides_visited - a.slides_visited,
        builds_patched: b.builds_patched - a.builds_patched,
    }
}
