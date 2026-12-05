//! `typeslides lsp`: the language server over standard input and output
//! (`typeslides_lsp`), reading decks from disk and drawing slides for
//! `typeslides/render`.

use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use lsp_server::Connection;
use typecore_doc::Built;
use typecore_doc::DocumentFaces;
use typecore_doc::Files;
use typecore_font::{AppFonts, CjkPlatform, default_font_mapping};
use typecore_lsp::{Host, Options, RenderFormat};
use typeslides_doc::read_deck_path;
use typeslides_doc::{DeckModel, ENTRY, read_folder, text_resolver_with};
use typeslides_lsp::serve;
use typeslides_render::{RenderOptions, TextFonts, render_slide};

use crate::fonts::app_fonts;
use crate::render::{Format, encode};

/// The decks on disk, with text drawn in the app font set.
struct Disk {
    fonts: Option<Arc<AppFonts>>,
}

impl Host for Disk {
    fn document_root(&self, file: &Path) -> Option<PathBuf> {
        file.ancestors()
            .skip(1)
            .find(|dir| dir.join(ENTRY).is_file())
            .map(Path::to_path_buf)
    }

    fn read_document(&self, root: &Path) -> io::Result<Files> {
        read_folder(root)
    }

    fn read_file(&self, root: &Path, path: &str) -> io::Result<Option<Vec<u8>>> {
        match read_deck_path(root, path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn render(
        &self,
        built: &Built,
        files: &Files,
        faces: &mut DocumentFaces,
        slide: usize,
        format: RenderFormat,
        scale: f64,
    ) -> Result<Vec<u8>, String> {
        let deck_model = DeckModel::of(built);
        let deck = &deck_model.deck;
        let resolver = match self.fonts.as_ref() {
            Some(app) => {
                Some(text_resolver_with(deck, files, app, faces).map_err(|e| e.to_string())?)
            }
            None => None,
        };
        let mapping = default_font_mapping();
        let options = RenderOptions {
            text: resolver.as_deref().map(|resolver| TextFonts {
                resolver,
                mapping: &mapping,
                platform: CjkPlatform::MacOs,
            }),
            ..RenderOptions::default()
        };
        let rendered = render_slide(deck, slide, &options).map_err(|e| e.to_string())?;
        let format = match format {
            RenderFormat::Png => Format::Png,
            RenderFormat::Svg => Format::Svg,
        };
        encode(&rendered, format, scale)
    }
}

/// `typeslides lsp`.
pub fn lsp(args: &[String]) -> ExitCode {
    if let Some(extra) = args.first() {
        eprintln!("typeslides lsp: takes no arguments, not {extra:?}");
        return ExitCode::from(2);
    }
    let fonts = match app_fonts("lsp") {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let (connection, threads) = Connection::stdio();
    let host = Arc::new(Disk {
        fonts: fonts.clone(),
    });
    let options = Options {
        fonts,
        ..Options::default()
    };
    let served = serve(&connection, host, options);
    drop(connection);
    let joined = threads.join();
    match (served, joined) {
        (Ok(()), Ok(())) => ExitCode::SUCCESS,
        (Err(e), _) => {
            eprintln!("typeslides lsp: {e}");
            ExitCode::FAILURE
        }
        (_, Err(e)) => {
            eprintln!("typeslides lsp: {e}");
            ExitCode::FAILURE
        }
    }
}
