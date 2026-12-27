//! `typeslides batch` (`docs/design/deck-inputs.md`, 「일괄 생성」): the files, the report in both
//! languages, the exit codes and the output folder that must lie outside the deck.

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use zip::ZipArchive;

/// A folder under the target directory named for one test, removed first.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    // A run's leftovers from an earlier test run, named for this test.
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// `typeslides <args>` without the app font set.
fn typeslides(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .args(args)
        .env_remove("TYPECORE_FONTS")
        .output()
        .expect("typeslides runs")
}

fn path(p: &Path) -> &str {
    p.to_str().expect("a UTF-8 path")
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).expect("UTF-8 output")
}

fn json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is JSON ({e}): {}\nstderr: {}",
            stdout(out),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn write(deck: &Path, file: &str, text: &str) {
    let target = deck.join(file);
    std::fs::create_dir_all(target.parent().expect("a parent")).expect("a folder");
    std::fs::write(target, text).expect("a file");
}

const SETTINGS: &str = r#"{
  "rows": { "file": "data/customers.csv", "key": "company" },
  "variables": { "client": "company", "amount": "amount" },
  "name": "{company} proposal",
  "out": "../out"
}"#;

/// A new deck whose cover reads two variables, with the batch settings and three customers.
fn deck(name: &str, settings: &str, data: &str) -> PathBuf {
    let deck = scratch(name).join("deck");
    assert!(typeslides(&["new", path(&deck)]).status.success());
    write(
        &deck,
        ".typeslides/config.json",
        r#"{ "variables": "variables.ts" }"#,
    );
    write(
        &deck,
        "variables.ts",
        concat!(
            "/** @variable {\"label\":\"Client\",\"kind\":\"text\"} */\n",
            "export const client = \"Default Co\";\n",
            "/** @variable {\"label\":\"Amount\",\"kind\":\"number\"} */\n",
            "export const amount = 1;\n",
        ),
    );
    write(
        &deck,
        "slides/cover.tsx",
        concat!(
            "import { CenteredTitle, Slide, Subtitle } from \"@typeslides/components\";\n",
            "import { amount, client } from \"../variables\";\n\n",
            "export default function Cover() {\n",
            "  return (\n",
            "    <Slide layout=\"title\" key=\"cover\">\n",
            "      <CenteredTitle>{client}</CenteredTitle>\n",
            "      <Subtitle>{amount}</Subtitle>\n",
            "    </Slide>\n",
            "  );\n",
            "}\n",
        ),
    );
    write(&deck, "data/customers.csv", data);
    write(&deck, ".typeslides/batch.json", settings);
    deck
}

const CUSTOMERS: &str = "company,amount\nAlpha,1200\nBeta,980\nGamma,40\n";

#[test]
fn a_file_is_written_for_each_row_and_a_second_run_skips_or_overwrites_it() {
    let deck = deck("batch-files", SETTINGS, CUSTOMERS);
    let out_dir = deck.parent().expect("a parent").join("out");
    let out = typeslides(&["batch", path(&deck), "--json"]);
    assert!(out.status.success(), "{}", stdout(&out));
    let report = json(&out);
    assert_eq!(report["written"], 3);
    let rows = report["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["key"], "Alpha");
    assert_eq!(rows[0]["status"], "ok");
    assert_eq!(rows[0]["files"][0]["outcome"], "written");
    for name in ["Alpha", "Beta", "Gamma"] {
        let bytes = std::fs::read(out_dir.join(format!("{name} proposal.pptx"))).expect("a file");
        assert_eq!(&bytes[..2], b"PK", "{name} is a package");
    }
    // Every file of a run says it was saved at the time given.
    let at = "2026-01-02T03:04:05Z";
    let dated = typeslides(&["batch", path(&deck), "--saved-at", at, "--json"]);
    assert_eq!(json(&dated)["written"], 3);
    for name in ["Alpha", "Beta", "Gamma"] {
        let bytes = std::fs::read(out_dir.join(format!("{name} proposal.pptx"))).expect("a file");
        let mut zip = ZipArchive::new(Cursor::new(bytes)).expect("a package");
        let mut core = String::new();
        zip.by_name("docProps/core.xml")
            .expect("core properties")
            .read_to_string(&mut core)
            .expect("text");
        assert!(core.contains(at), "{name}: {core}");
    }
    let skipped = typeslides(&["batch", path(&deck), "--existing", "skip", "--json"]);
    assert!(skipped.status.success());
    assert_eq!(json(&skipped)["skipped"], 3);
    let again = typeslides(&["batch", path(&deck), "--json"]);
    assert_eq!(json(&again)["written"], 3);
}

#[test]
fn formats_rows_and_keys_choose_what_is_written() {
    let settings = SETTINGS.replace("\"name\"", "\"formats\": [\"pptx\", \"pdf\"],\n  \"name\"");
    let deck = deck("batch-pdf", &settings, CUSTOMERS);
    let out_dir = deck.parent().expect("a parent").join("out");
    let out = typeslides(&["batch", path(&deck), "--only", "Beta", "--json"]);
    assert!(out.status.success(), "{}", stdout(&out));
    let pdf = std::fs::read(out_dir.join("Beta proposal.pdf")).expect("a PDF");
    assert_eq!(&pdf[..4], b"%PDF");
    assert!(out_dir.join("Beta proposal.pptx").exists());
    assert!(!out_dir.join("Alpha proposal.pptx").exists());
    let out = typeslides(&["batch", path(&deck), "--rows", "4-4", "--check", "--json"]);
    let rows: Vec<Value> = json(&out)["rows"].as_array().expect("rows").clone();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["key"], "Gamma");
    assert!(
        !out_dir.join("Gamma proposal.pdf").exists(),
        "a check writes nothing"
    );
}

