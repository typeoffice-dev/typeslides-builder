//! The JSX element a node was written as, and pieces of one build's modules put in the other's.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::str;

use typecore_author::edit::{
    Patch, bound_around, indentation, js_string, outer_names, relative_specifier,
};
use typecore_author::{ElementRanges, ImportBinding, StructureIndex, element_at, resolve_import};
use typecore_doc::Files;
use typecore_lang::ast::text;
use typecore_registry::{Child, Node, Source};
use typeslides_author::{index, is_component_source};

use crate::ast::SLIDES_LANG;

/// A JSX element in its module, a source of the deck.
pub(super) struct Jsx<'f> {
    pub(super) file: &'f str,
    pub(super) source: &'f str,
    pub(super) ranges: ElementRanges,
}

impl<'f> Jsx<'f> {
    /// The element that starts at `at`; none where no document source has one there: a library
    /// design draws what is written in its own module.
    pub(super) fn at(files: &'f Files, at: &Source) -> Option<Jsx<'f>> {
        let (file, _) = files.get_key_value(&at.file)?;
        let source = text(&SLIDES_LANG, files, file).ok()?;
        let ranges = element_at(file, source, at).ok()??;
        Some(Jsx {
            file,
            source,
            ranges,
        })
    }

    pub(super) fn text(&self, range: &Range<usize>) -> &'f str {
        &self.source[range.clone()]
    }
}

/// How many nodes of `tree` the JSX element at `at` draws.
pub(super) fn copies(tree: &Node, at: &Source) -> usize {
    let inside: usize = tree
        .children
        .iter()
        .map(|child| match child {
            Child::Node(node) => copies(node, at),
            Child::Text(_) => 0,
        })
        .sum();
    inside + usize::from(tree.source.as_ref() == Some(at))
}

/// Whether two pieces of source are the same but for where their lines break and stand.
pub(super) fn written_alike(a: &str, b: &str) -> bool {
    a.split_whitespace().eq(b.split_whitespace())
}

/// A piece of another build's source as a module of the deck takes it.
pub(super) struct Carried {
    pub(super) text: String,
    /// The imports of the names it reads that the module does not bind.
    pub(super) imports: Vec<Patch>,
    /// The modules they lead to that the deck no longer has, by document path.
    pub(super) files: BTreeSet<String>,
}

/// The text of `range` of `file`, a module of `then`, as it is written at byte `at` of `into`, a
/// module of `now`; none where a name it reads means something else there.
pub(super) fn carried(
    now: &Files,
    then: &Files,
    (file, range): (&str, &Range<usize>),
    (into, at): (&str, usize),
) -> Option<Carried> {
    let source = module(then, file)?;
    let target = module(now, into)?;
    let names = outer_names(file, source, range).ok()?;
    if !names.around.is_empty() && !bound_around(into, target, at, &names.around).ok()? {
        return None;
    }
    let mut bindings = Bindings {
        now,
        then,
        read: BTreeSet::new(),
        brought: BTreeMap::new(),
    };
    let same = names
        .module
        .iter()
        .all(|name| bindings.same(file, into, name));
    if !same {
        return None;
    }
    let (from, to) = (
        indentation(source, range.start),
        indentation(target, at.min(target.len())),
    );
    let last = index(into, target)
        .ok()?
        .imports
        .iter()
        .map(|import| import.range.end)
        .max();
    let line = |line: &String| match last {
        Some(end) => Patch::insert(into, end, format!("\n{line}")),
        None => Patch::insert(into, 0, format!("{line}\n")),
    };
    Some(Carried {
        text: reindented(&source[range.clone()], from, to),
        imports: bindings.brought.keys().map(line).collect(),
        files: bindings
            .brought
            .values()
            .flat_map(|path| with_imported(then, path))
            .filter(|path| !now.contains_key(path))
            .collect(),
    })
}

/// The module at `path` and those it imports ([`imported`]).
pub(super) fn with_imported(files: &Files, path: &str) -> BTreeSet<String> {
    let mut out = imported(files, path);
    out.insert(path.to_string());
    out
}

/// The modules of a deck the module at `file` imports by relative paths, and those they import,
/// by document path.
pub(super) fn imported(files: &Files, file: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut open = vec![file.to_string()];
    while let Some(file) = open.pop() {
        for import in module(files, &file)
            .and_then(|source| index(&file, source).ok())
            .map(|index| index.imports)
            .unwrap_or_default()
        {
            if let Some(path) = resolve_import(&file, &import.specifier, |p| files.contains_key(p))
                && out.insert(path.clone())
            {
                open.push(path);
            }
        }
    }
    out
}

