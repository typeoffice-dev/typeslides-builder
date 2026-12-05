//! The extended chart elements PowerPoint writes with a `val` attribute where the schema
//! gives text (`testing/powerpoint-probes/chartex-simple-forms`): importing the corpus decks
//! makes each a prop rather than a preserved fragment, and exporting writes the `val` form.

use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;

use typeslides_doc::{export_pptx, import_pptx};

const ELEMENTS: [&str; 3] = ["cx:binSize", "cx:binCount", "cx:axisId"];

fn deck(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/first-product")
        .join(name);
    fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Every `<qname .../>` and `<qname>...</qname>` in the extended chart parts of `pptx`, as
/// written, sorted: part names are renumbered on export, so parts are not matched by name.
fn written_elements(pptx: &[u8]) -> Vec<String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(pptx)).unwrap();
    let mut names: Vec<String> = archive
        .file_names()
        .map(|n| n.unwrap().into_owned())
        .filter(|n| n.starts_with("ppt/charts/chartEx") && n.ends_with(".xml"))
        .collect();
    names.sort();
    let mut out = Vec::new();
    for name in names {
        let mut text = String::new();
        archive
            .by_name(&name)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        for qname in ELEMENTS {
            let open = format!("<{qname}");
            for (at, _) in text.match_indices(&open) {
                let rest = &text[at..];
                let after = rest.as_bytes()[open.len()];
                if after != b' ' && after != b'/' && after != b'>' {
                    continue;
                }
                let close = format!("</{qname}>");
                let end = match (rest.find("/>"), rest.find('>')) {
                    (Some(s), Some(g)) if s + 1 == g => g + 1,
                    _ => rest.find(&close).map(|c| c + close.len()).unwrap(),
                };
                out.push(rest[..end].to_owned());
            }
        }
    }
    out.sort();
    out
}

#[test]
fn histogram_and_pareto_bins_and_axis_ids_import_as_props_and_export_with_val() {
    for name in ["chartex-histogram.pptx", "chartex-pareto.pptx"] {
        let source = deck(name);
        let expected = written_elements(&source);
        assert!(!expected.is_empty(), "{name}: no element to check");
        assert!(
            expected.iter().all(|e| e.contains(" val=\"")),
            "{name}: {expected:?}"
        );

        let imported = import_pptx(&source).unwrap();
        let preserved: Vec<&String> = imported
            .files
            .iter()
            .filter(|(path, xml)| {
                path.starts_with("preserved/") && {
                    let xml = String::from_utf8_lossy(xml);
                    ELEMENTS.iter().any(|q| xml.contains(&format!("<{q}")))
                }
            })
            .map(|(path, _)| path)
            .collect();
        assert!(preserved.is_empty(), "{name}: preserved {preserved:?}");
        let tsx: String = imported
            .files
            .iter()
            .filter(|(path, _)| path.ends_with(".tsx"))
            .map(|(_, src)| String::from_utf8_lossy(src).into_owned())
            .collect();
        for qname in ELEMENTS {
            let prop = &qname["cx:".len()..];
            if expected
                .iter()
                .any(|e| e.starts_with(&format!("<{qname} ")))
            {
                assert!(
                    tsx.contains(&format!("{prop}: ")),
                    "{name}: no {prop} prop in the TSX"
                );
            }
        }

        let exported = export_pptx(&imported.files, "deck.tsx", None).unwrap();
        let written = written_elements(&exported);
        assert_eq!(written, expected, "{name}");
    }
}
