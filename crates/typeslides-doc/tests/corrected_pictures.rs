//! A corrected picture the build computes (`corrections` with no `picture`) is computed once
//! per original and corrections: an edit that changes no correction computes none, an edit of
//! one picture's corrections computes that picture once, repeated edits keep one remembered
//! picture per corrected picture of the deck, a picture the asset store released loads again
//! from the bytes the builds hold, and a preview drops none of them.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_image::corrections::{Corrections, encode_png};
use typecore_model::assets::{AssetSource, Assets};
use typecore_model::relationship::RelTarget;
use typecore_registry::{complete_bakes, provisional_picture, provisional_preview};
use typeslides_doc::steps::block_on;
use typeslides_doc::{DeckModel, ENTRY, Memo, VariantSelection, build, read_folder};

/// How many times a repeated edit is made.
const K: usize = 20;

/// The box of `slides/motion.tsx` the pictures stand in for.
const BOX: &str = r#"<Shape key="box" frame={{ x: "19cm", y: "5cm", width: "4cm", height: "2cm" }} geometry="rect" fill={{ scheme: "accent2" }} descr="강조 상자" />"#;

fn picture(brightness: &str) -> String {
    format!(
        r#"<Picture key="box" frame={{{{ x: "19cm", y: "5cm", width: "4cm", height: "2cm" }}}} src="img/logo.png" corrections={{{{ brightness: "{brightness}", temperature: 5300 }}}} />"#
    )
}

/// The quarterly deck with its box replaced by `with`.
fn deck(with: &str) -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    edit(&mut files, "slides/motion.tsx", BOX, with);
    files
}

/// `files` with `from` replaced by `to` in `path`, once.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

fn changed(path: &str) -> Changed {
    Changed::Files(BTreeSet::from([path.to_string()]))
}

/// The corrected picture's path in `built`'s assets.
fn corrected(built: &Built) -> String {
    let paths: Vec<&str> = DeckModel::of(built)
        .deck
        .assets
        .paths()
        .filter(|p| p.starts_with(".corrected/"))
        .collect();
    let [path] = paths[..] else {
        panic!("{paths:?}");
    };
    path.to_string()
}

/// The deck folder's files as the place a released asset is read again.
struct Copy(Files);

impl AssetSource for Copy {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        self.0
            .get(path)
            .cloned()
            .ok_or_else(|| format!("no {path}"))
    }
}

/// An edit of another slide computes no picture, an edit of the correction computes the picture
/// once, and each build equals the full build of the same files.
#[test]
fn only_an_edit_of_a_correction_computes_its_picture() {
    let mut files = deck(&picture("20%"));
    let mut memo = Memo::default();
    let first = memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    assert_eq!(memo.work().pictures_corrected, 1);
    assert_eq!(memo.held_corrected().0, 1);
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약 정리</Title>",
    );
    let unrelated = memo
        .build(&files, ENTRY, None, &changed("slides/summary.tsx"))
        .unwrap();
    assert_eq!(memo.work().pictures_corrected, 1, "an unrelated edit");
    assert!(unrelated == build(&files, ENTRY, None).unwrap());
    assert_eq!(corrected(&unrelated), corrected(&first));
    edit(
        &mut files,
        "slides/motion.tsx",
        r#"brightness: "20%""#,
        r#"brightness: "30%""#,
    );
    let edited = memo
        .build(&files, ENTRY, None, &changed("slides/motion.tsx"))
        .unwrap();
    assert_eq!(memo.work().pictures_corrected, 2, "the correction's edit");
    assert!(edited == build(&files, ENTRY, None).unwrap());
    assert_ne!(corrected(&edited), corrected(&first));
}

