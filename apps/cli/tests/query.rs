//! The query commands on the quarterly deck: JSON on stdout, the exit code that says
//! whether the answer is a failure, and `typeslides edit` writing only what it keeps.

use crate::common;

use std::io::{BufRead as _, BufReader, Cursor, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use common::quarterly_copy;
use serde_json::Value;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `typeslides <args>` without the app font set.
fn typeslides(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .args(args)
        .env_remove("TYPECORE_FONTS")
        .output()
        .expect("typeslides runs")
}

/// `typeslides <args>` without the app font set, `input` on its stdin.
fn typeslides_with_stdin(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .args(args)
        .env_remove("TYPECORE_FONTS")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("typeslides runs");
    child
        .stdin
        .take()
        .expect("a stdin")
        .write_all(input.as_bytes())
        .expect("the input is written");
    child.wait_with_output().expect("typeslides ends")
}

fn json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is JSON ({e}): {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

fn path(p: &Path) -> &str {
    p.to_str().expect("a UTF-8 path")
}

#[test]
fn check_prints_the_report_and_exits_by_its_errors() {
    let out = typeslides(&["check", path(&quarterly_copy("check")), "--json"]);
    assert!(out.status.success());
    let report = json(&out);
    assert_eq!(report["errors"], 0);
    assert_eq!(report["diagnostics"][0]["code"], "layout-estimated");

    let deck = quarterly_copy("check-error");
    let plan = deck.join("slides/plan.tsx");
    let text = std::fs::read_to_string(&plan).expect("the plan slide");
    std::fs::write(&plan, text.replacen("<Title>", "<Title colour=\"red\">", 1))
        .expect("the plan slide is written");
    let out = typeslides(&["check", path(&deck), "--json"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(json(&out)["errors"], 1);
}

/// `testing/fixtures/content-parts.pptx` with `edit` applied to its first slide, written
/// under the target directory as `<name>.pptx`.
fn patched_package(name: &str, edit: impl Fn(&str) -> String) -> PathBuf {
    let bytes =
        std::fs::read(repo().join("testing/fixtures/content-parts.pptx")).expect("the fixture");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("a package");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).expect("a part");
        let name = f.name().unwrap().into_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).expect("the part is read");
        if name == "ppt/slides/slide1.xml" {
            data = edit(&String::from_utf8(data).expect("XML")).into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .expect("a part is started");
        out.write_all(&data).expect("the part is written");
    }
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.pptx"));
    std::fs::write(&path, out.finish().expect("the package").into_inner())
        .expect("the package is written");
    path
}

#[test]
fn check_reports_a_packages_diagnostics_in_the_same_report() {
    let clean = patched_package("check-package-clean", str::to_string);
    let out = typeslides(&["check", path(&clean), "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let report = json(&out);
    assert_eq!(report["errors"], 0);
    assert_eq!(report["measured"], "Estimate");

    let outside = patched_package("check-package-outside", |xml| {
        xml.replacen(
            r#"<a:off x="571500" y="762000"/>"#,
            r#"<a:off x="99999999999999" y="762000"/>"#,
            1,
        )
    });
    let out = typeslides(&["check", path(&outside), "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let report = json(&out);
    assert_eq!(report["errors"], 1);
    assert_eq!(report["measured"], "Estimate");
    assert_eq!(report["diagnostics"][0]["code"], "value-range");
    assert_eq!(report["diagnostics"][0]["actual"], "99999999999999");
    let out = typeslides(&["check", path(&outside)]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("1 errors"),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn describe_and_layout_answer_in_json() {
    let deck = quarterly_copy("describe-layout");
    let out = typeslides(&["describe", path(&deck), "--json"]);
    assert!(out.status.success());
    let context = json(&out);
    assert_eq!(context["unit"], "cm");
    assert_eq!(context["masters"][0]["id"], "corporate");
    assert!(context["conventions"].is_array());
    let out = typeslides(&["layout", path(&deck), "--json"]);
    assert!(out.status.success());
    let report = json(&out);
    assert_eq!(report["measured"], "Estimate");
    assert_eq!(report["slides"][0]["key"], "cover");
    assert_eq!(
        report["slides"][0]["fingerprint"]["hash"]
            .as_str()
            .map(str::len),
        Some(16)
    );
}

#[test]
fn layout_text_quotes_an_excerpt_with_its_paragraphs_and_line_breaks_set_apart() {
    let deck = quarterly_copy("layout-excerpt");
    let plan = deck.join("slides/plan.tsx");
    let source = std::fs::read_to_string(&plan).expect("the plan slide");
    let source = source
        .replace(
            "import { SmartArt, Slide, Title }",
            "import { Br, P, R, SmartArt, Slide, TextBox, Title }",
        )
        .replace(
            "      <PlanComment />",
            "      <TextBox key=\"excerpted\" frame={{ x: \"1.27cm\", y: \"16cm\", width: \"12cm\", height: \"2cm\" }}>\
             <P><R>Sales up</R></P><P><R>New</R><Br /><R>customers</R></P></TextBox>\n      <PlanComment />",
        );
    std::fs::write(&plan, source).expect("the edited slide");

    let out = typeslides(&["layout", path(&deck)]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let line = stdout
        .lines()
        .find(|l| l.trim_start().starts_with("excerpted "))
        .unwrap_or_else(|| panic!("the element in {stdout}"));
    assert!(line.contains(": \"Sales up ¶ New customers\" "), "{line}");
}

#[test]
fn layout_of_named_slides_reports_them_alone_and_refuses_a_key_no_slide_has() {
    let deck = quarterly_copy("layout-slides");
    let out = typeslides(&["layout", path(&deck), "--json"]);
    let whole = json(&out);
    let out = typeslides(&[
        "layout",
        path(&deck),
        "--slide",
        "summary",
        "--slide",
        "plan",
        "--json",
    ]);
    assert!(out.status.success());
    let alone = json(&out);
    let keys: Vec<&str> = alone["slides"]
        .as_array()
        .expect("slides")
        .iter()
        .map(|s| s["key"].as_str().expect("a key"))
        .collect();
    assert_eq!(keys, ["plan", "summary"], "in deck order");
    assert_eq!(alone["selected"], serde_json::json!(["plan", "summary"]));
    let plan = whole["slides"]
        .as_array()
        .expect("slides")
        .iter()
        .find(|s| s["key"] == "plan")
        .expect("the plan slide");
    assert_eq!(&alone["slides"][0], plan);
    assert!(
        whole.get("selected").is_none(),
        "left out for the whole deck"
    );

    let out = typeslides(&["layout", path(&deck), "--slide", "closing", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let error = json(&out);
    assert_eq!(error["kind"], "unknown-slide");
    assert_eq!(error["key"], "closing");
}

#[test]
fn watch_answers_each_query_line_after_the_files_changed_as_a_fresh_command_does() {
    let deck = quarterly_copy("watch");
    let mut child = Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .args(["watch", path(&deck)])
        .env_remove("TYPECORE_FONTS")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("typeslides runs");
    let mut stdin = child.stdin.take().expect("a stdin");
    let mut lines = BufReader::new(child.stdout.take().expect("a stdout")).lines();
    let mut ask = |query: &str| -> Value {
        writeln!(stdin, "{query}").expect("the query is written");
        let line = lines.next().expect("an answer").expect("a line");
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"))
    };
    let first = ask("layout --slide plan");
    assert_eq!(first["selected"], serde_json::json!(["plan"]));

    let plan = deck.join("slides/plan.tsx");
    let source = std::fs::read_to_string(&plan).expect("the plan slide");
    std::fs::write(&plan, source.replacen("다음 분기 계획", "다음 계획", 1))
        .expect("the edited slide");
    let edited = ask("layout --slide plan");
    assert_ne!(edited, first, "the edit is read");
    let fresh = json(&typeslides(&[
        "layout",
        path(&deck),
        "--slide",
        "plan",
        "--json",
    ]));
    assert_eq!(edited, fresh);
    assert_eq!(
        ask("describe"),
        json(&typeslides(&["describe", path(&deck), "--json"]))
    );
    assert_eq!(
        ask("check"),
        json(&typeslides(&["check", path(&deck), "--json"]))
    );
    assert_eq!(ask("export out.pptx")["kind"], "query-invalid");
    assert_eq!(ask("describe --slide plan")["kind"], "query-invalid");

    drop(stdin);
    let status = child.wait().expect("typeslides ends");
    assert!(status.success(), "the end of the input ends the watch");
}

#[test]
fn a_query_with_no_answer_prints_its_error_and_exits_1() {
    let out = typeslides(&["children", "TextBx", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let error = json(&out);
    assert_eq!(error["kind"], "unknown-component");
    assert_eq!(error["nearest"][0], "TextBox");
    let out = typeslides(&["catalog", "search", "bullet", "list", "--json"]);
    assert!(out.status.success());
    assert_eq!(json(&out)[0]["name"], "BulletList");
}

#[test]
fn edit_writes_what_it_keeps_and_leaves_a_refused_edit_unwritten() {
    let deck = quarterly_copy("edit");
    let plan = deck.join("slides/plan.tsx");
    let before = std::fs::read_to_string(&plan).expect("the plan slide");
    let line = before
        .lines()
        .position(|l| l.contains("<Title>"))
        .expect("the title line")
        + 1;
    let column = before
        .lines()
        .nth(line - 1)
        .expect("the line")
        .find("<Title>")
        .expect("the tag")
        + 1;
    // The range from `from` units after the tag's start, `length` units long, becomes
    // `text`.
    let request = |from: usize, length: usize, text: &str| {
        let file = deck.join(format!("edit-{from}.json"));
        let edit = serde_json::json!({
            "edits": [{
                "file": "slides/plan.tsx",
                "line": line, "column": column + from,
                "end_line": line, "end_column": column + from + length,
                "text": text,
            }]
        });
        std::fs::write(&file, edit.to_string()).expect("the request is written");
        file
    };
    // A text the title takes is kept.
    let kept = request(
        "<Title>".len(),
        "다음 분기 계획".encode_utf16().count(),
        "내년 계획",
    );
    let out = typeslides(&["edit", path(&deck), "--edits", path(&kept), "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(json(&out)["accepted"], true);
    let after = std::fs::read_to_string(&plan).expect("the plan slide");
    assert!(after.contains("<Title>내년 계획</Title>"), "{after}");
    // A prop the title does not take is refused and nothing is written.
    let refused = request("<Title".len(), 0, " colour=\"red\"");
    let out = typeslides(&["edit", path(&deck), "--edits", path(&refused), "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let outcome = json(&out);
    assert_eq!(outcome["accepted"], false);
    assert!(!outcome["refused_by"].as_array().expect("a list").is_empty());
    assert_eq!(
        std::fs::read_to_string(&plan).expect("the plan slide"),
        after
    );
}

#[test]
fn types_says_whether_it_changed_the_declarations() {
    let deck = quarterly_copy("types");
    let declarations = deck.join(".typeslides/deck.d.ts");
    let _ = std::fs::remove_file(&declarations);
    let out = typeslides(&["types", path(&deck), "--json"]);
    assert!(out.status.success());
    assert_eq!(json(&out)["changed"], true);
    assert!(declarations.is_file());
    let out = typeslides(&["types", path(&deck), "--json"]);
    assert_eq!(json(&out)["changed"], false);
    assert_eq!(json(&out)["path"], ".typeslides/deck.d.ts");
}

#[test]
fn catalog_show_answers_a_card_page_by_page() {
    let out = typeslides(&["catalog", "show", "BulletList", "--json"]);
    assert!(out.status.success());
    let first = json(&out);
    assert_eq!(first["page"], 1);
    assert_eq!(first["content"]["name"], "BulletList");
    let pages = first["pages"].as_u64().expect("a page count");
    let past = (pages + 1).to_string();
    let out = typeslides(&["catalog", "show", "BulletList", "--page", &past, "--json"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(json(&out)["kind"], "no-page");
}

#[test]
fn edit_reads_its_edits_from_stdin() {
    let deck = quarterly_copy("edit-stdin");
    let plan = deck.join("slides/plan.tsx");
    let before = std::fs::read_to_string(&plan).expect("the plan slide");
    let (index, text) = before
        .lines()
        .enumerate()
        .find(|(_, l)| l.contains("<Title>"))
        .expect("the title line");
    let column = text.find("<Title>").expect("the tag") + "<Title>".len() + 1;
    let length = "다음 분기 계획".encode_utf16().count();
    // A bare list of edits, as well as an edit request, is read.
    let edits = serde_json::json!([{
        "file": "slides/plan.tsx",
        "line": index + 1, "column": column,
        "end_line": index + 1, "end_column": column + length,
        "text": "내년 계획",
    }]);
    let out = typeslides_with_stdin(
        &["edit", path(&deck), "--edits", "-", "--json"],
        &edits.to_string(),
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(json(&out)["accepted"], true);
    assert!(
        std::fs::read_to_string(&plan)
            .expect("the plan slide")
            .contains("<Title>내년 계획</Title>")
    );
    // What stdin holds that is no edit is refused before the deck is touched.
    let out = typeslides_with_stdin(&["edit", path(&deck), "--edits", "-", "--json"], "{}");
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("-: not an edit request"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn catalog_show_refuses_an_unknown_component_with_the_nearest_names() {
    let out = typeslides(&["catalog", "show", "TextBx", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let error = json(&out);
    assert_eq!(error["kind"], "unknown-component");
    assert_eq!(error["nearest"][0], "TextBox");
    let out = typeslides(&["catalog", "show", "KpiTile"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("\"KpiTile\"") && text.contains("(page 1 of"),
        "{text}"
    );
}

#[test]
fn catalog_patterns_find_by_words_and_by_intent() {
    let out = typeslides(&["catalog", "patterns", "figures", "--json"]);
    assert!(out.status.success());
    let hits = json(&out);
    assert_eq!(hits[0]["id"], "KpiRow", "{hits:#}");
    assert_eq!(hits[0]["example"], "catalog/examples/KpiRow.tsx");
    assert_eq!(hits[0]["schema"], "catalog/KpiRow.schema.json");
    let out = typeslides(&["catalog", "patterns", "--intent", "table-metric", "--json"]);
    assert!(out.status.success());
    let hits = json(&out);
    let ids: Vec<&str> = hits
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(|h| h["id"].as_str())
        .collect();
    assert_eq!(ids, vec!["TableMetric"]);
    let out = typeslides(&["catalog", "patterns", "--intent", "nothing", "--json"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown pattern intent `nothing`"));
    let out = typeslides(&["catalog", "patterns", "--limit", "2", "--json"]);
    assert_eq!(json(&out).as_array().expect("a list").len(), 2);
}

#[test]
fn catalog_patterns_against_a_deck_say_where_the_deck_places_them() {
    let deck = quarterly_copy("catalog-deck");
    let deck = deck.to_str().expect("a path");
    let out = typeslides(&["catalog", "patterns", "timeline", "--deck", deck, "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let hits = json(&out);
    assert_eq!(hits[0]["id"], "Timeline", "{hits:#}");
    // The quarterly deck has one slide layout, title and content: it holds a title.
    assert_eq!(hits[0]["deck"]["placement"], "placed", "{hits:#}");
    assert_eq!(hits[0]["deck"]["layout"], "title-content");
    let out = typeslides(&[
        "catalog",
        "patterns",
        "two options",
        "--deck",
        deck,
        "--json",
    ]);
    let hits = json(&out);
    assert_eq!(hits[0]["id"], "TwoOptions", "{hits:#}");
    assert_eq!(hits[0]["deck"]["placement"], "pattern-layout-missing");
    assert_eq!(hits[0]["deck"]["missing"], serde_json::json!(["body"]));
    // Without a deck, a hit has none.
    let out = typeslides(&["catalog", "patterns", "timeline", "--json"]);
    assert!(json(&out)[0].get("deck").is_none());
    let out = typeslides(&["catalog", "patterns", "--deck", "/no/such/deck"]);
    assert!(!out.status.success());
}

#[test]
fn check_fix_writes_the_safe_fixes_that_pass() {
    let deck = quarterly_copy("fix");
    let motion = deck.join("slides/motion.tsx");
    let text = std::fs::read_to_string(&motion).expect("the motion slide");
    std::fs::write(
        &motion,
        text.replacen("fill={{ scheme: \"accent2\" }}", "fill=\"#ED7D31\"", 1),
    )
    .expect("the hex color is written");
    let out = typeslides(&["check", path(&deck), "--fix", "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let outcome = json(&out);
    assert_eq!(outcome["changed"], serde_json::json!(["slides/motion.tsx"]));
    assert_eq!(outcome["fixes"][0]["applied"], true);
    let after = std::fs::read_to_string(&motion).expect("the motion slide");
    assert!(after.contains("fill={{ scheme: \"accent2\" }}"), "{after}");
}

#[test]
fn edit_takes_edits_by_element_and_prop_and_what_they_must_keep() {
    let deck = quarterly_copy("ast-edit");
    let plan = deck.join("slides/plan.tsx");
    let before = std::fs::read_to_string(&plan).expect("the plan slide");
    let at = |needle: &str| {
        let line = before
            .lines()
            .position(|l| l.contains(needle))
            .expect("the line");
        let column = before
            .lines()
            .nth(line)
            .expect("the line")
            .find(needle)
            .expect("in it");
        (line + 1, column + 1)
    };
    let (line, column) = at("<SmartArt");
    let request = |slide: &str| {
        serde_json::json!({
            "edits": [{
                "op": "set-value",
                "target": { "file": "slides/plan.tsx", "line": line, "column": column },
                "path": ["frame", "width"],
                "value": "\"19cm\"",
            }],
            "expect": { "slide": slide },
        })
    };
    let refused = deck.join("refused.json");
    std::fs::write(&refused, request("summary").to_string()).expect("written");
    let out = typeslides(&["edit", path(&deck), "--edits", path(&refused), "--json"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        !json(&out)["unexpected"]
            .as_array()
            .expect("a list")
            .is_empty()
    );
    assert_eq!(
        std::fs::read_to_string(&plan).expect("the plan slide"),
        before
    );

    let kept = deck.join("kept.json");
    std::fs::write(&kept, request("plan").to_string()).expect("written");
    let out = typeslides(&["edit", path(&deck), "--edits", path(&kept), "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let after = std::fs::read_to_string(&plan).expect("the plan slide");
    assert!(
        after.contains("width: \"19cm\", height: \"6cm\""),
        "{after}"
    );
}

#[test]
fn edit_swaps_a_design_and_names_what_it_hides() {
    let deck = quarterly_copy("design");
    let summary = deck.join("slides/summary.tsx");
    let text = std::fs::read_to_string(&summary).expect("the summary slide");
    let text = text
        .replacen("import { BulletList,", "import { BulletList, KpiTile,", 1)
        .replacen(
            "      <DateTime key=\"date\" />",
            "      <KpiTile key=\"kpi\" design=\"basic\" position=\"absolute\" inset=\"13cm auto auto 2cm\" width=\"6cm\" label=\"매출\" value=\"412억\" delta=\"+18%\" />\n      <DateTime key=\"date\" />",
            1,
        );
    std::fs::write(&summary, text).expect("the slide writes");
    let element = "Presentation[0]/Section[2]/Slide[\"summary\"]/KpiTile[\"kpi\"]";
    let out = typeslides(&[
        "edit",
        path(&deck),
        "--element",
        element,
        "--design",
        "headline",
        "--json",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let after = std::fs::read_to_string(&summary).expect("the summary slide");
    assert!(after.contains("design=\"headline\""), "{after}");
    assert!(after.contains("delta=\"+18%\""), "{after}");
    let out = typeslides(&[
        "edit",
        path(&deck),
        "--element",
        element,
        "--hidden",
        "--json",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let hidden = json(&out);
    assert_eq!(hidden["hidden"], serde_json::json!(["delta"]));
    assert_eq!(hidden["drawn_by"], serde_json::json!(["basic"]));
}

#[test]
fn edit_swaps_a_chart_to_another_kind_and_refuses_one_without_a_mapping() {
    let deck = quarterly_copy("component");
    let charts = deck.join("slides/charts.tsx");
    let element = "Presentation[0]/Section[2]/Slide[\"charts\"]/BarChart[\"revenue\"]";
    let out = typeslides(&[
        "edit",
        path(&deck),
        "--element",
        element,
        "--component",
        "LineChart",
        "--json",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let after = std::fs::read_to_string(&charts).expect("the charts slide");
    assert!(after.contains("<LineChart design=\"basic\""), "{after}");
    let element = "Presentation[0]/Section[2]/Slide[\"charts\"]/PieChart[\"share\"]";
    let out = typeslides(&[
        "edit",
        path(&deck),
        "--element",
        element,
        "--component",
        "KpiTile",
    ]);
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr)
            .contains("PieChart declares no role mapping to KpiTile"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn migrate_designs_lists_with_check_and_writes_without() {
    let deck = quarterly_copy("migrate");
    let summary = deck.join("slides/summary.tsx");
    let text = std::fs::read_to_string(&summary).expect("the summary slide");
    let text = text
        .replacen("import { BulletList,", "import { BulletList, TakeawayBand,", 1)
        .replacen(
            "      <DateTime key=\"date\" />",
            "      <TakeawayBand key=\"band\" frame={{ x: \"10cm\", y: \"13cm\", width: \"20cm\", height: \"2cm\" }}>신규 고객이 성장을 이끈다</TakeawayBand>\n      <DateTime key=\"date\" />",
            1,
        );
    std::fs::write(&summary, &text).expect("the slide writes");
    let out = typeslides(&["migrate-designs", path(&deck), "--check", "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report = json(&out);
    assert_eq!(report["written"], false);
    assert_eq!(report["migrated"][0]["alias"], "TakeawayBand");
    assert_eq!(std::fs::read_to_string(&summary).expect("unchanged"), text);
    let out = typeslides(&["migrate-designs", path(&deck), "--ui-language", "ko"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("쓴 파일: slides/summary.tsx"),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let after = std::fs::read_to_string(&summary).expect("the summary slide");
    assert!(
        after.contains("<KeyMessage design=\"band\" key=\"band\""),
        "{after}"
    );
    assert!(!after.contains("TakeawayBand"), "{after}");
}

#[cfg(unix)]
#[test]
fn a_deck_file_linked_out_of_the_deck_is_refused_by_name_in_a_command_and_in_watch() {
    let deck = quarterly_copy("confine-link");
    let outside = deck.with_file_name("confine-link-outside.txt");
    std::fs::write(&outside, "secret").expect("an outside file");
    std::os::unix::fs::symlink(&outside, deck.join("leak.txt")).expect("a link");

    let out = typeslides(&["check", path(&deck)]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("leak.txt") && stderr.contains("outside the document folder"),
        "{stderr}"
    );

    let out = typeslides_with_stdin(&["watch", path(&deck)], "describe\n");
    let answer = String::from_utf8_lossy(&out.stdout);
    assert!(
        answer.contains("leak.txt") && answer.contains("outside the document folder"),
        "{answer}"
    );
}

#[cfg(unix)]
#[test]
fn writes_into_the_deck_through_a_link_out_of_it_are_refused() {
    let deck = quarterly_copy("confine-write");
    let outside = deck.with_file_name("confine-write-elsewhere");
    let _ = std::fs::remove_dir_all(&outside);
    std::fs::create_dir_all(&outside).expect("an outside folder");
    // The declarations `typeslides types` writes, a link out of the deck in their place.
    let declarations = deck.join(".typeslides/deck.d.ts");
    let _ = std::fs::remove_file(&declarations);
    std::os::unix::fs::symlink(outside.join("deck.d.ts"), &declarations).expect("a link");
    let out = typeslides(&["types", path(&deck)]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("outside the document folder"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    std::fs::remove_file(&declarations).expect("the link removed");

    // An export named inside the deck, under a hidden folder the deck reading skips, linked
    // out of it.
    std::os::unix::fs::symlink(&outside, deck.join(".out")).expect("a link");
    let target = deck.join(".out/deck.pptx");
    let out = typeslides(&["export", path(&deck), path(&target)]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("outside the document folder"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(std::fs::read_dir(&outside).expect("reads").count(), 0);
}

/// Exports the deck to `target` and asserts the write is refused and `outside` stays empty.
#[cfg(unix)]
fn export_is_refused(deck: &Path, target: &Path, outside: &Path) {
    let out = typeslides(&["export", path(deck), path(target)]);
    assert_eq!(out.status.code(), Some(1), "{}", target.display());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("outside the document folder"), "{stderr}");
    assert_eq!(std::fs::read_dir(outside).expect("reads").count(), 0);
}

#[cfg(unix)]
#[test]
fn an_output_reaching_the_deck_through_a_link_or_another_case_is_written_as_a_deck_file() {
    let deck = quarterly_copy("confine-output");
    let scratch = deck.with_file_name("confine-output-around");
    let _ = std::fs::remove_dir_all(&scratch);
    let outside = scratch.join("elsewhere");
    std::fs::create_dir_all(&outside).expect("an outside folder");
    // A hidden folder, which the deck reading skips, linked out of the deck.
    std::os::unix::fs::symlink(&outside, deck.join(".out")).expect("a link out of the deck");

    // A path outside the deck as written that leads into it through a link.
    std::os::unix::fs::symlink(&deck, scratch.join("into")).expect("a link into the deck");
    export_is_refused(&deck, &scratch.join("into/.out/deck.pptx"), &outside);
    let out = typeslides(&["export", path(&deck), path(&scratch.join("into/deck.pptx"))]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(deck.join("deck.pptx").is_file());

    // The deck folder named in another case, which a case-insensitive volume finds.
    let upper = deck.with_file_name("CONFINE-OUTPUT");
    if upper.exists() {
        export_is_refused(&deck, &upper.join(".out/deck.pptx"), &outside);
    }
}

/// Waits until `path` exists, for at most a minute.
#[cfg(unix)]
fn wait_for(path: &Path) {
    let start = std::time::Instant::now();
    while !path.exists() {
        assert!(start.elapsed().as_secs() < 60, "{} appears", path.display());
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Waits until `child` ends, for at most a minute, answering its status.
#[cfg(unix)]
fn wait_end(child: &mut std::process::Child) -> std::process::ExitStatus {
    let start = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait().expect("the server's state") {
            return status;
        }
        assert!(start.elapsed().as_secs() < 60, "the served watch ends");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// `typeslides watch --serve <deck>` without the app font set.
#[cfg(unix)]
fn serve(deck: &Path, idle: &str) -> std::process::Child {
    Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .args(["watch", path(deck), "--serve", "--idle", idle])
        .env_remove("TYPECORE_FONTS")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("typeslides serves")
}

#[cfg(unix)]
#[test]
fn a_served_watch_answers_clients_in_turn_only_for_its_owner_and_stops_when_asked() {
    use std::os::unix::fs::PermissionsExt as _;

    let deck = quarterly_copy("served-watch");
    let mut server = serve(&deck, "120");
    let socket = deck.join(".typeslides/watch/socket");
    wait_for(&socket);
    let mode = |p: &Path| std::fs::metadata(p).expect("a file").permissions().mode() & 0o777;
    assert_eq!(mode(&deck.join(".typeslides/watch")), 0o700);
    assert_eq!(mode(&socket), 0o600);
    // Two clients at once: each is answered whole, as the command itself answers.
    let ask = |query: &'static str| {
        let deck = deck.clone();
        std::thread::spawn(move || typeslides(&["query", path(&deck), query]))
    };
    let (first, second) = (ask("check"), ask("check"));
    let (first, second) = (
        first.join().expect("a client"),
        second.join().expect("a client"),
    );
    let fresh = json(&typeslides(&["check", path(&deck), "--json"]));
    assert!(first.status.success(), "{first:?}");
    assert_eq!(json(&first), fresh);
    assert_eq!(json(&second), fresh);
    // An error is an answer too, and the client says so by its exit code.
    let paginate = typeslides(&["query", path(&deck), "paginate"]);
    assert_eq!(paginate.status.code(), Some(1), "{paginate:?}");
    assert_eq!(json(&paginate)["kind"], "document-unreadable");
    // A second server for the same deck is refused while the first serves.
    let mut other = serve(&deck, "120");
    assert!(!wait_end(&mut other).success());
    let stop = typeslides(&["query", path(&deck), "stop"]);
    assert!(stop.status.success(), "{stop:?}");
    assert!(wait_end(&mut server).success());
    assert!(!socket.exists(), "the socket is removed");
    assert!(
        deck.join(".typeslides/measures.json").is_file(),
        "the measurements are kept"
    );
    // With no server, the query is answered by a watch made for it.
    let alone = typeslides(&["query", path(&deck), "check"]);
    assert_eq!(json(&alone), fresh);
    assert_eq!(
        typeslides(&["query", path(&deck), "stop"]).status.code(),
        Some(1)
    );
}

#[cfg(unix)]
#[test]
fn a_served_watch_stops_once_no_query_arrives_for_its_idle_time() {
    let deck = quarterly_copy("served-watch-idle");
    let mut server = serve(&deck, "1");
    let socket = deck.join(".typeslides/watch/socket");
    wait_for(&socket);
    assert!(wait_end(&mut server).success());
    assert!(!socket.exists());
}
