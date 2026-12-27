//! Effects written behind another effect of their `Animate` once a prop of them goes: what a
//! shape's click started plays in the slide's own order when the shape leaves the slide.

use std::ops::Range;

use typecore_author::ElementRanges;
use typecore_author::edit::{Patch, reindent, whole_lines};

/// The code of `element` as `source` writes it, without the prop `prop` and the whitespace before
/// it; none for an element that writes no such prop.
#[must_use]
pub fn code_without_prop(source: &str, element: &ElementRanges, prop: &str) -> Option<String> {
    let written = &element.attribute(prop)?.range;
    let before = source[element.range.start..written.start].trim_end();
    Some(format!(
        "{before}{}",
        &source[written.end..element.range.end]
    ))
}

/// The patches that write `effects` right after the element at `after`, in that order and each
/// without the prop `prop`: on lines of their own where that element stands on one. None for an
/// effect that writes no such prop. The first patch is the one that adds: another patch may take
/// out what starts where it stands.
#[must_use]
pub fn effects_after(
    path: &str,
    source: &str,
    effects: &[ElementRanges],
    prop: &str,
    after: &Range<usize>,
) -> Option<Vec<Patch>> {
    let line = source[..after.start].rfind('\n').map_or(0, |at| at + 1);
    let indent = &source[line..after.start];
    let apart = indent.trim().is_empty().then(|| format!("\n{indent}"));
    let mut code = String::new();
    for effect in effects {
        let written = code_without_prop(source, effect, prop)?;
        match &apart {
            Some(apart) => {
                code.push_str(apart);
                code.push_str(&reindent(&written, indent));
            }
            None => code.push_str(&written),
        }
    }
    let mut patches = vec![Patch::insert(path, after.end, code)];
    patches.extend(
        effects
            .iter()
            .map(|e| Patch::new(path, whole_lines(source, &e.range), "")),
    );
    Some(patches)
}

#[cfg(test)]
mod tests {
    use typecore_author::element_at;
    use typecore_registry::Source;

    use super::*;

    const LINES: &str =
        "<Animate>\n  <Fade target=\"a\" trigger=\"b\" />\n  <Zoom target=\"c\" />\n</Animate>\n";

    fn at(source: &str, code: &str) -> ElementRanges {
        let start = source.find(code).unwrap();
        let line = source[..start].matches('\n').count() + 1;
        let column = start - source[..start].rfind('\n').map_or(0, |at| at + 1) + 1;
        let [line, column] = [line, column].map(|n| u32::try_from(n).unwrap());
        let at = Source {
            file: "deck.tsx".into(),
            line,
            column,
            end_line: line,
            end_column: column,
        };
        element_at("deck.tsx", source, &at).unwrap().unwrap()
    }

    fn moved(source: &str) -> String {
        let after = at(source, "<Zoom").range;
        let fade = [at(source, "<Fade")];
        let patches = effects_after("deck.tsx", source, &fade, "trigger", &after).unwrap();
        let mut out = source.to_string();
        for patch in patches {
            out.replace_range(patch.range, &patch.text);
        }
        out
    }

    #[test]
    fn an_effect_goes_behind_another_on_a_line_of_its_own() {
        assert_eq!(
            moved(LINES),
            "<Animate>\n  <Zoom target=\"c\" />\n  <Fade target=\"a\" />\n</Animate>\n"
        );
    }

    #[test]
    fn effects_on_one_line_stay_on_it() {
        assert_eq!(
            moved(&LINES.replace("\n  ", "")),
            "<Animate><Zoom target=\"c\" /><Fade target=\"a\" />\n</Animate>\n"
        );
    }

    #[test]
    fn an_effect_that_takes_the_prop_from_a_spread_does_not_move() {
        let source = LINES.replace("trigger=\"b\"", "{...started}");
        let after = at(&source, "<Zoom").range;
        let fade = [at(&source, "<Fade")];
        assert_eq!(
            effects_after("deck.tsx", &source, &fade, "trigger", &after),
            None
        );
    }
}