/// K edits of a picture's correction keep one remembered picture: what the builds remember
/// stays flat while the pictures computed grow by one an edit.
#[test]
fn repeated_correction_edits_keep_one_remembered_picture() {
    let mut files = deck(&picture("0.5%"));
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    let mut at = "0.5%".to_string();
    for k in 1..=K {
        let next = format!("{}.5%", k);
        edit(
            &mut files,
            "slides/motion.tsx",
            &format!(r#"brightness: "{at}""#),
            &format!(r#"brightness: "{next}""#),
        );
        at = next;
        memo.build(&files, ENTRY, None, &changed("slides/motion.tsx"))
            .unwrap();
        assert_eq!(memo.held_corrected().0, 1, "after edit {k}");
    }
    assert_eq!(memo.work().pictures_corrected, K as u64 + 1);
}

/// A corrected picture the store released loads again from the bytes the builds hold, without
/// computing it, and an unrelated build after the release computes nothing either.
#[test]
fn a_released_corrected_picture_loads_again_without_computing() {
    let mut files = deck(&picture("20%"));
    let mut memo = Memo::default();
    let first = memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    let path = corrected(&first);
    let first_model = DeckModel::of(&first);
    let bytes = first_model.deck.assets.load(&path).unwrap().to_vec();
    drop(first);
    memo.release_assets(Arc::new(Copy(files.clone())), 0);
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약 정리</Title>",
    );
    let after = memo
        .build(&files, ENTRY, None, &changed("slides/summary.tsx"))
        .unwrap();
    let after_model = DeckModel::of(&after);
    assert!(after_model.deck.assets.get(&path).is_none(), "released");
    assert_eq!(after_model.deck.assets.load(&path).unwrap().to_vec(), bytes);
    assert_eq!(memo.work().pictures_corrected, 1, "nothing computed");
    assert_eq!(memo.held_corrected(), (1, bytes.len()));
}

/// A preview of another slide leaves the corrected pictures of the deck remembered: the build
/// of the whole after it computes none of them again.
#[test]
fn a_preview_keeps_the_pictures_it_does_not_show() {
    let files = deck(&picture("20%"));
    let mut memo = Memo::default();
    let first = memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    let path = corrected(&first);
    let other = DeckModel::of(&first)
        .deck
        .slides
        .iter()
        .position(|s| {
            !s.rels
                .iter()
                .any(|r| matches!(&r.target, RelTarget::Asset(p) if *p == path))
        })
        .expect("a slide without the picture");
    drop(first);
    block_on(memo.build_preview_stepping(
        &files,
        ENTRY,
        None,
        &Changed::All,
        &VariantSelection::default(),
        &[other],
        true,
    ))
    .unwrap();
    memo.build(&files, ENTRY, None, &Changed::Files(BTreeSet::new()))
        .unwrap();
    assert_eq!(memo.work().pictures_corrected, 1);
}

/// With its bakes deferred, a build puts a provisional picture in place of the one it would
/// compute and records it; running what it put off off the build's thread and building again
/// takes the computed picture without computing it, and completing a deck replaces a
/// provisional picture by the one a build that computes would have made.
#[test]
fn a_deferred_build_shows_a_provisional_picture_until_its_bake_is_run() {
    let mut files = big_deck("20%");
    let mut memo = Memo::default();
    memo.bakes().set_deferred(true);
    memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    assert_eq!(
        memo.work().pictures_corrected,
        0,
        "nothing computed to build"
    );
    let pending = memo.bakes().take_pending();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].original(), "img/big.png");
    pending[0].run().unwrap();
    assert_eq!(memo.work().pictures_corrected, 1);
    let taken = memo
        .build(&files, ENTRY, None, &Changed::Files(BTreeSet::new()))
        .unwrap();
    assert!(memo.bakes().take_pending().is_empty());
    assert_eq!(memo.work().pictures_corrected, 1, "taken, not computed");
    let path = corrected(&taken);
    let full = build(&files, ENTRY, None).unwrap();
    let full_model = DeckModel::of(&full);
    let taken_model = DeckModel::of(&taken);
    assert_eq!(
        taken_model.deck.assets.id(&path),
        full_model.deck.assets.id(&path)
    );
    // An edit of the correction: a provisional picture until its bake is run.
    edit(
        &mut files,
        "slides/motion.tsx",
        r#"brightness: "20%""#,
        r#"brightness: "30%""#,
    );
    let edited = memo
        .build(&files, ENTRY, None, &changed("slides/motion.tsx"))
        .unwrap();
    let path = corrected(&edited);
    let full = build(&files, ENTRY, None).unwrap();
    let full_model = DeckModel::of(&full);
    let edited_model = DeckModel::of(&edited);
    assert_ne!(
        edited_model.deck.assets.id(&path),
        full_model.deck.assets.id(&path)
    );
    let mut deck = (*edited_model.deck).clone();
    assert_eq!(complete_bakes(&mut deck.assets, memo.bakes()).unwrap(), 1);
    assert_eq!(deck.assets.id(&path), full_model.deck.assets.id(&path));
    assert_eq!(complete_bakes(&mut deck.assets, memo.bakes()).unwrap(), 0);
}

