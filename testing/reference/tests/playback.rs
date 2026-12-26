//! The playback mode's reading of a movie: still states, changes and the frames kept, on a
//! movie of thumbnails made here.

use std::fs;
use std::path::Path;

use serde_json::json;
use typeslides_reference::playback::{
    Frames, PlannedSlide, STILL, Spans, job_deck_name, keep, movie_length_ms, plan_still,
    planned_length_ms, read_gap_ms, read_plan, read_timeline, read_timeline_within, verify_movie,
};

/// A movie at 30 frames a second (20 ticks of 1/600 s) whose frames show `levels`, one
/// thumbnail cell each, over the backgrounds `corners`.
fn movie(levels: &[(u8, [u8; 3])]) -> Frames {
    Frames {
        width: 16,
        height: 16,
        ticks_per_second: 600,
        pts: (0..levels.len())
            .map(|i| i64::try_from(i).expect("small") * 20)
            .collect(),
        corner: levels.iter().map(|(_, c)| *c).collect(),
        thumbs: levels.iter().map(|(v, _)| vec![*v; 3]).collect(),
    }
}

const RED: [u8; 3] = [0xD0, 0x30, 0x30];
const BLUE: [u8; 3] = [0x30, 0x30, 0xD0];

fn plan() -> Vec<PlannedSlide> {
    plan_of(100)
}

/// Two slides, the second coming in over `transition_ms`.
fn plan_of(transition_ms: u32) -> Vec<PlannedSlide> {
    read_plan(
        &json!({"slides": [
            {"name": "a", "background": "D03030", "steps": [200], "transition_ms": null},
            {"name": "b", "background": "3030D0", "steps": [], "transition_ms": transition_ms}
        ]})
        .to_string(),
    )
    .expect("the plan reads")
}

