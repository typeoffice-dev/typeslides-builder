//! The deck context, the plan file, the layout report and the diff report over small decks
//! on the quarterly deck's master (`docs/design/agent-authoring.md`, deck context, plan
//! file, layout report and diff report, structure fingerprint, when a render is needed).

use std::path::Path;

use typecore_doc::Files;
use typeslides_doc::{CONFIG, Code, ENTRY, PLAN, Severity, SourceEdit, read_folder};
use typeslides_lang::{
    EditRequest, LayoutReport, SlideReport, Snapshot, apply_edit, built, check, describe_deck,
    diff_report, layout_report, run,
};

/// The quarterly deck's master with `slides` as its slides, every module marked imported so
/// no lint rule speaks.
fn deck(slides: &str) -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let entry = format!(
        "// typecore: imported\n\
         import {{ Box, Br, ChevronSteps, P, Presentation, R, Shape, Slide, TextBox, Title }} from \"@typeslides/components\";\n\
         import {{ CorporateMaster }} from \"./masters/corporate\";\n\
         export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n{slides}\n  </Presentation>\n);\n"
    );
    files.insert(ENTRY.into(), entry.into_bytes());
    files
}

fn report(files: &Files) -> LayoutReport {
    let (built, tree) = built(run(files, ENTRY, None)).expect("the deck builds");
    layout_report(&built, &tree, files, None)
}

fn slide<'r>(report: &'r LayoutReport, key: &str) -> &'r SlideReport {
    report
        .slides
        .iter()
        .find(|s| s.key == key)
        .unwrap_or_else(|| panic!("slide {key}"))
}

fn element<'s>(slide: &'s SlideReport, key: &str) -> &'s typeslides_lang::ElementReport {
    slide
        .elements
        .iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("{key} in {slide:#?}"))
}

const GRADIENT: &str = r#"spPr={{ gradFill: { gsLst: { gs: [{ pos: 0, srgbClr: { val: "4472C4" } }, { pos: 100000, srgbClr: { val: "70AD47" } }] }, lin: { ang: 0, scaled: false } } }}"#;

fn elements_slide() -> String {
    format!(
        r#"    <Slide layout="title-content" key="a">
      <Title>Report</Title>
      <TextBox key="long" frame={{{{ x: "2cm", y: "5cm", width: "4cm", height: "1cm" }}}}><P><R>one two three four five six seven eight nine ten eleven twelve thirteen fourteen</R></P></TextBox>
      <TextBox key="out" frame={{{{ x: "30cm", y: "5cm", width: "6cm", height: "2cm" }}}}><P><R>past</R></P></TextBox>
      <TextBox key="o1" frame={{{{ x: "10cm", y: "10cm", width: "6cm", height: "3cm" }}}}><P><R>first</R></P></TextBox>
      <TextBox key="o2" frame={{{{ x: "13cm", y: "11cm", width: "6cm", height: "3cm" }}}}><P><R>second</R></P></TextBox>
      <Shape key="turned" geometry="rect" frame={{{{ x: "2cm", y: "15cm", width: "3cm", height: "2cm", rotation: "30deg" }}}} />
      <Shape key="graded" geometry="rect" frame={{{{ x: "20cm", y: "15cm", width: "6cm", height: "3cm" }}}} {GRADIENT}><P><R>on a gradient</R></P></Shape>
    </Slide>"#
    )
}