/// The size of [`big`]: one halving reaches the provisional picture's size
/// (`typecore_registry::PREVIEW_SIZE`), so a provisional picture is not the computed one.
const BIG: (u32, u32) = (3840, 2160);

/// An opaque gradient picture of [`BIG`] pixels, as a PNG.
fn big() -> Vec<u8> {
    let (w, h) = BIG;
    let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        for x in 0..w {
            rgba.extend_from_slice(&[(x * 255 / w) as u8, (y * 255 / h) as u8, 128, 255]);
        }
    }
    encode_png(w, h, &rgba).expect("the picture encodes")
}

/// The quarterly deck with its box replaced by [`big`] corrected to `brightness`.
fn big_deck(brightness: &str) -> Files {
    let mut files = deck(&picture(brightness).replace("img/logo.png", "img/big.png"));
    files.insert("img/big.png".into(), big());
    files
}

/// The index of the slide whose relationships name `path`.
fn slide_naming(built: &Built, path: &str) -> usize {
    let deck_model = DeckModel::of(built);
    deck_model
        .deck
        .slides
        .iter()
        .position(|s| {
            s.rels
                .iter()
                .any(|r| matches!(&r.target, RelTarget::Asset(p) if p == path))
        })
        .expect("a slide shows the picture")
}

/// A deferred build makes the provisional picture of a corrected picture it puts off once: K
/// builds of another slide after it, and a build of nothing, take it again and make none,
/// until its bake is run.
#[test]
fn a_provisional_picture_is_made_once_until_its_bake_lands() {
    let mut files = big_deck("20%");
    let mut memo = Memo::default();
    memo.bakes().set_deferred(true);
    let first = memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    let path = corrected(&first);
    let first_model = DeckModel::of(&first);
    let shown = first_model.deck.assets.id(&path);
    drop(first);
    assert_eq!(memo.work().pictures_previewed, 1);
    let mut title = "요약".to_string();
    for k in 0..K {
        let next = format!("요약 {k}");
        edit(
            &mut files,
            "slides/summary.tsx",
            &format!("{title}</Title>"),
            &format!("{next}</Title>"),
        );
        title = next;
        let built = memo
            .build(&files, ENTRY, None, &changed("slides/summary.tsx"))
            .unwrap();
        let deck_model = DeckModel::of(&built);
        assert_eq!(deck_model.deck.assets.id(&path), shown, "after edit {k}");
    }
    memo.build(&files, ENTRY, None, &Changed::Files(BTreeSet::new()))
        .unwrap();
    assert_eq!(memo.work().pictures_previewed, 1, "made once");
    assert_eq!(memo.work().pictures_corrected, 0, "nothing computed");
}

