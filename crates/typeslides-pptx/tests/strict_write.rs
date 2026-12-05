//! A deck read from a Strict package is written Strict: every namespace and relationship type
//! of an area with a Strict form takes it, percentages are stated as the Strict schemas require,
//! and reading the Strict copy back gives the deck the transitional copy gives.

use std::fs;
use std::path::Path;

use typeslides_pptx::{Content, assemble, disassemble, read, write};

fn corpus(path: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/corpus/decks")
            .join(path),
    )
    .expect("the corpus deck")
}

fn xml_parts(package: &[u8]) -> Vec<(String, String)> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(package)).unwrap();
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().to_string();
        if name.ends_with(".xml") || name.ends_with(".rels") {
            let mut s = String::new();
            std::io::Read::read_to_string(&mut f, &mut s).unwrap();
            out.push((name, s));
        }
    }
    out
}

#[test]
fn a_strict_deck_writes_strict_and_reads_back_as_the_same_deck() {
    for deck in [
        "libreoffice/bullet-indent.pptx",
        "poi/bug60993.pptx",
        "libreoffice/tablescale.pptx",
    ] {
        let bytes = corpus(deck);
        let mut back = disassemble(&read(&bytes).unwrap()).unwrap();
        let transitional = write(&assemble(&back.deck).unwrap()).unwrap();
        back.deck.strict = true;
        let strict = write(&assemble(&back.deck).unwrap()).unwrap();
        for (name, text) in xml_parts(&strict) {
            for area in [
                "drawingml",
                "presentationml",
                "officeDocument/2006/relationships",
            ] {
                assert!(
                    !text.contains(&format!("http://schemas.openxmlformats.org/{area}")),
                    "{deck} {name} keeps a transitional {area} name"
                );
            }
        }
        assert!(
            xml_parts(&strict)
                .iter()
                .any(|(_, t)| t.contains("http://purl.oclc.org/ooxml/presentationml/main")),
            "{deck}"
        );
        let reread = disassemble(&read(&strict).unwrap()).unwrap();
        assert!(reread.deck.strict, "{deck}");
        let mut again = reread.deck.clone();
        again.strict = false;
        let rewritten = write(&assemble(&again).unwrap()).unwrap();
        let parts = |p: &[u8]| -> Vec<(String, Vec<u8>)> {
            read(p)
                .unwrap()
                .parts
                .into_iter()
                .map(|part| {
                    let bytes = match part.content {
                        Content::Xml(b) | Content::Binary(b) => b,
                        Content::Typed { root, .. } => root.write().into_bytes(),
                    };
                    (part.name, bytes)
                })
                .collect()
        };
        let (a, b) = (parts(&rewritten), parts(&transitional));
        let differing: Vec<String> = a
            .iter()
            .zip(&b)
            .filter(|(x, y)| x != y)
            .map(|((n, x), (_, y))| {
                let at = x.iter().zip(y).position(|(p, q)| p != q).unwrap_or(0);
                let show = |v: &[u8]| {
                    String::from_utf8_lossy(&v[at.saturating_sub(80)..(at + 80).min(v.len())])
                        .into_owned()
                };
                format!("{n}: {} | {}", show(x), show(y))
            })
            .collect();
        assert!(
            a.len() == b.len() && differing.is_empty(),
            "{deck}: the Strict copy reads back as another deck: {differing:?}"
        );
    }
}
