//! The patches that write one value of a node as another build had it.
//!
//! What the node's JSX writes otherwise than the other build's is written as that build wrote
//! it: the attribute, the entry of an object literal, what stands between the tags. Where both
//! write the same, the value came from what the text reads, so the literal it leads to is given
//! the other build's value.

use std::cell::OnceCell;
use std::fmt::Write;
use std::ops::Range;
use std::str;

use typecore_author::edit::{
    Patch, indentation, js_string, jsx_attribute, literal_text, object_entries, object_put,
    object_remove, value_text, written_children,
};
use typecore_author::{Value, offset};
use typecore_doc::ValueOrigin;
use typecore_lang::ProductLang;
use typecore_lang::ast::ops::reader;
use typecore_registry::{Child, Node, Prop, Source};
use typeslides_author::{array_in_prop, print_element, print_value};

use super::jsx::{Jsx, carried, copies, written_alike};
use crate::ast::SLIDES_LANG;
use crate::build_diff::{BuildSources, WrittenLiteral, literal_at};

/// What gives a value now, and what puts the other build's back.
pub(super) struct Back {
    pub(super) origin: ValueOrigin,
    /// How many places of the deck the patches change.
    pub(super) places: usize,
    /// Empty where the sources do not state the value.
    pub(super) patches: Vec<Patch>,
}

impl Back {
    fn none(origin: ValueOrigin) -> Back {
        Back {
            origin,
            places: 0,
            patches: Vec::new(),
        }
    }
}

/// A node both builds have.
pub(super) struct Pair<'s> {
    now: BuildSources<'s>,
    then: BuildSources<'s>,
    pub(super) here: &'s Node,
    pub(super) there: &'s Node,
    /// The JSX each wrote it as, read once a value of it differs.
    written: OnceCell<Option<(Jsx<'s>, Jsx<'s>)>>,
}