/// The provisional picture shows the corrections the picture has now: after an edit back to
/// corrections whose computed picture the builds no longer hold, it is the original corrected
/// with those corrections, as a first build makes it, not the picture computed last.
#[test]
fn a_provisional_picture_has_the_corrections_the_picture_has() {
    let mut files = big_deck("20%");
    let mut memo = Memo::default();
    memo.bakes().set_deferred(true);
    memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    for job in memo.bakes().take_pending() {
        job.run().unwrap();
    }
    let taken = memo
        .build(&files, ENTRY, None, &Changed::Files(BTreeSet::new()))
        .unwrap();
    let taken_model = DeckModel::of(&taken);
    let computed = taken_model.deck.assets.id(&corrected(&taken));
    drop(taken);
    edit(
        &mut files,
        "slides/motion.tsx",
        r#"brightness: "20%""#,
        r#"brightness: "30%""#,
    );
    let edited = memo
        .build(&files, ENTRY, None, &changed("slides/motion.tsx"))
        .unwrap();
    let path = corrected(&edited);
    let mut fresh = Memo::default();
    fresh.bakes().set_deferred(true);
    let first = fresh.build(&files, ENTRY, None, &Changed::All).unwrap();
    let edited_model = DeckModel::of(&edited);
    assert_ne!(
        edited_model.deck.assets.id(&path),
        computed,
        "not the last computed"
    );
    let first_model = DeckModel::of(&first);
    assert_eq!(
        edited_model.deck.assets.id(&path),
        first_model.deck.assets.id(&path),
        "the original corrected with the picture's corrections"
    );
}

/// A bake that lands changes the slide that shows the picture: the build that takes it names
/// that slide among its fresh slides, so an owner draws it again.
#[test]
fn a_landed_bake_makes_its_slide_fresh() {
    let files = big_deck("20%");
    let mut memo = Memo::default();
    memo.bakes().set_deferred(true);
    let first = memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    let path = corrected(&first);
    let slide = slide_naming(&first, &path);
    let first_model = DeckModel::of(&first);
    let provisional = first_model.deck.assets.id(&path);
    drop(first);
    // A build of nothing changes no slide while the bake waits.
    memo.build(&files, ENTRY, None, &Changed::Files(BTreeSet::new()))
        .unwrap();
    assert!(!memo.fresh_slides().contains(&slide), "nothing landed yet");
    for job in memo.bakes().take_pending() {
        job.run().unwrap();
    }
    let taken = memo
        .build(&files, ENTRY, None, &Changed::Files(BTreeSet::new()))
        .unwrap();
    let taken_model = DeckModel::of(&taken);
    assert_ne!(taken_model.deck.assets.id(&path), provisional);
    assert!(
        memo.fresh_slides().contains(&slide),
        "slide {slide} is fresh: {:?}",
        memo.fresh_slides()
    );
}

/// The corrections of [`picture`] at `brightness` thousandths of a percent.
fn corrections(brightness: i32) -> Corrections {
    Corrections {
        brightness,
        temperature: 5300,
        ..Corrections::NEUTRAL
    }
}