#[test]
fn an_excerpt_separates_the_paragraphs_of_a_body() {
    let files = deck(
        r#"    <Slide layout="title-content" key="a">
      <Title>Report</Title>
      <TextBox key="two" frame={{ x: "2cm", y: "5cm", width: "12cm", height: "3cm" }}><P><R>Sales up 12%</R></P><P><R>New </R><R>customers</R></P></TextBox>
      <TextBox key="gap" frame={{ x: "2cm", y: "10cm", width: "12cm", height: "3cm" }}><P><R>first</R></P><P><R>  </R></P><P><R>last</R></P></TextBox>
      <TextBox key="br" frame={{ x: "2cm", y: "14cm", width: "12cm", height: "3cm" }}><P><R>line one</R><Br /><R>line two</R></P></TextBox>
    </Slide>"#,
    );
    let report = report(&files);
    let a = slide(&report, "a");
    let excerpt = |key: &str| {
        element(a, key)
            .text
            .as_ref()
            .expect("its text")
            .excerpt
            .clone()
    };
    assert_eq!(excerpt("two"), "Sales up 12% ¶ New customers");
    assert_eq!(excerpt("gap"), "first ¶ last");
    assert_eq!(excerpt("br"), "line one line two");
}

#[test]
fn every_element_is_reported_with_its_text_measured_at_its_final_frame() {
    let files = deck(&elements_slide());
    let report = report(&files);
    let a = slide(&report, "a");

    let long = element(a, "long");
    assert_eq!(long.placed_by, "frame");
    let text = long.text.as_ref().expect("its text");
    assert!(text.excerpt.starts_with("one two three"), "{text:#?}");
    assert!(text.excerpt.ends_with('…') && text.excerpt.chars().count() == 41);
    assert!(text.lines > text.capacity, "{text:#?}");
    assert_eq!(text.overflow_lines, text.lines - text.capacity);
    assert!(text.overflow.emu > 0);
    let fits = text.fitting_size.expect("a size at which it fits");
    assert!(fits > 0.0 && fits < text.applied_size, "{text:#?}");
    assert_eq!(text.autofit_size, text.applied_size);

    // The title placeholder sits at the frame its layout gives it, and is measured there.
    let title = a
        .elements
        .iter()
        .find(|e| matches!(&e.placeholder, Some((t, _)) if t == "title"))
        .expect("the title");
    assert_eq!(title.placed_by, "placeholder");
    let title_text = title.text.as_ref().expect("the title's text");
    assert_eq!(
        (title_text.excerpt.as_str(), title_text.lines),
        ("Report", 1)
    );
    assert!(title_text.capacity >= 1);
    assert!(title_text.fitting_size.is_none());

    let out = element(a, "out");
    assert_eq!(out.off_slide.len(), 1, "{out:#?}");
    assert_eq!(out.off_slide[0].edge, "right");
    // 30cm + 6cm on a slide 33.867cm wide.
    assert!(
        (out.off_slide[0].distance.value - 2.13).abs() < 0.01,
        "{out:#?}"
    );

    let index = |key: &str| {
        a.elements
            .iter()
            .position(|e| e.key.as_deref() == Some(key))
            .expect("the element")
    };
    let overlap = a
        .overlaps
        .iter()
        .find(|o| o.first == index("o1") && o.second == index("o2"))
        .unwrap_or_else(|| panic!("o1 and o2 overlap: {:#?}", a.overlaps));
    assert_eq!((overlap.width.value, overlap.height.value), (3.0, 2.0));

    assert_eq!(element(a, "turned").render_reasons, ["transform"]);
    assert_eq!(
        element(a, "graded").render_reasons,
        ["background-not-solid"]
    );
    assert!(element(a, "o1").render_reasons.is_empty());
    assert_eq!(a.to_render, 2);
}

