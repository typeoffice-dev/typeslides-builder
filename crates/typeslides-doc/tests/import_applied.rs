//! The tier C import (`--applied`, `docs/design/import-restructuring.md`, R10 and P3) and the
//! table rewrite (R7): what they take out or raise shows in the TSX, and the deck they write
//! is the literal deck at their tier.

use crate::common;

use std::io::{Cursor, Read};
use std::path::Path;

use common::rewrite_slides;
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_doc::Tier;
use typeslides_doc::{
    ENTRY, ImportForm, ImportOptions, Imported, build, export_pptx, import_pptx,
    import_pptx_with_options, read_folder, same_deck,
};

fn repository(path: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

fn quarterly() -> Vec<u8> {
    let files = read_folder(&repository("testing/decks/quarterly")).expect("reads");
    export_pptx(&files, ENTRY, None).expect("exports")
}

fn built(files: &Files) -> Built {
    build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"))
}

fn import(pptx: &[u8], form: ImportForm) -> Imported {
    let options = ImportOptions {
        form,
        ..ImportOptions::default()
    };
    import_pptx_with_options(pptx, &options).expect("imports")
}

fn slide_sources(imported: &Imported) -> String {
    imported
        .files
        .iter()
        .filter(|(p, _)| p.starts_with("slides/"))
        .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
        .collect()
}

/// Paragraphs that state an empty `a:pPr` apply the same text without it: `--applied`
/// takes it out, the deck is the literal deck at tier C, and it is not at tier B, since the
/// model lost the elements.
#[test]
fn applied_takes_out_what_a_slides_text_inherits_the_same() {
    let package = rewrite_slides(&quarterly(), |xml| {
        xml.replace("<a:p><a:r>", "<a:p><a:pPr/><a:r>")
    });
    let literal = import_pptx(&package).expect("imports");
    assert!(slide_sources(&literal).contains("pPr={true}"));
    let applied = import(&package, ImportForm::Applied);
    let r10 = applied.report.rewrites.get("R10").map_or(0, |c| c.applied);
    assert!(r10 > 0, "{}", applied.report);
    assert!(applied.report.reverted.is_empty(), "{}", applied.report);
    assert!(!slide_sources(&applied).contains("pPr={true}"));
    let (l, a) = (built(&literal.files), built(&applied.files));
    assert_eq!(same_deck(&l, &a, &Tier::Applied), Ok(()));
    assert!(same_deck(&l, &a, &Tier::Identity).is_err());
}

/// A run size no stage of the run's chain gives stays: the text applies another size
/// without it.
#[test]
fn applied_keeps_a_value_the_text_does_not_inherit() {
    let package = rewrite_slides(&quarterly(), |xml| {
        xml.replacen("<a:r><a:rPr", "<a:r><a:rPr sz=\"9900\"", 1)
            .replacen("<a:r><a:t>", "<a:r><a:rPr sz=\"9900\"/><a:t>", 1)
    });
    let applied = import(&package, ImportForm::Applied);
    assert!(applied.report.reverted.is_empty(), "{}", applied.report);
    assert!(slide_sources(&applied).contains("99pt"));
    let literal = import_pptx(&package).expect("imports");
    assert_eq!(
        same_deck(
            &built(&literal.files),
            &built(&applied.files),
            &Tier::Applied
        ),
        Ok(())
    );
}

/// R7: a table PowerPoint wrote, the default table style over plain text cells and no row
/// or column ids, comes back as `DataTable`, what it states besides as residue, and the
/// deck is the literal deck at tier B.
#[test]
fn a_powerpoint_table_comes_back_as_a_data_table() {
    let pptx =
        std::fs::read(repository("testing/consistency/decks/auto-numbering.pptx")).expect("reads");
    let restructured = import(&pptx, ImportForm::Identity);
    let r7 = restructured
        .report
        .rewrites
        .get("R7")
        .map_or(0, |c| c.applied);
    assert!(r7 > 0, "{}", restructured.report);
    assert!(
        restructured.report.reverted.is_empty(),
        "{}",
        restructured.report
    );
    let sources = slide_sources(&restructured);
    assert!(sources.contains("<DataTable"), "{sources}");
    assert!(!sources.contains("graphic={{"), "{sources}");
    let literal = import_pptx(&pptx).expect("imports");
    assert_eq!(
        same_deck(
            &built(&literal.files),
            &built(&restructured.files),
            &Tier::Identity
        ),
        Ok(())
    );
}

/// A table whose cells state their own fill, alignment and run properties raises to
/// `DataTable` only with those values as `cells` residue, which counts against the residue
/// threshold like `shape` does: it stays a graphic frame.
#[test]
fn a_table_formatted_cell_by_cell_stays_a_graphic_frame() {
    let pptx =
        std::fs::read(repository("testing/consistency/decks/31_report.pptx")).expect("reads");
    let restructured = import(&pptx, ImportForm::Identity);
    let r7 = restructured
        .report
        .rewrites
        .get("R7")
        .expect("a table is offered");
    assert_eq!(r7.applied, 0, "{}", restructured.report);
    assert_eq!(
        r7.reasons.get("residue over the threshold"),
        Some(&1),
        "{}",
        restructured.report
    );
    assert!(!slide_sources(&restructured).contains("<DataTable"));
}

/// The quarterly deck with the paragraphs of its results slide's body placeholder replaced
/// by `paragraphs`.
fn with_body(paragraphs: &str) -> Vec<u8> {
    rewrite_slides(&quarterly(), |xml| {
        let Some(text) = xml.find("신규 고객 수 증가") else {
            return xml.to_string();
        };
        let body = xml[..text]
            .rfind("<p:txBody>")
            .expect("the body's text body");
        let end = text
            + xml[text..]
                .find("</p:txBody>")
                .expect("the text body closes");
        let first = body + xml[body..].find("<a:p>").expect("a paragraph");
        format!("{}{paragraphs}{}", &xml[..first], &xml[end..])
    })
}

/// The spell-check state PowerPoint recomputes goes in the default import, a run's language
/// stays: the deck is the literal deck at tier B, whose canonical form leaves the state out.
#[test]
fn the_default_import_folds_the_spell_check_state_and_keeps_the_language() {
    let package = rewrite_slides(&quarterly(), |xml| {
        xml.replace(
            "<a:r><a:rPr",
            "<a:r><a:rPr lang=\"en-US\" dirty=\"0\" err=\"1\"",
        )
        .replace(
            "<a:r><a:t>",
            "<a:r><a:rPr lang=\"en-US\" dirty=\"0\"/><a:t>",
        )
    });
    let literal = import_pptx(&package).expect("imports");
    assert!(slide_sources(&literal).contains("dirty"));
    let restructured = import(&package, ImportForm::Identity);
    assert!(
        restructured.report.reverted.is_empty(),
        "{}",
        restructured.report
    );
    let sources = slide_sources(&restructured);
    assert!(
        !sources.contains("dirty") && !sources.contains("err:"),
        "{sources}"
    );
    assert!(sources.contains("en-US"), "{sources}");
    assert_eq!(
        same_deck(
            &built(&literal.files),
            &built(&restructured.files),
            &Tier::Identity
        ),
        Ok(())
    );
}

/// R6: a body placeholder whose paragraphs state their level and runs that state only their
/// spell-check state takes its paragraphs as `items` in the default import.
#[test]
fn a_body_placeholder_of_level_paragraphs_takes_items() {
    let package = with_body(
        "<a:p><a:r><a:rPr dirty=\"0\"/><a:t>매출 증가</a:t></a:r></a:p>\
         <a:p><a:pPr lvl=\"1\"/><a:r><a:rPr dirty=\"0\"/><a:t>신규 고객</a:t></a:r></a:p>",
    );
    let restructured = import(&package, ImportForm::Identity);
    let r6 = restructured
        .report
        .rewrites
        .get("R6")
        .map_or(0, |c| c.applied);
    assert!(r6 > 0, "{}", restructured.report);
    assert!(slide_sources(&restructured).contains("items={"));
    let literal = import_pptx(&package).expect("imports");
    assert_eq!(
        same_deck(
            &built(&literal.files),
            &built(&restructured.files),
            &Tier::Identity
        ),
        Ok(())
    );
}

/// A paragraph that states level 0, which every paragraph applies without it, keeps the
/// body's paragraphs at tier B; `--applied` leaves the level out (R10) and the body takes
/// its paragraphs as `items` (R6), the deck the literal deck at tier C.
#[test]
fn applied_lets_a_body_placeholder_take_items_once_inherited_values_are_out() {
    let package = with_body(
        "<a:p><a:pPr lvl=\"0\"/><a:r><a:rPr dirty=\"0\"/><a:t>매출 증가</a:t></a:r></a:p>\
         <a:p><a:pPr lvl=\"1\"/><a:r><a:rPr dirty=\"0\"/><a:t>신규 고객</a:t></a:r></a:p>",
    );
    let identity = import(&package, ImportForm::Identity);
    assert!(!slide_sources(&identity).contains("items={"));
    let applied = import(&package, ImportForm::Applied);
    assert!(applied.report.reverted.is_empty(), "{}", applied.report);
    assert!(
        slide_sources(&applied).contains("items={"),
        "{}",
        applied.report
    );
    let literal = import_pptx(&package).expect("imports");
    assert_eq!(
        same_deck(
            &built(&literal.files),
            &built(&applied.files),
            &Tier::Applied
        ),
        Ok(())
    );
}

/// Adjacent runs that state the same properties once their spell-check state is out come
/// back as one run in the default import, as PowerPoint writes them when it saves; the deck
/// is the literal deck at tier B.
#[test]
fn the_default_import_joins_runs_that_state_the_same_properties() {
    let package = with_body(
        "<a:p><a:r><a:rPr lang=\"en-US\" dirty=\"0\"/><a:t>매출 </a:t></a:r>\
         <a:r><a:rPr lang=\"en-US\" err=\"1\"/><a:t>증가</a:t></a:r></a:p>",
    );
    let restructured = import(&package, ImportForm::Identity);
    assert!(
        restructured.report.reverted.is_empty(),
        "{}",
        restructured.report
    );
    let sources = slide_sources(&restructured);
    assert!(sources.contains("매출 증가"), "{}", restructured.report);
    let literal = import_pptx(&package).expect("imports");
    assert_eq!(
        same_deck(
            &built(&literal.files),
            &built(&restructured.files),
            &Tier::Identity
        ),
        Ok(())
    );
}

/// A value that stands for a shared constant is no literal: two references to one constant
/// are no repeated literal for M5, while two equal literals are.
#[test]
fn m5_counts_literals_and_not_references_to_constants() {
    use typecore_registry::{Child, Node, Prop, object};
    use typeslides_doc::ImportMetrics;
    use typeslides_registry::restructure::reference;
    let slide = |value: Prop| {
        let mut slide = Node::new("Slide");
        for _ in 0..2 {
            slide
                .children
                .push(Child::from(Node::new("Shape").prop("shape", value.clone())));
        }
        let mut root = Node::new("Presentation");
        root.children.push(Child::from(slide));
        ImportMetrics::of(&root, &Files::new())
    };
    let literal = slide(object([("a", Prop::Bool(true)), ("b", Prop::Bool(false))]));
    assert_eq!((literal.repeated, literal.objects), (1, 2));
    let referenced = slide(reference("shape"));
    assert_eq!((referenced.repeated, referenced.objects), (0, 0));
}

/// The names the slide parts of `package` write, part by part in the package's order.
fn written_names(package: &[u8]) -> Vec<String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(package)).expect("a zip");
    let mut parts: Vec<(String, String)> = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).expect("an entry");
        let name = entry.name().expect("a UTF-8 name").into_owned();
        if name.starts_with("ppt/slides/slide") && name.ends_with(".xml") {
            let mut text = String::new();
            entry.read_to_string(&mut text).expect("reads");
            parts.push((name, text));
        }
    }
    parts.sort();
    let mut out = Vec::new();
    for (_, text) in parts {
        for after in text.split("<p:cNvPr ").skip(1) {
            let tag = after.split('>').next().unwrap_or_default();
            if let Some(at) = tag.find("name=\"") {
                let rest = &tag[at + 6..];
                out.push(rest[..rest.find('"').unwrap_or(rest.len())].to_string());
            }
        }
    }
    out
}

/// A name equal to the element's default name is no name of the source: the import leaves it
/// to the writer, which gives the same one back; a name someone gave stays. Exported, imported
/// and exported again, the deck writes the same names.
#[test]
fn a_default_name_is_left_to_the_writer_and_a_given_name_kept() {
    let package = rewrite_slides(&quarterly(), |xml| {
        xml.replacen("name=\"Title ", "name=\"Cover Title ", 1)
    });
    let imported = import_pptx(&package).expect("imports");
    let sources = slide_sources(&imported);
    assert!(sources.contains("\"Cover Title "), "{sources}");
    assert!(!sources.contains("\"Title "), "{sources}");
    assert!(!sources.contains("\"Text Placeholder "), "{sources}");
    let again = export_pptx(&imported.files, ENTRY, None).expect("exports");
    assert_eq!(written_names(&again), written_names(&package));
    assert!(
        written_names(&package)
            .iter()
            .any(|n| n.starts_with("Cover Title ")),
        "the renamed title is written"
    );
}
