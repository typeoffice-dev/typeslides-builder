//! The `render-pdf` hash follows what the PDF draws and not the workspace version its
//! `/Producer` names: a release bump, which lengthens the producer and shifts every byte offset
//! after it, leaves the hash; a page more or less moves it.

use std::path::Path;

use sha2::{Digest, Sha256};
use typeslides_consistency::pdf::drawing_bytes;
use typecore_pdf::{PdfOptions, PdfPage};
use typeslides_render::{RenderOptions, Rendered, render_slide};

/// The slides of a recorded deck drawn without fonts, which a PDF needs none of here.
fn slides() -> Vec<Rendered> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("decks/inset-stroke.pptx");
    let bytes = std::fs::read(path).expect("the deck reads");
    let package = typeslides_pptx::read(&bytes).expect("the package reads");
    let deck = typeslides_pptx::disassemble(&package)
        .expect("the deck disassembles")
        .deck;
    (0..deck.slides.len())
        .map(|i| render_slide(&deck, i, &RenderOptions::default()).expect("the slide draws"))
        .collect()
}

fn export(slides: &[Rendered]) -> Vec<u8> {
    let pages: Vec<PdfPage<'_>> = slides
        .iter()
        .map(|r| PdfPage::new(&r.list, r.faces.as_slice()))
        .collect();
    typecore_pdf::export(&pages, &PdfOptions::default())
        .expect("the PDF writes")
        .pdf
}

fn hash(pdf: &[u8]) -> Vec<u8> {
    Sha256::digest(drawing_bytes(pdf)).to_vec()
}

/// `pdf` as a build of another version writes it: `suffix` appended to the producer's version,
/// every cross-reference offset past it and `startxref` moved by the added length.
fn bumped(pdf: &[u8], suffix: &str) -> Vec<u8> {
    let find = |hay: &[u8], needle: &[u8]| hay.windows(needle.len()).position(|w| w == needle);
    let at = find(pdf, b"/Producer (typecore-pdf ").expect("the producer is written");
    let close = at + find(&pdf[at..], b")").expect("the producer string ends");
    let xref = pdf
        .windows(6)
        .rposition(|w| w == b"\nxref\n")
        .expect("a cross-reference table");
    assert!(
        xref > close,
        "the info dictionary is written before the table"
    );
    let shift = suffix.len();
    let mut out = Vec::with_capacity(pdf.len() + shift);
    out.extend_from_slice(&pdf[..close]);
    out.extend_from_slice(suffix.as_bytes());
    out.extend_from_slice(&pdf[close..xref]);
    // The table and the trailer are ASCII.
    let tail = std::str::from_utf8(&pdf[xref..]).expect("the table is text");
    let mut after_startxref = false;
    for line in tail.split_inclusive('\n') {
        let body = line.trim_end_matches('\n');
        let entry = body.len() == 18 && body.as_bytes()[10] == b' ' && body.ends_with(" n");
        if entry && let Ok(offset) = body[..10].parse::<usize>() {
            let offset = if offset > close {
                offset + shift
            } else {
                offset
            };
            out.extend_from_slice(format!("{offset:010}{}\n", &body[10..]).as_bytes());
        } else if after_startxref && let Ok(offset) = body.parse::<usize>() {
            out.extend_from_slice(format!("{}\n", offset + shift).as_bytes());
            after_startxref = false;
        } else {
            after_startxref = body == "startxref";
            out.extend_from_slice(line.as_bytes());
        }
    }
    out
}

#[test]
fn a_version_bump_leaves_the_hash() {
    let pdf = export(&slides());
    let other = bumped(&pdf, "-rc.12");
    assert_ne!(pdf, other, "the bumped file differs in its bytes");
    let tail = |p: &[u8]| {
        p[p.windows(9)
            .rposition(|w| w == b"startxref")
            .expect("startxref")..]
            .to_vec()
    };
    assert_ne!(
        tail(&pdf),
        tail(&other),
        "the bump moves the startxref offset"
    );
    assert_eq!(hash(&pdf), hash(&other));
}

#[test]
fn a_drawing_change_moves_the_hash() {
    let slides = slides();
    assert!(slides.len() > 1, "the deck has a slide to leave out");
    let all = export(&slides);
    let fewer = export(&slides[..slides.len() - 1]);
    assert_ne!(hash(&all), hash(&fewer));
}
