//! The effect components `Animate` takes, each with PowerPoint's number of the preset it writes
//! and the duration it plays for when its own is not written: the one PowerPoint writes for the
//! preset.

use typeslides_registry::effect_presets;

#[test]
fn every_preset_names_the_duration_it_plays_for_unwritten() {
    let of = |name: &str| {
        effect_presets()
            .find(|p| p.name == name)
            .map(|p| p.duration)
    };
    assert_eq!(of("Appear"), Some(Some(0.0)));
    assert_eq!(of("Fade"), Some(Some(0.5)));
    assert_eq!(of("FlyIn"), Some(Some(0.5)));
    assert_eq!(of("FloatIn"), Some(Some(1.0)));
    assert_eq!(of("Spin"), Some(Some(2.0)));
    assert_eq!(of("MotionPath"), Some(Some(2.0)));
    // It lasts until the slide ends.
    assert_eq!(of("Transparency"), Some(None));
    assert!(effect_presets().all(|p| p.duration.is_none_or(|seconds| seconds >= 0.0)));
}

#[test]
fn a_preset_names_the_prop_that_is_its_own() {
    let of = |name: &str| effect_presets().find(|p| p.name == name).map(|p| p.own);
    assert_eq!(of("Fade"), Some(None));
    assert_eq!(of("FlyIn"), Some(Some("from")));
    assert_eq!(of("Spin"), Some(Some("by")));
    assert_eq!(of("GrowShrink"), Some(Some("size")));
    assert_eq!(of("Transparency"), Some(Some("amount")));
    assert_eq!(of("FillColor"), Some(Some("color")));
    assert_eq!(of("MotionPath"), Some(Some("path")));
}

#[test]
fn a_preset_names_its_number_where_no_call_states_it() {
    let of = |name: &str| effect_presets().find(|p| p.name == name).map(|p| p.number);
    assert_eq!(of("Fade"), Some(Some(10)));
    assert_eq!(of("FadeOut"), Some(Some(10)));
    assert_eq!(of("Spin"), Some(Some(8)));
    // A path states its kind, and sizes gone through are none of PowerPoint's.
    assert_eq!(of("MotionPath"), Some(None));
    assert_eq!(of("GrowShrink"), Some(None));
}
