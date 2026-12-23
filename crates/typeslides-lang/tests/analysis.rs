//! One analysis reads the built deck's slides once, however many answers it computes from
//! them: the reading measures every text, so it is what the analysis costs.

use crate::common;

use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_doc::face_parses;
use typecore_font::{AppFonts, DirectorySource};
use typecore_lang::Wants;
use typeslides_doc::{DeckModel, ENTRY, inventory_reads, read_folder};
use typeslides_lang::{Analyser, analyse, describe_deck, layout_report, run};

#[test]
fn the_review_the_layout_report_and_the_deck_context_share_one_reading() {
    let files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let all = Wants {
        layout: true,
        context: true,
    };
    let before = inventory_reads();
    let analysis = analyse(&files, ENTRY, None, all);
    assert_eq!(
        inventory_reads() - before,
        1,
        "one reading for the review and both reports"
    );
    let (Some(layout), Some(context)) = (&analysis.layout, &analysis.context) else {
        panic!("the deck builds: {:?}", analysis.run.report);
    };
    // The same answers the separate queries give, each of which reads the deck itself.
    let built = analysis.run.built.as_ref().expect("built");
    let tree = analysis.run.tree.as_ref().expect("evaluated");
    assert_eq!(layout, &layout_report(built, tree, &files, None));
    assert_eq!(context, &describe_deck(built, tree, &files, None));
    assert_eq!(analysis.run.report, run(&files, ENTRY, None).report);

    let mut analyser = Analyser::default();
    let before = inventory_reads();
    let memoized = analyser.analyse(&Changed::All, &files, ENTRY, None, all);
    assert_eq!(inventory_reads() - before, 1);
    assert_eq!(memoized.layout.as_ref(), Some(layout));
    assert_eq!(
        memoized.run.tree.as_ref(),
        Some(tree),
        "the memo's evaluated tree"
    );
    assert_eq!(memoized.context.as_ref(), Some(context));
}

#[test]
fn the_placeholders_are_measured_again_only_when_what_they_read_changes() {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let all = Wants {
        layout: true,
        context: true,
    };
    let mut analyser = Analyser::default();
    let first = analyser.analyse(&Changed::All, &files, ENTRY, None, all);
    assert_eq!(analyser.measured(), 1);
    // A slide's text: the masters and layouts are as they were.
    let plan = "slides/plan.tsx";
    let text = String::from_utf8(files[plan].clone()).unwrap();
    files.insert(
        plan.into(),
        text.replacen("다음 분기 계획", "다음 계획", 1).into_bytes(),
    );
    let changed = Changed::Files([plan.to_string()].into());
    let second = analyser.analyse(&changed, &files, ENTRY, None, all);
    assert_eq!(analyser.measured(), 1, "taken from the cache");
    assert_eq!(
        second.context.as_ref().map(|c| &c.masters),
        first.context.as_ref().map(|c| &c.masters)
    );
    // A layout's placeholder frame: measured again, and the context says so.
    let master = "masters/corporate.tsx";
    let text = String::from_utf8(files[master].clone()).unwrap();
    files.insert(
        master.into(),
        text.replacen("height: \"12.6cm\"", "height: \"6cm\"", 1)
            .into_bytes(),
    );
    let changed = Changed::Files([master.to_string()].into());
    let third = analyser.analyse(&changed, &files, ENTRY, None, all);
    assert_eq!(analyser.measured(), 2);
    let fresh = describe_deck(
        third.run.built.as_ref().unwrap(),
        third.run.tree.as_ref().unwrap(),
        &files,
        None,
    );
    assert_eq!(third.context.as_ref(), Some(&fresh));
    assert_ne!(third.context, second.context);
}

#[test]
fn a_slides_texts_are_measured_again_only_when_the_slide_or_what_it_reads_changes() {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let all = Wants {
        layout: true,
        context: false,
    };
    let mut analyser = Analyser::default();
    let first = analyser.analyse(&Changed::All, &files, ENTRY, None, all);
    let slides = DeckModel::of(first.run.built.as_ref().unwrap())
        .deck
        .slides
        .len() as u64;
    assert_eq!(analyser.slides_measured(), slides);
    // One slide's text: that slide alone is measured again, and the analysis is the one a
    // fresh analyser gives.
    let plan = "slides/plan.tsx";
    let text = String::from_utf8(files[plan].clone()).unwrap();
    files.insert(
        plan.into(),
        text.replacen("다음 분기 계획", "다음 계획", 1).into_bytes(),
    );
    let changed = Changed::Files([plan.to_string()].into());
    let second = analyser.analyse(&changed, &files, ENTRY, None, all);
    assert_eq!(analyser.slides_measured(), slides + 1);
    let fresh = Analyser::default().analyse(&Changed::All, &files, ENTRY, None, all);
    assert_eq!(second.run.report, fresh.run.report);
    assert_eq!(second.layout, fresh.layout);
    // A file beside the modules may be a font every slide is measured in.
    let changed = Changed::Files(["fonts/face.ttf".to_string()].into());
    analyser.analyse(&changed, &files, ENTRY, None, all);
    assert_eq!(analyser.slides_measured(), 2 * slides + 1);
}

