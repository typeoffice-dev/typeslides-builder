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

use std::collections::HashMap;

use typecore_doc::{DocumentFaces, Embedded, EmbeddedList, EmbeddedTypeface, UnreadReason};
use typecore_font::embedded::{
    EmbeddedFaceError, embedded_face_bytes_counted, is_embedded_open_type,
};
use typecore_model::relationship::{RelKind, RelTarget};
use typeslides_model::deck::Deck;

/// The faces `deck` embeds and the parts that gave none, from what `faces` keeps where a
/// part's content is unchanged.
pub(crate) fn embedded_faces(faces: &mut DocumentFaces, deck: &Deck) -> Embedded {
    let list = embedded_list(deck);
    faces.embedded(list.as_ref(), &deck.assets, &unwrap)
}

/// The typefaces the presentation's `p:embeddedFontLst` names, each with its faces'
/// relationship IDs and the font parts they name; `None` when it holds no list.
fn embedded_list(deck: &Deck) -> Option<EmbeddedList> {
    let list = deck.presentation.embedded_font_lst.as_deref()?;
    let mut font_parts: HashMap<&str, &str> = HashMap::new();
    for rel in &deck.presentation_rels {
        if let (RelKind::Font, RelTarget::Asset(path)) = (&rel.kind, &rel.target) {
            font_parts.entry(&rel.id).or_insert(path);
        }
    }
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
                    let path = font_parts.get(r_id.as_str()).map(|path| (*path).to_owned());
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

/// The font file the part `bytes`, stored at `path`, holds, `work` growing by what reading it
/// took.
fn unwrap(bytes: &[u8], path: &str, work: &mut u64) -> Result<Vec<u8>, UnreadReason> {
    if !is_embedded_open_type(bytes) {
        return Err(UnreadReason::Bare);
    }
    embedded_face_bytes_counted(bytes, path, work).map_err(|error| match error {
        EmbeddedFaceError::Compressed(_) => UnreadReason::Compressed,
        EmbeddedFaceError::Malformed => UnreadReason::Malformed,
    })
}