impl<'s> Pair<'s> {
    pub(super) fn new(
        now: BuildSources<'s>,
        then: BuildSources<'s>,
        here: &'s Node,
        there: &'s Node,
    ) -> Pair<'s> {
        Pair {
            now,
            then,
            here,
            there,
            written: OnceCell::new(),
        }
    }

    fn written(&self) -> Option<&(Jsx<'s>, Jsx<'s>)> {
        let jsx = |src: BuildSources<'s>, node: &Node| Jsx::at(src.files, node.source.as_ref()?);
        self.written
            .get_or_init(|| jsx(self.now, self.here).zip(jsx(self.then, self.there)))
            .as_ref()
    }

    /// What puts back the value at `path` of a prop, which is `now` in the deck and `then` in the
    /// other build.
    pub(super) fn value(&self, path: &[String], now: Option<&Prop>, then: Option<&Prop>) -> Back {
        let scalar = now.filter(|now| !matches!(now, Prop::Object(_) | Prop::List(_)));
        let found = scalar.map(|_| literal_at(&self.now, self.here, path));
        if let Some(patches) = self.rewritten(path) {
            return self.in_jsx(found.map_or(ValueOrigin::Unsupported, origin), patches);
        }
        match (found, now, then) {
            (Some(Ok(literal)), _, Some(then)) => self.literal(literal, &print_value(then)),
            (Some(Err(origin)), ..) => Back::none(origin),
            (None, Some(Prop::List(items)), Some(then)) => self.array(path, items, then),
            (None, None, _) => Back::none(ValueOrigin::Unsupported),
            // Whether there is a value stands or falls with what the sources compute.
            (Some(Ok(_)), ..) | (None, Some(_), _) => Back::none(ValueOrigin::Computed),
        }
    }

    /// What puts back the text the node has as its child `i`, the other build's child `j`.
    pub(super) fn text(&self, i: usize, j: usize, then: &str) -> Back {
        let path = ["children".to_string(), i.to_string()];
        let found = literal_at(&self.now, self.here, &path);
        if let Some(patches) = self.text_rewritten(i, j, then) {
            return self.in_jsx(origin(found), patches);
        }
        match found {
            Ok(literal) => self.literal(literal, &js_string(then)),
            Err(origin) => Back::none(origin),
        }
    }

    /// What puts back everything between the node's tags.
    pub(super) fn content(&self) -> Back {
        let rewritten = self.written().filter(|(here, there)| {
            match (&here.ranges.children, &there.ranges.children) {
                (Some(a), Some(b)) => !written_alike(here.text(a), there.text(b)),
                (a, b) => a.is_some() || b.is_some(),
            }
        });
        match rewritten {
            Some((here, there)) => self.in_jsx(ValueOrigin::Computed, self.children(here, there)),
            None => Back::none(ValueOrigin::Computed),
        }
    }

    /// What writes the element again as the other build's component.
    pub(super) fn replaced(&self) -> Back {
        let Some((here, there)) = self.written() else {
            return Back::none(ValueOrigin::Computed);
        };
        let range = here.ranges.range.clone();
        let tsx = self
            .carried(here, there, &there.ranges.range, range.start)
            .unwrap_or_else(|| print_element(self.there));
        self.in_jsx(
            ValueOrigin::Computed,
            vec![Patch::new(here.file, range, tsx)],
        )
    }

    /// `patches` of the node's own JSX: they change every element it draws.
    fn in_jsx(&self, origin: ValueOrigin, patches: Vec<Patch>) -> Back {
        let at = self.here.source.as_ref();
        Back {
            origin,
            places: at.map_or(1, |at| copies(self.now.tree, at)),
            patches,
        }
    }

    /// `value`, a TSX expression, where `literal` stands.
    fn literal(&self, literal: WrittenLiteral, value: &str) -> Back {
        let Source {
            file,
            line,
            column,
            end_line,
            end_column,
        } = &literal.written;
        let patch = self
            .now
            .files
            .get(file)
            .and_then(|text| str::from_utf8(text).ok())
            .and_then(|source| {
                let start = offset(source, *line, *column)?;
                let end = offset(source, *end_line, *end_column)?;
                let (range, text) = literal_text(source, &(start..end), value);
                Some(Patch::new(file, range, text))
            });
        Back {
            places: literal.uses,
            patches: patch.into_iter().collect(),
            origin: literal.origin(),
        }
    }

    /// The patches that write the value at `path` in the node's JSX as the other build's writes
    /// it; none where the two write it the same.
    fn rewritten(&self, path: &[String]) -> Option<Vec<Patch>> {
        let (here, there) = self.written()?;
        let (name, inside) = path.split_first()?;
        let given = self.there.props.get(name);
        let attribute = |range: &Range<usize>, at: usize| {
            self.carried(here, there, range, at)
                .or_else(|| given.map(|then| jsx_attribute(name, &print_value(then))))
        };
        let (a, b) = match (here.ranges.attribute(name), there.ranges.attribute(name)) {
            (None, None) => return None,
            // One added since goes, with the space before it.
            (Some(a), None) => {
                let start = here.source[..a.range.start].trim_end().len();
                return Some(vec![Patch::new(here.file, start..a.range.end, "")]);
            }
            // One taken away since comes back after the one it followed.
            (None, Some(b)) => {
                let at = there
                    .ranges
                    .attributes
                    .iter()
                    .take_while(|x| x.range.start < b.range.start)
                    .filter_map(|x| here.ranges.attribute(&x.name))
                    .last()
                    .map_or(here.ranges.name_range.end, |x| x.range.end);
                let ahead = &there.source[..b.range.start];
                let space = &ahead[ahead.trim_end().len()..];
                let text = format!("{space}{}", attribute(&b.range, at)?);
                return Some(vec![Patch::insert(here.file, at, text)]);
            }
            (Some(a), Some(b)) => (a, b),
        };
        let (Some(mut x), Some(mut y)) = (a.value.as_ref(), b.value.as_ref()) else {
            // A bare attribute (`hidden`) has no value to write by itself.
            if written_alike(here.text(&a.range), there.text(&b.range)) {
                return None;
            }
            let text = attribute(&b.range, a.range.start)?;
            return Some(vec![Patch::new(here.file, a.range.clone(), text)]);
        };
        let (mut then, mut whole) = (given, true);
        for (depth, key) in inside.iter().enumerate() {
            let held = then.and_then(|then| leaf(then, key));
            let (next, other) = (x.at(&[key.as_str()]), y.at(&[key.as_str()]));
            match (x, y) {
                (Value::Object { .. }, Value::Object { .. })
                    if next.is_some() != other.is_some() =>
                {
                    return self.entry(here, there, (x, y), key, held);
                }
                (Value::Object { .. }, Value::Object { .. }) => {}
                (Value::Array { items, .. }, Value::Array { items: others, .. })
                    if holds(self.here, &path[..=depth], items.len())
                        && holds(self.there, &path[..=depth], others.len()) => {}
                _ => break,
            }
            // An entry neither writes by its name comes with something else: a spread.
            (x, y, then, whole) = (next?, other?, held, false);
        }
        let (range, other) = (x.range(), y.range());
        if written_alike(here.text(&range), there.text(&other)) {
            return None;
        }
        // A string stands in an attribute without the braces an expression has.
        if whole {
            let text = attribute(&b.range, a.range.start)?;
            return Some(vec![Patch::new(here.file, a.range.clone(), text)]);
        }
        let text = self
            .carried(here, there, &other, range.start)
            .or_else(|| then.map(print_value))?;
        let text = value_text(here.source, &range, &text);
        Some(vec![Patch::new(here.file, range, text)])
    }

    /// The patch that takes the entry `key` out of the object literal `x`, or puts it back after
    /// the one it followed in the other build's, `y`, where it held `then`.
    fn entry(
        &self,
        here: &Jsx<'_>,
        there: &Jsx<'_>,
        (x, y): (&Value, &Value),
        key: &str,
        then: Option<&Prop>,
    ) -> Option<Vec<Patch>> {
        let (start, other) = (x.range().start, y.range().start);
        let Some(written) = y.at(&[key]) else {
            let patch = object_remove(here.file, here.source, start, key).ok()?;
            return Some(vec![patch]);
        };
        let mine = object_entries(here.file, here.source, start).ok()?;
        let others = object_entries(there.file, there.source, other).ok()?;
        let index = others
            .iter()
            .take_while(|entry| entry.key.as_deref() != Some(key))
            .filter_map(|before| {
                let before = before.key.as_ref()?;
                mine.iter().position(|e| e.key.as_ref() == Some(before))
            })
            .last()
            .map_or(0, |before| before + 1);
        let text = self
            .carried(here, there, &written.range(), start)
            .or_else(|| then.map(print_value))?;
        let patch = object_put(here.file, here.source, start, index, key, &text).ok()?;
        Some(vec![patch])
    }

    /// The patches that write the text at child `i` as the other build's child `j`; none where
    /// both write it the same, or the children written are not those the node was given.
    fn text_rewritten(&self, i: usize, j: usize, then: &str) -> Option<Vec<Patch>> {
        let (here, there) = self.written()?;
        let child = |jsx: &Jsx<'_>, node: &Node, at: usize| {
            let written = written_children(jsx.file, jsx.source, jsx.ranges.range.start).ok()?;
            let given = written.len() == node.children.len();
            written.into_iter().nth(at).filter(|_| given)
        };
        let (x, y) = (child(here, self.here, i)?, child(there, self.there, j)?);
        if written_alike(here.text(&x), there.text(&y)) {
            return None;
        }
        let text = self
            .carried(here, there, &y, x.start)
            .unwrap_or_else(|| format!("{{{}}}", js_string(then)));
        Some(vec![Patch::new(here.file, x, text)])
    }

    /// The patches that write what stands between the tags as the other build does.
    fn children(&self, here: &Jsx<'_>, there: &Jsx<'_>) -> Vec<Patch> {
        let whole = &here.ranges.range;
        let own = here.ranges.children.as_ref();
        let inner = there.ranges.children.as_ref().map(|range| {
            self.carried(here, there, range, own.map_or(whole.start, |own| own.start))
                .unwrap_or_else(|| self.printed(here))
        });
        match (own, inner) {
            (Some(range), Some(inner)) => vec![Patch::new(here.file, range.clone(), inner)],
            // `<X>…</X>` becomes `<X />`.
            (Some(range), None) => {
                let tag = here.source[..range.start - ">".len()].trim_end();
                vec![Patch::new(here.file, tag.len()..whole.end, " />")]
            }
            // `<X />` becomes `<X>…</X>`.
            (None, Some(inner)) => match here.source[..whole.end].strip_suffix("/>") {
                Some(tag) => {
                    let text = format!(">{inner}</{}>", here.ranges.name);
                    vec![Patch::new(here.file, tag.trim_end().len()..whole.end, text)]
                }
                None => Vec::new(),
            },
            (None, None) => Vec::new(),
        }
    }

    /// What the other build evaluated between the tags, each child on a line of its own.
    fn printed(&self, here: &Jsx<'_>) -> String {
        let indent = indentation(here.source, here.ranges.range.start);
        let mut out = String::new();
        for child in self.there.children.iter() {
            let text = match child {
                Child::Node(node) => print_element(node),
                Child::Text(text) => format!("{{{}}}", js_string(text)),
            };
            for line in text.lines() {
                let _ = write!(out, "\n{indent}  {line}");
            }
        }
        out + "\n" + indent
    }

    /// The patch that writes a list given elsewhere, a constant's array literal, as the other
    /// build has it.
    fn array(&self, path: &[String], items: &[Prop], then: &Prop) -> Back {
        let Ok(site) = array_in_prop(self.here, path, reader(self.now.files)) else {
            return Back::none(ValueOrigin::Computed);
        };
        // As many places read the list as read the first value in it.
        let mut first = path.to_vec();
        let mut at = items.first().map(|item| ("0".to_string(), item));
        while let Some((key, value)) = at {
            first.push(key);
            at = match value {
                Prop::Object(entries) => entries.iter().next().map(|(k, v)| (k.clone(), v)),
                Prop::List(items) => items.first().map(|item| ("0".to_string(), item)),
                _ => None,
            };
        }
        Back {
            origin: ValueOrigin::Computed,
            places: literal_at(&self.now, self.here, &first).map_or(1, |literal| literal.uses),
            patches: vec![Patch::new(&site.file, site.range, print_value(then))],
        }
    }

    /// The text at `range` of the other build's JSX, as it is written at byte `at` of the
    /// deck's; none where the deck's module does not bind every name it reads.
    fn carried(
        &self,
        here: &Jsx<'_>,
        there: &Jsx<'_>,
        range: &Range<usize>,
        at: usize,
    ) -> Option<String> {
        let (now, then) = (self.now.files, self.then.files);
        carried(now, then, (there.file, range), (here.file, at))
            .filter(|carried| carried.imports.is_empty())
            .map(|carried| carried.text)
    }
}

