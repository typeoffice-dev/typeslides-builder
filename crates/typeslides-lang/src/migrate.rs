//! `typeslides migrate-designs` (`docs/design/component-model.md`, 「원문 형식」): every alias tag of
//! a deck (`ChevronSteps`) written as its component's tag with its `design`
//! (`<ProcessSteps design="chevron">`), the component imported, the alias's import taken
//! out of each module that no longer names it, and the variant-file keys naming a rewritten
//! element written under its new path.

use crate::ast::SLIDES_LANG;
use std::collections::BTreeSet;
use std::ops::Range;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_doc::Files;
use typecore_registry::{Child, Node, Source};
use typeslides_author::index;
use typeslides_doc::SourceEdit;
use typeslides_registry::Registry;

use crate::designs::swap_design_edits;
use typecore_lang::QueryError;
use typecore_lang::Rekeyed;
use typecore_lang::ast::{lower, source_edit, text};
use typecore_lang::edited;

/// One alias call a migration rewrites.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Migrated {
    /// The call's element path before the migration.
    pub element: String,
    /// Where its JSX element starts.
    pub file: String,
    pub line: u32,
    pub alias: String,
    pub component: String,
    pub design: String,
}

/// What a migration of a deck's alias tags writes.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Migration {
    /// The alias calls, one per JSX element, in source order.
    pub migrated: Vec<Migrated>,
    /// The variant-file keys written under the new element paths.
    pub rekeyed: Vec<Rekeyed>,
    /// The source edits that make them, the imports included: each changed module written
    /// whole.
    pub edits: Vec<SourceEdit>,
}

/// The alias calls of `node` and its descendants, one per JSX element.
fn alias_calls<'n>(
    registry: &Registry,
    node: &'n Node,
    seen: &mut BTreeSet<(String, u32, u32)>,
    out: &mut Vec<&'n Node>,
) {
    if registry.alias(&node.component).is_some()
        && let Some(at) = &node.source
        && seen.insert((at.file.clone(), at.line, at.column))
    {
        out.push(node);
    }
    for c in &node.children {
        if let Child::Node(n) = c {
            alias_calls(registry, n, seen, out);
        }
    }
}

/// Whether `name` stands in `text` as a whole word.
pub(crate) fn names(text: &str, name: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    text.match_indices(name).any(|(at, _)| {
        !text[..at].chars().next_back().is_some_and(word)
            && !text[at + name.len()..].chars().next().is_some_and(word)
    })
}

/// The range of the specifier `name` in the named imports of the declaration at `decl`,
/// with the comma that joins it to its neighbour.
pub(crate) fn specifier_range(
    source: &str,
    decl: &Range<usize>,
    name: &str,
) -> Option<Range<usize>> {
    let text = &source[decl.clone()];
    let open = text.find('{')?;
    let close = text[open..].find('}')? + open;
    let inner = &text[open + 1..close];
    let mut parts: Vec<(usize, &str)> = Vec::new();
    let mut at = 0;
    for part in inner.split(',') {
        parts.push((at, part));
        at += part.len() + 1;
    }
    let i = parts.iter().position(|(_, p)| p.trim() == name)?;
    let base = decl.start + open + 1;
    let (start, part) = parts[i];
    let range = if i + 1 < parts.len() && !parts[i + 1].1.trim().is_empty() {
        // Up to the next specifier: `A, ` out of `A, B`.
        let next = parts[i + 1].0;
        let lead = parts[i + 1].1.len() - parts[i + 1].1.trim_start().len();
        base + start + (part.len() - part.trim_start().len())..base + next + lead
    } else if i > 0 {
        // From the comma after the one before: `, A` out of `B, A`.
        base + start - 1..base + start + part.trim_end().len()
    } else {
        return None;
    };
    Some(range)
}

/// The edits that write every alias tag of the deck as its component's tag and design.
pub fn migrate_designs(
    registry: &Registry,
    files: &Files,
    tree: &Node,
) -> Result<Migration, QueryError> {
    let mut calls = Vec::new();
    alias_calls(registry, tree, &mut BTreeSet::new(), &mut calls);
    calls.sort_by_key(|n| {
        n.source
            .as_ref()
            .map(|s| (s.file.clone(), s.line, s.column))
    });
    let mut ast = Vec::new();
    let mut migrated = Vec::new();
    let (mut rekeys, mut rekeyed) = (Vec::new(), Vec::new());
    for node in &calls {
        let alias = registry
            .alias(&node.component)
            .ok_or_else(|| QueryError::edit(format!("<{}> is no alias", node.component)))?;
        let path = node.path.to_string();
        let swap = swap_design_edits(registry, None, files, tree, &path, alias.design)?;
        ast.extend(swap.edits);
        rekeys.extend(swap.rekeys);
        rekeyed.extend(swap.rekeyed);
        let at: Option<&Source> = node.source.as_ref();
        migrated.push(Migrated {
            element: path,
            file: at.map(|s| s.file.clone()).unwrap_or_default(),
            line: at.map_or(0, |s| s.line),
            alias: alias.tag.to_string(),
            component: alias.component.to_string(),
            design: alias.design.to_string(),
        });
    }
    let mut lowered = lower(&SLIDES_LANG, files, Some(tree), &ast)?;
    lowered.extend(rekeys);
    let (mut after, changed) = edited(files, &lowered)?;
    // An alias the migrated module no longer names leaves its import.
    let mut renamed: BTreeSet<(&str, &str)> = BTreeSet::new();
    for m in &migrated {
        renamed.insert((m.file.as_str(), m.alias.as_str()));
    }
    for (file, alias) in renamed {
        let source = text(&SLIDES_LANG, &after, file)?.to_string();
        let own = index(file, &source).map_err(|ds| {
            QueryError::edit(ds.first().map(ToString::to_string).unwrap_or_default())
        })?;
        let Some(import) = own
            .imports
            .iter()
            .find(|i| i.local == alias && i.imported.as_deref() == Some(alias))
        else {
            continue;
        };
        let outside = format!(
            "{}{}",
            &source[..import.range.start],
            &source[import.range.end..]
        );
        if names(&outside, alias) {
            continue;
        }
        if let Some(range) = specifier_range(&source, &import.range, alias) {
            let mut out = source.clone();
            out.replace_range(range, "");
            after.insert(file.to_string(), out.into_bytes());
        }
    }
    // Each changed file is written whole.
    let mut edits = Vec::new();
    for file in changed {
        let before = text(&SLIDES_LANG, files, &file)?;
        let end = before.len();
        edits.push(source_edit(
            &file,
            before,
            0..end,
            text(&SLIDES_LANG, &after, &file)?.to_string(),
        ));
    }
    Ok(Migration {
        migrated,
        rekeyed,
        edits,
    })
}