/// `text`, taken from lines indented by `from`, as it is written on lines indented by `to`: a
/// blank line stays as it is, but for the last, which stands before what follows the text.
fn reindented(text: &str, from: &str, to: &str) -> String {
    let mut lines = text.split('\n').peekable();
    let mut out = lines.next().unwrap_or_default().to_string();
    while let Some(line) = lines.next() {
        out.push('\n');
        let stands = !line.trim().is_empty() || lines.peek().is_none();
        match line.strip_prefix(from).filter(|_| stands) {
            Some(rest) => {
                out.push_str(to);
                out.push_str(rest);
            }
            None => out.push_str(line),
        }
    }
    out
}

fn module<'f>(files: &'f Files, file: &str) -> Option<&'f str> {
    str::from_utf8(files.get(file)?).ok()
}

/// Whether names two builds' modules bind at their top level mean the same in both.
struct Bindings<'f> {
    now: &'f Files,
    then: &'f Files,
    /// The names and modules read, by module and name: one that leads back to itself is the same
    /// when everything else it reads is.
    read: BTreeSet<(String, Option<String>)>,
    /// The import lines the deck's module needs for names it does not bind, each with the module
    /// it names.
    brought: BTreeMap<String, String>,
}

impl Bindings<'_> {
    /// Whether `name` in `file` of `then` is what it is in `into` of `now`: an import of the same
    /// name from the same module, or a declaration written the same whose names are the same. A
    /// name `into` does not bind yet is the same where it can import it: a component, which the
    /// text brings the import of, or what a module gives ([`Self::brings`]).
    fn same(&mut self, file: &str, into: &str, name: &str) -> bool {
        if !self.read.insert((file.to_string(), Some(name.to_string()))) {
            return true;
        }
        let (Some(there), Some(here)) = (module(self.then, file), module(self.now, into)) else {
            return false;
        };
        let (Ok(a), Ok(b)) = (index(file, there), index(into, here)) else {
            return false;
        };
        let import = |index: &StructureIndex| {
            let mut imports = index.imports.iter();
            imports.find(|i| i.local == name).cloned()
        };
        let declared = |index: &StructureIndex| {
            let mut declarations = index.declarations.iter();
            declarations
                .find(|d| d.name == name)
                .map(|d| d.range.clone())
        };
        match (import(&a), import(&b)) {
            (Some(a), Some(b)) => {
                a.imported == b.imported
                    && match resolve_import(file, &a.specifier, |p| self.then.contains_key(p)) {
                        Some(path) => {
                            resolve_import(into, &b.specifier, |p| self.now.contains_key(p))
                                .is_some_and(|other| other == path)
                                && self.same_module(&path)
                        }
                        None => a.specifier == b.specifier,
                    }
            }
            (Some(a), None) => {
                let component =
                    is_component_source(&a.specifier) && a.imported.as_deref() == Some(name);
                declared(&b).is_none() && (component || self.brings(file, into, &a))
            }
            (None, Some(_)) => false,
            (None, None) => match (declared(&a), declared(&b)) {
                (Some(x), Some(y)) => {
                    there[x.clone()] == here[y]
                        && outer_names(file, there, &x).is_ok_and(|names| {
                            names.module.iter().all(|name| self.same(file, into, name))
                        })
                }
                _ => false,
            },
        }
    }

    /// Whether `into` can import what `import` gives in `file`: the module it names, and every
    /// one that module imports, is the same in the deck or gone from it, and comes back.
    fn brings(&mut self, file: &str, into: &str, import: &ImportBinding) -> bool {
        let ImportBinding {
            local, specifier, ..
        } = import;
        let Some(path) = resolve_import(file, specifier, |p| self.then.contains_key(p)) else {
            return false;
        };
        let held = |path: &String| {
            let now = self.now.get(path);
            now.is_none() || now == self.then.get(path)
        };
        if !with_imported(self.then, &path).iter().all(held) {
            return false;
        }
        let binding = match import.imported.as_deref() {
            None => local.clone(),
            Some("*") => format!("* as {local}"),
            Some(name) if name == local => format!("{{ {name} }}"),
            Some(name) => format!("{{ {name} as {local} }}"),
        };
        let from = if file == into {
            specifier.clone()
        } else {
            relative_specifier(into, &path)
        };
        let line = format!("import {binding} from {};", js_string(&from));
        self.brought.insert(line, path);
        true
    }

    /// Whether both builds have the module at `path` with the same text, and every module it
    /// imports.
    fn same_module(&mut self, path: &str) -> bool {
        if !self.read.insert((path.to_string(), None)) {
            return true;
        }
        self.then
            .get(path)
            .is_some_and(|text| self.now.get(path) == Some(text))
            && imported(self.then, path)
                .iter()
                .all(|path| self.now.get(path) == self.then.get(path))
    }
}