#[test]
fn the_report_is_written_in_the_language_asked_for() {
    let deck = deck("batch-language", SETTINGS, CUSTOMERS);
    let english = typeslides(&["batch", path(&deck), "--check"]);
    assert!(english.status.success());
    let text = stdout(&english);
    assert!(text.contains("row 2 Alpha (default): ok"), "{text}");
    assert!(
        text.contains("3 rows checked: 3 ok, 0 held, 0 with errors"),
        "{text}"
    );
    let korean = typeslides(&["batch", path(&deck), "--check", "--ui-language", "ko"]);
    let text = stdout(&korean);
    assert!(text.contains("2번 행 Alpha (default): 정상"), "{text}");
    assert!(text.contains("행 3개 검사"), "{text}");
    let help = typeslides(&["batch", "--help", "--ui-language", "ko"]);
    assert!(stdout(&help).contains("모든 행을 검사하고 파일을 쓰지 않습니다"));
    let help = typeslides(&["batch", "--help"]);
    assert!(stdout(&help).contains("check every row and write nothing"));
}

#[test]
fn a_row_that_cannot_be_made_ends_the_run_with_exit_code_1() {
    let deck = deck(
        "batch-error",
        SETTINGS,
        "company,amount\nAlpha,1200\nBeta,many\n",
    );
    let out_dir = deck.parent().expect("a parent").join("out");
    let out = typeslides(&["batch", path(&deck), "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let report = json(&out);
    assert_eq!(report["rows"][1]["status"], "error");
    assert_eq!(
        report["rows"][1]["diagnostics"][0]["code"],
        "batch-value-type"
    );
    assert_eq!(report["not_made"], 1);
    assert!(out_dir.join("Alpha proposal.pptx").exists());
    assert!(!out_dir.join("Beta proposal.pptx").exists());
}

#[test]
fn an_output_folder_inside_the_deck_folder_is_refused_however_it_is_written() {
    let deck = deck(
        "batch-inside",
        &SETTINGS.replace("../out", "build"),
        CUSTOMERS,
    );
    let out = typeslides(&["batch", path(&deck), "--json"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(json(&out)["problems"][0]["code"], "batch-invalid");
    assert!(!deck.join("build").exists());
    // The flag replaces the setting, and is judged where the folder is, not how it is spelled.
    let inside = deck.join("sub/../more");
    let out = typeslides(&["batch", path(&deck), "--out", path(&inside), "--json"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(json(&out)["problems"][0]["code"], "batch-invalid");
    let elsewhere = deck.parent().expect("a parent").join("elsewhere");
    let out = typeslides(&["batch", path(&deck), "--out", path(&elsewhere), "--json"]);
    assert!(out.status.success(), "{}", stdout(&out));
    assert!(elsewhere.join("Alpha proposal.pptx").exists());
}

#[test]
fn a_usage_mistake_exits_2_and_names_the_option() {
    let deck = deck("batch-usage", SETTINGS, CUSTOMERS);
    for (args, said) in [
        (vec!["batch"], "needs <deck-folder>"),
        (
            vec!["batch", path(&deck), "--rows", "9"],
            "--rows takes two row numbers",
        ),
        (
            vec!["batch", path(&deck), "--existing", "keep"],
            "overwrite or skip",
        ),
        (
            vec!["batch", path(&deck), "--nope"],
            "unknown option `--nope`",
        ),
    ] {
        let out = typeslides(&args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(said),
            "{args:?}"
        );
    }
}

#[test]
fn a_deck_cannot_choose_a_folder_beyond_the_one_beside_it_but_the_flag_can() {
    let deck = deck(
        "batch-beyond",
        &SETTINGS.replace("../out", "../../escape"),
        CUSTOMERS,
    );
    let escape = deck
        .parent()
        .expect("a parent")
        .parent()
        .expect("a grandparent")
        .join("escape");
    let out = typeslides(&["batch", path(&deck), "--json"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(json(&out)["problems"][0]["code"], "batch-invalid");
    assert!(!escape.exists());
    let chosen = deck.parent().expect("a parent").join("chosen");
    let out = typeslides(&["batch", path(&deck), "--out", path(&chosen), "--json"]);
    assert!(out.status.success(), "{}", stdout(&out));
    assert!(chosen.join("Alpha proposal.pptx").exists());
    assert!(!escape.exists());
}
