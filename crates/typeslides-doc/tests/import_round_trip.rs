//! Every deck under `testing/fixtures` and `testing/corpus/decks`, and the feature deck with
//! its variant decks, imported as TSX and exported again: the TSX builds, and every part of the source package is either carried
//! into the exported package or named in the import's report (`findings`, `dropped`,
//! `problems` or `warnings`).
//! A part lost with nothing said is the defect this guards.
//!
//! A part is carried when the exported package holds a part of the same kind: a binary
//! part with the same bytes, an XML part of the same root (part names are renumbered on
//! export, so XML parts are counted per root rather than matched by name). Counting is an
//! approximation where a deck has several parts of one root and the report names one of
//! them: that one may stand for another that was lost.

use crate::feature_deck;
use crate::missing_target_cases::cases;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use typecore_model::schema::{a, a14};
use typeslides_doc::{export_pptx, import_pptx};
use typeslides_model::read_part;
use typeslides_model::schema::p;
use typeslides_pptx::{Content, Package};
use typeslides_registry::PRESENTATION_COMPONENTS;

/// The decks directly under `dir`, relative to the repository root, in name order.
fn decks(dir: &str) -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(dir);
    let mut out: Vec<PathBuf> = fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("{}: {e}", root.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "pptx"))
        .collect();
    out.sort();
    assert!(!out.is_empty(), "no deck under {dir}");
    out
}

/// What kind of part `content` is, for counting XML parts across renumbered names.
fn kind(content: &Content) -> String {
    match content {
        Content::Typed { root, .. } => root.qname().to_string(),
        Content::Xml(bytes) => {
            let text = String::from_utf8_lossy(bytes);
            let start = text
                .match_indices('<')
                .map(|(i, _)| &text[i + 1..])
                .find(|rest| !rest.starts_with('?') && !rest.starts_with('!'))
                .unwrap_or_default();
            let name: String = start
                .chars()
                .take_while(|c| !c.is_whitespace() && *c != '>' && *c != '/')
                .collect();
            name
        }
        Content::Binary(_) => "binary".into(),
    }
}

/// The parts that carry content: relationship parts and the content types part are the
/// package's structure, which the writer makes from the deck.
fn content_parts(package: &Package) -> Vec<(&str, &Content)> {
    package
        .parts
        .iter()
        .filter(|p| !p.name.ends_with(".rels") && p.name != "[Content_Types].xml")
        .map(|p| (p.name.as_str(), &p.content))
        .collect()
}

/// The source parts neither carried into `exported` nor named in `report`.
fn lost(source: &Package, exported: &Package, report: &[String]) -> Vec<String> {
    let named = |name: &str| report.iter().any(|line| line.contains(name));
    let out_parts = content_parts(exported);
    let mut out_counts: BTreeMap<String, usize> = BTreeMap::new();
    for (_, content) in &out_parts {
        *out_counts.entry(kind(content)).or_default() += 1;
    }
    let mut lost = Vec::new();
    let mut by_kind: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for (name, content) in content_parts(source) {
        match content {
            Content::Binary(bytes) => {
                let carried = out_parts
                    .iter()
                    .any(|(_, c)| matches!(c, Content::Binary(b) if b == bytes));
                if !carried && !named(name) {
                    lost.push(name.to_string());
                }
            }
            _ => by_kind.entry(kind(content)).or_default().push(name),
        }
    }
    for (k, names) in by_kind {
        let carried = out_counts.get(&k).copied().unwrap_or(0);
        let missing = names.len().saturating_sub(carried);
        let unnamed: Vec<&str> = names.iter().copied().filter(|n| !named(n)).collect();
        // The parts of this kind the report does not name are the ones that could be
        // missing unreported.
        if missing > names.len() - unnamed.len() {
            lost.push(format!("{missing} of {k}, among {}", unnamed.join(", ")));
        }
    }
    lost
}