#[test]
fn the_review_takes_the_faces_under_fonts_the_memoized_build_parsed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files =
        read_folder(&root.join("testing/decks/quarterly")).expect("the quarterly deck reads");
    files.insert(
        "fonts/TypecoreTest-Regular.ttf".into(),
        common::typecore::fixture_face("TypecoreTest-Regular.ttf"),
    );
    let fonts = common::app_fonts();
    let wants = Wants {
        layout: false,
        context: false,
    };
    let mut analyser = Analyser::default();
    let before = face_parses();
    analyser.analyse(&Changed::All, &files, ENTRY, Some(&fonts), wants);
    assert_eq!(face_parses() - before, 1, "the build parses the face");
    let plan = "slides/plan.tsx";
    let original = files[plan].clone();
    let edited = String::from_utf8(original.clone())
        .unwrap()
        .replacen("다음 분기 계획", "다음 계획", 1)
        .into_bytes();
    let changed = Changed::Files([plan.to_string()].into());
    for i in 0..10 {
        files.insert(
            plan.into(),
            if i % 2 == 0 {
                edited.clone()
            } else {
                original.clone()
            },
        );
        let analysis = analyser.analyse(&changed, &files, ENTRY, Some(&fonts), wants);
        assert!(analysis.run.built.is_some(), "{:?}", analysis.run.report);
    }
    assert_eq!(
        face_parses() - before,
        1,
        "neither the builds nor their reviews parse it again"
    );
}

#[test]
fn the_deck_context_takes_the_faces_the_memoized_build_parsed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files =
        read_folder(&root.join("testing/decks/quarterly")).expect("the quarterly deck reads");
    let fixture = common::typecore::fixture_face;
    // One face in the deck folder and one the deck embeds.
    files.insert(
        "fonts/TypecoreTest-Regular.ttf".into(),
        fixture("TypecoreTest-Regular.ttf"),
    );
    files.insert(
        "fonts/brand.fntdata".into(),
        common::eot(&fixture("TypecoreTest-FallbackA.ttf")),
    );
    let deck = String::from_utf8(files[ENTRY].clone()).unwrap();
    let opening = r#"tags={{ owner: "finance" }}>"#;
    assert!(deck.contains(opening));
    let embedded = r#"tags={{ owner: "finance" }} embedTrueTypeFonts={true} embeddedFontLst={{ embeddedFont: [{ font: { typeface: "Brand Face" }, regular: { rId: "fonts/brand.fntdata" } }] }}>"#;
    files.insert(ENTRY.into(), deck.replace(opening, embedded).into_bytes());
    let fonts = common::app_fonts();
    let wants = Wants {
        layout: true,
        context: true,
    };
    let mut analyser = Analyser::default();
    let before = face_parses();
    let first = analyser.analyse(&Changed::All, &files, ENTRY, Some(&fonts), wants);
    assert!(first.context.is_some(), "{:?}", first.run.report);
    assert_eq!(
        face_parses() - before,
        2,
        "the build parses the two faces, and neither the review nor the context parses them"
    );
    assert_eq!(analyser.measured(), 1);

    // A slide edit leaves the placeholders cached and the faces kept.
    let edit = |files: &mut Files, path: &str, from: &str, to: &str| {
        let text = String::from_utf8(files[path].clone()).unwrap();
        assert!(text.contains(from), "{path} has no {from:?}");
        files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
    };
    let plan = "slides/plan.tsx";
    for i in 0..4 {
        let (from, to) = if i % 2 == 0 {
            ("다음 분기 계획", "다음 계획")
        } else {
            ("다음 계획", "다음 분기 계획")
        };
        edit(&mut files, plan, from, to);
        let changed = Changed::Files([plan.to_string()].into());
        analyser.analyse(&changed, &files, ENTRY, Some(&fonts), wants);
    }
    assert_eq!(
        analyser.measured(),
        1,
        "a slide edit leaves the placeholders"
    );

    // A master edit measures the placeholders again, in the faces the build parsed.
    let master = "masters/corporate.tsx";
    for i in 0..4 {
        let (from, to) = if i % 2 == 0 {
            ("height: \"12.6cm\"", "height: \"6cm\"")
        } else {
            ("height: \"6cm\"", "height: \"12.6cm\"")
        };
        edit(&mut files, master, from, to);
        let changed = Changed::Files([master.to_string()].into());
        let analysis = analyser.analyse(&changed, &files, ENTRY, Some(&fonts), wants);
        assert!(analysis.context.is_some(), "{:?}", analysis.run.report);
    }
    assert_eq!(analyser.measured(), 5, "every master edit measures them");
    assert_eq!(analyser.work().faces_parsed, 2);
    assert_eq!(
        face_parses() - before,
        2,
        "no reading of the deck parses a face again"
    );
}

/// An app font set that reads no face (its folder is missing, as when `TYPECORE_FONTS`
/// names nothing fetched) fails the analysis with the reason. Measuring a deck's placeholders
/// through such a set answers nothing and takes minutes, so the analysis runs on a thread the
/// test waits for a bounded time.
#[test]
fn an_app_font_set_that_reads_no_face_fails_the_analysis_with_its_reason() {
    let dir = std::env::temp_dir().join("typeslides-no-such-font-folder");
    assert!(!dir.exists(), "{} exists", dir.display());
    let fonts = Arc::new(AppFonts::new(DirectorySource::new(dir.clone())).expect("the lock reads"));
    let files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let wants = Wants {
        layout: true,
        context: true,
    };
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let analysis =
            Analyser::default().analyse(&Changed::All, &files, ENTRY, Some(&fonts), wants);
        // The test has stopped waiting when the receiver is gone.
        let _ = sender.send((
            analysis.run.built.is_some(),
            analysis.layout.is_some(),
            analysis.context.is_some(),
            analysis.run.report.failure,
        ));
    });
    let (built, layout, context, failure) = receiver
        .recv_timeout(Duration::from_secs(60))
        .unwrap_or_else(|_| {
            panic!("the analysis did not finish in 60 s over a font set that reads no face")
        });
    assert!(
        !built && !layout && !context,
        "nothing is built or measured"
    );
    let failure = failure.expect("the report says why");
    assert!(failure.contains("app font set reads no face"), "{failure}");
    assert!(failure.contains(&*dir.to_string_lossy()), "{failure}");
}