#[test]
fn a_slide_carries_its_fingerprint_and_composition_and_alike_slides_make_a_run() {
    let alike = |key: &str| {
        format!(
            r#"    <Slide layout="title-content" key="{key}">
      <Title>Same</Title>
      <Shape key="s" geometry="roundRect" frame={{{{ x: "2cm", y: "5cm", width: "4cm", height: "3cm" }}}}><P><R>one</R></P></Shape>
      <Shape key="t" geometry="rect" frame={{{{ x: "8cm", y: "5cm", width: "4cm", height: "3cm" }}}} />
    </Slide>"#
        )
    };
    let steps = r#"    <Slide layout="title-content" key="steps">
      <ChevronSteps key="flow" items={["plan", "build", "ship"]} stepHeight="2cm" position="absolute" inset="5cm auto auto 2cm" width="20cm" />
    </Slide>"#;
    let files = deck(&[alike("x"), alike("y"), elements_slide(), steps.to_string()].join("\n"));
    let report = report(&files);
    let (x, y, a) = (
        slide(&report, "x"),
        slide(&report, "y"),
        slide(&report, "a"),
    );
    assert_eq!(x.fingerprint, y.fingerprint);
    assert_ne!(x.fingerprint.hash, a.fingerprint.hash);
    assert_eq!(x.fingerprint.hash.len(), 16);
    assert!(x.fingerprint.description.contains("placeholders [title]"));
    assert_eq!(x.composition.presets.get("roundRect"), Some(&1));
    assert_eq!(x.composition.presets.get("rect"), Some(&1));
    // The title's line and the shape's.
    assert_eq!(x.composition.text_lines, 2);
    assert_eq!(x.composition.groups, 2);
    // One call however many shapes it makes.
    let steps = slide(&report, "steps");
    assert!(steps.elements.len() > 2, "{steps:#?}");
    assert_eq!(
        steps.composition.library.get("ChevronSteps"),
        Some(&1),
        "{steps:#?}"
    );
    assert_eq!(report.runs.len(), 1, "{:#?}", report.runs);
    let run = &report.runs[0];
    assert_eq!(
        (run.first.as_str(), run.last.as_str(), run.slides),
        ("x", "y", 2)
    );
    assert_eq!(run.composition.presets.get("roundRect"), Some(&2));
    assert_eq!(
        report.composition.text_lines,
        report
            .slides
            .iter()
            .map(|s| s.composition.text_lines)
            .sum::<usize>()
    );
}

const PLAN_TEXT: &str = r#"{
  "audience": "board",
  "purpose": "decision",
  "outcome": "approve",
  "coreMessage": "it pays back",
  "delivery": "presented",
  "readingMode": "balanced",
  "slides": [
    { "key": "a", "title": "Report", "coreMessage": "where we stand", "rhythm": "anchor" },
    { "key": "b", "title": "Cost", "coreMessage": "cost falls" },
    { "key": "c", "title": "The  ask", "coreMessage": "approve" }
  ]
}"#;

fn planned(slides: &str, plan: &str) -> Files {
    let mut files = deck(slides);
    files.insert(PLAN.into(), plan.as_bytes().to_vec());
    files
}

fn titled(key: &str, title: &str) -> String {
    format!(
        "    <Slide layout=\"title-content\" key=\"{key}\">\n      <Title>{title}</Title>\n    </Slide>"
    )
}

#[test]
fn the_plan_is_held_against_the_deck_and_its_warnings_name_the_slide() {
    let slides = [
        titled("a", "Report"),
        titled("c", "The\nask"),
        titled("d", "Extra"),
    ]
    .join("\n");
    let files = planned(&slides, PLAN_TEXT);
    let report = check(&files, ENTRY, None);
    assert!(report.passes(), "{report:#?}");
    let of = |code: Code| -> Vec<_> {
        report
            .diagnostics
            .iter()
            .filter(|d| d.code == code)
            .collect()
    };
    let missing = of(Code::PlanSlideMissing);
    assert_eq!(missing.len(), 1, "{report:#?}");
    assert_eq!(missing[0].actual.as_deref(), Some("b"));
    let at = missing[0].source.as_ref().expect("the plan's entry");
    assert_eq!((at.file.as_str(), at.line), (PLAN, 10));
    let unplanned = of(Code::PlanSlideUnplanned);
    assert_eq!(unplanned.len(), 1);
    assert_eq!(unplanned[0].actual.as_deref(), Some("d"));
    assert_eq!(unplanned[0].severity, Severity::Warning);
    // "The\nask" and "The  ask" are one title once white space is normalised.
    assert!(of(Code::PlanTitleMismatch).is_empty(), "{report:#?}");

    let mismatched = planned(&titled("a", "Status"), PLAN_TEXT);
    let report = check(&mismatched, ENTRY, None);
    let mismatch: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::PlanTitleMismatch)
        .collect();
    assert_eq!(mismatch.len(), 1, "{report:#?}");
    assert_eq!(mismatch[0].expected, ["Report"]);
}

