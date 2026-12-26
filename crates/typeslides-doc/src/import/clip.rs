//! A clip PowerPoint wrote to the clipboard, read into TSX through the import
//! (`docs/design/import-restructuring.md`, 「클립보드 조각」): the bytes of one pasteboard type
//! in, the TSX an editor inserts out. Nothing here reads the clipboard or touches an open
//! deck; an editor hands over the bytes and inserts what comes back.

use crate::DeckError;
use std::borrow::Cow;
use std::collections::BTreeMap;

use base64::Engine;
use serde::Deserialize;
use typecore_registry::{Child, Node};
use typeslides_pptx::clipboard::{ClipError, ClipKind, read_clip_into};

use super::{ImportOptions, Imported, import_tree};
use typecore_doc::DocError;
use typecore_doc::{Files, is_module};

/// The custom format a browser hands a page the slides PowerPoint copied under: PowerPoint
/// 16.114 writes them as Chromium's and Firefox's custom clipboard data too, keyed
/// `ppt/slides`, as JSON whose `data` is the slides package in base64.
pub const WEB_SLIDES: &str = "ppt/slides";

/// The JSON of [`WEB_SLIDES`].
#[derive(Deserialize)]
struct WebSlides {
    data: String,
    #[serde(rename = "isDataCompressed", default)]
    compressed: bool,
}

/// A clip read into TSX.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedClip {
    pub kind: ClipKind,
    /// The deck folder the clip imports as: for slides, the copied slides with their layouts,
    /// masters and the files they refer to; for shapes and a table, a deck whose first slide
    /// holds them, on a blank layout whose master's theme takes the source's colors and fonts.
    pub imported: Imported,
    /// For shapes and a table, the JSX of each element of that slide, in order, keyed as
    /// the import keys every element (unique within the clip; a key the target slide already
    /// uses is the inserting editor's to change). Empty for slides.
    pub elements: Vec<String>,
    /// The import lines of the components `elements` name.
    pub imports: String,
    /// The files `elements` refer to, by deck path: pictures, chart workbooks, diagram parts.
    pub files: Files,
    /// The slides of the presentation the clip was copied from that `elements` jump to: the key
    /// each jump names (`slide:<key>`), and that slide's number there. In the deck the clip
    /// imports as a blank slide stands for each.
    pub jumps: BTreeMap<String, i64>,
    /// What reading the clip found and left out, one line each: a connector's glue to a shape
    /// the clip does not hold.
    pub findings: Vec<String>,
}

/// Reads the bytes of one pasteboard type PowerPoint writes when it copies
/// ([`typeslides_pptx::clipboard::SLIDES_PACKAGE`], [`DRAWING`](typeslides_pptx::clipboard::DRAWING)
/// or [`TABLE`](typeslides_pptx::clipboard::TABLE)) into TSX, in the form `options` asks for.
/// The JSON a browser gives a page under [`WEB_SLIDES`] is read as the slides package it
/// carries. The kind is read from the package, not taken from the type's name.
pub fn import_clip(bytes: &[u8], options: &ImportOptions) -> Result<ImportedClip, DocError> {
    import_clip_into(bytes, options, None)
}

/// As [`import_clip`], for a paste into a presentation of `slides` slides (none: of any number):
/// a jump of the elements to a later one goes nowhere.
pub fn import_clip_into(
    bytes: &[u8],
    options: &ImportOptions,
    slides: Option<usize>,
) -> Result<ImportedClip, DocError> {
    let clip = read_clip_into(&package_bytes(bytes)?, &options.limits, slides)
        .map_err(|e| DocError::from(DeckError::Clip(e)))?;
    // Shapes and a table go into a slide of another deck, whose shared styles and components
    // they cannot name: their elements share no value among them (R12 off). Slides arrive
    // as a deck folder of their own, with their shared values beside them.
    let options = ImportOptions {
        template: false,
        repeat: if clip.kind == ClipKind::Slides {
            options.repeat
        } else {
            usize::MAX
        },
        // The deck a clip goes to has none of the components made of repeated elements.
        form_repeat: usize::MAX,
        ..options.clone()
    };
    let (mut imported, root) = import_tree(&clip.package, &options)?;
    if clip.kind == ClipKind::Slides {
        super::pin_newest(&mut imported.files);
        return Ok(ImportedClip {
            kind: clip.kind,
            imported,
            elements: Vec::new(),
            imports: String::new(),
            files: Files::new(),
            jumps: BTreeMap::new(),
            findings: clip.findings,
        });
    }
    let mut slides = root.children.iter().filter_map(|c| match c {
        Child::Node(n) if n.component == "Slide" => Some(n),
        _ => None,
    });
    let slide = slides.next().ok_or_else(|| {
        DocError::from(DeckError::Clip(ClipError::NotAClip(
            "the clip's deck holds no slide".into(),
        )))
    })?;
    let jumps = slides
        .zip(&clip.jumps)
        .filter_map(|(slide, number)| Some((slide.key.clone()?, *number)))
        .collect();
    let nodes: Vec<Node> = slide
        .children
        .iter()
        .filter_map(|c| match c {
            Child::Node(n) => Some(Node::clone(n)),
            Child::Text(_) => None,
        })
        .collect();
    let marked = typeslides_author::module_file(slide)
        .and_then(|path| imported.files.get(&path))
        .is_some_and(|source| {
            typecore_registry::profile::is_marked(&String::from_utf8_lossy(source))
        });
    let (elements, imports) = typeslides_author::print_elements(&nodes, marked);
    let files = imported
        .files
        .iter()
        .filter(|(path, _)| !is_module(path))
        .map(|(path, bytes)| (path.clone(), bytes.clone()))
        .collect();
    Ok(ImportedClip {
        kind: clip.kind,
        imported,
        elements,
        imports,
        files,
        jumps,
        findings: clip.findings,
    })
}

/// The package `bytes` are or, for the JSON of [`WEB_SLIDES`], carry.
fn package_bytes(bytes: &[u8]) -> Result<Cow<'_, [u8]>, DocError> {
    if bytes.trim_ascii_start().first() != Some(&b'{') {
        return Ok(Cow::Borrowed(bytes));
    }
    let refused = |message: String| DocError::from(DeckError::Clip(ClipError::NotAClip(message)));
    let web: WebSlides = serde_json::from_slice(bytes)
        .map_err(|e| refused(format!("the {WEB_SLIDES} data does not read: {e}")))?;
    if web.compressed {
        // NOT_IMPLEMENTED: compressed web slides; PowerPoint 16.114 writes them uncompressed and
        // its compression is not known.
        return Err(refused(format!(
            "the {WEB_SLIDES} data is compressed, which is not read"
        )));
    }
    base64::engine::general_purpose::STANDARD
        .decode(web.data.as_bytes())
        .map(Cow::Owned)
        .map_err(|e| refused(format!("the {WEB_SLIDES} data is not base64: {e}")))
}
