//! A finished deck folder scored as a run's last deck and judged against its task:
//! `typeslides-eval score-deck` and the starting decks `typeslides-eval start-deck` writes.

use crate::common;

use std::path::PathBuf;
use std::process::Command;

use common::app_fonts;
use typecore_doc::Files;
use typeslides_doc::{ENTRY, export_pptx, read_folder};
use typeslides_eval::accept::{score_deck, score_run, session_task};
use typeslides_eval::mistakes::{starting_deck, write_starting_deck};
use typeslides_eval::session::{RunInfo, final_files, read_session, sessions_dir};
use typeslides_eval::tasks::read_tasks;

/// A folder of this test's own under the target directory, emptied.
fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("accept")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The seed session's last deck: the starting deck with an agenda slide of two items.
fn seed_deck() -> Files {
    let session = read_session(&sessions_dir().join("new-three-mistakes.json")).unwrap();
    final_files(&session, Some(&app_fonts())).unwrap()
}

#[test]
fn an_untouched_deck_adds_no_slide_and_a_finished_one_is_accepted() {
    let fonts = app_fonts();
    let task = read_tasks().unwrap().task("agenda/en/new").unwrap();

    let untouched = score_deck(&task, &starting_deck("new").unwrap(), Some(&fonts)).unwrap();
    assert_eq!(untouched.score.mistakes.total, 0, "{untouched:#?}");
    assert!(!untouched.acceptance.slide_added, "{untouched:#?}");
    assert!(!untouched.acceptance.accepted);

    // The seed adds the agenda with two of the task's four items.
    let mut files = seed_deck();
    let partial = score_deck(&task, &files, Some(&fonts)).unwrap();
    assert!(partial.acceptance.slide_added, "{partial:#?}");
    assert_eq!(partial.acceptance.missing, ["Customers", "Risks"]);
    assert!(!partial.acceptance.accepted);

    let agenda = String::from_utf8(files["slides/agenda.tsx"].clone())
        .unwrap()
        .replace(
            r#"items={["Results", "Plan"]}"#,
            r#"items={["Results", "Customers", "Risks", "Plan"]}"#,
        );
    files.insert("slides/agenda.tsx".into(), agenda.into_bytes());
    let done = score_deck(&task, &files, Some(&fonts)).unwrap();
    assert_eq!(done.score.mistakes.total, 0, "{done:#?}");
    assert!(done.acceptance.accepted, "{done:#?}");
    // No session: the metrics read from one stay empty rather than reading as zero.
    assert_eq!(done.score.first_write_acceptance, None);
    assert_eq!(done.score.context_tokens, None);
}

#[test]
fn a_written_starting_deck_reads_back_as_the_runner_starts_from_it() {
    for name in ["new", "standard", "quarterly", "imported"] {
        let dir = folder(name);
        write_starting_deck(name, &dir).unwrap();
        assert_eq!(
            read_folder(&dir).unwrap(),
            starting_deck(name).unwrap(),
            "{name}"
        );
        // A folder that holds files is never written over.
        assert!(write_starting_deck(name, &dir).is_err(), "{name}");
    }
}

