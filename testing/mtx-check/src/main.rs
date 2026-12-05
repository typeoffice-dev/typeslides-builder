//! Decodes every MicroType Express compressed face embedded in the decks named on the
//! command line and counts the faces that fail.
//!
//! A part counts when it is an Embedded OpenType container (`ppt/fonts/*.fntdata` with
//! the EOT magic) whose flags set `TTCOMPRESSED`. Each is decoded through
//! `typecore_font::embedded::embedded_face_bytes` and parsed with `ttf_parser`; the
//! tool prints one line per part and the totals. With `--chars` first, each line also names the
//! characters outside printable ASCII the decoded face maps. It reads the decks and writes
//! nothing.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use typecore_font::embedded::embedded_face_bytes;
use ttf_parser::Face;
use zip::ZipArchive;

const EOT_MAGIC: u16 = 0x504C;
const EOT_OFFSET_FLAGS: usize = 12;
const EOT_OFFSET_MAGIC: usize = 34;
const EOT_FLAG_TT_COMPRESSED: u32 = 0x0000_0004;

#[derive(Default)]
struct Totals {
    decoded: usize,
    failed: usize,
}

fn main() -> ExitCode {
    let mut paths: Vec<String> = std::env::args().skip(1).collect();
    let chars = paths.first().is_some_and(|a| a == "--chars");
    if chars {
        paths.remove(0);
    }
    if paths.is_empty() {
        eprintln!("usage: typeslides-mtx-check [--chars] <deck.pptx>...");
        return ExitCode::from(2);
    }
    let mut totals = Totals::default();
    let mut unreadable = 0usize;
    for path in &paths {
        if let Err(e) = check_deck(Path::new(path), chars, &mut totals) {
            eprintln!("{path}: {e}");
            unreadable += 1;
        }
    }
    println!("decoded {}, failed {}", totals.decoded, totals.failed);
    if totals.failed > 0 || unreadable > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// Checks every compressed face part of the deck at `path`, adding to `totals`; with `chars`,
/// names the characters beyond printable ASCII each face maps.
fn check_deck(path: &Path, chars: bool, totals: &mut Totals) -> Result<(), String> {
    let file = File::open(path).map_err(|e| format!("cannot open: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("not a zip package: {e}"))?;
    let mut names = Vec::new();
    for name in archive.file_names() {
        let name = name.map_err(|e| format!("a part name: {e}"))?;
        if name.starts_with("ppt/fonts/") && name.ends_with(".fntdata") {
            names.push(name.into_owned());
        }
    }
    names.sort();
    for name in names {
        let mut bytes = Vec::new();
        archive
            .by_name(&name)
            .map_err(|e| format!("{name}: {e}"))?
            .read_to_end(&mut bytes)
            .map_err(|e| format!("{name}: {e}"))?;
        if !is_compressed_eot(&bytes) {
            continue;
        }
        match decode(&bytes, &name) {
            Ok((glyphs, mapped)) => {
                if chars {
                    let beyond: String = mapped.iter().filter(|c| !(' '..='~').contains(*c)).collect();
                    println!("ok {name} glyphs={glyphs} mapped={} beyond={beyond}", mapped.len());
                } else {
                    println!("ok {name} glyphs={glyphs}");
                }
                totals.decoded += 1;
            }
            Err(e) => {
                println!("FAIL {name}: {e}");
                totals.failed += 1;
            }
        }
    }
    Ok(())
}

/// Whether `bytes` is an Embedded OpenType container whose flags set `TTCOMPRESSED`.
fn is_compressed_eot(bytes: &[u8]) -> bool {
    let magic = bytes
        .get(EOT_OFFSET_MAGIC..EOT_OFFSET_MAGIC + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]));
    let flags = bytes
        .get(EOT_OFFSET_FLAGS..EOT_OFFSET_FLAGS + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    magic == Some(EOT_MAGIC) && flags.is_some_and(|f| f & EOT_FLAG_TT_COMPRESSED != 0)
}

/// The glyph count of the face the part `bytes` decodes to, and the characters its Unicode
/// character maps map, in order.
fn decode(bytes: &[u8], name: &str) -> Result<(u16, Vec<char>), String> {
    let sfnt = embedded_face_bytes(bytes, name).map_err(|e| e.to_string())?;
    let face =
        Face::parse(&sfnt, 0).map_err(|e| format!("the decoded face does not parse: {e}"))?;
    let mut mapped = BTreeSet::new();
    if let Some(cmap) = face.tables().cmap {
        for sub in cmap.subtables.into_iter().filter(|s| s.is_unicode()) {
            sub.codepoints(|c| {
                if let Some(ch) = char::from_u32(c) {
                    mapped.insert(ch);
                }
            });
        }
    }
    Ok((face.number_of_glyphs(), mapped.into_iter().collect()))
}
