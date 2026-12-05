//! An imported deck's slide modules export the slide as a value, which the deck module places
//! as a child (`{slide_slide1}`). An edit to one slide module runs that module alone and puts
//! its new value in the tree where the old one stood, so the deck module is neither parsed nor
//! run again, and the evaluated tree and the build equal the full evaluation's and the full
//! build. A module whose value the deck module uses otherwise is run through its importer as
//! before.

use std::collections::BTreeSet;
use std::path::Path;

use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_doc::Work;
use typeslides_doc::{
    ENTRY, ImportForm, ImportOptions, Memo, build, evaluate, export_pptx, import_pptx_with_options,
    read_folder,
};

/// The quarterly deck written as a PPTX and imported again as literal modules: one module per
/// slide, each exporting the slide element, and a deck module placing them as children.
fn imported() -> Files {
    let folder =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let package = export_pptx(&folder, ENTRY, None).expect("exports");
    let options = ImportOptions {
        form: ImportForm::Literal,
        ..ImportOptions::default()
    };
    import_pptx_with_options(&package, &options)
        .expect("imports")
        .files
}

/// `files` with `from` replaced by `to` in `path`, once.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

/// Builds `files` through `memo` after a change to `changed`, checks the kept evaluation and
/// the build are the full ones, and answers the evaluations that ran every module, the modules
/// run again and the evaluations that put a module's new exports in the tree.
fn same(memo: &mut Memo, files: &Files, changed: &[&str]) -> (u64, u64, u64) {
    let before = memo.work();
    let changed = Changed::Files(
        changed
            .iter()
            .map(|p| p.to_string())
            .collect::<BTreeSet<_>>(),
    );
    let built = memo.build(files, ENTRY, None, &changed);
    let full = evaluate(files, ENTRY).expect("the deck evaluates");
    assert!(
        memo.evaluated() == Some(&full),
        "the kept evaluation is the full one, provenance included"
    );
    assert!(
        built.unwrap() == build(files, ENTRY, None).unwrap(),
        "the builds differ"
    );
    let after: Work = memo.work();
    (
        after.full_evaluations - before.full_evaluations,
        after.modules_rerun - before.modules_rerun,
        after.relinked_evaluations - before.relinked_evaluations,
    )
}

const SLIDE: &str = "slides/slide3.tsx";

#[test]
fn a_slide_module_exporting_a_value_runs_alone_and_its_new_value_stands_in_the_tree() {
    let mut files = imported();
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    for (i, text) in ["분기별 매출 수정", "분기별 매출 다시", "분기별 매출"]
        .into_iter()
        .enumerate()
    {
        let was = ["분기별 매출", "분기별 매출 수정", "분기별 매출 다시"][i];
        edit(
            &mut files,
            SLIDE,
            &format!("t: \"{was}\""),
            &format!("t: \"{text}\""),
        );
        assert_eq!(
            same(&mut memo, &files, &[SLIDE]),
            (0, 1, 1),
            "edit {i}: the slide module alone ran, and its value was put in the tree"
        );
    }
}

#[test]
fn edits_to_two_slide_modules_at_once_run_both_and_the_deck_module_not() {
    let mut files = imported();
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    edit(
        &mut files,
        SLIDE,
        "t: \"분기별 매출\"",
        "t: \"분기별 매출 셋\"",
    );
    let other = "slides/slide4.tsx";
    let text = String::from_utf8(files[other].clone()).unwrap();
    let from = text.find("t: \"").expect("a text run") + 4;
    let to = from + text[from..].find('"').unwrap();
    let mut edited = text.clone();
    edited.insert_str(to, " 넷");
    files.insert(other.into(), edited.into_bytes());
    assert_eq!(same(&mut memo, &files, &[SLIDE, other]), (0, 2, 1));
}

