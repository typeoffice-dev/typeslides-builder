//! An imported chart keeps its workbook as read, and writing it checks that the chart's cell
//! references lie in that workbook: the feature deck's charts read back write with no finding,
//! and a reference moved past the workbook's cells is a finding of the written package.
//!
//! A package as read gets the same check for its extended charts, whose formulas are `cx:f`:
//! the corpus decks of extended charts report nothing.

#[path = "../../../testing/feature-deck/slides.rs"]
mod feature_deck;

use std::fs;
use std::path::{Path, PathBuf};

use typecore_model::relationship::{RelKind, RelTarget};
use typecore_model::schema::c;
use typecore_package::DrawingRoot;
use typeslides_pptx::{Checked, Content, Root, assemble, check, disassemble, read};

/// Every `chartex-*.pptx` under `dir`, in path order.
fn extended_chart_decks(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            extended_chart_decks(&path, out);
        } else if path.extension().is_some_and(|e| e == "pptx")
            && path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("chartex-"))
        {
            out.push(path);
        }
    }
    out.sort();
}

#[test]
fn the_corpus_decks_of_extended_charts_report_nothing() {
    let mut decks = Vec::new();
    extended_chart_decks(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/decks"),
        &mut decks,
    );
    assert!(!decks.is_empty(), "no extended chart deck in the corpus");
    for deck in decks {
        let package = read(&fs::read(&deck).unwrap()).unwrap();
        // A deck whose extended charts were kept as bytes would report nothing for want of
        // a typed part.
        let typed = package
            .parts
            .iter()
            .filter(|p| {
                matches!(
                    &p.content,
                    Content::Typed {
                        root: Root::Drawing(DrawingRoot::ExtendedChart(_)),
                        ..
                    }
                )
            })
            .count();
        assert!(typed > 0, "{}: no typed extended chart", deck.display());
        assert_eq!(check(&package), Checked::default(), "{}", deck.display());
    }
}

#[test]
fn a_reference_outside_the_kept_workbook_is_a_finding_of_the_written_package() {
    let package =
        read(&fs::read(feature_deck::deck_path(env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    let mut deck = disassemble(&package).unwrap().deck;
    let written = assemble(&deck).unwrap();
    assert!(written.findings.is_empty(), "{:?}", written.findings);

    // The first chart whose workbook is a file of the deck, with its first reference moved
    // far past the workbook's cells.
    let i = deck
        .charts
        .iter()
        .position(|chart| {
            chart
                .rels
                .iter()
                .any(|r| r.kind == RelKind::Package && matches!(r.target, RelTarget::Asset(_)))
        })
        .expect("a chart with its workbook");
    let xml = typecore_ooxml::write_fragment(&deck.charts[i].chart, "c:chartSpace");
    let start = xml.find("<c:f>").expect("a reference") + "<c:f>".len();
    let end = start + xml[start..].find("</c:f>").unwrap();
    let formula = xml[start..end].to_owned();
    let (sheet, _) = formula.rsplit_once('!').unwrap();
    let moved = format!("{sheet}!$ZZ$9000");
    let edited = format!("{}{moved}{}", &xml[..start], &xml[end..]);
    deck.charts[i].chart = typeslides_model::read_part::<c::ChartSpace>(edited.as_bytes()).unwrap();

    let written = assemble(&deck).unwrap();
    assert_eq!(written.findings.len(), 1, "{:?}", written.findings);
    assert!(
        written.findings[0].part.starts_with("ppt/charts/chart"),
        "{:?}",
        written.findings
    );
    assert!(
        written.findings[0]
            .message
            .starts_with(&format!("{moved}: it lies outside the cells of sheet")),
        "{:?}",
        written.findings
    );
}
