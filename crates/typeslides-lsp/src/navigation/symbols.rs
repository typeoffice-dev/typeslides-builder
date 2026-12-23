//! Document and workspace symbols (`docs/design/agent-authoring.md`, language server,
//! features): the deck's structure in one file and across the deck.

use std::collections::HashMap;

use lsp_server::ErrorCode;
use lsp_types::{
    DocumentSymbol, DocumentSymbolParams, DocumentSymbolResponse, OneOf, SymbolKind,
    WorkspaceSymbol, WorkspaceSymbolParams, WorkspaceSymbolResponse,
};
use typecore_author::Tag;

use crate::Slides;
use typecore_lsp::{LineIndex, Server, attribute_text, location, nodes, prop_str, tag_place};

/// The deck's structure in one file: masters, layouts, sections, slides and the keyed
/// elements in them.
pub(crate) fn document_symbols(
    server: &mut Server<'_, Slides>,
    p: DocumentSymbolParams,
) -> Result<Option<DocumentSymbolResponse>, (ErrorCode, String)> {
    let Some((root, path)) = server.locate(&p.text_document.uri) else {
        return Ok(None);
    };
    let Some((deck, _)) = server.deck(&root) else {
        return Ok(None);
    };
    let Some(index) = deck.index(&path) else {
        return Ok(None);
    };
    let Some(text) = deck.text(&path).map(|t| t.into_owned()) else {
        return Ok(None);
    };
    let lines = LineIndex::new(&text);
    const STRUCTURE: &[&str] = &["Presentation", "Master", "Layout", "Section", "Slide"];
    let symbol_of = |i: usize| -> Option<(String, SymbolKind)> {
        let e = &index.elements[i];
        let structural = matches!(&e.tag, Tag::Runtime(n) if STRUCTURE.contains(&n.as_str()));
        let named = attribute_text(&index, i, "key")
            .or_else(|| attribute_text(&index, i, "id"))
            .or_else(|| attribute_text(&index, i, "name").filter(|_| structural));
        if !structural && named.is_none() {
            return None;
        }
        let kind = if structural {
            SymbolKind::NAMESPACE
        } else {
            SymbolKind::OBJECT
        };
        Some((
            match named {
                Some(n) => format!("{} \"{n}\"", e.ranges.name),
                None => e.ranges.name.clone(),
            },
            kind,
        ))
    };
    // Each symbol under the nearest element around it that is one.
    let mut symbols: Vec<(Option<usize>, usize, DocumentSymbol)> = Vec::new();
    for (i, e) in index.elements.iter().enumerate() {
        let Some((name, kind)) = symbol_of(i) else {
            continue;
        };
        let mut up = e.parent;
        while let Some(u) = up {
            if symbol_of(u).is_some() {
                break;
            }
            up = index.elements[u].parent;
        }
        #[allow(deprecated)]
        let symbol = DocumentSymbol {
            name,
            detail: None,
            kind,
            tags: None,
            deprecated: None,
            range: lines.range(&text, e.ranges.range.clone()),
            selection_range: lines.range(&text, e.ranges.name_range.clone()),
            children: None,
        };
        symbols.push((up, i, symbol));
    }
    // Nest children into parents, innermost first (an element comes after its parent).
    let mut built: HashMap<usize, DocumentSymbol> = HashMap::new();
    let mut tops: Vec<(usize, DocumentSymbol)> = Vec::new();
    for (parent, i, symbol) in symbols.into_iter().rev() {
        let mut symbol = symbol;
        if let Some(mut kids) = built.remove(&i).and_then(|s| s.children) {
            kids.reverse();
            symbol.children = Some(kids);
        }
        match parent {
            Some(p) => {
                let entry = built.entry(p).or_insert_with(|| DocumentSymbol {
                    children: Some(Vec::new()),
                    ..symbol.clone()
                });
                entry.children.get_or_insert_with(Vec::new).push(symbol);
            }
            None => tops.push((i, symbol)),
        }
    }
    // A parent's entry was a placeholder holding its children until the parent came.
    tops.reverse();
    Ok(Some(DocumentSymbolResponse::Nested(
        tops.into_iter().map(|(_, s)| s).collect(),
    )))
}

/// The deck's slides, slide layouts and keyed elements matching the query.
pub(crate) fn workspace_symbols(
    server: &mut Server<'_, Slides>,
    p: WorkspaceSymbolParams,
) -> Result<Option<WorkspaceSymbolResponse>, (ErrorCode, String)> {
    let query = p.query.to_lowercase();
    let mut out = Vec::new();
    for root in server.roots() {
        let Some((deck, _)) = server.deck(&root) else {
            continue;
        };
        let Some(snapshot) = deck.good() else {
            continue;
        };
        let Some(tree) = snapshot.tree.as_ref() else {
            continue;
        };
        for n in nodes(tree, &|n| {
            n.component == "Slide" || n.component == "Layout" || n.key.is_some()
        }) {
            let name = match (n.component.as_str(), &n.key, prop_str(n, "id")) {
                ("Layout", _, Some(id)) => format!("Layout \"{id}\""),
                (c, Some(k), _) => format!("{c} \"{k}\""),
                (c, None, _) => c.to_string(),
            };
            if !name.to_lowercase().contains(&query) {
                continue;
            }
            let Some(source) = &n.source else { continue };
            let Some(loc) = tag_place(deck, &snapshot, source).and_then(|p| location(deck, &p))
            else {
                continue;
            };
            out.push(WorkspaceSymbol {
                name,
                kind: if n.component == "Slide" || n.component == "Layout" {
                    SymbolKind::NAMESPACE
                } else {
                    SymbolKind::OBJECT
                },
                tags: None,
                container_name: None,
                location: OneOf::Left(loc),
                data: None,
            });
        }
    }
    Ok(Some(WorkspaceSymbolResponse::Nested(out)))
}
