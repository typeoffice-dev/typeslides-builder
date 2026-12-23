//! The fix kinds a presentation adds to the shared ones ([`typecore_registry::CORE_FIX_KINDS`]),
//! their text this crate's `strings/<tag>/fixes.ftl`.

use typecore_model::language::Catalog;
use typecore_registry::FixKind;

static FIXES: Catalog = Catalog::new(
    &[include_str!("../strings/en/fixes.ftl")],
    &[include_str!("../strings/ko/fixes.ftl")],
);

fn fixes() -> &'static Catalog {
    &FIXES
}

/// The elements a library component expands to, written as that component (`component`).
pub const WRITE_COMPONENT: FixKind = FixKind::new("write-component", fixes);
/// The deck's type declarations written again from its build (`file`).
pub const WRITE_DECK_TYPES: FixKind = FixKind::new("write-deck-types", fixes);

/// The fix kinds a presentation adds.
pub const PRESENTATION_FIX_KINDS: &[FixKind] = &[WRITE_COMPONENT, WRITE_DECK_TYPES];

#[cfg(test)]
mod tests {
    use typecore_registry::kind_problems;

    use super::*;

    #[test]
    fn every_presentation_fix_kind_has_its_text_in_every_language() {
        assert_eq!(kind_problems(PRESENTATION_FIX_KINDS), Vec::<String>::new());
    }
}