/// Imports each deck under `dir`, exports the TSX again, and checks that it builds and
/// that no part was lost unreported.
fn round_trip(dir: &str) {
    round_trip_decks(decks(dir));
}

/// Imports each deck of `paths`, exports the TSX again, and checks that it builds and that
/// no part was lost unreported.
fn round_trip_decks(paths: Vec<PathBuf>) {
    let mut failures = Vec::new();
    for path in paths {
        let label = path.file_name().unwrap().to_string_lossy().into_owned();
        if let Err(failure) = round_trip_of(&fs::read(&path).unwrap()) {
            failures.push(format!("{label}: {failure}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Imports the deck `bytes` and exports the TSX again: what the import reports, or what is wrong
/// when the TSX does not build or a part was lost unreported.
fn round_trip_of(bytes: &[u8]) -> Result<Vec<String>, String> {
    let source = typeslides_pptx::read(bytes).unwrap();
    let imported = import_pptx(bytes).map_err(|e| format!("import: {e}"))?;
    let exported = export_pptx(&imported.files, "deck.tsx", None);
    let exported = exported.map_err(|e| format!("export: {e}"))?;
    let exported = typeslides_pptx::read(&exported).unwrap();
    let report: Vec<String> = imported
        .findings
        .iter()
        .chain(&imported.dropped)
        .chain(&imported.problems)
        .chain(&imported.warnings)
        .cloned()
        .collect();
    let lost = lost(&source, &exported, &report);
    match lost.is_empty() {
        true => Ok(report),
        false => Err(format!("lost unreported: {}", lost.join("; "))),
    }
}

#[test]
fn fixture_decks_round_trip_through_tsx() {
    round_trip("testing/fixtures");
}

#[test]
fn the_feature_deck_and_its_variants_round_trip_through_tsx() {
    let folder = feature_deck::folder(env!("CARGO_MANIFEST_DIR"));
    let mut paths = vec![folder.join("feature-deck.pptx")];
    for variant in ["kinsoku-standard", "no-default-text-style"] {
        paths.push(
            folder
                .join("variants")
                .join(variant)
                .join(format!("{variant}.pptx")),
        );
    }
    round_trip_decks(paths);
}

#[test]
fn generated_corpus_decks_round_trip_through_tsx() {
    round_trip("testing/corpus/decks/generated");
}

#[test]
fn libreoffice_corpus_decks_round_trip_through_tsx() {
    round_trip("testing/corpus/decks/libreoffice");
}

#[test]
fn open_xml_sdk_corpus_decks_round_trip_through_tsx() {
    round_trip("testing/corpus/decks/open-xml-sdk");
}

#[test]
fn poi_corpus_decks_round_trip_through_tsx() {
    round_trip("testing/corpus/decks/poi");
}

#[test]
fn python_pptx_corpus_decks_round_trip_through_tsx() {
    round_trip("testing/corpus/decks/python-pptx");
}

#[test]
fn first_product_corpus_decks_round_trip_through_tsx() {
    round_trip("testing/corpus/decks/first-product");
}

#[test]
fn shapecrawler_corpus_decks_round_trip_through_tsx() {
    round_trip("testing/corpus/decks/shapecrawler");
}

#[test]
fn tika_corpus_decks_round_trip_through_tsx() {
    round_trip("testing/corpus/decks/tika");
}

#[test]
fn zenodo_corpus_decks_round_trip_through_tsx() {
    round_trip("testing/corpus/decks/zenodo");
}

/// A deck that lacks a part an element names is imported as TSX that builds, and what went is told.
#[test]
fn decks_that_lack_a_part_round_trip_through_tsx() {
    const MANIFEST: &str = env!("CARGO_MANIFEST_DIR");
    let mut whole: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut failures = Vec::new();
    for case in cases() {
        let told = whole.entry(case.deck).or_insert_with(|| {
            round_trip_of(&case.whole(MANIFEST)).unwrap_or_else(|e| panic!("{case:?}: {e}"))
        });
        let cuts = [
            ("part", case.without_part(MANIFEST), Some(case.part)),
            ("relationship", case.without_relationship(MANIFEST), None),
        ];
        for (cut, bytes, part) in cuts {
            // What the deck lacks is told, by the part's name where a relationship still says it.
            let tells =
                |line: &String| !told.contains(line) && part.is_none_or(|part| line.contains(part));
            match round_trip_of(&bytes) {
                Ok(report) if report.iter().any(tells) => {}
                Ok(report) => failures.push(format!("{} ({cut}): told {report:?}", case.name)),
                Err(failure) => failures.push(format!("{} ({cut}): {failure}", case.name)),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The slide of the feature deck that draws user shapes over its chart.
const USER_SHAPES: &str = "charts/user-shapes";

/// The package `deck` writes.
fn written(deck: &typeslides_model::deck::Deck) -> Vec<u8> {
    typeslides_pptx::write(&typeslides_pptx::assemble(deck).unwrap()).unwrap()
}

#[test]
fn a_charts_user_shapes_come_back_through_tsx() {
    let bytes = written(&feature_deck::chart_slide_deck(
        env!("CARGO_MANIFEST_DIR"),
        USER_SHAPES,
    ));
    let source = typeslides_pptx::read(&bytes).unwrap();
    let swatch = source
        .parts
        .iter()
        .find_map(|p| match &p.content {
            Content::Binary(b) if p.name == "ppt/media/charts-swatch.png" => Some(b.clone()),
            _ => None,
        })
        .expect("the drawing's picture");
    let imported = import_pptx(&bytes).unwrap();
    assert!(
        imported
            .files
            .iter()
            .any(|(path, src)| path.ends_with(".tsx")
                && String::from_utf8_lossy(src).contains("<CdrDrawing")),
        "the user shapes are written as the Chart's CdrDrawing child"
    );
    let exported = export_pptx(&imported.files, "deck.tsx", None).unwrap();
    let package = typeslides_pptx::read(&exported).unwrap();
    assert!(
        package.parts.iter().any(|p| matches!(
            &p.content,
            Content::Typed { root, .. } if root.qname() == "c:userShapes"
        )),
        "the exported package holds the user shapes drawing"
    );
    assert!(
        package
            .parts
            .iter()
            .any(|p| matches!(&p.content, Content::Binary(b) if *b == swatch)),
        "the exported package holds the drawing's picture"
    );
    // The deck read from the exported package writes what the deck read from the source
    // writes.
    let back = typeslides_pptx::disassemble(&source).unwrap();
    let again = typeslides_pptx::disassemble(&package).unwrap();
    let diffs =
        typecore_ooxml_compare::diff_packages(&written(&back.deck), &written(&again.deck)).unwrap();
    assert!(diffs.is_empty(), "{diffs:#?}");
}

#[test]
fn a_charts_style_and_colors_come_back_through_tsx() {
    let chartex = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/corpus/decks/first-product/chartex-funnel.pptx"),
    )
    .unwrap();
    let chartex = typeslides_pptx::disassemble(&typeslides_pptx::read(&chartex).unwrap())
        .unwrap()
        .deck;
    let mut deck = feature_deck::chart_slide_deck(env!("CARGO_MANIFEST_DIR"), USER_SHAPES);
    deck.charts[0].style = chartex.extended_charts[0].style.clone();
    deck.charts[0].colors = chartex.extended_charts[0].colors.clone();
    assert!(deck.charts[0].style.is_some() && deck.charts[0].colors.is_some());
    let registry = typeslides_registry::Registry::new(&PRESENTATION_COMPONENTS);
    let nodes = registry.deck_nodes(&deck);
    assert!(nodes.problems.is_empty(), "{:?}", nodes.problems);
    let mut files = deck.assets.to_map();
    files.extend(nodes.files);
    let built = typeslides_registry::build_deck(&registry, &nodes.root, &files)
        .unwrap_or_else(|f| panic!("{f:?}"));
    assert_eq!(built.deck.charts[0].style, deck.charts[0].style);
    assert_eq!(built.deck.charts[0].colors, deck.charts[0].colors);
    let diffs =
        typecore_ooxml_compare::diff_packages(&written(&deck), &written(&built.deck)).unwrap();
    assert!(diffs.is_empty(), "{diffs:#?}");
}

/// A fraction with its numerator and no denominator, as a paragraph carries an equation.
/// PowerPoint 16.113.4 draws neither the equation nor the fallback text beside it.
const FRACTION_WITHOUT_DENOMINATOR: &str = concat!(
    r#"<a14:m xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" "#,
    r#"xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">"#,
    r#"<m:oMath><m:f><m:num><m:r><m:t>1</m:t></m:r></m:num></m:f></m:oMath></a14:m>"#,
);

/// The package of the feature deck's `kinsoku-standard` variant with the paragraph of its
/// `kinsoku` text box replaced by [`FRACTION_WITHOUT_DENOMINATOR`].
fn deck_with_a_fraction_lacking_its_denominator() -> Vec<u8> {
    let path = feature_deck::folder(env!("CARGO_MANIFEST_DIR"))
        .join("variants/kinsoku-standard/kinsoku-standard.pptx");
    let source = typeslides_pptx::read(&fs::read(path).unwrap()).unwrap();
    let mut deck = typeslides_pptx::disassemble(&source).unwrap().deck;
    let math: a14::TextMath =
        read_part(FRACTION_WITHOUT_DENOMINATOR.as_bytes()).expect("the equation reads");
    let tree = Arc::make_mut(&mut deck.slides[0])
        .slide
        .c_sld
        .as_deref_mut()
        .and_then(|c| c.sp_tree.as_deref_mut())
        .expect("the slide has a shape tree");
    let shape = tree
        .choice
        .iter_mut()
        .find_map(|c| match c {
            p::GroupShapeChoiceChoice::Sp(shape)
                if shape
                    .nv_sp_pr
                    .as_deref()
                    .and_then(|n| n.c_nv_pr.as_deref())
                    .is_some_and(|c| c.name.as_deref() == Some("kinsoku")) =>
            {
                Some(shape)
            }
            _ => None,
        })
        .expect("the kinsoku text box");
    let body = shape.tx_body.as_deref_mut().expect("its text body");
    body.p.truncate(1);
    body.p[0].choice = vec![a::TextParagraphChoiceChoice::M(Box::new(math))];
    written(&deck)
}

#[test]
fn a_fraction_lacking_its_denominator_is_read_with_its_finding_and_imports_as_tsx_that_builds() {
    let bytes = deck_with_a_fraction_lacking_its_denominator();
    let source = typeslides_pptx::read(&bytes).unwrap();
    assert!(
        source.findings.iter().any(
            |f| f.part == "ppt/slides/slide1.xml" && f.message == "required m:CT_F/den missing"
        ),
        "{:?}",
        source.findings
    );
    let imported = import_pptx(&bytes).unwrap();
    assert!(
        imported
            .findings
            .iter()
            .any(|f| f.contains("required m:CT_F/den missing")),
        "{:?}",
        imported.findings
    );
    assert!(
        imported.problems.iter().any(|p| p.contains("m:den")),
        "{:?}",
        imported.problems
    );
    let exported = export_pptx(&imported.files, "deck.tsx", None).unwrap();
    // The denominator written empty stays: the export imported and exported again
    // writes the same package.
    let again = import_pptx(&exported).unwrap();
    let twice = export_pptx(&again.files, "deck.tsx", None).unwrap();
    let diffs = typecore_ooxml_compare::diff_packages(&exported, &twice).unwrap();
    assert!(diffs.is_empty(), "{diffs:#?}");
    assert!(again.problems.is_empty(), "{:?}", again.problems);
}