/// The edit that replaces the first `from` in `file` with `to`, on one line.
fn edit(files: &Files, file: &str, from: &str, to: &str) -> SourceEdit {
    let text = String::from_utf8(files[file].clone()).expect("UTF-8");
    let at = text.find(from).expect("the text is in the file");
    let before = &text[..at];
    let line = before.matches('\n').count() + 1;
    let column = before[before.rfind('\n').map_or(0, |i| i + 1)..]
        .encode_utf16()
        .count()
        + 1;
    let (line, column) = (line as u32, column as u32);
    SourceEdit {
        file: file.into(),
        line,
        column,
        end_line: line,
        end_column: column + from.encode_utf16().count() as u32,
        text: to.into(),
        create: false,
        delete: false,
    }
}

#[test]
fn a_plan_that_does_not_read_is_an_error_and_refuses_edits_until_it_is_fixed() {
    let broken = PLAN_TEXT.replace("\"balanced\"", "\"dense\"");
    let files = planned(&titled("a", "Report"), &broken);
    let report = check(&files, ENTRY, None);
    assert!(!report.passes());
    let invalid: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::PlanInvalid)
        .collect();
    assert_eq!(invalid.len(), 1, "{report:#?}");
    assert_eq!(invalid[0].source.as_ref().map(|s| s.line), Some(7));

    // An edit elsewhere is refused while the plan stays broken.
    let elsewhere = edit(&files, ENTRY, "Report", "Status");
    let (outcome, kept) = apply_edit(
        &files,
        ENTRY,
        None,
        &EditRequest::source(vec![elsewhere]),
        None,
    )
    .expect("applies");
    assert!(!outcome.accepted, "{outcome:#?}");
    assert!(kept.is_none());
    assert_eq!(outcome.refused_by[0].code, Code::PlanInvalid);

    // The edit that fixes the plan is kept.
    let fix = edit(&files, PLAN, "\"dense\"", "\"balanced\"");
    let (outcome, kept) =
        apply_edit(&files, ENTRY, None, &EditRequest::source(vec![fix]), None).expect("applies");
    assert!(outcome.accepted, "{outcome:#?}");
    assert!(kept.is_some());
}

#[test]
fn the_deck_context_gives_capacity_conventions_policy_and_plan() {
    let slides = [
        titled("a", "Report"),
        titled("b", "Cost"),
        titled("c", "The ask"),
    ]
    .join("\n");
    let mut files = planned(&slides, PLAN_TEXT);
    files.insert(
        CONFIG.into(),
        br#"{ "policy": { "minFontSize": "12pt", "repetition": { "runLength": 3 } } }"#.to_vec(),
    );
    let (built, tree) = built(run(&files, ENTRY, None)).expect("the deck builds");
    let context = describe_deck(&built, &tree, &files, None);

    let body = context.masters[0].layouts[0]
        .placeholders
        .iter()
        .find(|p| p.kind == "body")
        .expect("the body placeholder");
    assert!(body.default_size.is_some_and(|s| s > 0.0), "{body:#?}");
    assert!(body.autofit.is_some());
    let scripts: Vec<&str> = body.capacity.iter().map(|c| c.script.as_str()).collect();
    // The quarterly master's slides hold no Hangul here: Latin alone.
    assert_eq!(scripts, ["latin"], "{body:#?}");
    let latin = &body.capacity[0];
    assert!(latin.lines > 1 && latin.chars_per_line > 10, "{latin:#?}");

    let title = context
        .conventions
        .iter()
        .find(|c| c.kind == "title" && c.property == "frame")
        .unwrap_or_else(|| panic!("{:#?}", context.conventions));
    assert_eq!((title.count, title.of), (3, 3));
    assert!(title.frame.is_some() && title.value.is_none());

    let policy = context.policy.as_ref().expect("the policy as written");
    assert_eq!(policy["minFontSize"], "12pt");
    assert_eq!(policy["repetition"]["runLength"], 3);

    let plan = context.plan.as_ref().expect("the plan");
    assert_eq!(plan.plan.as_ref().map(|p| p.slides.len()), Some(3));
    assert!(plan.diagnostics.is_empty(), "{:#?}", plan.diagnostics);
}

