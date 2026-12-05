//! What a presentation fails to read of its deck, as a slide that cannot be drawn.

use typeslides_model::resolve::ResolveError;

use typecore_render::{ProductError, RenderError};

/// The slide, its layout or its master is not in the deck.
pub fn resolve_failure(e: ResolveError) -> RenderError {
    RenderError::Product(ProductError::new("the slide cannot be resolved", e))
}

#[cfg(test)]
mod tests {
    use typecore_text::applied::TextError;

    use super::*;

    #[test]
    fn a_product_failure_keeps_its_own_error() {
        let resolve = resolve_failure(ResolveError::NoSlide(3));
        let RenderError::Product(failure) = &resolve else {
            panic!("a product failure: {resolve:?}");
        };
        assert_eq!(
            failure.downcast_ref::<ResolveError>(),
            Some(&ResolveError::NoSlide(3))
        );
        assert!(failure.downcast_ref::<TextError>().is_none());
        assert_eq!(resolve, resolve_failure(ResolveError::NoSlide(3)));
        assert_ne!(resolve, resolve_failure(ResolveError::NoSlide(4)));
    }
}
