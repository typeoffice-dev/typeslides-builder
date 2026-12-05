//! Hashes every pipeline stage's output for one input, so the same inputs can be
//! compared across macOS, Windows, Linux and wasm.
//!
//! Each stage the pipeline has is one entry: `pptx-roundtrip` is the package read
//! into the model and written back; for a deck folder, `tsx-modules` is its sources
//! transformed, `tsx-tree` the tree the entry evaluates to, `tsx-deck` the deck model
//! built from it (not the site indexes, layout plan or diagnostics the build carries) and
//! `tsx-pptx` the package written. Every deck is then drawn slide by slide:
//! `render-display-list` is the display lists (their `Debug` form, which the toolchain
//! `rust-toolchain.toml` pins prints the same everywhere), `render-svg` the SVG
//! documents, `render-raster` the raster backend's premultiplied RGBA at scale 1 and
//! `render-pdf` the PDF of all of them (without its producer and its byte offsets, `src/pdf.rs`), and `edit-shape` the point editing answers and the
//! shape merges of the drawn elements as exact bits; a deck with timing or a transition adds the
//! `playback-*` stages of the show's pictures at fixed positions (`src/playback.rs`). `render-fonts` says whether the app font set
//! was given; without it no text is drawn. A stage added to the pipeline adds its entry
//! here, and every platform must give the same hash for it.

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};
use std::sync::Arc;

use sha2::{Digest, Sha256};
use typecore_doc::Files;
use typecore_font::{AppFonts, CjkPlatform, default_font_mapping};
use typeslides_model::deck::Deck;
use typecore_pdf::{PdfOptions, PdfPage};
use typeslides_registry::Built;
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::Registry;
use typeslides_render::boxes::edit::ElementGeometry;
use typeslides_render::{RenderOptions, TextFonts, render_slide, slide_fragment};
use typecore_model::geometry::{MergeOp, merge};
use typeslides_doc::{DeckModel, ENTRY, KEPT_HIDDEN_FILES, build, evaluate, text_resolver};

pub mod pdf;
pub mod playback;

/// `(stage, hash)` pairs for one deck, in a fixed order, its slides drawn in `fonts`.
pub fn hashes(deck: &[u8], fonts: Option<&Arc<AppFonts>>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    match typeslides_pptx::read(deck) {
        Ok(package) => {
            out.push((
                "pptx-findings".into(),
                hex(&Sha256::digest(
                    format!("{:?}", package.findings).as_bytes(),
                )),
            ));
            match typeslides_pptx::write(&package) {
                Ok(bytes) => out.push(("pptx-roundtrip".into(), hex(&Sha256::digest(&bytes)))),
                Err(e) => out.push(("pptx-roundtrip".into(), format!("error: {e}"))),
            }
            match typeslides_pptx::disassemble(&package) {
                Ok(read) => out.extend(render_hashes(&read.deck, &Files::new(), fonts)),
                Err(e) => out.push(("render".into(), format!("error: {e}"))),
            }
        }
        Err(e) => out.push(("pptx-read".into(), format!("error: {e}"))),
    }
    out
}