/// A provisional picture offered for the corrections the next build puts off is the one it
/// shows, made from nothing, and the picture a build makes of its own; one offered for other
/// corrections is not taken and goes when the build ends.
#[test]
fn a_provisional_picture_offered_is_taken_in_place_of_making_it() {
    let mut files = big_deck("20%");
    let mut memo = Memo::default();
    memo.bakes().set_deferred(true);
    let first = memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    let first_model = DeckModel::of(&first);
    let original = first_model.deck.assets.id("img/big.png").unwrap();
    drop(first);
    assert_eq!(memo.work().pictures_previewed, 1);
    let preview = provisional_preview(&big()).unwrap();
    let offer = |brightness: i32| -> Arc<[u8]> {
        let pixels = preview.correct(&corrections(brightness)).unwrap();
        Arc::from(provisional_picture(&pixels).unwrap())
    };
    edit(
        &mut files,
        "slides/motion.tsx",
        r#"brightness: "20%""#,
        r#"brightness: "30%""#,
    );
    let offered = offer(30_000);
    memo.bakes()
        .offer_provisional(original, corrections(30_000), Arc::clone(&offered));
    let edited = memo
        .build(&files, ENTRY, None, &changed("slides/motion.tsx"))
        .unwrap();
    assert_eq!(memo.work().pictures_previewed, 1, "nothing made");
    let path = corrected(&edited);
    let edited_model = DeckModel::of(&edited);
    assert_eq!(edited_model.deck.assets.load(&path).unwrap(), offered);
    let mut fresh = Memo::default();
    fresh.bakes().set_deferred(true);
    let made = fresh.build(&files, ENTRY, None, &Changed::All).unwrap();
    let made_model = DeckModel::of(&made);
    assert_eq!(
        made_model.deck.assets.id(&path),
        edited_model.deck.assets.id(&path),
        "the picture a build makes"
    );
    drop(edited);
    // An offer for corrections no build puts off is dropped by the build that ends.
    memo.bakes()
        .offer_provisional(original, corrections(50_000), offer(50_000));
    edit(
        &mut files,
        "slides/motion.tsx",
        r#"brightness: "30%""#,
        r#"brightness: "40%""#,
    );
    memo.build(&files, ENTRY, None, &changed("slides/motion.tsx"))
        .unwrap();
    assert_eq!(memo.work().pictures_previewed, 2, "made from the original");
    edit(
        &mut files,
        "slides/motion.tsx",
        r#"brightness: "40%""#,
        r#"brightness: "50%""#,
    );
    memo.build(&files, ENTRY, None, &changed("slides/motion.tsx"))
        .unwrap();
    assert_eq!(memo.work().pictures_previewed, 3, "the offer was dropped");
}

/// Where a released asset can no longer be read again.
struct Gone;

impl AssetSource for Gone {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        Err(format!("{path} is gone"))
    }
}

/// A computation whose original cannot be read lands: the build after it reports the picture
/// as not made, without a file changed, and so do the builds after it until one is told a file
/// changed, which reads the original again.
#[test]
fn an_original_a_computation_cannot_read_is_reported_by_the_next_build() {
    let files = big_deck("20%");
    let mut memo = Memo::default();
    memo.bakes().set_deferred(true);
    let first = memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    let pending = memo.bakes().take_pending();
    assert_eq!(pending.len(), 1);
    let first_model = DeckModel::of(&first);
    // The store lets the original go and has nowhere to read it again.
    let mut store = Assets::sharing(&first_model.deck.assets);
    store.attach_source(Arc::new(Gone));
    first_model.deck.assets.release_to(0);
    drop(first);
    assert!(pending[0].run().is_err(), "the original cannot be read");
    let nothing = Changed::Files(BTreeSet::new());
    for _ in 0..2 {
        let error = memo
            .build(&files, ENTRY, None, &nothing)
            .expect_err("the picture is not made");
        assert!(
            error
                .to_string()
                .contains("the corrected picture of img/big.png cannot be made"),
            "{error}"
        );
        assert!(memo.bakes().take_pending().is_empty(), "not put off again");
    }
    let read = memo
        .build(&files, ENTRY, None, &changed("img/big.png"))
        .unwrap();
    drop(read);
    assert_eq!(
        memo.bakes().take_pending().len(),
        1,
        "read and put off again"
    );
}

/// A deferred build whose provisional picture cannot be made reports it itself and puts
/// nothing off: what a computation would fail on, the provisional picture fails on first.
#[test]
fn a_deferred_build_reports_a_picture_it_cannot_correct() {
    let mut files = deck(&picture("20%").replace("img/logo.png", "img/broken.png"));
    files.insert("img/broken.png".into(), b"not a picture".to_vec());
    let mut memo = Memo::default();
    memo.bakes().set_deferred(true);
    let error = memo
        .build(&files, ENTRY, None, &Changed::All)
        .expect_err("the picture is not made");
    assert!(
        error
            .to_string()
            .contains("the corrected picture of img/broken.png cannot be made"),
        "{error}"
    );
    assert!(memo.bakes().take_pending().is_empty());
}
