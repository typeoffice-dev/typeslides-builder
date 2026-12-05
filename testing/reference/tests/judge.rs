//! A pair's result from its slides, with and without a second comparison.

use serde_json::{Value, json};
use typeslides_reference::compare::judge;

fn slide(n: u32, verdict: &str) -> Value {
    json!({ "slide": n, "verdict": verdict, "tolerance": { "pixels": 0, "max_delta": 0 } })
}

#[test]
fn every_slide_within_is_ok() {
    let (result, _) = judge(&[slide(1, "within"), slide(2, "within")], &[]);
    assert_eq!(result, "ok");
}

#[test]
fn a_slide_exceeding_on_the_only_comparison_is_different() {
    let (result, detail) = judge(&[slide(1, "within"), slide(2, "exceeds")], &[]);
    assert_eq!(result, "DIFFERENT");
    assert!(detail.contains("[2]"), "{detail}");
}

#[test]
fn a_slide_exceeding_on_every_comparison_is_different() {
    let first = [slide(1, "exceeds")];
    let second = [slide(1, "exceeds")];
    let (result, detail) = judge(&[slide(1, "exceeds")], &[&first, &second]);
    assert_eq!(result, "DIFFERENT");
    assert!(detail.contains("on 3 of 3 comparisons"), "{detail}");
}

#[test]
fn a_difference_the_second_comparison_does_not_repeat_is_ok_and_named() {
    let first = [slide(1, "within"), slide(2, "exceeds")];
    let second = [slide(1, "within"), slide(2, "exceeds")];
    let (result, detail) = judge(
        &[slide(1, "within"), slide(2, "within")],
        &[&first, &second],
    );
    assert_eq!(result, "ok");
    assert!(
        detail.contains("slides [2] exceeded it on 2 of 3 comparisons"),
        "{detail}"
    );
}
