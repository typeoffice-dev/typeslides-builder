//! Definition and rename over the protocol.

use lsp_server::ErrorCode;
use lsp_types::{
    GotoDefinitionParams, GotoDefinitionResponse, RenameParams, TextEdit, Uri, WorkspaceEdit,
};
use typecore_lsp::{LineIndex, Server, add, at, edit_of, invalid, location, refused};

use super::{definition_at, rename_at};
use crate::Slides;
use crate::slides::said;

pub(crate) fn definition(
    server: &mut Server<'_, Slides>,
    p: GotoDefinitionParams,
) -> Result<Option<GotoDefinitionResponse>, (ErrorCode, String)> {
    let pos = p.text_document_position_params;
    let Some(at) = at(server, &pos.text_document.uri, pos.position) else {
        return Ok(None);
    };
    let Some((deck, product)) = server.deck(&at.root) else {
        return Ok(None);
    };
    let Some(place) = definition_at(deck, product, &at.path, at.offset) else {
        return Ok(None);
    };
    Ok(location(deck, &place).map(GotoDefinitionResponse::Scalar))
}

pub(crate) fn rename(
    server: &mut Server<'_, Slides>,
    p: RenameParams,
) -> Result<Option<WorkspaceEdit>, (ErrorCode, String)> {
    let pos = p.text_document_position;
    let Some(at) = at(server, &pos.text_document.uri, pos.position) else {
        return Ok(None);
    };
    let language = server.language();
    let (deck, _) = server
        .deck(&at.root)
        .ok_or_else(|| invalid(said("rename-no-deck", Vec::new()).text(language)))?;
    let found =
        rename_at(deck, &at.path, at.offset, &p.new_name).map_err(|r| refused(&r, language))?;
    let mut changes: Vec<(Uri, Vec<TextEdit>)> = Vec::new();
    for (path, change) in found {
        let (Some(text), Some(uri)) = (deck.text(&path), deck.uri(&path)) else {
            continue;
        };
        let range = LineIndex::new(&text).range(&text, change.range);
        add(&mut changes, uri, TextEdit::new(range, change.text));
    }
    Ok(Some(edit_of(changes)))
}
