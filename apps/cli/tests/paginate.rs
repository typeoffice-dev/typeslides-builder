//! `typeslides paginate` (`docs/design/deck-inputs.md`, 「원고 쪽 나눔」): a manuscript flowed across
//! page slides until it converges, the cache written only for a converged plan, a run stopped
//! at the round limit leaving the module and the cache as they were, and `--full`.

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

/// `typeslides <args>` without the app font set, so the text is measured by estimate.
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

fn json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is JSON ({e}): {}\nstderr: {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn write(deck: &Path, file: &str, text: &str) {
    let target = deck.join(file);
    std::fs::create_dir_all(target.parent().expect("a parent")).expect("a folder");
    std::fs::write(target, text).expect("a file");
}

const APPENDIX: &str = r#"import { P, R, Slide, TextBox } from "@typeslides/components";
import { pages } from "../flow/appendix";

export default function Appendix() {
  return (
    <>
      {pages.map((paragraphs, i) => (
        <Slide layout="blank" key={`appendix-${i + 1}`}>
          <TextBox key="flow" frame={{ x: "2cm", y: "2cm", width: "14cm", height: "8cm" }}>
            {paragraphs.map((text) => (
              <P>
                <R>{text}</R>
              </P>
            ))}
          </TextBox>
        </Slide>
      ))}
    </>
  );
}
"#;

const ENTRY: &str = r#"import { Presentation } from "@typeslides/components";
import { ExampleMaster } from "./masters/master";
import Cover from "./slides/cover";
import Appendix from "./slides/appendix";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Cover />
    <Appendix />
  </Presentation>
);
"#;

const SETTINGS: &str = r#"{
  "flows": [
    { "id": "appendix", "manuscript": "text/appendix.md", "module": "flow/appendix.tsx" }
  ]
}"#;

