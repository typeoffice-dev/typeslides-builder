//! The restructured import (`docs/design/import-restructuring.md`): the deck folder `typeslides import`
//! writes by default builds the deck the literal form builds, at the form's tier; the rewrites
//! it reports applied show in the TSX; the import is deterministic; and a module left without
//! residue loses the import marker.

use std::collections::BTreeSet;
use std::path::Path;

use typecore_doc::Built;
use typecore_doc::Files;
use typecore_doc::Tier;
use typecore_registry::profile::is_marked;
use typeslides_doc::{
    ENTRY, ImportForm, ImportOptions, build, export_pptx, import_pptx, import_pptx_with_options,
    read_folder, same_deck,
};
use typeslides_doc::{Imported, evaluate};
use typeslides_registry::effect_presets;

use crate::common;
use common::plan_deck::with_plan;

fn repository(path: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

fn read(path: &str) -> Vec<u8> {
    std::fs::read(repository(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The quarterly deck written as a PPTX, as PowerPoint content would arrive.
fn quarterly() -> Vec<u8> {
    let files = read_folder(&repository("testing/decks/quarterly")).expect("reads");
    export_pptx(&files, ENTRY, None).expect("exports")
}

fn built(files: &Files) -> Built {
    build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"))
}

fn options(form: ImportForm) -> ImportOptions {
    ImportOptions {
        form,
        ..ImportOptions::default()
    }
}

/// Decks of the corpus from other generators than TypeSlides, small enough for a debug run.
const DECKS: &[&str] = &[
    "testing/corpus/decks/generated/wrap-korean.pptx",
    "testing/corpus/decks/generated/latin-bullets.pptx",
    "testing/corpus/decks/generated/arabic-table.pptx",
    "testing/corpus/decks/first-product/ink-bare.pptx",
];

#[test]
fn the_restructured_deck_builds_what_the_literal_deck_builds_at_tier_b() {
    let mut bytes: Vec<(String, Vec<u8>)> =
        DECKS.iter().map(|d| (d.to_string(), read(d))).collect();
    bytes.push(("quarterly".into(), quarterly()));
    for (name, pptx) in &bytes {
        let literal = import_pptx(pptx).expect("imports");
        let restructured =
            import_pptx_with_options(pptx, &options(ImportForm::Identity)).expect("imports");
        let differences = same_deck(
            &built(&literal.files),
            &built(&restructured.files),
            &Tier::Identity,
        );
        assert_eq!(differences, Ok(()), "{name}");
        assert!(
            restructured.report.reverted.is_empty(),
            "{name}: {:#?}",
            restructured.report.reverted
        );
    }
}

#[test]
fn strict_keeps_the_written_package_byte_identical() {
    // The second deck has modules every element of which is restructured.
    for pptx in [
        quarterly(),
        read("testing/corpus/decks/generated/latin-bullets.pptx"),
    ] {
        let literal = import_pptx(&pptx).expect("imports");
        let strict =
            import_pptx_with_options(&pptx, &options(ImportForm::Package)).expect("imports");
        assert_eq!(
            same_deck(
                &built(&literal.files),
                &built(&strict.files),
                &Tier::Package
            ),
            Ok(())
        );
        // Tier A takes no rewrite that drops a shape's number.
        assert!(
            !strict.report.rewrites.contains_key("ids"),
            "{}",
            strict.report
        );
    }
}

#[test]
fn the_rewrites_it_reports_show_in_the_tsx() {
    let pptx = quarterly();
    let literal = import_pptx(&pptx).expect("imports");
    let restructured =
        import_pptx_with_options(&pptx, &options(ImportForm::Identity)).expect("imports");
    let report = &restructured.report;
    for code in ["R1", "R2", "R3", "ids"] {
        assert!(
            report.rewrites.get(code).is_some_and(|c| c.applied > 0),
            "{code}: {report}"
        );
    }
    let text = |files: &Files| -> String {
        files
            .iter()
            .filter(|(p, _)| p.ends_with(".tsx"))
            .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
            .collect()
    };
    let (before, after) = (text(&literal.files), text(&restructured.files));
    // R2 and R3: frames as the `frame` convenience in unit strings.
    assert!(
        !before.contains(" frame={{"),
        "the literal form writes spPr.xfrm"
    );
    assert!(after.contains(" frame={{ height: \""), "{after}");
    // Tier B: a keyed shape states no number.
    assert!(before.contains("cNvPr: { id: "));
    assert!(after.len() < before.len());
}

#[test]
fn importing_twice_writes_the_same_folder() {
    let pptx = quarterly();
    let a = import_pptx_with_options(&pptx, &options(ImportForm::Identity)).expect("imports");
    let b = import_pptx_with_options(&pptx, &options(ImportForm::Identity)).expect("imports");
    assert_eq!(a.files, b.files);
}

#[test]
fn the_literal_form_is_what_import_pptx_writes() {
    let pptx = read(DECKS[0]);
    let literal = import_pptx(&pptx).expect("imports");
    let options = options(ImportForm::Literal);
    let again = import_pptx_with_options(&pptx, &options).expect("imports");
    assert_eq!(literal.files, again.files);
    assert!(again.report.rewrites.is_empty());
}

#[test]
fn a_module_restructured_without_residue_loses_the_import_marker() {
    let pptx = quarterly();
    let literal = import_pptx(&pptx).expect("imports");
    assert!(
        literal
            .files
            .iter()
            .filter(|(p, _)| p.ends_with(".tsx"))
            .all(|(_, b)| is_marked(&String::from_utf8_lossy(b)))
    );
    let restructured =
        import_pptx_with_options(&pptx, &options(ImportForm::Identity)).expect("imports");
    for path in &restructured.report.unmarked {
        let source = String::from_utf8_lossy(&restructured.files[path]).into_owned();
        assert!(!is_marked(&source), "{path}");
        assert!(!source.contains("spPr={{"), "{path}: {source}");
    }
    for (path, bytes) in &restructured.files {
        if path.ends_with(".tsx") && !restructured.report.unmarked.contains(path) {
            assert!(is_marked(&String::from_utf8_lossy(bytes)), "{path}");
        }
    }
}

/// `package` with every entry `edit` gives new text for replaced.
fn rewrite(package: &[u8], edit: impl Fn(&str, &str) -> Option<String>) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let mut archive = zip::ZipArchive::new(Cursor::new(package)).expect("a zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).expect("an entry");
        let name = entry.name().expect("a UTF-8 name").into_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).expect("reads");
        let bytes = match std::str::from_utf8(&bytes)
            .ok()
            .and_then(|t| edit(&name, t))
        {
            Some(text) => text.into_bytes(),
            None => bytes,
        };
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .expect("starts");
        out.write_all(&bytes).expect("writes");
    }
    out.finish().expect("finishes").into_inner()
}

/// The text of `part` in `package`.
fn part(package: &[u8], part: &str) -> String {
    use std::io::{Cursor, Read};
    let mut archive = zip::ZipArchive::new(Cursor::new(package)).expect("a zip");
    let mut text = String::new();
    archive
        .by_name(part)
        .expect("the part")
        .read_to_string(&mut text)
        .expect("reads");
    text
}

/// `xml` without its build list and without the build group of every effect.
fn without_builds(xml: &str) -> Option<String> {
    let start = xml.find("<p:bldLst>")?;
    let end = xml.find("</p:bldLst>")? + "</p:bldLst>".len();
    let mut out = format!("{}{}", &xml[..start], &xml[end..]);
    while let Some(at) = out.find(" grpId=\"") {
        let close = out[at + 8..].find('"').expect("the value closes") + at + 9;
        out.replace_range(at..close, "");
    }
    Some(out)
}

/// A timing read from a package states its effects' build groups and its build list, or
/// leaves them out, and the restructured deck writes it back as it was: R9 takes a timing as
/// an `Animate` call only when the call writes it whole, the build list the deck builder
/// gives the call's effects included.
#[test]
fn an_imported_timing_gains_no_build_list_it_did_not_state() {
    let applied = |imported: &Imported| imported.report.rewrites.get("R9").map_or(0, |c| c.applied);
    let stated =
        import_pptx_with_options(&quarterly(), &options(ImportForm::Identity)).expect("imports");
    assert!(applied(&stated) > 0, "{}", stated.report);
    let package = rewrite(&quarterly(), |name, xml| {
        name.starts_with("ppt/slides/slide")
            .then(|| without_builds(xml))?
    });
    let slides: Vec<String> = zip::ZipArchive::new(std::io::Cursor::new(&package))
        .expect("a zip")
        .file_names()
        .map(|n| n.expect("a UTF-8 name").into_owned())
        .filter(|n| n.starts_with("ppt/slides/slide"))
        .collect::<Vec<_>>()
        .into_iter()
        .filter(|p| part(&package, p).contains("<p:timing>"))
        .collect();
    assert!(!slides.is_empty(), "the quarterly deck animates a slide");
    let imported =
        import_pptx_with_options(&package, &options(ImportForm::Identity)).expect("imports");
    assert_eq!(applied(&imported), 0, "{}", imported.report);
    assert!(imported.report.reverted.is_empty(), "{}", imported.report);
    let written = export_pptx(&imported.files, ENTRY, None).expect("exports");
    for slide in &slides {
        let after = part(&written, slide);
        assert!(after.contains("<p:timing>"), "{slide}");
        assert!(
            !after.contains("grpId") && !after.contains("bldLst"),
            "{slide}: {after}"
        );
    }
}

/// R9: an effect comes back from the package it was written to as the component that writes it,
/// whatever unit the import states its values in.
#[test]
fn every_effect_comes_back_as_the_component_that_writes_it() {
    let names: Vec<&str> = effect_presets().map(|p| p.name).collect();
    let mut calls: Vec<String> = names
        .iter()
        .map(|name| format!("<SG.{name} target=\"note\" />"))
        .collect();
    calls.push(r#"<SG.Spin target="note" by="-90deg" />"#.into());
    calls.push(
        r#"<SG.MotionPath target="note" marks={{ points: "AA", angle: "45deg", center: { x: "12.5%", y: "0%" } }} />"#
            .into(),
    );
    let files = with_plan(
        "// typecore: imported",
        &format!(
            r##"      <SG.TextBox key="note" frame={{{{ x: "11cm", y: "14cm", width: "9cm", height: "2cm" }}}} fill="#DCE6F2">Note</SG.TextBox>
      <SG.Animate>{}</SG.Animate>"##,
            calls.concat()
        ),
    );
    let package = export_pptx(&files, ENTRY, None).expect("exports");
    let imported =
        import_pptx_with_options(&package, &options(ImportForm::Identity)).expect("imports");
    let module = imported
        .files
        .values()
        .map(|file| String::from_utf8_lossy(file))
        .find(|text| text.contains("<Animate>") && text.contains("Note"))
        .expect("a module animates the note");
    let (_, animated) = module.split_once("<Animate>").expect("its effects");
    let (animated, _) = animated.split_once("</Animate>").expect("their end");
    assert!(!animated.contains("<Kept"), "{animated}");
    let read = |name: &str| animated.matches(&format!("<{name} ")).count();
    for name in names {
        let written = calls
            .iter()
            .filter(|c| c.starts_with(&format!("<SG.{name} ")));
        assert_eq!(read(name), written.count(), "{name}: {animated}");
    }
}

/// R9: PowerPoint saved the package from a `.ppt`, so that the steps and the groups of its timings
/// state their kinds: they come back as `Animate` with `groupKinds`, and are written as they were.
/// Two slides state no build list and keep the timing as it is.
#[test]
fn a_timing_powerpoint_saved_from_a_ppt_comes_back_with_the_kinds_of_its_groups() {
    let pptx = read("testing/package-files/binary/powerpoint/emphases.pptx");
    let imported =
        import_pptx_with_options(&pptx, &options(ImportForm::Identity)).expect("imports");
    let report = &imported.report;
    let applied = report.rewrites.get("R9").map_or(0, |c| c.applied);
    assert_eq!(applied, 27, "{report}");
    let calls: usize = imported
        .files
        .values()
        .map(|file| {
            String::from_utf8_lossy(file)
                .matches("<Animate groupKinds={true}>")
                .count()
        })
        .sum();
    assert_eq!(calls, applied);
    let timing = |package: &[u8], slide: usize| {
        let xml = part(package, &format!("ppt/slides/slide{slide}.xml"));
        let at = xml.find("<p:timing").expect("a timing");
        let end = xml.find("</p:timing>").expect("its end");
        xml[at..end].to_string()
    };
    let written = export_pptx(&imported.files, ENTRY, None).expect("exports");
    for slide in 1..=29 {
        let kinds = ["clickPar", "withGroup"].map(|kind| format!("nodeType=\"{kind}\""));
        let after = timing(&written, slide);
        for kind in &kinds {
            assert_eq!(
                after.matches(kind).count(),
                timing(&pptx, slide).matches(kind).count(),
                "slide {slide}: {after}"
            );
        }
    }
}

/// R13: the quarterly deck's runs of cards are placed by `Box`es, and the restructured deck
/// writes the same package with the app fonts and by estimate (「글꼴 독립」), the package
/// the literal deck writes at tier B.
#[test]
fn boxes_place_runs_and_write_the_same_package_with_any_fonts() {
    let pptx = quarterly();
    let fonts = common::app_fonts();
    let options = ImportOptions {
        fonts: Some(fonts.clone()),
        ..options(ImportForm::Identity)
    };
    let restructured = import_pptx_with_options(&pptx, &options).expect("imports");
    let report = &restructured.report;
    assert!(
        report.rewrites.get("R13").is_some_and(|c| c.applied > 0),
        "{report}"
    );
    assert!(
        restructured
            .files
            .values()
            .any(|b| String::from_utf8_lossy(b).contains("<Box key=")),
        "{report}"
    );
    let with = export_pptx(&restructured.files, ENTRY, Some(&fonts)).expect("exports");
    let without = export_pptx(&restructured.files, ENTRY, None).expect("exports");
    assert!(
        with == without,
        "the restructured deck depends on the fonts"
    );
    let literal = import_pptx(&pptx).expect("imports");
    let build_in = |files: &Files| build(files, ENTRY, Some(&fonts)).expect("builds");
    assert_eq!(
        same_deck(
            &build_in(&literal.files),
            &build_in(&restructured.files),
            &Tier::Identity
        ),
        Ok(())
    );
}

/// The quarterly deck with a slide whose title placeholder inherits `spAutoFit` from the
/// master, framed beside a shape at the same top and one gap: a run R13 proposes that P2
/// refuses, since inside a `Box` the title takes its measured height.
fn inherited_autofit() -> Vec<u8> {
    let mut files = read_folder(&repository("testing/decks/quarterly")).expect("reads");
    let mut edit = |path: &str, from: &str, to: &str| {
        let text = String::from_utf8(files[path].clone()).expect("text");
        assert!(text.contains(from), "{path}: {from}");
        files.insert(path.to_string(), text.replacen(from, to, 1).into_bytes());
    };
    edit(
        "masters/corporate.tsx",
        r#"<Shape key="title" placeholder={{ type: "title" }}
             frame"#,
        r#"<Shape key="title" placeholder={{ type: "title" }} body={{ spAutoFit: true }}
             frame"#,
    );
    edit(
        "deck.tsx",
        "import Summary from \"./slides/summary\";",
        "import Summary from \"./slides/summary\";\nimport Fitted from \"./slides/fitted\";",
    );
    edit(
        "deck.tsx",
        "      <Summary />",
        "      <Summary />\n      <Fitted />",
    );
    files.insert(
        "slides/fitted.tsx".into(),
        br#"import { P, Shape, Slide } from "@typeslides/components";

export default function Fitted() {
  return (
    <Slide layout="title-content" key="fitted">
      <Shape key="title" placeholder={{ type: "title" }}
             frame={{ x: "1cm", y: "1cm", width: "10cm", height: "6cm" }}>
        <P>Revenue</P>
      </Shape>
      <Shape key="note" geometry="rect"
             frame={{ x: "12cm", y: "1cm", width: "10cm", height: "6cm" }} />
    </Slide>
  );
}
"#
        .to_vec(),
    );
    export_pptx(&files, ENTRY, None).expect("exports")
}

/// P2 refuses a `Box` whose build differs: the run of an inherited-autofit title and a shape
/// is split at the title and nothing of it is placed, and the deck builds what it built.
#[test]
fn p2_refuses_a_box_whose_member_takes_its_measured_height() {
    let pptx = inherited_autofit();
    let literal = import_pptx(&pptx).expect("imports");
    let restructured =
        import_pptx_with_options(&pptx, &options(ImportForm::Identity)).expect("imports");
    let report = &restructured.report;
    let r13 = report.rewrites.get("R13").cloned().unwrap_or_default();
    assert!(r13.reasons.get("P2").is_some_and(|n| *n > 0), "{report}");
    let fitted = String::from_utf8_lossy(&restructured.files["slides/slide7.tsx"]).into_owned();
    assert!(!fitted.contains("<Box"), "{fitted}");
    assert_eq!(
        same_deck(
            &built(&literal.files),
            &built(&restructured.files),
            &Tier::Identity
        ),
        Ok(())
    );
}

/// R12's components: the bullet boxes of a generated deck share every prop but their box,
/// name and text, so they become the document component `Card` under `components/Card/`,
/// which the slide calls by the tag `components/index.ts` names, and the deck builds what the
/// literal deck builds.
#[test]
fn repeated_element_forms_become_the_decks_components() {
    let pptx = read("testing/corpus/decks/generated/latin-bullets.pptx");
    let literal = import_pptx(&pptx).expect("imports");
    let restructured =
        import_pptx_with_options(&pptx, &options(ImportForm::Identity)).expect("imports");
    let text = |path: &str| {
        String::from_utf8_lossy(
            restructured
                .files
                .get(path)
                .unwrap_or_else(|| panic!("{path}: {}", restructured.report)),
        )
        .into_owned()
    };
    let design = text("components/Card/designs/basic.tsx");
    assert!(
        design.contains("export default function Basic({ children, ...item }) {"),
        "{design}"
    );
    assert!(
        text("components/index.ts").contains("export const Card = \"Card\";"),
        "{}",
        text("components/index.ts")
    );
    let contract: typeslides_registry::contract::files::ContractFile =
        serde_json::from_str(&text("components/Card/component.json")).expect("a contract");
    assert_eq!(contract.default_design, "basic");
    assert!(contract.role("children").is_some_and(|r| r.children));
    assert!(!restructured.files.contains_key("components.tsx"));
    let slide = String::from_utf8_lossy(&restructured.files["slides/slide1.tsx"]).into_owned();
    assert!(
        slide.contains("import { Card } from \"../components\";"),
        "{slide}"
    );
    assert!(slide.contains("<Card key="), "{slide}");
    assert_eq!(
        same_deck(
            &built(&literal.files),
            &built(&restructured.files),
            &Tier::Identity
        ),
        Ok(())
    );
}

/// The quarterly deck with a slide of three hexagons that share every prop but their box, in a
/// row at one gap: R12 writes them as calls of one document component, and R13 places the
/// calls as a run, since the form draws no measured text.
fn tiled() -> Vec<u8> {
    let mut files = read_folder(&repository("testing/decks/quarterly")).expect("reads");
    let mut edit = |path: &str, from: &str, to: &str| {
        let text = String::from_utf8(files[path].clone()).expect("text");
        assert!(text.contains(from), "{path}: {from}");
        files.insert(path.to_string(), text.replacen(from, to, 1).into_bytes());
    };
    edit(
        "deck.tsx",
        "import Summary from \"./slides/summary\";",
        "import Summary from \"./slides/summary\";\nimport Tiles from \"./slides/tiles\";",
    );
    edit(
        "deck.tsx",
        "      <Summary />",
        "      <Summary />\n      <Tiles />",
    );
    files.insert(
        "slides/tiles.tsx".into(),
        br#"import { Shape, Slide } from "@typeslides/components";

export default function Tiles() {
  return (
    <Slide layout="title-content" key="tiles">
      <Shape key="a" geometry="hexagon" fill={{ scheme: "accent4" }}
             frame={{ x: "1cm", y: "8cm", width: "5cm", height: "3cm" }} />
      <Shape key="b" geometry="hexagon" fill={{ scheme: "accent4" }}
             frame={{ x: "7cm", y: "8cm", width: "5cm", height: "3cm" }} />
      <Shape key="c" geometry="hexagon" fill={{ scheme: "accent4" }}
             frame={{ x: "13cm", y: "8cm", width: "5cm", height: "3cm" }} />
    </Slide>
  );
}
"#
        .to_vec(),
    );
    export_pptx(&files, ENTRY, None).expect("exports")
}

/// R13 places calls of R12's document components: a `Box` takes a call whose design draws an
/// element it takes, so the run of hexagon calls is placed, and the deck builds what the
/// literal deck builds.
#[test]
fn boxes_place_calls_of_the_decks_components() {
    let pptx = tiled();
    let literal = import_pptx(&pptx).expect("imports");
    let restructured =
        import_pptx_with_options(&pptx, &options(ImportForm::Identity)).expect("imports");
    let report = &restructured.report;
    let (path, slide) = restructured
        .files
        .iter()
        .map(|(p, b)| (p, String::from_utf8_lossy(b).into_owned()))
        .find(|(p, s)| p.starts_with("slides/") && s.contains("<Card"))
        .unwrap_or_else(|| panic!("no slide calls a component: {report}"));
    let boxed = slide.split("<Box").skip(1).any(|after| {
        let inside = after.split("</Box>").next().unwrap_or_default();
        inside.matches("<Card").count() == 3
    });
    assert!(boxed, "{path} places no run of calls: {report}\n{slide}");
    assert_eq!(
        same_deck(
            &built(&literal.files),
            &built(&restructured.files),
            &Tier::Identity
        ),
        Ok(())
    );
}

/// The nodes of `node`'s tree, outer first.
fn all_nodes<'n>(node: &'n typecore_registry::Node, out: &mut Vec<&'n typecore_registry::Node>) {
    out.push(node);
    for child in &node.children {
        if let typecore_registry::Child::Node(n) = child {
            all_nodes(n, out);
        }
    }
}

/// An edit to a restructured import is a patch of one literal where the value is written
/// once (「가져온 덱의 편집」): a run's shared size in `styles.ts`, a card's look in its
/// component's design, a placed child's width in its slide, a text in its slide.
#[test]
fn an_edit_to_a_restructured_import_patches_one_literal() {
    let pptx = read("testing/corpus/decks/generated/latin-bullets.pptx");
    let imported =
        import_pptx_with_options(&pptx, &options(ImportForm::Identity)).expect("imports");
    let files = &imported.files;
    let evaluated = evaluate(files, ENTRY).expect("evaluates");
    let mut nodes = Vec::new();
    all_nodes(&evaluated.root, &mut nodes);
    let source = |path: &str| {
        files
            .get(path)
            .map(|b| String::from_utf8_lossy(b).into_owned())
    };
    let site = |node: &typecore_registry::Node, path: &str| {
        typeslides_author::literal_of(node, path, source)
            .expect("the sources parse")
            .unwrap_or_else(|| panic!("{path} of {} has a literal", node.component))
    };
    let styles = String::from_utf8_lossy(&files["styles.ts"]).into_owned();
    // Every run spreading the body constant reads its size from that one literal.
    let sized: Vec<_> = nodes
        .iter()
        .filter(|n| {
            n.component == "R"
                && n.props.get("size") == Some(&typecore_registry::Prop::String("18pt".into()))
        })
        .map(|n| site(n, "size"))
        .collect();
    assert!(sized.len() > 1, "{styles}");
    assert!(sized.iter().all(|s| s.file == "styles.ts"), "{sized:?}");
    assert_eq!(
        sized
            .iter()
            .map(|s| (s.range.start, s.range.end))
            .collect::<BTreeSet<_>>()
            .len(),
        1
    );
    // A card's look is written once in its component, its box where it is called.
    let card = nodes
        .iter()
        .find(|n| n.component == "Shape" && !n.call_stack.is_empty())
        .expect("a card");
    assert_eq!(
        site(card, "geometry").file,
        "components/Card/designs/basic.tsx"
    );
    assert!(site(card, "frame.x").file.starts_with("slides/"));
    let text = nodes
        .iter()
        .find(|n| matches!(n.children.first(), Some(typecore_registry::Child::Text(_))))
        .expect("a text");
    assert!(site(text, "children.0").file.starts_with("slides/"));
    // A child a `Box` places states its size in its slide, where the `Box` stands.
    let imported =
        import_pptx_with_options(&quarterly(), &options(ImportForm::Identity)).expect("imports");
    let files = &imported.files;
    let evaluated = evaluate(files, ENTRY).expect("evaluates");
    let mut nodes = Vec::new();
    all_nodes(&evaluated.root, &mut nodes);
    let source = |path: &str| {
        files
            .get(path)
            .map(|b| String::from_utf8_lossy(b).into_owned())
    };
    let boxed = nodes
        .iter()
        .find(|n| n.component == "Box")
        .and_then(|b| match b.children.first() {
            Some(typecore_registry::Child::Node(n)) => Some(n),
            _ => None,
        })
        .expect("a placed child");
    let width = typeslides_author::literal_of(boxed, "width", source)
        .expect("the sources parse")
        .expect("the width has a literal");
    assert!(width.file.ends_with(".tsx"), "{width:?}");
    let text = String::from_utf8_lossy(&files[&width.file]).into_owned();
    assert!(text[..width.range.start].contains("<Box key="), "{width:?}");
}

/// R8: a chart the library writes is read back as its library chart, its data as
/// `categories` and `series` and what the library does not write as residue, and the deck
/// builds what it built.
#[test]
fn a_library_chart_comes_back_as_its_library_component() {
    let restructured =
        import_pptx_with_options(&quarterly(), &options(ImportForm::Identity)).expect("imports");
    let report = &restructured.report;
    assert!(
        report.rewrites.get("R8").is_some_and(|c| c.applied >= 2),
        "{report}"
    );
    let charts = restructured
        .files
        .iter()
        .find(|(p, b)| p.starts_with("slides/") && String::from_utf8_lossy(b).contains("<BarChart"))
        .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
        .expect("a slide holds the bar chart");
    assert!(
        charts.contains(r#"categories={["1분기", "2분기", "3분기", "4분기"]}"#),
        "{charts}"
    );
    assert!(
        charts.contains(r#"name: "제품 A", values: [12, 15, 18, 21]"#),
        "{charts}"
    );
    assert!(charts.contains("<PieChart key="), "{charts}");
}

/// The hand-written reference deck meets the stop criteria it sets
/// (`docs/design/import-restructuring.md`, 「중단 기준」): no bare number, no schema container
/// prop, no identifier noise, and under 400 bytes a frame element.
#[test]
fn the_hand_written_deck_meets_the_stop_criteria() {
    let files = read_folder(&repository("testing/decks/quarterly")).expect("reads");
    let evaluated = evaluate(&files, ENTRY).expect("evaluates");
    let m = typeslides_doc::ImportMetrics::of(&evaluated.root, &files);
    assert_eq!((m.m3(), m.m4(), m.m7()), (0, 0.0, 0), "{m:?}");
    assert!(m.m6() < 400.0, "{m:?}");
}

/// Elements inside alternate content (an extended chart and its style parts) are
/// restructured as any element is, a slide's transition held in alternate content stays the
/// slide's own, and a chart counts as a frame element: no part is left unproved, no bare
/// number stays in a unit field, and each deck builds what it built.
#[test]
fn alternate_content_and_transitions_are_restructured_too() {
    for deck in [
        "testing/corpus/decks/first-product/chartex-box.pptx",
        "testing/corpus/decks/libreoffice/tdf165261.pptx",
    ] {
        let pptx = read(deck);
        let literal = import_pptx(&pptx).expect("imports");
        let restructured =
            import_pptx_with_options(&pptx, &options(ImportForm::Identity)).expect("imports");
        let report = &restructured.report;
        assert!(
            report
                .rewrites
                .values()
                .all(|c| !c.reasons.contains_key("shape tree does not write alone")),
            "{deck}: {report}"
        );
        assert_eq!(report.metrics.bare_numbers, 0, "{deck}: {report}");
        assert!(report.metrics.frame_elements > 0, "{deck}");
        // Every element counted is told where it stands.
        let places = &report.places;
        assert_eq!(places.boxed.len(), report.metrics.boxed, "{deck}");
        assert_eq!(
            places.library.len(),
            report.metrics.library_elements,
            "{deck}"
        );
        let told = places
            .boxed
            .iter()
            .chain(&places.library)
            .chain(&places.kept);
        for place in told {
            assert!(
                restructured.slide_ids.contains_key(&place.slide),
                "{place:?}"
            );
        }
        assert_eq!(
            same_deck(
                &built(&literal.files),
                &built(&restructured.files),
                &Tier::Identity
            ),
            Ok(()),
            "{deck}"
        );
    }
}

/// `--template`: the template deck holds no slide, and its theme, master and slide layout
/// parts are the original deck's at tier B.
#[test]
fn a_template_deck_writes_the_masters_parts_of_the_original() {
    let pptx = quarterly();
    let literal = import_pptx(&pptx).expect("imports");
    let template = import_pptx_with_options(
        &pptx,
        &ImportOptions {
            template: true,
            ..options(ImportForm::Identity)
        },
    )
    .expect("imports");
    assert!(!template.files.keys().any(|p| p.starts_with("slides/")));
    let differences = same_deck(
        &built(&literal.files),
        &built(&template.files),
        &Tier::Identity,
    )
    .expect_err("the template has no slides");
    let masters: Vec<String> = differences
        .iter()
        .map(|d| d.path.0.clone())
        .filter(|p| p.starts_with("master:") || p.starts_with("layout:") || p.contains("theme"))
        .collect();
    assert!(masters.is_empty(), "{masters:?}");
}
