//! The value an effect's prop is written as: read from the slide's source where it is written
//! as data, and printed as an attribute.

use std::collections::BTreeMap;
use std::ops::Range;

use typecore_author::{Literal, Value};
use typecore_registry::Prop;

use crate::print_attributes;

/// The value of an effect's prop an edit writes.
#[derive(Debug, Clone, PartialEq)]
pub enum EffectValue {
    /// A string, written as an attribute in quotes.
    Text(String),
    /// A number, written in braces.
    Number(f64),
    /// True or false, written in braces.
    Flag(bool),
    /// An object or a list of literals, written in braces.
    Data(Prop),
}

impl EffectValue {
    /// The `trigger` that names the element keyed `key`: a click on it, or its media reaching
    /// `bookmark`.
    pub fn trigger(key: &str, bookmark: Option<&str>) -> Self {
        let text = |s: &str| Prop::String(s.to_string());
        match bookmark {
            None => EffectValue::Text(key.to_string()),
            Some(name) => EffectValue::Data(Prop::Object(BTreeMap::from([
                ("media".to_string(), text(key)),
                ("bookmark".to_string(), text(name)),
            ]))),
        }
    }

    /// The value an attribute writes as literals in `source`; none where a part of it is
    /// computed.
    pub(super) fn of(source: &str, value: Option<&Value>) -> Option<Self> {
        // An attribute without a value is true.
        let Some(value) = value else {
            return Some(EffectValue::Flag(true));
        };
        Some(match literal(source, value)? {
            Prop::String(s) => EffectValue::Text(s),
            Prop::Number(n) => EffectValue::Number(n),
            Prop::Bool(b) => EffectValue::Flag(b),
            Prop::Null => return None,
            data @ (Prop::List(_) | Prop::Object(_)) => EffectValue::Data(data),
        })
    }

    /// The text of the attribute that writes it as `name`.
    pub(super) fn attribute(&self, name: &str) -> String {
        let value = match self {
            EffectValue::Text(s) => Prop::String(s.clone()),
            EffectValue::Number(n) => Prop::Number(*n),
            EffectValue::Flag(b) => Prop::Bool(*b),
            EffectValue::Data(data) => data.clone(),
        };
        let text = print_attributes(&BTreeMap::from([(name.to_string(), value)]));
        text.trim_start().to_string()
    }
}

/// The data `value` writes in `source`; none where a part of it is computed, or is one the
/// value does not list: a spread, a hole, a computed key or a method.
fn literal(source: &str, value: &Value) -> Option<Prop> {
    match value {
        Value::Literal(l) => Some(match &l.value {
            Literal::String(s) => Prop::String(s.clone()),
            Literal::Number(n) => Prop::Number(*n),
            Literal::Bool(b) => Prop::Bool(*b),
            Literal::Null => Prop::Null,
        }),
        Value::Object { range, entries } => {
            let around = around(source, range, entries.iter().map(|(_, v)| v.range()))?;
            let listed = |text: &&str| !text.contains("...") && !text.contains(['[', '(']);
            if !around.iter().all(listed) {
                return None;
            }
            entries
                .iter()
                .map(|(key, v)| Some((key.clone(), literal(source, v)?)))
                .collect::<Option<BTreeMap<_, _>>>()
                .map(Prop::Object)
        }
        Value::Array { range, items } => {
            let around = around(source, range, items.iter().map(Value::range))?;
            // One comma stands between two items, and one may follow the last.
            let commas: Vec<usize> = around.iter().map(|t| t.matches(',').count()).collect();
            let listed = match commas.as_slice() {
                [alone] => *alone == 0,
                [first, between @ .., last] => {
                    *first == 0 && between.iter().all(|n| *n == 1) && *last <= 1
                }
                [] => true,
            };
            if !listed || around.iter().any(|text| text.contains("...")) {
                return None;
            }
            items
                .iter()
                .map(|v| literal(source, v))
                .collect::<Option<Vec<_>>>()
                .map(Prop::List)
        }
        Value::Element(_) | Value::Computed(_) => None,
    }
}

/// The texts of `whole` around the `parts` that stand in it in order: before the first,
/// between each two, and after the last.
fn around<'s>(
    source: &'s str,
    whole: &Range<usize>,
    parts: impl Iterator<Item = Range<usize>>,
) -> Option<Vec<&'s str>> {
    let mut texts = Vec::new();
    let mut from = whole.start;
    for part in parts {
        texts.push(source.get(from..part.start)?);
        from = part.end;
    }
    texts.push(source.get(from..whole.end)?);
    Some(texts)
}

