//! The faces a deck embeds (`p:embeddedFontLst`), listed for the faces cache
//! (`typecore_doc::DocumentFaces::embedded`) and read from their font parts for the resolver chain
//! text is measured through, each registered under the typeface the list names. A face that
//! cannot be read is reported with its reason and left out, and the chain goes on to the app
//! font set for that typeface.
//!
//! The faces are used as PowerPoint 16.114 for Mac uses them
//! (TypeCORE's `testing/powerpoint-probes/undrawn-parts`, `font-*`): only where the presentation states
//! `embedTrueTypeFonts`, whatever its `saveSubsetFonts`; only from an Embedded OpenType
//! container, with or without its XOR flag, a bare sfnt drawing as though nothing were
//! embedded; under the typeface the list names, whatever family the face itself names; and a
//! character the face lacks, as in a subset, from the chain after it. PowerPoint asks to
//! repair a deck whose font part is named for a GUID, so such a part draws in no deck it
//! opens.

use std::sync::Arc;

use typecore_doc::{
    DocumentFaces, Embedded, EmbeddedList, EmbeddedPart, EmbeddedTypeface, UnreadReason,
};
use typecore_font::embedded::{EmbeddedFaceError, embedded_face_bytes, is_embedded_open_type};
use typecore_font::{ParsedSetFont, SetFont};
use typecore_model::relationship::{RelKind, RelTarget};
use typeslides_model::deck::Deck;

/// The faces `deck` embeds and the parts that gave none, from what `faces` keeps where a
/// part's content is unchanged.
pub(crate) fn embedded_faces(faces: &mut DocumentFaces, deck: &Deck) -> Embedded {
    let list = embedded_list(deck);
    faces.embedded(list.as_ref(), &deck.assets, &read)
}

/// The typefaces the presentation's `p:embeddedFontLst` names, each with its faces'
/// relationship IDs and the font parts they name; `None` when it holds no list.
fn embedded_list(deck: &Deck) -> Option<EmbeddedList> {
    let list = deck.presentation.embedded_font_lst.as_deref()?;
    let typefaces = list
        .embedded_font
        .iter()
        .filter_map(|entry| {
            let typeface = entry
                .font
                .as_deref()
                .and_then(|f| f.typeface.clone())
                .filter(|t| !t.is_empty())?;
            let variants = [
                &entry.regular,
                &entry.bold,
                &entry.italic,
                &entry.bold_italic,
            ];
            let faces = variants
                .into_iter()
                .filter_map(|v| v.as_deref().and_then(|id| id.r_id.clone()))
                .map(|r_id| {
                    let path = font_part(deck, &r_id).map(str::to_owned);
                    (r_id, path)
                })
                .collect();
            Some(EmbeddedTypeface { typeface, faces })
        })
        .collect();
    Some(EmbeddedList {
        enabled: deck.presentation.embed_true_type_fonts == Some(true),
        typefaces,
    })
}

/// The path of the font file the presentation's relationship `r_id` names.
fn font_part<'d>(deck: &'d Deck, r_id: &str) -> Option<&'d str> {
    deck.presentation_rels
        .iter()
        .find(|rel| rel.id == r_id && rel.kind == RelKind::Font)
        .and_then(|rel| match &rel.target {
            RelTarget::Asset(path) => Some(path.as_str()),
            _ => None,
        })
}

/// What the part `bytes`, stored at `path`, gives for `typeface`.
fn read(bytes: &[u8], path: &str, typeface: &str) -> EmbeddedPart {
    if !is_embedded_open_type(bytes) {
        return EmbeddedPart::Unread(UnreadReason::Bare);
    }
    let sfnt = match embedded_face_bytes(bytes, path) {
        Ok(sfnt) => sfnt,
        Err(EmbeddedFaceError::Compressed(_)) => {
            return EmbeddedPart::Unread(UnreadReason::Compressed);
        }
        Err(EmbeddedFaceError::Malformed) => return EmbeddedPart::Unread(UnreadReason::Malformed),
    };
    let font = SetFont {
        bytes: Arc::new(sfnt),
        family: Some(typeface.to_owned()),
    };
    match ParsedSetFont::parse(&font) {
        Ok(face) => EmbeddedPart::Face(Arc::new(face)),
        Err(e) => EmbeddedPart::Invalid(e.to_string()),
    }
}