#[test]
fn a_value_the_deck_module_uses_otherwise_runs_through_its_importer() {
    let mut files = imported();
    // The deck module also reads the slide's value into a list the tree is not made from.
    edit(
        &mut files,
        ENTRY,
        "export default (",
        "const placed = [slide_slide3];\nexport default (",
    );
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    edit(
        &mut files,
        SLIDE,
        "t: \"분기별 매출\"",
        "t: \"분기별 매출 수정\"",
    );
    assert_eq!(
        same(&mut memo, &files, &[SLIDE]),
        (0, 2, 0),
        "the slide module and the deck module ran, nothing was put in the tree"
    );
}

#[test]
fn a_slide_module_whose_export_is_no_element_runs_through_its_importer() {
    let mut files = imported();
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    // The slide's module now exports a text next to the element: the deck module cannot use it,
    // but the exports differ in kind, so the new value is not put in the tree.
    let text = String::from_utf8(files[SLIDE].clone()).unwrap();
    files.insert(
        SLIDE.into(),
        format!("{text}\nexport const note = \"n\";\n").into_bytes(),
    );
    let (full, rerun, relinked) = same(&mut memo, &files, &[SLIDE]);
    assert_eq!(full, 0);
    assert!(rerun >= 1);
    assert_eq!(relinked, 0, "an export added is the importer's to run");
}

/// The deck with its second section written in a module of its own, which places the slides
/// of the section the way the deck module places the others.
fn with_section_module() -> Files {
    let mut files = imported();
    edit(
        &mut files,
        ENTRY,
        "    <Section name=\"실적\">\n      {slide_slide2}\n      {slide_slide3}\n      {slide_slide4}\n      {slide_slide5}\n      {slide_slide6}\n      {slide_slide7}\n    </Section>\n",
        "    {section_results}\n",
    );
    edit(
        &mut files,
        ENTRY,
        "import slide_slide1 from \"./slides/slide1\";",
        "import slide_slide1 from \"./slides/slide1\";\nimport section_results from \"./sections/results\";",
    );
    files.insert(
        "sections/results.tsx".into(),
        b"// typecore: imported\nimport { Section } from \"@typeslides/components\";\nimport slide_slide2 from \"../slides/slide2\";\nimport slide_slide3 from \"../slides/slide3\";\nimport slide_slide4 from \"../slides/slide4\";\nimport slide_slide5 from \"../slides/slide5\";\nimport slide_slide6 from \"../slides/slide6\";\nimport slide_slide7 from \"../slides/slide7\";\n\nexport default (\n  <Section name=\"\xEC\x8B\xA4\xEC\xA0\x81\">\n    {slide_slide2}\n    {slide_slide3}\n    {slide_slide4}\n    {slide_slide5}\n    {slide_slide6}\n    {slide_slide7}\n  </Section>\n);\n"
            .to_vec(),
    );
    files
}

#[test]
fn a_module_placing_slides_is_changed_after_they_were_put_in_its_copy() {
    let mut files = with_section_module();
    let mut memo = Memo::default();
    memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    let section = "sections/results.tsx";
    // The slide module alone: its value stands in the copy of the section's element.
    edit(
        &mut files,
        SLIDE,
        "t: \"분기별 매출\"",
        "t: \"분기별 매출 하나\"",
    );
    assert_eq!(same(&mut memo, &files, &[SLIDE]), (0, 1, 1));
    // The section module is changed: the element it exported is no longer in the tree, a copy
    // is, so the deck module runs again as it would without this change.
    edit(&mut files, section, "name=\"실적\"", "name=\"실적 둘\"");
    let (full, rerun, relinked) = same(&mut memo, &files, &[section]);
    assert_eq!((full, relinked), (0, 0));
    assert!(rerun >= 1);
    // And the slide module's change then reaches the new element the deck holds.
    edit(
        &mut files,
        SLIDE,
        "t: \"분기별 매출 하나\"",
        "t: \"분기별 매출 둘\"",
    );
    let (full, _, _) = same(&mut memo, &files, &[SLIDE]);
    assert_eq!(full, 0);
}