/// `(stage, hash)` pairs for every slide of `deck` drawn, `files` being the deck
/// folder's (a deck read from a package has none): its display lists, SVG documents,
/// premultiplied RGBA and PDF, each stage one hash over the slides in order.
pub fn render_hashes(
    deck: &Deck,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
) -> Vec<(String, String)> {
    let mut out = vec![(
        "render-fonts".to_owned(),
        if fonts.is_some() {
            "app font set"
        } else {
            "none"
        }
        .to_owned(),
    )];
    let resolver = match fonts
        .map(|app| text_resolver(deck, files, app))
        .transpose()
    {
        Ok(r) => r,
        Err(e) => {
            out.push(("render".into(), format!("error: {e}")));
            return out;
        }
    };
    let mapping = default_font_mapping();
    let options = RenderOptions {
        text: resolver.as_deref().map(|resolver| TextFonts {
            resolver,
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        edit_geometry: true,
        ..RenderOptions::default()
    };
    let mut lists = Sha256::new();
    let mut svg = Sha256::new();
    let mut raster = Sha256::new();
    let mut edit = Sha256::new();
    let mut slides = Vec::new();
    for index in 0..deck.slides.len() {
        let rendered = match render_slide(deck, index, &options) {
            Ok(r) => r,
            Err(e) => {
                out.push(("render".into(), format!("error: slide {}: {e}", index + 1)));
                return out;
            }
        };
        let faces = rendered.faces.as_slice();
        let _ = write!(HashWriter(&mut lists), "{:?}", rendered.list);
        match typecore_svg::write_svg(&rendered.list, faces, &slide_fragment) {
            Ok(doc) => svg.update(doc.as_bytes()),
            Err(e) => svg.update(format!("error: {e}").as_bytes()),
        }
        match typecore_raster::render(&rendered.list, faces, 1.0) {
            Ok(pixels) => raster.update(pixels.premultiplied()),
            Err(e) => raster.update(format!("error: {e}").as_bytes()),
        }
        edit_shape_bits(&rendered.elements, &mut edit);
        slides.push(rendered);
    }
    let pages: Vec<PdfPage<'_>> = slides
        .iter()
        .map(|r| PdfPage::new(&r.list, r.faces.as_slice()))
        .collect();
    let pdf = match typecore_pdf::export(&pages, &PdfOptions::default()) {
        Ok(doc) => hex(&Sha256::digest(pdf::drawing_bytes(&doc.pdf))),
        Err(e) => format!("error: {e}"),
    };
    out.push(("render-display-list".into(), hex(&lists.finalize())));
    out.push(("render-svg".into(), hex(&svg.finalize())));
    out.push(("render-raster".into(), hex(&raster.finalize())));
    out.push(("render-pdf".into(), pdf));
    out.push(("edit-shape".into(), hex(&edit.finalize())));
    if playback::has_playback(deck) {
        out.extend(playback::hashes(deck, &slides, &options));
    }
    out
}

/// Hashes the shape editing answers of a slide's elements as exact bits: every vertex and handle
/// each geometry shows for point editing, and the union and the fragments of each element with
/// the next one that also has a geometry.
fn edit_shape_bits(elements: &[ElementGeometry], h: &mut Sha256) {
    let mut put = |v: f64| h.update(v.to_bits().to_le_bytes());
    let shaped: Vec<&ElementGeometry> =
        elements.iter().filter(|e| e.definition.is_some()).collect();
    for e in &shaped {
        for n in e.edit_path().map(|p| p.nodes()).unwrap_or_default() {
            for (x, y) in [Some(n.point), n.before, n.after].into_iter().flatten() {
                put(x);
                put(y);
            }
        }
    }
    for pair in shaped.windows(2) {
        let shapes = [pair[0].merge_contours(), pair[1].merge_contours()];
        if shapes.iter().any(Vec::is_empty) {
            continue;
        }
        for op in [MergeOp::Union, MergeOp::Fragment] {
            for m in merge(&shapes, op).unwrap_or_default() {
                for v in [m.x, m.y, m.path.width, m.path.height] {
                    put(v);
                }
                for n in m.path.nodes() {
                    for (x, y) in [Some(n.point), n.before, n.after].into_iter().flatten() {
                        put(x);
                        put(y);
                    }
                }
            }
        }
    }
}

/// A hasher written to as text, so a value's `Debug` form is hashed without being held.
pub(crate) struct HashWriter<'a>(pub(crate) &'a mut Sha256);

impl fmt::Write for HashWriter<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.0.update(s.as_bytes());
        Ok(())
    }
}

/// The `tsx-deck` hash of a build: the deck model it made, which is what the deck is and what
/// every drawn stage reads. The build's derived lookup structures (`Built::sites`), its layout
/// plan and its diagnostics are not hashed, so an internal index or counter that changes
/// without changing the deck leaves the hash alone.
pub fn tsx_deck_hash(built: &Built) -> String {
    hex(&Sha256::digest(format!("{:?}", built.deck).as_bytes()))
}

