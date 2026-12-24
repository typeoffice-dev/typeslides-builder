//! A slide's `Sound` written by its author lowers into the form PowerPoint writes a sound it
//! inserts (`docs/design/playback.md` 「소리」), and an edit of it builds its own slide alone.

use crate::common;

use common::plan_deck::{PLAN, changed, with_plan};
use typecore_doc::{Changed, Files};
use typeslides_doc::{DeckModel, ENTRY, Memo, build};
use typeslides_playback::SlideSound;

/// The quarterly deck with `sounds` on its plan slide, their files beside it.
fn sounding(sounds: &str) -> Files {
    let mut files = with_plan("", sounds);
    files.insert("media/sound/rain.mp3".into(), b"ID3 rain".to_vec());
    files.insert(
        "media/sound/icon.png".into(),
        include_bytes!("../../../testing/decks/quarterly/img/logo.png").to_vec(),
    );
    files
}

#[test]
fn a_sound_is_played_as_its_author_states_it() {
    let files = sounding(
        r#"      <SG.Sound key="rain" src="media/sound/rain.mp3" length={12} trim={{ start: 1, end: 0.5 }} fade={{ in: 0.25, out: 2 }} volume={0.4} loop slides={3} hideInShow bookmarks={[{ name: "Thunder", at: 4 }]} />"#,
    );
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let deck = &DeckModel::of(&built).deck;
    let index = deck
        .slides
        .iter()
        .position(|s| s.key.contains("plan"))
        .expect("the plan slide");
    let sound = SlideSound::read(deck, index);
    let media = sound.media.values().next().expect("the slide's sound");
    assert_eq!((media.trim, media.fade), ((1000.0, 500.0), (250.0, 2000.0)));
    assert_eq!((media.volume, media.mute), (0.4, false));
    assert_eq!((media.slides, media.plays), (3, None));
    assert!(!media.shown_when_stopped && !media.narration, "{media:?}");
    let marks: Vec<(&str, f64)> = media
        .bookmarks
        .iter()
        .map(|b| (b.name.as_str(), b.at))
        .collect();
    assert_eq!(marks, [("Thunder", 4000.0)]);
}

#[test]
fn a_sound_on_a_click_past_the_slides_steps_is_reported_at_its_call() {
    let files = sounding(r#"      <SG.Sound src="media/sound/rain.mp3" start={{ step: 40 }} />"#);
    let err = build(&files, ENTRY, None).expect_err("a click the slide does not have");
    let said = format!("{err} {:?}", err.diagnostics());
    assert!(said.contains("click 40"), "{said}");
    assert!(said.contains(PLAN), "{said}");
}

#[test]
fn a_sounds_edit_builds_its_slide_alone() {
    let volume = |v: &str| {
        sounding(&format!(
            r#"      <SG.Sound key="rain" src="media/sound/rain.mp3" slides={{3}} volume={{{v}}} />"#
        ))
    };
    let mut memo = Memo::default();
    let before = memo
        .build(&volume("0.8"), ENTRY, None, &Changed::All)
        .unwrap_or_else(|e| panic!("{e}"));
    let slides = DeckModel::of(&before).deck.slides.len() as u64;
    let files = volume("0.3");
    let after = memo
        .build(&files, ENTRY, None, &changed(&[PLAN]))
        .unwrap_or_else(|e| panic!("{e}"));
    let full = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(after == full, "the memoized build is not the full one");
    assert_eq!(memo.work().parts.parts_built, slides + 1);
}