#[test]
fn a_plan_reads_its_slides() {
    let plan = plan();
    assert_eq!(plan.len(), 2);
    assert_eq!(plan[0].background, RED);
    assert_eq!(plan[0].steps, [200]);
    assert_eq!(plan[1].transition_ms, Some(100));
    assert!(read_plan(r#"{"slides": [{"background": "zz"}]}"#).is_err());
}

#[test]
fn still_states_and_changes_are_read_in_the_plans_order() {
    // Slide 1 still, a click step of six frames, still, a transition of three frames, still.
    let mut levels = vec![(10, RED); 6];
    levels.extend((1..=6).map(|k| (10 + 20 * k, RED)));
    levels.extend(vec![(130, RED); 6]);
    levels.extend([(100, BLUE), (60, BLUE), (20, BLUE)]);
    levels.extend(vec![(0, BLUE); 6]);
    let frames = movie(&levels);
    let timeline = read_timeline(&frames, &plan()).expect("the movie matches the plan");
    assert_eq!(timeline.stills.len(), 3);
    assert_eq!((timeline.stills[1].slide, timeline.stills[1].step), (1, 1));
    assert_eq!(timeline.stills[2].slide, 2);
    let step = &timeline.changes[0];
    // The last frame already equals the state after it, so it is not part of the change.
    assert_eq!(
        (step.slide, step.step, step.first, step.last),
        (1, Some(1), 6, 10)
    );
    // Five frames shown of a 200 ms step (20 ticks, 40 half ticks short): its start is half a
    // frame before its first frame less half of that, in half ticks.
    assert_eq!(step.start, (100 + 120) - 20);
    let kept = keep(&frames, &timeline);
    assert!(kept.iter().any(|k| k.file() == "s1-k0-t67.png"), "{kept:?}");
    assert!(kept.iter().any(|k| k.step.is_none() && k.slide == 2));
    // A movie with a state the plan lacks is refused.
    let mut extra = levels.clone();
    extra.extend([(200, BLUE)]);
    extra.extend(vec![(220, BLUE); 6]);
    assert!(read_timeline(&movie(&extra), &plan()).is_err());
}

#[test]
fn an_encoder_refresh_inside_a_still_state_does_not_split_it() {
    // Slide 1 still, six frames moving 3 or 4 levels each within 5 of it (the encoder
    // refreshing the picture), still, then the click step and the transition of the plan.
    let mut levels = vec![(10, RED); 6];
    levels.extend([14, 11, 15, 11, 15, 12].map(|v| (v, RED)));
    levels.extend(vec![(10, RED); 6]);
    levels.extend((1..=6).map(|k| (10 + 20 * k, RED)));
    levels.extend(vec![(130, RED); 6]);
    levels.extend([(100, BLUE), (60, BLUE), (20, BLUE)]);
    levels.extend(vec![(0, BLUE); 6]);
    let timeline = read_timeline(&movie(&levels), &plan()).expect("the movie matches the plan");
    assert_eq!(timeline.stills.len(), 3);
}

#[test]
fn black_held_inside_a_transition_is_no_state_of_a_slide() {
    // A cut through black: slide 1 still, a click step, still, six frames of black, slide 2.
    let mut levels = vec![(10, RED); 6];
    levels.extend((1..=6).map(|k| (10 + 20 * k, RED)));
    levels.extend(vec![(130, RED); 6]);
    levels.extend(vec![(0, [0, 0, 0]); 6]);
    levels.extend(vec![(200, BLUE); 6]);
    let mut plan = plan();
    plan[1].transition_ms = Some(400);
    plan[1].transition = Some("cut(thruBlk=1)".to_owned());
    let timeline = read_timeline(&movie(&levels), &plan).expect("the movie matches the plan");
    assert_eq!(timeline.stills.len(), 3);
    let cut = &timeline.changes[1];
    assert_eq!((cut.slide, cut.first, cut.last), (2, 18, 23));
    // Black for its second half, six frames: it starts six frames before the black.
    assert_eq!(cut.start, 2 * 17 * 20 + 20 - 6 * 40);
}

#[test]
fn a_change_that_settles_by_a_small_step_lasts_until_that_step() {
    // The incoming slide stands six frames in its place 6 levels under its own light.
    let mut levels = vec![(10, RED); 6];
    levels.extend((1..=6).map(|k| (10 + 20 * k, RED)));
    levels.extend(vec![(130, RED); 6]);
    levels.extend([(100, BLUE), (150, BLUE), (180, BLUE)]);
    levels.extend(vec![(194, BLUE); 6]);
    levels.extend(vec![(200, BLUE); 12]);
    let timeline =
        read_timeline(&movie(&levels), &plan_of(300)).expect("the movie matches the plan");
    let change = &timeline.changes[1];
    assert_eq!((change.slide, change.first, change.last), (2, 18, 26));
}

#[test]
fn what_a_movie_mends_after_a_changes_length_is_no_part_of_it() {
    // The incoming slide stands in its place after ten of the fifteen frames of its transition,
    // 6 levels off until the movie codes a whole picture thirty frames later.
    let mut levels = vec![(10, RED); 6];
    levels.extend((1..=6).map(|k| (10 + 20 * k, RED)));
    levels.extend(vec![(130, RED); 6]);
    levels.extend((1..=10).map(|k| (90 + 10 * k, BLUE)));
    levels.extend(vec![(194, BLUE); 30]);
    levels.extend(vec![(200, BLUE); 40]);
    let timeline =
        read_timeline(&movie(&levels), &plan_of(500)).expect("the movie matches the plan");
    let change = &timeline.changes[1];
    assert_eq!((change.slide, change.first, change.last), (2, 18, 33));
}

#[test]
fn a_change_ends_within_its_length_while_the_movie_still_mends_the_slide() {
    // The incoming slide stands in its place after ten of the fifteen frames of its transition, but
    // the movie goes on mending it from frame to frame, so its still state starts twenty frames on.
    let mut levels = vec![(10, RED); 6];
    levels.extend((1..=6).map(|k| (10 + 20 * k, RED)));
    levels.extend(vec![(130, RED); 6]);
    levels.extend((1..=10).map(|k| (90 + 10 * k, BLUE)));
    levels.extend([(194, BLUE), (188, BLUE)].repeat(10));
    levels.extend(vec![(200, BLUE); 40]);
    let timeline =
        read_timeline(&movie(&levels), &plan_of(500)).expect("the movie matches the plan");
    let change = &timeline.changes[1];
    assert_eq!((change.slide, change.first, change.last), (2, 18, 33));
}

/// The start of the transition of a movie that shows it for `shown` frames from the twelfth on
/// (halves of a tick of 1/600 s), planned 500 ms long under the name `name`.
fn transition_start(shown: u8, name: Option<&str>, spans: &str) -> Result<i64, String> {
    let mut levels = vec![(10, RED); 12];
    levels.extend((1..=shown).map(|k| (10 + 20 * k, BLUE)));
    levels.extend(vec![(250, BLUE); 6]);
    let mut plan = plan();
    plan[0].steps.clear();
    plan[1].transition_ms = Some(500);
    plan[1].transition = name.map(str::to_owned);
    let timeline = read_timeline_within(&movie(&levels), &plan, STILL, &Spans::read(spans)?)?;
    Ok(timeline.changes[0].start)
}

#[test]
fn a_transition_is_placed_by_the_part_of_its_length_it_shows() {
    let spans = r#"{"even": [0.2, 0.8], "late": [0.4, 1.0], "early": [0.0, 0.6]}"#;
    // Nine frames shown of 500 ms, fifteen frames: from half a frame before the twelfth frame.
    // As long unseen at either end is what a name that tells nothing reads too.
    let even = transition_start(9, Some("even"), spans).expect("it reads");
    assert_eq!(even, 2 * 11 * 20 + 20 - 3 * 40);
    assert_eq!(transition_start(9, None, spans), Ok(even));
    // Unseen for its first 200 ms, or its last: six frames earlier, or none.
    let late = transition_start(9, Some("late"), spans).expect("it reads");
    assert_eq!(late, 2 * 11 * 20 + 20 - 6 * 40);
    let early = transition_start(9, Some("early"), spans).expect("it reads");
    assert_eq!(early, 2 * 11 * 20 + 20);
    let refused = transition_start(9, Some("other"), spans);
    assert!(refused.is_err_and(|e| e.contains("other")));
    assert!(Spans::read(r#"{"back": [0.8, 0.2]}"#).is_err());
}

#[test]
fn every_transition_the_playback_cases_name_has_its_span() {
    let spans = Spans::measured().expect("the measured spans read");
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vrt/cases");
    let mut named = 0;
    for case in fs::read_dir(cases).expect("the VRT's cases") {
        let plan = case.expect("a case").path().join("deck.json");
        if !plan.is_file() {
            continue;
        }
        let text = fs::read_to_string(&plan).expect("the plan reads");
        for slide in read_plan(&text).expect("the plan parses") {
            let (Some(name), Some(1..)) = (&slide.transition, slide.transition_ms) else {
                continue;
            };
            spans.of(name).expect("a span");
            named += 1;
        }
    }
    assert!(named > 0);
}

/// The movie of `still_states_and_changes_are_read_in_the_plans_order`: slide 1 still, a click
/// step, still, a transition into slide 2, still; 27 frames, 900 ms.
fn two_slide_movie() -> Frames {
    let mut levels = vec![(10, RED); 6];
    levels.extend((1..=6).map(|k| (10 + 20 * k, RED)));
    levels.extend(vec![(130, RED); 6]);
    levels.extend([(100, BLUE), (60, BLUE), (20, BLUE)]);
    levels.extend(vec![(0, BLUE); 6]);
    movie(&levels)
}

#[test]
fn each_job_deck_is_named_after_its_case_and_process() {
    let graphics = Path::new("testing/vrt/cases/playback-graphics/deck.pptx");
    let authoring = Path::new("testing/vrt/cases/playback-authoring/deck.pptx");
    assert_eq!(
        job_deck_name(graphics, 4242),
        "playback-graphics-deck-4242.pptx"
    );
    // Two cases' decks, both deck.pptx, and one case in two runs, never share a name.
    assert_ne!(
        job_deck_name(graphics, 4242),
        job_deck_name(authoring, 4242)
    );
    assert_ne!(job_deck_name(graphics, 4242), job_deck_name(graphics, 4243));
    // A name PowerPoint and AppleScript take as it is: no spaces, quotes or path separators.
    assert_eq!(
        job_deck_name(Path::new("cases/a case \"x\"/my deck.pptx"), 7),
        "a-case--x--my-deck-7.pptx"
    );
}

#[test]
fn a_movie_is_checked_against_the_plans_slides_and_length() {
    let frames = two_slide_movie();
    assert_eq!(movie_length_ms(&frames), 900);
    let text = r#"{"slides": [
            {"name": "a", "background": "D03030", "steps": [200], "transition_ms": null},
            {"name": "b", "background": "3030D0", "steps": [], "transition_ms": 100}
        ], "gap_ms": 150}"#;
    let plan = read_plan(text).expect("the plan reads");
    let gap = read_gap_ms(text).expect("the plan has a gap");
    // 200 + 2 gaps on slide 1, a 100 ms transition and one gap on slide 2.
    assert_eq!(planned_length_ms(&plan, gap), 200 + 2 * 150 + 100 + 150);
    verify_movie(&frames, &plan, gap, STILL).expect("the movie is of this plan");
    // Another case's plan with one slide more: the movie shows two slides of three.
    let mut longer = plan.clone();
    longer.push(PlannedSlide {
        name: "c".into(),
        background: [0x30, 0xD0, 0x30],
        steps: vec![],
        transition_ms: Some(100),
        transition: None,
        length_ms: None,
        starts: None,
    });
    let refused = verify_movie(&frames, &longer, gap, STILL).expect_err("a slide is missing");
    assert!(refused.contains("slides [1, 2]"), "{refused}");
    // A case with the same slides but a much longer plan: the length gives it away.
    let refused = verify_movie(&frames, &plan, 2000, STILL).expect_err("the length is off");
    assert!(refused.contains("plays 900 ms"), "{refused}");
    // A movie of a deck whose slides come in another order.
    let mut swapped = plan.clone();
    swapped.swap(0, 1);
    assert!(verify_movie(&frames, &swapped, gap, STILL).is_err());
    assert!(read_gap_ms(r#"{"slides": []}"#).is_err());
}

/// A slide of two steps of 300 ms, planned to start at 300 and 900 ms and played a frame later: the
/// first shows from its start to its end, `second` is what the frames of the other show.
fn two_steps(second: [u8; 9], starts: Option<[u32; 2]>) -> Result<Vec<i64>, String> {
    let mut levels = vec![(0, RED); 10];
    levels.extend((1..=9).map(|k| (10 * k, RED)));
    levels.extend(vec![(100, RED); 9]);
    levels.extend(second.map(|v| (v, RED)));
    levels.extend(vec![(200, RED); 10]);
    let mut slide =
        json!({"name": "a", "background": "D03030", "steps": [300, 300], "transition_ms": null});
    if let Some(starts) = starts {
        slide["starts"] = json!(starts);
    }
    let plan = read_plan(&json!({ "slides": [slide] }).to_string())?;
    let timeline = read_timeline(&movie(&levels), &plan)?;
    // In ms: 1200 half ticks to a second.
    Ok(timeline
        .changes
        .iter()
        .map(|c| c.start * 1000 / 1200)
        .collect())
}

#[test]
fn a_step_that_ends_early_or_rests_on_its_way_starts_when_its_plan_says() {
    let whole = [110, 120, 130, 140, 150, 160, 170, 180, 190];
    assert_eq!(two_steps(whole, None), Ok(vec![316, 916]));
    assert_eq!(two_steps(whole, Some([300, 900])), Ok(vec![316, 916]));
    // What shows is over after four of its frames: by itself it seems to start earlier.
    let early = [125, 150, 175, 200, 200, 200, 200, 200, 200];
    assert_eq!(two_steps(early, None), Ok(vec![316, 816]));
    assert_eq!(two_steps(early, Some([300, 900])), Ok(vec![316, 916]));
    let rests = [120, 140, 140, 140, 140, 140, 140, 160, 180];
    assert!(two_steps(rests, None).is_err(), "a state too many");
    assert_eq!(two_steps(rests, Some([300, 900])), Ok(vec![316, 916]));
}

#[test]
fn a_plan_that_states_starts_states_one_for_each_step_of_a_slide_without_a_transition() {
    let plan = |starts: serde_json::Value, transition: serde_json::Value| {
        let slide = json!({"background": "D03030", "steps": [200, 200], "transition_ms": transition, "starts": starts});
        read_plan(&json!({ "slides": [slide] }).to_string())
    };
    let read = plan(json!([100, 400]), json!(null)).expect("the plan reads");
    assert_eq!(read[0].starts.as_deref(), Some([100, 400].as_slice()));
    assert!(plan(json!([100]), json!(null)).is_err());
    assert!(plan(json!([100, "x"]), json!(null)).is_err());
    assert!(plan(json!([100, 400]), json!(100)).is_err());
}

#[test]
fn a_plan_may_state_its_still_threshold() {
    assert_eq!(plan_still(r#"{"slides": []}"#), Ok(STILL));
    assert_eq!(plan_still(r#"{"slides": [], "still": 3}"#), Ok(3));
    assert!(plan_still(r#"{"slides": [], "still": 300}"#).is_err());
}

#[test]
fn a_slide_with_its_own_length_is_planned_at_that_length() {
    // A slide whose clicks a TIMING tag records stays for its advTm, not its steps and gaps.
    let text = r#"{"slides": [
            {"name": "a", "background": "D03030", "steps": [200], "transition_ms": null, "length_ms": 600},
            {"name": "b", "background": "3030D0", "steps": [], "transition_ms": 100}
        ], "gap_ms": 150}"#;
    let plan = read_plan(text).expect("the plan reads");
    assert_eq!(plan[0].length_ms, Some(600));
    assert_eq!(plan[1].length_ms, None);
    assert_eq!(planned_length_ms(&plan, 150), 600 + 100 + 150);
}
