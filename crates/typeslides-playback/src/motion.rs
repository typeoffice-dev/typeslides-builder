//! What a slide's previews say of its transition and effects.

use typeslides_model::schema::p;

/// Whether `slide` has a transition of a kind or an effect in its own order, which the slide list
/// marks beside the slide's number. As PowerPoint 16.114 marks its slides (measured): a transition
/// that states only when the slide advances is none, and neither are effects that another shape's
/// click starts.
#[must_use]
pub fn has_motion(slide: &p::Slide) -> bool {
    let transition = slide.transition.as_deref();
    transition.is_some_and(|t| t.choice.is_some())
        || slide.timing.as_deref().is_some_and(plays_in_order)
}

/// How long after it came `slide` moves on by itself, in milliseconds, by its own transition;
/// `None` where that leaves it to a click.
#[must_use]
pub fn advances_after(slide: &p::Slide) -> Option<u32> {
    slide.transition.as_deref().and_then(moves_on_after)
}

/// How long after it came a slide brought in by `transition` moves on by itself, in milliseconds;
/// `None` where only a click moves on.
pub(crate) fn moves_on_after(transition: &p::SlideTransition) -> Option<u32> {
    transition.adv_tm.as_deref()?.trim().parse().ok()
}

/// Whether the main sequence of `timing` holds anything to play.
fn plays_in_order(timing: &p::SlideTiming) -> bool {
    let roots = timing.tn_lst.as_deref().map_or(&[][..], |l| &l.choice[..]);
    roots
        .iter()
        .filter_map(|root| match root {
            p::TimeNodeListChoiceChoice::Par(par) => par.c_tn.as_deref(),
            _ => None,
        })
        .flat_map(children)
        .any(|child| match child {
            p::TimeNodeListChoiceChoice::Seq(seq) => seq.c_tn.as_deref().is_some_and(|ctn| {
                ctn.node_type == Some(p::TLTimeNodeType::MainSeq) && !children(ctn).is_empty()
            }),
            _ => false,
        })
}

fn children(ctn: &p::TLCommonTimeNodeData) -> &[p::TimeNodeListChoiceChoice] {
    ctn.child_tn_lst
        .as_deref()
        .map_or(&[][..], |l| &l.choice[..])
}

#[cfg(test)]
mod tests {
    use std::slice;

    use super::{advances_after, has_motion};
    use crate::tests::{deck, fade, timing, two_boxes};

    #[test]
    fn a_transition_of_a_kind_and_an_effect_in_the_slides_order_are_motion() {
        let effect = timing(&[vec![fade(10, 2, 500)]]);
        let triggered = effect.replace("mainSeq", "interactiveSeq");
        let advance = r#"<p:transition advTm="3000"/>"#;
        let slides = [
            (two_boxes("", ""), false),
            (
                two_boxes("<p:transition><p:fade/></p:transition>", ""),
                true,
            ),
            (two_boxes("", &effect), true),
            (two_boxes(advance, ""), false),
            (two_boxes(advance, &effect), true),
            (two_boxes("", &timing(&[])), false),
            (two_boxes("", &triggered), false),
        ];
        for (xml, expected) in slides {
            let deck = deck(slice::from_ref(&xml));
            assert_eq!(has_motion(&deck.slides[0].slide), expected, "{xml}");
        }
    }

    #[test]
    fn a_slide_with_a_time_moves_on_by_itself() {
        let slides = [
            ("", None),
            ("<p:transition><p:fade/></p:transition>", None),
            (r#"<p:transition advTm="3000"/>"#, Some(3000)),
            (
                r#"<p:transition advClick="0" advTm="75000"><p:fade/></p:transition>"#,
                Some(75_000),
            ),
        ];
        for (transition, expected) in slides {
            let deck = deck(&[two_boxes(transition, "")]);
            let after = advances_after(&deck.slides[0].slide);
            assert_eq!(after, expected, "{transition}");
        }
    }
}