#[test]
fn instruction_prints_what_a_run_tells_the_model() {
    let task = read_tasks().unwrap().task("table/en/quarterly").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_typeslides-eval"))
        .args(["instruction", "table/en/quarterly"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        task.instruction() + "\n"
    );
}

#[test]
fn score_deck_prints_one_line_and_writes_the_json() {
    let dir = folder("cli");
    let deck = dir.join("deck");
    let out = dir.join("score.json");
    let typeslides_eval = env!("CARGO_BIN_EXE_typeslides-eval");
    let started = Command::new(typeslides_eval)
        .args(["start-deck", "new"])
        .arg(&deck)
        .output()
        .unwrap();
    assert!(started.status.success(), "{started:?}");
    let scored = Command::new(typeslides_eval)
        .args(["score-deck", "cover/ko/new"])
        .arg(&deck)
        .arg("--out")
        .arg(&out)
        .env("TYPECORE_FONTS", common::fonts_dir())
        .output()
        .unwrap();
    assert!(scored.status.success(), "{scored:?}");
    let line = String::from_utf8(scored.stdout).unwrap();
    assert!(
        line.starts_with(
            "cover/ko/new: 0 mistakes reached the output, accepted: no, no slide added"
        ),
        "{line}"
    );
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(json["task"], "cover/ko/new");
    assert_eq!(json["acceptance"]["accepted"], false);
    assert_eq!(json["score"]["mistakes"]["total"], 0);
}

/// `files` with the module `source` added as `slides/<name>.tsx` at the end of the deck's last
/// section, as a run adds a slide.
fn with_slide(files: &Files, name: &str, source: &str) -> Files {
    let mut files = files.clone();
    let deck = String::from_utf8(files["deck.tsx"].clone()).unwrap();
    let end = deck.rfind("</Section>").unwrap();
    let component = format!("Added{}", name.replace('-', ""));
    let deck = format!(
        "import {component} from \"./slides/{name}\";\n{}<{component} />\n    {}",
        &deck[..end],
        &deck[end..]
    );
    files.insert("deck.tsx".into(), deck.into_bytes());
    files.insert(format!("slides/{name}.tsx"), source.as_bytes().to_vec());
    files
}

#[test]
fn every_starting_deck_holds_the_pictures_the_tasks_name() {
    let tasks = read_tasks().unwrap();
    let pictures = tasks.pictures();
    assert!(pictures.contains("media/photo.png"), "{pictures:?}");
    let photo = std::fs::read(typeslides_eval::root().join("decks/new/media/photo.png")).unwrap();
    for deck in tasks.decks.keys() {
        let files = starting_deck(deck).unwrap();
        for path in &pictures {
            assert_eq!(files.get(path), Some(&photo), "{deck}: {path}");
        }
    }
}

#[test]
fn a_picture_slide_needs_a_picture_element() {
    let fonts = app_fonts();
    let task = read_tasks().unwrap().task("picture/en/standard").unwrap();
    let start = starting_deck("standard").unwrap();
    let slide = |picture: &str| {
        format!(
            r#"import {{ P, Picture, Slide, TextBox, Title }} from "@typeslides/components";

export default function Added() {{
  return (
    <Slide layout="titleOnly" key="warehouse">
      <Title>The new warehouse</Title>
      {picture}
      <TextBox key="caption" frame={{{{ x: "2cm", y: "14cm", width: "20cm", height: "2cm" }}}}>
        <P>Opened in September, it holds 40% of our stock</P>
      </TextBox>
    </Slide>
  );
}}
"#
        )
    };

    // Every string of the task and no picture element.
    let text_only = with_slide(&start, "warehouse", &slide(""));
    let scored = score_deck(&task, &text_only, Some(&fonts)).unwrap();
    assert_eq!(scored.score.mistakes.total, 0, "{scored:#?}");
    assert!(scored.acceptance.slide_added, "{scored:#?}");
    assert_eq!(scored.acceptance.missing, ["picture media/photo.png"]);
    assert!(!scored.acceptance.accepted);

    let picture = r#"<Picture key="photo" src="media/photo.png" frame={{ x: "2cm", y: "4cm", width: "20cm", height: "9cm" }} />"#;
    let done = with_slide(&start, "warehouse", &slide(picture));
    let scored = score_deck(&task, &done, Some(&fonts)).unwrap();
    assert_eq!(scored.score.mistakes.total, 0, "{scored:#?}");
    assert!(scored.acceptance.accepted, "{scored:#?}");

    // A picture of another file is not the task's picture.
    let mut other = done.clone();
    other.insert(
        "media/other.png".into(),
        include_bytes!("../../decks/quarterly/img/logo.png").to_vec(),
    );
    let other = with_slide(
        &other,
        "warehouse2",
        &slide(&picture.replace("photo.png", "other.png")),
    );
    let scored = score_deck(&task, &other, Some(&fonts)).unwrap();
    assert!(!scored.acceptance.accepted, "{scored:#?}");
}

/// The table task's slide on quarterly with `rows`.
fn table_slide(rows: &str) -> String {
    format!(
        r#"import {{ DataTable, Slide, Title }} from "@typeslides/components";

export default function Added() {{
  return (
    <Slide layout="title-content" key="revenue">
      <Title>Revenue by region</Title>
      <DataTable
        key="table"
        frame={{{{ x: "2cm", y: "4.5cm", width: "25cm", height: "8cm" }}}}
        columns={{["5cm", "5cm", "5cm", "5cm", "5cm"]}}
        rows={{[
          ["Region", "Q1", "Q2", "Q3", "Q4"],
          ["North", "1.1", "1.2", "1.3", "1.4"],
          ["South", "0.9", "1.0", "1.0", "1.1"],
          {rows}
        ]}}
      />
    </Slide>
  );
}}
"#
    )
}

#[test]
fn a_table_slide_needs_the_merged_cell_and_every_repeated_value() {
    let fonts = app_fonts();
    let task = read_tasks().unwrap().task("table/en/quarterly").unwrap();
    let start = starting_deck("quarterly").unwrap();
    let judge = |east: &str, total: &str| {
        let files = with_slide(
            &start,
            "revenue",
            &table_slide(&format!("{east},\n          {total}")),
        );
        score_deck(&task, &files, Some(&fonts)).unwrap()
    };
    let east = r#"["East", "0.8", "0.8", "0.9", "1.0"]"#;
    let merged = r#"["Total", { text: "5.8", colSpan: 2 }, "3.2", "3.5"]"#;

    let done = judge(east, merged);
    assert_eq!(done.score.mistakes.total, 0, "{done:#?}");
    assert!(done.acceptance.accepted, "{done:#?}");

    // The total row written as five cells, the two quarters apart: no merged cell.
    let apart = judge(east, r#"["Total", "2.8", "3.0", "3.2", "3.5"]"#);
    assert_eq!(
        apart.acceptance.missing,
        ["merged cell 5.8 in the Total row"],
        "{apart:#?}"
    );

    // The cells merged but not holding the value.
    let blank = judge(east, r#"["Total", { text: "", colSpan: 2 }, "3.2", "3.5"]"#);
    assert_eq!(
        blank.acceptance.missing,
        ["merged cell 5.8 in the Total row"]
    );

    // 1.0 is listed three times (South twice, East once) and shown twice.
    let short = judge(r#"["East", "0.8", "0.8", "0.9", "1.5"]"#, merged);
    assert_eq!(short.acceptance.missing, ["1.0"], "{short:#?}");
    assert!(!short.acceptance.accepted);
}

#[test]
fn a_recorded_run_is_judged_as_a_deck_folder_is() {
    let fonts = app_fonts();
    let task = read_tasks().unwrap().task("agenda/en/new").unwrap();
    let mut session = read_session(&sessions_dir().join("new-three-mistakes.json")).unwrap();
    session.run = Some(RunInfo {
        task: task.id.clone(),
        condition: "A".into(),
        model: "recorded".into(),
        skill_commit: None,
        builder_commit: "0".into(),
    });
    let by_run = score_run(&task, &session, &[], Some(&fonts)).unwrap();
    let by_folder = score_deck(
        &task,
        &final_files(&session, Some(&fonts)).unwrap(),
        Some(&fonts),
    )
    .unwrap();
    assert_eq!(by_run.acceptance, by_folder.acceptance);
    assert_eq!(by_run.acceptance.missing, ["Customers", "Risks"]);
    assert!(!by_run.acceptance.accepted);
    // The run keeps the session's metrics, which a folder has none of.
    assert!(by_run.score.first_write_acceptance.is_some());
    assert_eq!(session_task(&session).unwrap(), task);

    // `typeslides-eval score` prints the same judgement for a run record.
    let dir = folder("record");
    std::fs::create_dir_all(&dir).unwrap();
    let record = dir.join("run.json");
    let json = serde_json::json!({
        "session": session,
        "usage": [],
        "stop": "finished",
        "cost_usd": 0.0,
    });
    std::fs::write(&record, serde_json::to_string(&json).unwrap()).unwrap();
    let scored = Command::new(env!("CARGO_BIN_EXE_typeslides-eval"))
        .arg("score")
        .arg(&record)
        .env("TYPECORE_FONTS", common::fonts_dir())
        .output()
        .unwrap();
    assert!(scored.status.success(), "{scored:?}");
    let out: serde_json::Value = serde_json::from_slice(&scored.stdout).unwrap();
    assert_eq!(out["task"], "agenda/en/new");
    assert_eq!(out["acceptance"]["accepted"], false);
    assert_eq!(
        out["acceptance"]["missing"],
        serde_json::json!(["Customers", "Risks"])
    );
}

#[test]
fn the_picture_the_quarterly_deck_holds_leaves_its_export_as_it_was() {
    let with = starting_deck("quarterly").unwrap();
    let mut without = with.clone();
    assert!(without.remove("media/photo.png").is_some());
    let export = |files: &Files| export_pptx(files, ENTRY, None).unwrap();
    assert_eq!(export(&with), export(&without));
}
