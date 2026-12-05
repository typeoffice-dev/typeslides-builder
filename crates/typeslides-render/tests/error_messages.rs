//! What a slide that cannot be drawn says: the message of each reason, the deck's own failures
//! (a slide the deck lacks, a text body naming a relationship its part lacks) among them.

use typecore_render::RenderError;
use typecore_text::applied::TextError;
use typeslides_model::resolve::ResolveError;
use typeslides_render::resolve_failure;

#[test]
fn a_deck_failure_says_what_failed_in_the_deck_s_own_words() {
    let resolve = resolve_failure(ResolveError::NoSlide(3));
    assert_eq!(
        resolve.to_string(),
        "the slide cannot be resolved: the deck has no slide 3"
    );
    let text = RenderError::from(TextError::MissingRelationship { id: "rId7".into() });
    assert_eq!(
        text.to_string(),
        "a text body cannot be read: no relationship rId7 in the part that states it"
    );
    assert_eq!(
        RenderError::NotImplemented("effects").to_string(),
        "renderer feature not implemented: effects"
    );
}
