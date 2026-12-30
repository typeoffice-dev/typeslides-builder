//! `typeslides edit` words what it prints for a person in the language `--ui-language` names, and
//! its JSON answer is the same in every language.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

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

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// A new deck and the path of its first element.
fn deck_with_title(name: &str) -> (PathBuf, Value) {
    let deck = scratch(name);
    assert!(typeslides(&["new", path(&deck)]).status.success());
    let layout = typeslides(&["layout", path(&deck), "--json"]);
    let layout: Value = serde_json::from_slice(&layout.stdout).expect("a layout");
    let title = layout["slides"][0]["elements"][0]["path"].clone();
    (deck, title)
}

/// The edit file of `prop` set on the element `title`.
fn edit_file(deck: &Path, title: &Value, prop: &str, value: &str) -> PathBuf {
    let request = serde_json::json!({ "edits": [{
        "op": "set-prop",
        "target": { "element": title },
        "prop": prop,
        "value": value,
    }] });
    let file = deck.join(format!("edit-{prop}.json"));
    std::fs::write(&file, request.to_string()).expect("the edits");
    file
}

const FRAME: &str = "{ x: \"2cm\", y: \"2cm\", width: \"20cm\", height: \"3cm\" }";

#[test]
fn a_kept_edit_is_reported_in_the_language_asked_for() {
    let (deck, title) = deck_with_title("edit-language-kept");
    let edits = edit_file(&deck, &title, "frame", FRAME);
    let out = typeslides(&[
        "edit",
        path(&deck),
        "--edits",
        path(&edits),
        "--ui-language",
        "ko",
    ]);
    let text = stdout(&out);
    assert!(out.status.success(), "{text}{}", stderr(&out));
    assert!(text.contains("반영한 파일: "), "{text}");
    assert!(text.contains("바뀐 항목: cover/"), "{text}");
    assert!(text.contains("오류 0개, 경고 "), "{text}");
    assert!(
        !text.contains("kept:") && !text.contains("errors,"),
        "{text}"
    );
    // The same edit, applied again, is kept and reported in English by default.
    let (deck, title) = deck_with_title("edit-language-kept-en");
    let edits = edit_file(&deck, &title, "frame", FRAME);
    let text = stdout(&typeslides(&["edit", path(&deck), "--edits", path(&edits)]));
    assert!(text.contains("kept: "), "{text}");
    assert!(text.contains("0 errors, "), "{text}");
}

#[test]
fn a_refused_edit_is_reported_in_the_language_asked_for_and_its_json_does_not_change() {
    let (deck, title) = deck_with_title("edit-language-refused");
    let edits = edit_file(&deck, &title, "colour", "\"red\"");
    let args = |extra: &'static [&'static str]| {
        let mut args = vec!["edit", path(&deck), "--edits", path(&edits)];
        args.extend_from_slice(extra);
        args
    };
    let korean = typeslides(&args(&["--ui-language", "ko"]));
    assert_eq!(korean.status.code(), Some(1));
    let text = stdout(&korean);
    assert!(
        text.contains("거부했습니다. 파일은 바뀌지 않았습니다:"),
        "{text}"
    );
    assert!(text.contains("오류: "), "{text}");
    let english = typeslides(&args(&[]));
    assert!(stdout(&english).contains("refused, the files are as they were:"));
    let korean = typeslides(&args(&["--json", "--ui-language", "ko"]));
    let english = typeslides(&args(&["--json"]));
    assert_eq!(korean.stdout, english.stdout);
    let outcome: Value = serde_json::from_slice(&english.stdout).expect("JSON");
    assert_eq!(outcome["accepted"], false);
}

