//! A reading's text measurements kept in the deck folder between runs: each text's
//! measurement by its [`TextKey`], under the digest of everything a measurement reads beside
//! the text ([`environment`]), so a run in a new process measures only the texts no earlier
//! run measured with the same faces.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use sha2::{Digest, Sha256};
use typecore_doc::Built;
use typecore_font::{AppFonts, FontStep, FontSubstitution, InstalledRecord};
use typecore_model::relationship::RelTarget;
use typeslides_text::applied::deck_kinsoku;

use super::cache::{MeasuredText, TextKey};
use super::capacity::Autofit;
use super::geometry::Rect;
use super::inventory::Text;
use crate::{DeckModel, DocumentFiles};
use typecore_doc::is_font_path;

/// Where the measurements are kept, beside the deck's other dot files; the deck reading
/// skips the folder.
pub const MEASURES: &str = ".typeslides/measures.json";

/// The largest file of measurements written: a deck whose texts take more is measured anew
/// on each run rather than filling the folder.
pub const MEASURES_MAX_BYTES: usize = 64 << 20;

/// The layout of the file; a file of another is not read.
const FORMAT: u32 = 2;

/// The file: its layout, the digest its texts were measured under, and the SHA-256 of the
/// texts as written, which a file cut short or changed by hand fails.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredFile<'a> {
    format: u32,
    environment: String,
    checksum: String,
    #[serde(borrow)]
    texts: &'a RawValue,
}

/// One text's measurement as written.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredText {
    key: String,
    /// The text rectangle relative to its frame's origin: x, y, width and height in EMU.
    rect: [i64; 4],
    lines: usize,
    capacity: usize,
    overflow: i64,
    font_scale: f64,
    autofit: String,
    fitting_size: Option<f64>,
    fonts: Vec<String>,
    pitches: Vec<(usize, f64, f64)>,
    rows: Vec<StoredRow>,
    installed_used: Vec<StoredRow>,
    installed_asked: Vec<String>,
    installed_named: Vec<String>,
    named: BTreeMap<String, Option<(usize, usize)>>,
}

/// One answer a measurement asked for ([`FontSubstitution`]).
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredRow {
    requested: String,
    step: String,
    used: Option<String>,
    file: Option<String>,
}

/// What every text's measurement reads of the deck beside its [`TextKey`]: the line-break
/// rules, and the embedded faces (whether embedding is on, each entry's font description and
/// the content of each face part). The slide list, the slide size and the relationships'
/// identifiers are left out, so adding, removing or moving a slide changes none of it.
pub(super) fn text_inputs(built: &Built) -> String {
    let deck_model = DeckModel::of(built);
    let deck = &deck_model.deck;
    let presentation = &deck.presentation;
    let mut out = format!(
        "{:?}\u{1}{:?}",
        deck_kinsoku(presentation),
        presentation.embed_true_type_fonts
    );
    for entry in presentation
        .embedded_font_lst
        .iter()
        .flat_map(|list| &list.embedded_font)
    {
        let _ = write!(out, "\u{1}{:?}", entry.font);
        let variants = [
            &entry.regular,
            &entry.bold,
            &entry.italic,
            &entry.bold_italic,
        ];
        for variant in variants {
            let part = variant
                .as_deref()
                .and_then(|id| id.r_id.as_deref())
                .and_then(|r_id| deck.presentation_rels.iter().find(|r| r.id == r_id))
                .and_then(|rel| match &rel.target {
                    RelTarget::Asset(path) => deck.assets.id(path),
                    _ => None,
                });
            let _ = write!(out, "\u{2}{part:?}");
        }
    }
    out
}

/// The digest of everything a text's measurement reads beside its [`TextKey`]: the
/// measuring program (`identity`), the app font set and the installed faces it reads
/// ([`AppFonts::measure_digest`]), the deck's line-break rules and embedded faces
/// ([`text_inputs`]), and the deck's own font files.
pub(super) fn environment(
    identity: &str,
    built: &Built,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(FORMAT.to_le_bytes());
    hash.update(identity.as_bytes());
    hash.update([0]);
    match fonts {
        Some(fonts) => hash.update(fonts.measure_digest()),
        None => hash.update(b"estimate"),
    }
    hash.update(text_inputs(built).as_bytes());
    for path in files.paths().filter(|path| is_font_path(path)) {
        // A font that cannot be read again is left out, as the layout leaves it out of the
        // faces it measures with.
        if let Ok(bytes) = files.read(path) {
            hash.update(path.as_bytes());
            hash.update([0]);
            hash.update(Sha256::digest(&*bytes));
        }
    }
    hash.finalize().into()
}

