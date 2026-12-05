//! Usage: measure_import <deck.pptx>...
//!
//! Imports each deck as a viewing session does (the literal form, binary files left in the
//! package: `import_pptx_deferred`), builds it, and imports it again as a session does when the
//! file changes. Prints, per deck, its size, the import and build times, the most bytes the
//! process held above what it held before the deck, and the time of the second import, one tab
//! separated line each. Natively the package is read from its file, as the desktop app reads
//! it; built for `wasm32-wasip1` it is read into memory first, as the web app holds it.
//! `testing/large-decks/measure.sh` runs it both ways.

use std::time::Instant;

use typecore_alloc_count::{Counting, bytes_alive, peak_bytes, reset_peak};
use typecore_package::ReadLimits;
use typecore_package::deferred::PackageOrigin;
use typeslides_doc::{ENTRY, ImportForm, ImportOptions, build, import_pptx_deferred};

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn origin(path: &str) -> Result<PackageOrigin, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        Ok(PackageOrigin::File(path.into()))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        Ok(PackageOrigin::Memory(bytes.into()))
    }
}

fn mb(bytes: usize) -> f64 {
    bytes as f64 / 1_000_000.0
}

fn measure(path: &str) -> Result<String, String> {
    let size = std::fs::metadata(path)
        .map_err(|e| format!("{path}: {e}"))?
        .len();
    let options = ImportOptions {
        form: ImportForm::Literal,
        limits: ReadLimits::default(),
        ..ImportOptions::default()
    };
    let before = bytes_alive();
    reset_peak();
    let start = Instant::now();
    let imported = import_pptx_deferred(origin(path)?, &options).map_err(|e| e.to_string())?;
    let import_ms = start.elapsed().as_secs_f64() * 1000.0;
    let start = Instant::now();
    let built = build(&imported.files, ENTRY, None).map_err(|e| e.to_string())?;
    let build_ms = start.elapsed().as_secs_f64() * 1000.0;
    let peak = peak_bytes().saturating_sub(before);
    drop(built);
    let start = Instant::now();
    let again = import_pptx_deferred(origin(path)?, &options).map_err(|e| e.to_string())?;
    let reimport_ms = start.elapsed().as_secs_f64() * 1000.0;
    drop(again);
    let name = path.rsplit('/').next().unwrap_or(path);
    Ok(format!(
        "{name}\t{:.2}\t{import_ms:.0}\t{build_ms:.0}\t{:.1}\t{reimport_ms:.0}",
        size as f64 / 1_000_000.0,
        mb(peak)
    ))
}

fn main() {
    println!("deck\tMB\timport ms\tbuild ms\tpeak MB\treimport ms");
    let mut failed = false;
    for path in std::env::args().skip(1) {
        match measure(&path) {
            Ok(line) => println!("{line}"),
            Err(e) => {
                eprintln!("{e}");
                failed = true;
            }
        }
    }
    if failed {
        std::process::exit(1);
    }
}