#[test]
fn the_errors_of_the_command_are_worded_in_the_language_asked_for() {
    let (deck, _) = deck_with_title("edit-language-errors");
    let deck = path(&deck);
    let out = typeslides(&["edit", deck, "--bogus", "--ui-language", "ko"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        stderr(&out).contains("알 수 없는 옵션 `--bogus`"),
        "{}",
        stderr(&out)
    );
    assert!(
        stderr(&out).contains("--ui-language en|ko"),
        "{}",
        stderr(&out)
    );
    let out = typeslides(&["edit", deck, "--ui-language", "ko"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        stderr(&out).contains("다음 중 하나가 필요합니다"),
        "{}",
        stderr(&out)
    );
    let out = typeslides(&[
        "edit",
        deck,
        "--edits",
        "missing.json",
        "--ui-language",
        "ko",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("파일을 읽을 수 없습니다 (missing.json)"),
        "{}",
        stderr(&out)
    );
    let out = typeslides(&[
        "edit",
        "no-such-deck",
        "--edits",
        "-",
        "--ui-language",
        "ko",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("덱 폴더를 읽을 수 없습니다 (no-such-deck)"),
        "{}",
        stderr(&out)
    );
    let out = typeslides(&["edit", deck, "--edits", "-", "--ui-language", "fr"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        stderr(&out).contains("--ui-language takes en or ko"),
        "{}",
        stderr(&out)
    );
    let out = typeslides(&["edit", deck, "--bogus"]);
    assert!(
        stderr(&out).contains("unknown option `--bogus`"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn the_help_of_the_command_is_printed_in_the_language_asked_for() {
    let korean = typeslides(&["edit", "--help", "--ui-language", "ko"]);
    assert!(korean.status.success());
    assert!(stdout(&korean).contains("같은 검사를 거쳐 슬라이드 레이아웃을 바꿉니다"));
    let english = typeslides(&["edit", "--help"]);
    assert!(stdout(&english).contains("Change the slide's layout through the same check"));
}

#[test]
fn a_layout_plan_and_a_design_swap_are_worded_in_the_language_asked_for() {
    let (deck, _) = deck_with_title("edit-language-queries");
    let slide = "Presentation[0]/Slide[\"cover\"]";
    let plan = |language: &str| {
        let out = typeslides(&[
            "edit",
            path(&deck),
            "--element",
            slide,
            "--layout",
            "titleOnly",
            "--plan",
            "--ui-language",
            language,
        ]);
        assert!(out.status.success(), "{}", stderr(&out));
        stdout(&out)
    };
    let korean = plan("ko");
    assert!(korean.contains("짝은 title 0번 개체 틀"), "{korean}");
    assert!(
        korean.contains("짝 없음, 처리 방식 2개, 기본값은 첫 번째"),
        "{korean}"
    );
    let english = plan("en");
    assert!(english.contains("pairs with title 0"), "{english}");
    assert!(
        english.contains("unpaired, 2 treatments, the first by default"),
        "{english}"
    );

    let cover = deck.join("slides/cover.tsx");
    let text = std::fs::read_to_string(&cover).expect("the cover slide");
    let text = text
        .replacen("import { CenteredTitle,", "import { CenteredTitle, KpiTile,", 1)
        .replacen(
            "      <Subtitle>",
            "      <KpiTile key=\"kpi\" design=\"basic\" position=\"absolute\" inset=\"13cm auto auto 2cm\" width=\"6cm\" label=\"A\" value=\"1\" delta=\"+18%\" />\n      <Subtitle>",
            1,
        );
    std::fs::write(&cover, text).expect("the slide writes");
    let element = format!("{slide}/KpiTile[\"kpi\"]");
    let hidden = |language: &str| {
        let out = typeslides(&[
            "edit",
            path(&deck),
            "--element",
            &element,
            "--design",
            "headline",
            "--ui-language",
            language,
        ]);
        assert!(out.status.success(), "{}", stderr(&out));
        stdout(&out)
    };
    // The swap is written, so the second language sees the design already swapped back.
    let korean = hidden("ko");
    assert!(
        korean.contains("headline에서 표시되지 않는 내용: delta"),
        "{korean}"
    );
    let query = |language: &str| {
        let out = typeslides(&[
            "edit",
            path(&deck),
            "--element",
            &element,
            "--hidden",
            "--ui-language",
            language,
        ]);
        assert!(out.status.success(), "{}", stderr(&out));
        stdout(&out)
    };
    let korean = query("ko");
    assert!(korean.contains("표시되지 않는 내용: delta"), "{korean}");
    assert!(
        korean.contains("이 내용을 그리는 디자인: basic"),
        "{korean}"
    );
    let english = query("en");
    assert!(english.contains("hidden: delta"), "{english}");
    assert!(english.contains("drawn by: basic"), "{english}");
}
