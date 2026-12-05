//! Usage: consistency <deck-list.txt> <out.json>
//! Writes `{"deck": {"stage": "hash"}}` for every deck listed, one per line: a `.pptx`
//! file, or a deck folder of TSX sources. Text is measured and drawn in the app font
//! set in `$TYPECORE_FONTS` (TypeCORE's `scripts/fetch-fonts.py`); without it no text is drawn
//! and the `render-fonts` stage says so. A folder that is missing or reads no face stops the
//! tool at startup with the first file that did not read (exit 2), before the list is read.

use std::process::ExitCode;
use std::sync::Arc;

use typecore_font::{AppFonts, DirectorySource};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [list, out] = args.as_slice() else {
        eprintln!("usage: consistency <deck-list.txt> <out.json>");
        return ExitCode::from(2);
    };
    let fonts = match typecore_font::env::FONTS.get() {
        Some(dir) => match AppFonts::checked(DirectorySource::new(dir)) {
            Ok(f) => Some(Arc::new(f)),
            Err(e) => {
                eprintln!("$TYPECORE_FONTS: {e}");
                return ExitCode::from(2);
            }
        },
        None => None,
    };
    let Ok(text) = std::fs::read_to_string(list) else {
        eprintln!("cannot read {list}");
        return ExitCode::from(2);
    };
    let mut entries = Vec::new();
    for path in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        // A folder is a deck's sources; a file is a package.
        if std::path::Path::new(path).is_dir() {
            match typeslides_doc::read_folder(std::path::Path::new(path)) {
                Ok(sources) => {
                    let fields: Vec<String> =
                        typeslides_consistency::source_hashes(&sources, fonts.as_ref())
                            .into_iter()
                            .map(|(k, v)| format!("{k:?}: {v:?}"))
                            .collect();
                    entries.push(format!("{:?}: {{{}}}", deck_key(path), fields.join(", ")));
                }
                Err(e) => {
                    eprintln!("{path}: {e}");
                    return ExitCode::from(2);
                }
            }
            continue;
        }
        match std::fs::read(path) {
            Ok(bytes) => entries.push(format!(
                "{:?}: {}",
                deck_key(path),
                typeslides_consistency::hashes_json(&bytes, fonts.as_ref())
            )),
            Err(e) => {
                eprintln!("{path}: {e}");
                return ExitCode::from(2);
            }
        }
    }
    if let Err(e) = std::fs::write(out, format!("{{\n{}\n}}\n", entries.join(",\n"))) {
        eprintln!("{out}: {e}");
        return ExitCode::from(2);
    }
    println!("{} deck(s) hashed into {out}", entries.len());
    ExitCode::SUCCESS
}

/// The deck's path with platform separators made `/`, so keys match across platforms.
fn deck_key(path: &str) -> String {
    path.replace('\\', "/")
}