/// `(stage, hash)` pairs for a deck folder's files, by deck-relative path, its slides
/// laid out and drawn in `fonts`.
pub fn source_hashes(
    files: &BTreeMap<String, Vec<u8>>,
    fonts: Option<&Arc<AppFonts>>,
) -> Vec<(String, String)> {
    let hash = |s: &[u8]| hex(&Sha256::digest(s));
    let mut out = Vec::new();
    let mut modules = String::new();
    let is_module = |p: &str| {
        [".tsx", ".ts", ".jsx", ".js"]
            .iter()
            .any(|e| p.ends_with(e))
            && !p.ends_with(".d.ts")
    };
    for (path, bytes) in files.iter().filter(|(p, _)| is_module(p)) {
        let text = String::from_utf8_lossy(bytes);
        match typeslides_author::transform(path, &text) {
            Ok(js) => modules.push_str(&format!("{path}\n{js}\n")),
            Err(e) => {
                for d in e {
                    modules.push_str(&format!("{path}\nerror: {d}\n"));
                }
            }
        }
    }
    out.push(("tsx-modules".into(), hash(modules.as_bytes())));
    match evaluate(files, ENTRY) {
        Ok(evaluated) => {
            let tree = evaluated.root;
            out.push(("tsx-tree".into(), hash(format!("{tree:?}").as_bytes())));
            match typeslides_registry::build_deck(
                &Registry::new(&PRESENTATION_COMPONENTS),
                &tree,
                files,
            ) {
                Ok(built) => {
                    out.push(("tsx-deck".into(), tsx_deck_hash(&built)));
                    let bytes = typeslides_pptx::assemble(&built.deck)
                        .map_err(|e| e.to_string())
                        .and_then(|p| typeslides_pptx::write(&p).map_err(|e| e.to_string()));
                    match bytes {
                        Ok(b) => out.push(("tsx-pptx".into(), hash(&b))),
                        Err(e) => out.push(("tsx-pptx".into(), format!("error: {e}"))),
                    }
                }
                Err(findings) => out.push(("tsx-deck".into(), format!("error: {findings:?}"))),
            }
        }
        Err(e) => out.push(("tsx-tree".into(), format!("error: {e}"))),
    }
    match build(files, ENTRY, fonts) {
        Ok(built) => out.extend(render_hashes(&DeckModel::of(&built).deck, files, fonts)),
        Err(e) => out.push(("render".into(), format!("error: {e}"))),
    }
    out
}

/// The JSON object `{"stage": "hash", ...}` for a deck folder whose files come as the
/// JSON object `{"path": "base64 of the bytes", ...}`.
pub fn source_hashes_json(files_json: &str, fonts: Option<&Arc<AppFonts>>) -> String {
    use base64::Engine as _;
    let decoded = serde_json::from_str::<BTreeMap<String, String>>(files_json)
        .map_err(|e| e.to_string())
        .and_then(|m| {
            m.into_iter()
                .map(|(k, v)| {
                    base64::engine::general_purpose::STANDARD
                        .decode(v)
                        .map(|b| (k, b))
                        .map_err(|e| e.to_string())
                })
                .collect::<Result<BTreeMap<_, _>, _>>()
        });
    let fields: Vec<String> = match decoded {
        Ok(files) => source_hashes(&files, fonts)
            .into_iter()
            .map(|(k, v)| format!("{k:?}: {v:?}"))
            .collect(),
        Err(e) => vec![format!("\"sources\": {:?}", format!("error: {e}"))],
    };
    format!("{{{}}}", fields.join(", "))
}

/// The hidden files a deck folder's reading keeps, as a JSON list of deck paths, for a host
/// that hands a folder's files over itself.
pub fn kept_hidden_files_json() -> String {
    serde_json::to_string(&KEPT_HIDDEN_FILES).unwrap_or_else(|_| "[]".to_string())
}

/// The JSON object `{"stage": "hash", ...}` for one deck.
pub fn hashes_json(deck: &[u8], fonts: Option<&Arc<AppFonts>>) -> String {
    let fields: Vec<String> = hashes(deck, fonts)
        .into_iter()
        .map(|(k, v)| format!("{k:?}: {v:?}"))
        .collect();
    format!("{{{}}}", fields.join(", "))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