#[test]
fn hangul_on_a_slide_adds_its_capacity() {
    let files = deck(&titled("a", "다음 분기 계획"));
    let (built, tree) = built(run(&files, ENTRY, None)).expect("the deck builds");
    let context = describe_deck(&built, &tree, &files, None);
    let body = context.masters[0].layouts[0]
        .placeholders
        .iter()
        .find(|p| p.kind == "body")
        .expect("the body placeholder");
    let hangul = body
        .capacity
        .iter()
        .find(|c| c.script == "hangul")
        .unwrap_or_else(|| panic!("{body:#?}"));
    let latin = &body.capacity[0];
    assert_eq!(hangul.lines, latin.lines);
    // A Hangul syllable is wider than a Latin letter.
    assert!(hangul.chars_per_line < latin.chars_per_line, "{body:#?}");
}

#[test]
fn the_diff_report_names_elements_by_path_so_an_insertion_moves_nothing_else() {
    let before_slides = format!(
        "{}\n{}",
        titled("a", "Report"),
        r#"    <Slide layout="title-content" key="b">
      <Title>Cost</Title>
      <TextBox key="note" frame={{ x: "2cm", y: "5cm", width: "8cm", height: "2cm" }}><P><R>note</R></P></TextBox>
    </Slide>"#
    );
    let before_files = planned(&before_slides, PLAN_TEXT);
    let after_slides = before_slides.replace(
        "      <Title>Cost</Title>\n",
        "      <Title>Cost</Title>\n      <TextBox key=\"added\" frame={{ x: \"0.2cm\", y: \"5cm\", width: \"1.5cm\", height: \"2cm\" }}><P><R>new</R></P></TextBox>\n",
    ) + "\n" + &titled("z", "Extra");
    let after_files = planned(&after_slides, PLAN_TEXT);
    let snapshot = |files: &Files| {
        let checked = check(files, ENTRY, None);
        Snapshot::new(&report(files), &checked.diagnostics)
    };
    let diff = diff_report(&snapshot(&before_files), &snapshot(&after_files));
    assert!(diff.changed.is_empty(), "{:#?}", diff.changed);
    assert!(diff.removed.is_empty(), "{:#?}", diff.removed);
    assert!(
        diff.added
            .iter()
            .any(|n| n.starts_with("b/") && n.ends_with("TextBox[\"added\"]")),
        "{:#?}",
        diff.added
    );
    assert!(
        diff.added.iter().any(|n| n.starts_with("z/")),
        "{:#?}",
        diff.added
    );
    assert_eq!(
        diff.opened.iter().map(|d| d.code).collect::<Vec<_>>(),
        [Code::PlanSlideUnplanned]
    );
    assert!(diff.closed.is_empty());

    // Moving the note changes its frame and nothing else.
    let moved = before_slides.replace("x: \"2cm\", y: \"5cm\"", "x: \"3cm\", y: \"5cm\"");
    let diff = diff_report(
        &snapshot(&before_files),
        &snapshot(&planned(&moved, PLAN_TEXT)),
    );
    assert_eq!(diff.changed.len(), 1, "{:#?}", diff.changed);
    assert!(diff.changed[0].name.ends_with("TextBox[\"note\"]"));
    assert_eq!(diff.changed[0].fields, ["frame", "text"]);
}