/// The measurements `bytes` holds, when it is a file of this layout measured under
/// `environment` whose texts are whole; `None` for any other file.
pub(super) fn read(bytes: &[u8], environment: &[u8; 32]) -> Option<Vec<(TextKey, MeasuredText)>> {
    let file: StoredFile<'_> = serde_json::from_slice(bytes).ok()?;
    if file.format != FORMAT || file.environment != hex(environment) {
        return None;
    }
    let texts = file.texts.get();
    if file.checksum != hex(&Sha256::digest(texts).into()) {
        return None;
    }
    let stored: Vec<StoredText> = serde_json::from_str(texts).ok()?;
    stored.into_iter().map(from_stored).collect()
}

/// The file holding `texts` measured under `environment`; `None` where it would exceed
/// [`MEASURES_MAX_BYTES`] or a figure does not write.
pub(super) fn write<'t>(
    texts: impl Iterator<Item = (&'t TextKey, &'t MeasuredText)>,
    environment: &[u8; 32],
) -> Option<Vec<u8>> {
    let stored: Vec<StoredText> = texts.map(|(key, text)| to_stored(key, text)).collect();
    let texts = serde_json::to_string(&stored).ok()?;
    if texts.len() > MEASURES_MAX_BYTES {
        return None;
    }
    let checksum = hex(&Sha256::digest(texts.as_bytes()).into());
    let raw = RawValue::from_string(texts).ok()?;
    let file = StoredFile {
        format: FORMAT,
        environment: hex(environment),
        checksum,
        texts: &raw,
    };
    serde_json::to_vec(&file).ok()
}

fn to_stored(key: &TextKey, measured: &MeasuredText) -> StoredText {
    let text = &measured.text;
    StoredText {
        key: hex(key),
        rect: [text.rect.x, text.rect.y, text.rect.w, text.rect.h],
        lines: text.lines,
        capacity: text.capacity,
        overflow: text.overflow,
        font_scale: text.font_scale,
        autofit: autofit_name(text.autofit).to_string(),
        fitting_size: text.fitting_size,
        fonts: text.fonts.clone(),
        pitches: text.pitches.clone(),
        rows: measured.rows.iter().map(to_row).collect(),
        installed_used: measured.installed.used.iter().map(to_row).collect(),
        installed_asked: measured.installed.asked.iter().cloned().collect(),
        installed_named: measured.installed.named.iter().cloned().collect(),
        named: measured.named.clone(),
    }
}

fn from_stored(stored: StoredText) -> Option<(TextKey, MeasuredText)> {
    let key = unhex(&stored.key)?;
    let [x, y, w, h] = stored.rect;
    let text = Text {
        rect: Rect { x, y, w, h },
        lines: stored.lines,
        capacity: stored.capacity,
        overflow: stored.overflow,
        font_scale: stored.font_scale,
        autofit: autofit_of(&stored.autofit)?,
        fitting_size: stored.fitting_size,
        fonts: stored.fonts,
        pitches: stored.pitches,
        runs: Vec::new(),
        anchor: None,
        named_lines: Vec::new(),
        key,
    };
    let rows = stored
        .rows
        .into_iter()
        .map(from_row)
        .collect::<Option<Vec<_>>>()?;
    let installed = InstalledRecord {
        used: stored
            .installed_used
            .into_iter()
            .map(from_row)
            .collect::<Option<Vec<_>>>()?,
        asked: stored.installed_asked.into_iter().collect(),
        named: stored.installed_named.into_iter().collect(),
    };
    Some((
        key,
        MeasuredText::stored(text, rows, installed, stored.named),
    ))
}

fn to_row(row: &FontSubstitution) -> StoredRow {
    StoredRow {
        requested: row.requested.clone(),
        step: row.step.wire_name().to_string(),
        used: row.used.clone(),
        file: row.file.as_ref().map(hex),
    }
}

fn from_row(row: StoredRow) -> Option<FontSubstitution> {
    Some(FontSubstitution {
        requested: row.requested,
        step: FontStep::from_wire_name(&row.step)?,
        used: row.used,
        file: match row.file {
            Some(file) => Some(unhex(&file)?),
            None => None,
        },
    })
}

fn autofit_name(autofit: Autofit) -> &'static str {
    match autofit {
        Autofit::None => "none",
        Autofit::Shrink => "shrink",
        Autofit::Resize => "resize",
    }
}

fn autofit_of(name: &str) -> Option<Autofit> {
    [Autofit::None, Autofit::Shrink, Autofit::Resize]
        .into_iter()
        .find(|a| autofit_name(*a) == name)
}

fn hex(bytes: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn unhex(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    let mut out = [0_u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}
