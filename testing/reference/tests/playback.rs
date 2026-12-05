//! The playback mode's reading of a movie: still states, changes and the frames kept, on a
//! movie of thumbnails made here.

use std::path::Path;

use typeslides_reference::playback::{
    Frames, PlannedSlide, STILL, job_deck_name, keep, movie_length_ms, plan_still,
    planned_length_ms, read_gap_ms, read_plan, read_timeline, verify_movie,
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
    read_plan(
        r#"{"slides": [
            {"name": "a", "background": "D03030", "steps": [200], "transition_ms": null},
            {"name": "b", "background": "3030D0", "steps": [], "transition_ms": 100}
        ]}"#,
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
        length_ms: None,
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