#[test]
fn charts_diagrams_cropped_pictures_and_kept_overlaps_carry_their_render_reason() {
    let files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let quarterly = report(&files);
    let reasons = |key: &str| -> Vec<String> {
        slide(&quarterly, key)
            .elements
            .iter()
            .flat_map(|e| e.render_reasons.clone())
            .collect()
    };
    assert!(
        reasons("charts").iter().any(|r| r == "chart"),
        "{:?}",
        reasons("charts")
    );
    let charts = &slide(&quarterly, "charts").composition;
    assert_eq!(charts.charts, 2, "{charts:#?}");
    assert_eq!(charts.library.get("BarChart"), Some(&1), "{charts:#?}");
    assert_eq!(charts.library.get("PieChart"), Some(&1));
    assert!(
        reasons("plan").iter().any(|r| r == "smartart"),
        "{:?}",
        reasons("plan")
    );

    let files = deck(
        r#"    <Slide layout="title-content" key="a">
      <Picture key="cropped" src="img/logo.png" geometry="rect" frame={{ x: "2cm", y: "5cm", width: "5cm", height: "5cm" }} blipFill={{ srcRect: { l: 25000, t: 25000 } }} />
      <Picture key="whole" src="img/logo.png" geometry="rect" frame={{ x: "9cm", y: "5cm", width: "5cm", height: "5cm" }} />
      <Box group key="g" position="absolute" inset="12cm auto auto 20cm" width="8cm" height="4cm">
        <TextBox key="g1" position="absolute" inset="0cm auto auto 0cm" width="5cm" height="2cm">one</TextBox>
        <TextBox key="g2" position="absolute" inset="1cm auto auto 2cm" width="5cm" height="2cm">two</TextBox>
      </Box>
    </Slide>"#,
    );
    let files = {
        let mut files = files;
        let entry = String::from_utf8(files[ENTRY].clone()).expect("UTF-8");
        files.insert(
            ENTRY.into(),
            entry
                .replacen("import { Box,", "import { Box, Picture,", 1)
                .into_bytes(),
        );
        files
    };
    let report = report(&files);
    let a = slide(&report, "a");
    assert_eq!(element(a, "cropped").render_reasons, ["picture-effect"]);
    assert!(element(a, "whole").render_reasons.is_empty());
    assert_eq!(element(a, "g1").render_reasons, ["kept-warning"]);
    assert_eq!(element(a, "g2").render_reasons, ["kept-warning"]);
    assert!(a.overlaps.is_empty(), "{:#?}", a.overlaps);
}

#[test]
fn a_finding_the_config_keeps_gives_its_element_the_kept_warning_in_the_report() {
    let mut files = deck(&elements_slide());
    let reasons = |files: &Files| {
        let report = report(files);
        let a = slide(&report, "a");
        ["long", "out", "o1"].map(|key| element(a, key).render_reasons.clone())
    };
    let none = Vec::<String>::new;
    assert_eq!(reasons(&files), [none(), none(), none()]);
    files.insert(
        CONFIG.into(),
        format!(
            r#"{{ "review": {{ "kept": [ {{ "code": "layout-overflow", "file": "{ENTRY}", "reason": "the box is the source deck's" }} ] }} }}"#
        )
        .into_bytes(),
    );
    // Only the overflowing text's finding is kept: the element past the slide is not marked.
    assert_eq!(
        reasons(&files),
        [vec!["kept-warning".to_string()], none(), none()]
    );
}

#[test]
fn reading_a_deck_folder_keeps_its_plan_file() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("plan-folder");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".typeslides")).expect("the folder");
    std::fs::write(root.join(PLAN), PLAN_TEXT).expect("the plan");
    std::fs::write(root.join(".typeslides/notes.txt"), "not read").expect("a hidden file");
    std::fs::write(root.join(ENTRY), "export default null;").expect("the entry");
    let files = read_folder(&root).expect("the folder reads");
    assert_eq!(
        files.get(PLAN).map(Vec::as_slice),
        Some(PLAN_TEXT.as_bytes())
    );
    assert!(!files.contains_key(".typeslides/notes.txt"));
    std::fs::remove_dir_all(&root).expect("removed");
}
