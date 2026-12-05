//! The effect components `Animate` takes, each with the duration it plays for when its own is
//! not written: the one PowerPoint writes for the preset.

use typeslides_registry::effect_presets;

#[test]
fn every_preset_names_the_duration_it_plays_for_unwritten() {
    let of = |name: &str| {
        effect_presets()
            .find(|p| p.name == name)
            .map(|p| p.duration)
    };
    assert_eq!(of("Appear"), Some(0.0));
    assert_eq!(of("Fade"), Some(0.5));
    assert_eq!(of("FlyIn"), Some(0.5));
    assert_eq!(of("FloatIn"), Some(1.0));
    assert!(effect_presets().all(|p| p.duration >= 0.0));
}