/// `count` paragraphs of Korean text of varied lengths, blank lines between them.
fn manuscript(count: usize) -> String {
    (0..count)
        .map(|i| {
            let words = 6 + (i * 7) % 23;
            (0..words)
                .map(|w| format!("부록{i}문장{w}"))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// A new deck with an appendix flowed from `paragraphs` paragraphs.
fn deck(name: &str, paragraphs: usize) -> PathBuf {
    let deck = scratch(name).join("deck");
    assert!(typeslides(&["new", path(&deck)]).status.success());
    write(&deck, "slides/appendix.tsx", APPENDIX);
    write(&deck, "deck.tsx", ENTRY);
    write(&deck, ".typeslides/paginate.json", SETTINGS);
    write(&deck, "text/appendix.md", &manuscript(paragraphs));
    deck
}

fn module(deck: &Path) -> Option<String> {
    std::fs::read_to_string(deck.join("flow/appendix.tsx")).ok()
}

fn cache(deck: &Path) -> Option<String> {
    std::fs::read_to_string(deck.join(".typeslides/paginate/appendix.json")).ok()
}

/// The flow text box of each appendix slide of a full build: its lines, capacity and overflow.
fn appendix_boxes(deck: &Path) -> Vec<(usize, usize, usize)> {
    let out = typeslides(&["layout", path(deck), "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report = json(&out);
    report["slides"]
        .as_array()
        .expect("slides")
        .iter()
        .filter(|s| {
            s["key"]
                .as_str()
                .is_some_and(|k| k.starts_with("appendix-"))
        })
        .map(|s| {
            let text = s["elements"]
                .as_array()
                .expect("elements")
                .iter()
                .find(|e| e["key"] == "flow")
                .map(|e| &e["text"])
                .expect("the flow box");
            let n = |f: &str| text[f].as_u64().expect("a count") as usize;
            (n("lines"), n("capacity"), n("overflow_lines"))
        })
        .collect()
}

fn flow(report: &Value) -> &Value {
    &report["flows"][0]
}

#[test]
fn a_round_limited_run_writes_nothing_and_a_later_run_converges() {
    let deck = deck("paginate-round-limit", 80);

    let out = typeslides(&["paginate", path(&deck), "--max-rounds", "1", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let report = json(&out);
    assert_eq!(flow(&report)["status"], "unconverged");
    let unsettled = flow(&report)["unsettled"].as_array().expect("unsettled");
    assert!(!unsettled.is_empty());
    assert!(unsettled.iter().all(|u| {
        u["slide"]
            .as_str()
            .is_some_and(|s| s == format!("appendix-{}", u["page"]))
    }));
    assert_eq!(module(&deck), None, "the unconverged pages are not written");
    assert_eq!(cache(&deck), None, "the unconverged pages are not cached");

    // The settings' round limit stops the run as the option does.
    write(
        &deck,
        ".typeslides/paginate.json",
        &SETTINGS.replace("\n  ]\n}", "\n  ],\n  \"maxRounds\": 2\n}"),
    );
    let out = typeslides(&["paginate", path(&deck)]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("not converged after 2 rounds"), "{stderr}");
    assert!(stderr.contains("(appendix-"), "{stderr}");
    assert_eq!(module(&deck), None);
    assert_eq!(cache(&deck), None);

    write(&deck, ".typeslides/paginate.json", SETTINGS);
    let out = typeslides(&["paginate", path(&deck), "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report = json(&out);
    assert_eq!(flow(&report)["status"], "converged");
    let pages = flow(&report)["pages"].as_u64().expect("pages") as usize;
    assert!(
        pages > 3,
        "80 paragraphs take more than three pages: {pages}"
    );
    assert!(cache(&deck).is_some());

    let boxes = appendix_boxes(&deck);
    assert_eq!(boxes.len(), pages);
    assert!(
        boxes.iter().all(|&(_, _, overflow)| overflow == 0),
        "{boxes:?}"
    );
    // Every page but the last is filled: none is left half empty.
    for &(lines, capacity, _) in &boxes[..pages - 1] {
        assert!(lines * 3 >= capacity * 2, "{boxes:?}");
    }
}

#[test]
fn a_cached_plan_equals_a_full_run_and_an_edit_misses_the_cache() {
    let deck = deck("paginate-cache", 30);
    let out = typeslides(&["paginate", path(&deck), "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(flow(&json(&out))["status"], "converged");
    let fresh = module(&deck).expect("the module");
    let stored = cache(&deck).expect("the cache");

    let out = typeslides(&["paginate", path(&deck), "--json"]);
    assert!(out.status.success());
    let report = json(&out);
    assert_eq!(flow(&report)["status"], "cached");
    assert_eq!(flow(&report)["rounds"], 0);
    assert_eq!(module(&deck).as_deref(), Some(fresh.as_str()));

    let out = typeslides(&["paginate", path(&deck), "--full", "--json"]);
    assert!(out.status.success());
    assert_eq!(flow(&json(&out))["status"], "converged");
    assert_eq!(
        module(&deck).as_deref(),
        Some(fresh.as_str()),
        "--full gives the cached plan"
    );

    // A longer manuscript stopped at the round limit leaves the module and the cache alone,
    // and the next run paginates it rather than taking the old plan.
    write(&deck, "text/appendix.md", &manuscript(90));
    let out = typeslides(&["paginate", path(&deck), "--max-rounds", "1", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(module(&deck).as_deref(), Some(fresh.as_str()));
    assert_eq!(cache(&deck).as_deref(), Some(stored.as_str()));
    let out = typeslides(&["paginate", path(&deck), "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report = json(&out);
    assert_eq!(flow(&report)["status"], "converged");
    let pages = flow(&report)["pages"].as_u64().expect("pages") as usize;
    let boxes = appendix_boxes(&deck);
    assert_eq!(boxes.len(), pages);
    assert!(
        boxes.iter().all(|&(_, _, overflow)| overflow == 0),
        "{boxes:?}"
    );
}

#[test]
fn a_deck_without_the_page_slides_is_an_error() {
    let deck = deck("paginate-no-slides", 5);
    write(
        &deck,
        "deck.tsx",
        &ENTRY.replace("    <Appendix />\n", "").replace(
            "import Appendix from \"./slides/appendix\";\n",
            "import { pages } from \"./flow/appendix\";\nexport const count = pages.length;\n",
        ),
    );
    let out = typeslides(&["paginate", path(&deck)]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("no slide appendix-1"), "{stderr}");
    assert_eq!(cache(&deck), None);
}

#[test]
fn the_help_is_in_both_languages() {
    let out = typeslides(&["paginate", "--help", "--ui-language", "ko"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("--full"));
    let out = typeslides(&["paginate"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn settings_naming_a_path_outside_the_deck_are_refused_and_nothing_is_written() {
    for (n, flow) in [
        r#"{ "id": "appendix", "manuscript": "text/appendix.md", "module": "../outside.tsx" }"#,
        r#"{ "id": "appendix", "manuscript": "../../etc/passwd", "module": "flow/appendix.tsx" }"#,
        r#"{ "id": "../../escape", "manuscript": "text/appendix.md", "module": "flow/appendix.tsx" }"#,
    ]
    .iter()
    .enumerate()
    {
        let deck = deck(&format!("paginate-outside-{n}"), 5);
        write(&deck, ".typeslides/paginate.json", &format!("{{ \"flows\": [{flow}] }}"));
        let out = typeslides(&["paginate", path(&deck)]);
        assert_eq!(out.status.code(), Some(1), "{flow}");
        let parent = deck.parent().expect("the scratch folder");
        assert!(!parent.join("outside.tsx").exists());
        assert!(!parent.join("escape.json").exists());
        assert_eq!(module(&deck), None);
        assert!(!deck.join(".typeslides/paginate").exists());
    }
}

#[cfg(unix)]
#[test]
fn folders_linked_out_of_the_deck_are_not_written_through() {
    // The module's folder: the deck does not read, and nothing lands outside.
    let linked = deck("paginate-symlink-module", 5);
    let outside = linked
        .parent()
        .expect("the scratch folder")
        .join("elsewhere");
    std::fs::create_dir_all(&outside).expect("a folder");
    std::os::unix::fs::symlink(&outside, linked.join("flow")).expect("a link");
    let out = typeslides(&["paginate", path(&linked)]);
    assert_eq!(out.status.code(), Some(1));
    assert!(!outside.join("appendix.tsx").exists());

    // The cache folder, which the deck reading skips: the plan converges, the module is
    // written inside the deck and the cache is refused, not written through the link.
    let deck = deck("paginate-symlink-cache", 5);
    let outside = deck.parent().expect("the scratch folder").join("elsewhere");
    std::fs::create_dir_all(&outside).expect("a folder");
    std::os::unix::fs::symlink(&outside, deck.join(".typeslides/paginate")).expect("a link");
    let out = typeslides(&["paginate", path(&deck)]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("symbolic link"), "{stderr}");
    assert!(module(&deck).is_some());
    assert!(!outside.join("appendix.json").exists());
}

#[test]
fn a_page_box_that_autofits_is_refused_naming_the_element() {
    for fit in ["normAutofit", "spAutoFit"] {
        let deck = deck(&format!("paginate-autofit-{fit}"), 30);
        write(
            &deck,
            "slides/appendix.tsx",
            &APPENDIX.replace("TextBox", "Shape").replace(
                "height: \"8cm\" }}",
                &format!("height: \"8cm\" }}}} txBody={{{{ bodyPr: {{ {fit}: true }} }}}}"),
            ),
        );
        let out = typeslides(&["paginate", path(&deck)]);
        assert_eq!(out.status.code(), Some(1), "{fit}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("element \"flow\""), "{fit}: {stderr}");
        assert!(stderr.contains(fit), "{fit}: {stderr}");
        assert_eq!(module(&deck), None);
        assert_eq!(cache(&deck), None);
    }
}

#[cfg(unix)]
#[test]
fn a_deck_file_linked_out_of_the_deck_is_refused_by_name() {
    let deck = deck("paginate-symlink-read", 5);
    let outside = deck.with_file_name("paginate-symlink-read-outside.md");
    std::fs::write(&outside, "secret").expect("an outside file");
    std::os::unix::fs::symlink(&outside, deck.join("text/leak.md")).expect("a link");
    let out = typeslides(&["paginate", path(&deck)]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("text/leak.md") && stderr.contains("outside the document folder"),
        "{stderr}"
    );
    assert_eq!(module(&deck), None);
}

/// A deck flowing two manuscripts, `appendix` and `annex`, of `paragraphs` paragraphs each.
fn two_flows(name: &str, paragraphs: usize) -> PathBuf {
    let deck = deck(name, paragraphs);
    write(
        &deck,
        "slides/annex.tsx",
        &APPENDIX
            .replace("../flow/appendix", "../flow/annex")
            .replace("appendix-", "annex-")
            .replace("function Appendix", "function Annex"),
    );
    write(
        &deck,
        "deck.tsx",
        &ENTRY
            .replace(
                "import Appendix from \"./slides/appendix\";\n",
                "import Appendix from \"./slides/appendix\";\nimport Annex from \"./slides/annex\";\n",
            )
            .replace("    <Appendix />\n", "    <Appendix />\n    <Annex />\n"),
    );
    write(
        &deck,
        ".typeslides/paginate.json",
        r#"{
  "flows": [
    { "id": "appendix", "manuscript": "text/appendix.md", "module": "flow/appendix.tsx" },
    { "id": "annex", "manuscript": "text/annex.md", "module": "flow/annex.tsx" }
  ]
}"#,
    );
    write(
        &deck,
        "text/annex.md",
        &manuscript(paragraphs).replace("부록", "별첨"),
    );
    deck
}

/// The status of each flow of a successful `typeslides paginate --json` run, with its rounds.
fn statuses(deck: &Path, full: bool) -> Vec<(String, u64)> {
    let mut args = vec!["paginate", path(deck), "--json"];
    if full {
        args.push("--full");
    }
    let out = typeslides(&args);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    json(&out)["flows"]
        .as_array()
        .expect("flows")
        .iter()
        .map(|f| {
            (
                f["status"].as_str().expect("a status").to_string(),
                f["rounds"].as_u64().expect("rounds"),
            )
        })
        .collect()
}

fn modules(deck: &Path) -> [String; 2] {
    ["flow/appendix.tsx", "flow/annex.tsx"]
        .map(|m| std::fs::read_to_string(deck.join(m)).expect("the module"))
}

#[test]
fn each_flow_is_keyed_by_its_own_inputs_and_a_cached_plan_equals_a_full_run() {
    let deck = two_flows("paginate-two-flows", 40);
    let first = statuses(&deck, false);
    assert!(first.iter().all(|(s, _)| s == "converged"), "{first:?}");
    let fresh = modules(&deck);

    let second = statuses(&deck, false);
    assert!(
        second.iter().all(|(s, r)| s == "cached" && *r == 0),
        "an unchanged deck takes every flow from the cache: {second:?}"
    );
    assert_eq!(modules(&deck), fresh);

    // Another slide's module is not an input of the pages.
    write(
        &deck,
        "slides/cover.tsx",
        &format!(
            "{}\n// edited\n",
            std::fs::read_to_string(deck.join("slides/cover.tsx")).expect("the cover")
        ),
    );
    let after_cover = statuses(&deck, false);
    assert!(
        after_cover.iter().all(|(s, _)| s == "cached"),
        "{after_cover:?}"
    );

    let full = statuses(&deck, true);
    assert!(full.iter().all(|(s, _)| s == "converged"), "{full:?}");
    assert_eq!(modules(&deck), fresh, "--full gives the cached plans");
}

/// The builds of the deck a successful `typeslides paginate --json` run took.
fn builds(deck: &Path) -> u64 {
    let out = typeslides(&["paginate", path(deck), "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    json(&out)["builds"].as_u64().expect("builds")
}

#[test]
fn unchanged_files_take_every_plan_without_a_build_and_another_slides_edit_takes_one() {
    let deck = two_flows("paginate-builds", 30);
    assert!(builds(&deck) > 0);
    assert_eq!(builds(&deck), 0, "unchanged files build nothing");
    write(
        &deck,
        "slides/cover.tsx",
        &format!(
            "{}\n// edited\n",
            std::fs::read_to_string(deck.join("slides/cover.tsx")).expect("the cover")
        ),
    );
    assert_eq!(builds(&deck), 1, "one build reads both flows' keys");
    assert_eq!(builds(&deck), 0, "the keys were stored under the new files");
    // An edited manuscript is paginated again from the build that read the keys.
    write(
        &deck,
        "text/appendix.md",
        &manuscript(30).replacen("부록20문장0", "부록20문장0 고친 문장", 1),
    );
    assert_eq!(
        builds(&deck),
        1,
        "the edited flow goes on from the build that read the keys"
    );
}

#[test]
fn editing_one_flow_resumes_it_and_leaves_the_other_cached() {
    let deck = two_flows("paginate-two-flows-edit", 60);
    let first = statuses(&deck, false);
    assert!(first.iter().all(|(s, _)| s == "converged"), "{first:?}");
    let [_, annex] = modules(&deck);

    // One sentence changed past the middle of the appendix.
    let mut text = manuscript(60);
    text = text.replacen("부록40문장0", "부록40문장0 고친 문장", 1);
    write(&deck, "text/appendix.md", &text);
    let resumed = statuses(&deck, false);
    assert_eq!(resumed[0].0, "converged", "{resumed:?}");
    assert_eq!(resumed[1], ("cached".to_string(), 0), "{resumed:?}");
    assert!(
        resumed[0].1 < first[0].1,
        "resuming takes fewer rounds than paginating anew: {resumed:?} {first:?}"
    );
    let [appendix, after] = modules(&deck);
    assert_eq!(after, annex);

    // The resumed plan is the one a run from scratch converges to.
    let full = statuses(&deck, true);
    assert!(full.iter().all(|(s, _)| s == "converged"), "{full:?}");
    assert_eq!(modules(&deck), [appendix, annex]);
}

#[test]
fn flows_paginated_at_once_give_the_report_modules_and_cache_of_one_at_a_time() {
    let run = |name: &str, jobs: &str| {
        let deck = two_flows(name, 50);
        let out = typeslides(&["paginate", path(&deck), "--json", "--jobs", jobs]);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let caches = ["appendix", "annex"].map(|f| {
            std::fs::read_to_string(deck.join(format!(".typeslides/paginate/{f}.json")))
                .expect("the cache")
        });
        let mut report = json(&out);
        // Each thread builds the deck on its own, so the builds depend on the threads.
        report["builds"] = Value::Null;
        (report, modules(&deck), caches)
    };
    let one = run("paginate-jobs-1", "1");
    let two = run("paginate-jobs-2", "2");
    assert_eq!(one, two);
    let first = &one.0["flows"][0];
    assert!(
        first["rounds"].as_u64().expect("rounds") <= 4,
        "the whole manuscript on one page gives each paragraph's lines: {first}"
    );
}

#[test]
fn the_watchs_paginate_query_flows_and_writes_as_the_command_does() {
    let by_command = deck("paginate-command", 40);
    let by_query = deck("paginate-query", 40);
    let command = typeslides(&["paginate", path(&by_command), "--json"]);
    assert!(command.status.success(), "{command:?}");
    // No watch serves the deck, so the query is answered by one made for it.
    let query = typeslides(&["query", path(&by_query), "paginate"]);
    assert!(query.status.success(), "{query:?}");
    assert_eq!(
        flow(&json(&query))["status"],
        flow(&json(&command))["status"]
    );
    assert_eq!(module(&by_query), module(&by_command));
    assert_eq!(cache(&by_query), cache(&by_command));
}