#[cfg(test)]
mod tests {
    use typecore_registry::Source;
    use typecore_registry::node::object;

    use super::*;
    use crate::edit::{animate_source, set_effect_prop};

    const FILE: &str = "deck.tsx";

    fn slide() -> Source {
        Source {
            file: FILE.into(),
            line: 1,
            column: 1,
            end_line: 1,
            end_column: 1,
        }
    }

    /// A slide whose one effect writes its `size` as `written`.
    fn sized(written: &str) -> String {
        format!(
            "<Slide key=\"a\">\n  <Animate>\n    <GrowShrink target=\"a\" size={written} />\n  </Animate>\n</Slide>\n"
        )
    }

    /// The value the effect of `source` writes its `size` as.
    fn size(source: &str) -> Option<EffectValue> {
        let animate = animate_source(FILE, source, &slide()).unwrap().unwrap();
        animate.effects[0].props["size"].clone()
    }

    /// The sizes an effect goes through, as data.
    fn sizes() -> Prop {
        let key = |at: &str, size: &str| object([("at", at.into()), ("size", size.into())]);
        Prop::List(vec![key("0%", "100%"), key("50%", "150%")])
    }

    #[test]
    fn an_object_or_a_list_of_literals_is_read_as_data() {
        let both = object([("height", "80%".into()), ("width", "150%".into())]);
        for (written, value) in [
            ("{{ width: \"150%\", height: \"80%\" }}", both.clone()),
            ("{{ \"width\": \"150%\", 'height': \"80%\", }}", both),
            (
                "{[{ at: \"0%\", size: \"100%\" }, { at: \"50%\", size: \"150%\" }]}",
                sizes(),
            ),
            (
                "{[\n  { at: \"0%\", size: \"100%\" }, // the start\n  { at: \"50%\", size: \"150%\" },\n]}",
                sizes(),
            ),
            (
                "{[0, -0.5, true]}",
                Prop::List(vec![
                    Prop::Number(0.0),
                    Prop::Number(-0.5),
                    Prop::Bool(true),
                ]),
            ),
            ("{[]}", Prop::List(Vec::new())),
        ] {
            assert_eq!(
                size(&sized(written)),
                Some(EffectValue::Data(value)),
                "{written}"
            );
        }
    }

    /// A value that lists less than it holds is not taken for what it lists.
    #[test]
    fn a_value_with_a_part_that_is_not_written_in_it_is_computed() {
        for written in [
            "{[...sizes]}",
            "{[{ at: 0 }, ...sizes]}",
            "{[{ at: 0 }, , { at: 1 }]}",
            "{[, { at: 1 }]}",
            "{[,]}",
            "{[{ at: start }]}",
            "{{ ...base, width: \"150%\" }}",
            "{{ [side]: \"150%\" }}",
            "{{ width }}",
            "{{ width: \"150%\", height() { return \"80%\"; } }}",
            "{`${wide}%`}",
            "{null}",
        ] {
            assert_eq!(size(&sized(written)), None, "{written}");
        }
    }

    #[test]
    fn data_is_written_as_one_attribute_and_read_back() {
        let source = sized("\"150%\"");
        let value = EffectValue::Data(sizes());
        let patches = set_effect_prop(FILE, &source, &slide(), 0, "size", Some(&value)).unwrap();
        let [patch] = patches.as_slice() else {
            panic!("one patch: {patches:?}");
        };
        let mut edited = source.clone();
        edited.replace_range(patch.range.clone(), &patch.text);
        assert_eq!(
            edited,
            sized("{[{ at: \"0%\", size: \"100%\" }, { at: \"50%\", size: \"150%\" }]}")
        );
        assert_eq!(size(&edited), Some(value));
    }

    /// A string that cannot stand in quotes as it is stands in braces.
    #[test]
    fn a_key_with_a_quote_is_written_so_that_it_reads_back() {
        let source = sized("\"150%\"");
        let value = EffectValue::Text("a \"b\"".to_string());
        let patches = set_effect_prop(FILE, &source, &slide(), 0, "trigger", Some(&value)).unwrap();
        let mut edited = source.clone();
        edited.replace_range(patches[0].range.clone(), &patches[0].text);
        let animate = animate_source(FILE, &edited, &slide()).unwrap().unwrap();
        assert_eq!(animate.effects[0].trigger(), Some(&value), "{edited}");
    }
}
