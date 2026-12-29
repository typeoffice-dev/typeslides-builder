//! A slide's `Sound` written by its author lowers into the form PowerPoint writes a sound it
//! inserts (`docs/design/playback.md` 「소리」), and an edit of it builds its own slide alone.

use crate::common;

use common::plan_deck::{PLAN, changed, with_plan};
use typecore_doc::{Changed, Files};
use typecore_registry::{Code, Severity};
use typeslides_doc::{
    DeckModel, ENTRY, ImportOptions, Memo, build, export_pptx, import_pptx_with_options,
};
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

/// The clicks of a slide may end before the one a sound states: a paragraph typed away takes one with
/// it, where the effects play the text by paragraph.
#[test]
fn a_sound_on_a_click_past_the_slides_steps_plays_behind_the_last() {
    let deck = |steps: [u32; 4]| {
        let effects = r#"      <SG.Animate><SG.Fade target="steps" /></SG.Animate>"#.to_string();
        let sound = |(key, step)| {
            format!(
                r#"      <SG.Sound key="{key}" src="media/sound/rain.mp3" start={{{{ step: {step} }}}} />"#
            )
        };
        let sounds = ["a", "b", "c", "d"].into_iter().zip(steps).map(sound);
        let lines: Vec<String> = std::iter::once(effects).chain(sounds).collect();
        sounding(&lines.join("\n"))
    };
    let written = |files: &Files| {
        let built = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
        let found = built.diagnostics.iter();
        let said: Vec<(Severity, String)> = found
            .filter(|d| d.code == Code::ValueRange && d.prop.as_deref() == Some("start"))
            .map(|d| {
                let file = d.source.as_ref().map(|source| source.file.as_str());
                assert_eq!(file, Some(PLAN), "{d:?}");
                (d.severity, d.message.clone())
            })
            .collect();
        let package = export_pptx(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
        (package, said)
    };
    // The file is the one of sounds that state the clicks they stand on, which keep their order.
    let (package, said) = written(&deck([9, 1, 40, 9]));
    let (stated, nothing) = written(&deck([2, 1, 3, 2]));
    assert!(package == stated, "the sounds stand on other clicks");
    assert_eq!(nothing, []);
    let says = |key: &str, why: &str| {
        let message = format!("slide \"plan\": the sound {key:?}: {why}");
        (Severity::Warning, message)
    };
    let ninth = "it states click 9, and the slide has 1 before it, so it starts on click 2";
    let last = "it states click 40, and the slide has 2 before it, so it starts on click 3";
    assert_eq!(said, [says("a", ninth), says("c", last), says("d", ninth)]);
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

#[test]
fn an_imported_sound_is_its_call_again_and_the_effects_beside_it_are_components() {
    let files = sounding(
        r#"      <SG.Animate><SG.Fade target="steps" /></SG.Animate>
      <SG.Sound key="rain" src="media/sound/rain.mp3" length={12} trim={{ start: 1 }} volume={0.4} loop slides={3} hideInShow start={{ step: 2 }} />"#,
    );
    let package = export_pptx(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let imported = import_pptx_with_options(&package, &ImportOptions::default()).unwrap();
    let applied = |code: &str| {
        let counts = imported.report.rewrites.get(code);
        counts.map_or(0, |c| c.applied)
    };
    assert_eq!(applied("R9a"), 1, "{}", imported.report);
    let module = (imported.files.iter())
        .filter(|(path, _)| path.ends_with(".tsx"))
        .map(|(_, bytes)| String::from_utf8_lossy(bytes))
        .find(|text| text.contains("<Sound"))
        .expect("the slide's sound");
    assert!(module.contains("<Animate"), "{module}");
    assert!(!module.contains("timing="), "{module}");
    let again = export_pptx(&imported.files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let deck = |package: &[u8]| {
        let files = import_pptx_with_options(package, &ImportOptions::default()).unwrap();
        files.files
    };
    assert_eq!(deck(&again), imported.files);
}

/// The icon of a sound may fill a placeholder of its slide's layout, as PowerPoint puts one in, and
/// stands at its own frame there too.
#[test]
fn a_sound_in_a_placeholder_is_its_call_again() {
    let placeholder = r#"placeholder={{ idx: 40, type: "media" }}"#;
    let frame = r#"frame={{ height: "2cm", width: "2cm", x: "2cm", y: "3cm" }}"#;
    let files = sounding(&format!(
        r#"      <SG.Sound key="rain" src="media/sound/rain.mp3" length={{12}} {placeholder} {frame} />"#
    ));
    let package = export_pptx(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let read = |package: &[u8]| {
        import_pptx_with_options(package, &ImportOptions::default())
            .unwrap_or_else(|e| panic!("{e}"))
    };
    let imported = read(&package);
    let sounds = &imported.report.rewrites["R9a"];
    assert_eq!(sounds.applied, 1, "{}", imported.report);
    let modules = imported
        .files
        .iter()
        .filter(|(path, _)| path.ends_with(".tsx"));
    let sound = modules
        .map(|(_, bytes)| String::from_utf8_lossy(bytes))
        .find_map(|text| {
            text.split_once("<Sound")
                .map(|(_, sound)| sound.to_string())
        })
        .expect("the slide's sound");
    let sound = sound
        .split_once("/>")
        .expect("an element without children")
        .0;
    for stated in [placeholder, frame] {
        assert!(sound.contains(stated), "{stated}: {sound}");
    }
    let again = export_pptx(&imported.files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(read(&again).files, imported.files);
}

/// A narration is read before the sounds of its slide and added after them, so a slide with both
/// comes back as both calls.
#[test]
fn a_sound_and_the_narration_of_its_slide_come_back_as_their_calls() {
    let mut files = sounding(
        r#"      <SG.Sound key="rain" src="media/sound/rain.mp3" length={12} volume={0.4} />
      <SG.Narration key="voice" src="media/sound/rain.mp3" recorded={5} length={5} />
      <SG.Sound key="bell" src="media/sound/rain.mp3" length={12} start={{ step: 1 }} />"#,
    );
    let icon = files["media/sound/icon.png"].clone();
    files.insert("media/narration/icon.png".into(), icon);
    let package = export_pptx(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let imported = import_pptx_with_options(&package, &ImportOptions::default()).unwrap();
    let applied = |code: &str| imported.report.rewrites[code].applied;
    assert_eq!(
        (applied("R15"), applied("R9a")),
        (1, 2),
        "{}",
        imported.report
    );
    let again = export_pptx(&imported.files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let read = import_pptx_with_options(&again, &ImportOptions::default()).unwrap();
    assert_eq!(read.files, imported.files);
}

/// Each sound of a slide is proved by the whole slide, so a file with very many could ask for the
/// square of their count: the ones past the limit stay as they were read, and nothing is lost.
#[test]
fn a_slide_of_very_many_sounds_is_read_within_its_limit() {
    const SOUNDS: usize = 60;
    let calls: Vec<String> = (0..SOUNDS)
        .map(|i| {
            format!(r#"      <SG.Sound key="s{i}" src="media/sound/rain.mp3" length={{12}} />"#)
        })
        .collect();
    let files = sounding(&calls.join("\n"));
    let package = export_pptx(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let imported = import_pptx_with_options(&package, &ImportOptions::default()).unwrap();
    let sounds = &imported.report.rewrites["R9a"];
    let past = &sounds.reasons["more sounds than a slide of its size is proved for"];
    assert!(sounds.applied > 0, "{}", imported.report);
    assert_eq!(sounds.applied + past, SOUNDS, "{}", imported.report);
    let again = export_pptx(&imported.files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let read = import_pptx_with_options(&again, &ImportOptions::default()).unwrap();
    assert_eq!(read.files, imported.files);
}