fn origin(found: Result<WrittenLiteral, ValueOrigin>) -> ValueOrigin {
    match found {
        Ok(literal) => literal.origin(),
        Err(origin) => origin,
    }
}

/// The value a prop holds at a key of its object or an index of its list.
fn leaf<'p>(prop: &'p Prop, key: &str) -> Option<&'p Prop> {
    match prop {
        Prop::Object(entries) => entries.get(key),
        Prop::List(items) => items.get(key.parse::<usize>().ok()?),
        _ => None,
    }
}

/// Whether the list at `path` of `node` has the `written` elements of its literal: one with a
/// spread has more, so the places in the literal are not the list's.
fn holds(node: &Node, path: &[String], written: usize) -> bool {
    let list = path.split_first().and_then(|(name, inside)| {
        inside
            .iter()
            .try_fold(node.props.get(name)?, |at, key| leaf(at, key))
    });
    matches!(list, Some(Prop::List(items)) if items.len() == written)
}

/// What `node` has between its tags, as one text: its paragraphs and the elements inside it on
/// lines of their own, a paragraph's runs one after the other.
pub(super) fn plain_text(node: &Node) -> String {
    let runs = SLIDES_LANG.author().library.paragraph_runs();
    let mut out = String::new();
    for child in node.children.iter() {
        let text = match child {
            Child::Text(text) => text.clone(),
            Child::Node(inner) => {
                if !out.is_empty() && !runs.contains(&inner.component) {
                    out.push('\n');
                }
                plain_text(inner)
            }
        };
        out.push_str(&text);
    }
    out
}
