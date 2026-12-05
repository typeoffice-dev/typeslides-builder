//! Hiding a slide from the slide show where its element is written: the `Slide` component's
//! `hidden` prop, or the schema's `show` attribute where the element states it.

use std::cmp::Reverse;
use std::ops::Range;

use typecore_author::edit::{EditError, Patch, fail};
use typecore_author::{AttributeRange, Literal, Value, element_at};
use typecore_registry::Source;

/// The patches that hide the slide element of `source` starting at `at` from the slide show
/// (`hidden`) or show it there again; none when it already is so.
///
/// Hiding writes `show={false}` over a `show` the element states, and otherwise a bare
/// `hidden` (`show={false}` on a schema element, `p:sld`) after the tag name. Showing removes
/// `hidden` and a `show={false}`, each with the whitespace before it, so a slide hidden and
/// shown again is written as it was. A value the source computes is refused: the slide's
/// state is not written there.
pub fn set_slide_hidden(
    path: &str,
    source: &str,
    at: &Source,
    hidden: bool,
) -> Result<Vec<Patch>, EditError> {
    let element = match element_at(path, source, at) {
        Ok(Some(element)) => element,
        Ok(None) => return fail(format!("{at}: no slide element starts here")),
        Err(diagnostics) => {
            let first = diagnostics.first().map(ToString::to_string);
            return fail(first.unwrap_or_else(|| format!("{path} does not parse")));
        }
    };
    let flag = |name: &str| -> Result<Option<(&AttributeRange, bool)>, EditError> {
        let Some(attribute) = element.attribute(name) else {
            return Ok(None);
        };
        match &attribute.value {
            None => Ok(Some((attribute, true))),
            Some(Value::Literal(l)) => match l.value {
                Literal::Bool(b) => Ok(Some((attribute, b))),
                _ => fail(format!("{at}: `{name}` is not true or false")),
            },
            Some(_) => fail(format!(
                "{at}: `{name}` is computed, not written on the slide"
            )),
        }
    };
    let hidden_prop = flag("hidden")?;
    let show = flag("show")?;
    let now = hidden_prop.is_some_and(|(_, h)| h) || show.is_some_and(|(_, s)| !s);
    if now == hidden {
        return Ok(Vec::new());
    }
    let mut patches = Vec::new();
    if hidden {
        match (show, hidden_prop) {
            (Some((attribute, _)), _) => {
                patches.push(Patch::new(path, attribute.range.clone(), "show={false}"));
            }
            (None, Some((attribute, _))) => {
                patches.push(Patch::new(path, attribute.range.clone(), "hidden"));
            }
            (None, None) => {
                let written = match element.name.as_str() {
                    "Slide" => " hidden",
                    _ => " show={false}",
                };
                patches.push(Patch::insert(path, element.name_range.end, written));
            }
        }
    } else {
        for (attribute, _) in [hidden_prop.filter(|(_, h)| *h), show.filter(|(_, s)| !*s)]
            .into_iter()
            .flatten()
        {
            patches.push(Patch::new(path, with_space(source, &attribute.range), ""));
        }
        patches.sort_by_key(|p| Reverse(p.range.start));
    }
    Ok(patches)
}

/// `range` with the whitespace before it.
fn with_space(source: &str, range: &Range<usize>) -> Range<usize> {
    let before = source[..range.start].trim_end_matches([' ', '\t', '\r', '\n']);
    before.len()..range.end
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_author::position;

    fn at(source: &str, needle: &str) -> Source {
        let offset = source.find(needle).unwrap();
        let (line, column) = position(source, offset);
        Source {
            file: "deck.tsx".into(),
            line,
            column,
            end_line: line,
            end_column: column,
        }
    }

    fn applied(source: &str, patches: &[Patch]) -> String {
        let mut out = source.to_string();
        let mut sorted = patches.to_vec();
        sorted.sort_by_key(|p| Reverse(p.range.start));
        for p in sorted {
            out.replace_range(p.range.clone(), &p.text);
        }
        out
    }

    fn set(source: &str, hidden: bool) -> String {
        let patches = set_slide_hidden("deck.tsx", source, &at(source, "<Slide"), hidden).unwrap();
        applied(source, &patches)
    }

    const DECK: &str = "export default () => (\n  <Deck>\n    <Slide\n      key=\"a\"\n      layout=\"title\"\n    >\n      <Title>A</Title>\n    </Slide>\n  </Deck>\n);\n";

    #[test]
    fn hiding_writes_a_bare_hidden_and_showing_gives_the_source_back() {
        let hidden = set(DECK, true);
        assert!(
            hidden.contains("<Slide hidden\n      key=\"a\""),
            "{hidden}"
        );
        assert_eq!(set(&hidden, false), DECK);
        assert_eq!(set(&hidden, true), hidden, "already hidden");
        assert_eq!(set(DECK, false), DECK, "already shown");
    }

    #[test]
    fn a_written_show_is_set_where_it_stands() {
        let src = "const s = <Slide key=\"a\" show={true}><Title>A</Title></Slide>;\n";
        let hidden = set(src, true);
        assert_eq!(hidden, src.replace("show={true}", "show={false}"));
        let src = "const s = <Slide key=\"a\" show={false} hidden={false}/>;\n";
        assert_eq!(
            set(src, false),
            "const s = <Slide key=\"a\" hidden={false}/>;\n"
        );
    }

    #[test]
    fn a_false_hidden_is_turned_true() {
        let src = "const s = <Slide hidden={false} key=\"a\"/>;\n";
        assert_eq!(set(src, true), "const s = <Slide hidden key=\"a\"/>;\n");
    }

    #[test]
    fn a_schema_slide_takes_show_false() {
        let src = "const s = <p:sld key=\"a\"><p:cSld/></p:sld>;\n";
        let patches = set_slide_hidden("deck.tsx", src, &at(src, "<p:sld"), true).unwrap();
        let hidden = applied(src, &patches);
        assert_eq!(
            hidden,
            "const s = <p:sld show={false} key=\"a\"><p:cSld/></p:sld>;\n"
        );
        let patches = set_slide_hidden("deck.tsx", &hidden, &at(&hidden, "<p:sld"), false).unwrap();
        assert_eq!(applied(&hidden, &patches), src);
    }

    #[test]
    fn a_computed_state_is_refused() {
        let src = "const s = <Slide hidden={draft} key=\"a\"/>;\n";
        let err = set_slide_hidden("deck.tsx", src, &at(src, "<Slide"), false).unwrap_err();
        assert!(err.0.contains("computed"), "{err}");
    }
}
