//! Time nodes aimed at ink, a sound and a media bookmark (`p:inkTgt`, `p:sndTgt`,
//! `p14:bmkTgt`): ink plays as a shape, the other two are reported as media.

use crate::tests::{deck, effect, show_to, slide_xml, timing};
use crate::{At, SlideTimeline};

/// A slide holding one ink content part, id 5, and the click effect `click`.
fn ink_slide(click: String) -> String {
    let ink = r#"<p:contentPart r:id="rIdInk"><p14:nvContentPartPr><p14:cNvPr id="5" name="Ink 4"/><p14:cNvContentPartPr/><p14:nvPr/></p14:nvContentPartPr><p14:xfrm><a:off x="952500" y="952500"/><a:ext cx="1905000" cy="952500"/></p14:xfrm></p:contentPart>"#;
    slide_xml(ink, "308080", "", &timing(&[vec![click]]))
}

#[test]
fn ink_appears_on_its_click_whichever_target_names_it() {
    for target in [
        r#"<p:tgtEl><p:inkTgt spid="5"/></p:tgtEl>"#,
        r#"<p:tgtEl><p:spTgt spid="5"/></p:tgtEl>"#,
    ] {
        let d = deck(&[ink_slide(effect(
            10,
            1,
            "entr",
            "clickEffect",
            &show_to(11, target),
        ))]);
        let tl = SlideTimeline::read(&d, 0).expect("reads");
        assert!(tl.unplayed().is_empty(), "{target}: {:?}", tl.unplayed());
        assert!(!tl.state(&At::step(0, 0)).shapes["5"].visible, "{target}");
        assert!(tl.state(&At::step(1, 1)).shapes["5"].visible, "{target}");
    }
}

#[test]
fn a_sound_and_a_bookmark_are_reported_by_their_kind() {
    for (target, what) in [
        (
            r#"<p:tgtEl><p:sndTgt r:embed="rIdSnd" name="chime.wav"/></p:tgtEl>"#,
            "a sound (p:sndTgt)",
        ),
        (
            r#"<p:tgtEl><p14:bmkTgt spid="5" bmkName="intro"/></p:tgtEl>"#,
            "a media bookmark (p14:bmkTgt)",
        ),
    ] {
        let d = deck(&[ink_slide(effect(
            10,
            1,
            "entr",
            "clickEffect",
            &show_to(11, target),
        ))]);
        let tl = SlideTimeline::read(&d, 0).expect("reads");
        assert!(
            tl.unplayed().iter().any(|u| u.what == what),
            "{target}: {:?}",
            tl.unplayed()
        );
    }
}
