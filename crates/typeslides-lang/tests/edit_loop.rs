//! The edit loop over the quarterly deck: edits stated by element and prop, what `expect`
//! keeps, the diff report, and safe fixes judged and applied by `typeslides check --fix`.

use std::path::Path;

use typecore_author::position;
use typecore_doc::Files;
use typecore_lang::Edits;
use typecore_lang::ast::{AstEdit, Target};
use typeslides_doc::SourceEdit;
use typeslides_doc::{Applicability, Code, ENTRY, export_pptx, import_pptx, read_folder};
use typeslides_lang::{ContentCache, EditRequest, Expect, LiveDeck, apply_edit, fix_deck, run};

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

const MOTION: &str = "slides/motion.tsx";

fn replaced(mut files: Files, file: &str, from: &str, to: &str) -> Files {
    let text = String::from_utf8(files[file].clone()).expect("UTF-8");
    assert!(text.contains(from), "{from} is not in {file}");
    files.insert(file.into(), text.replacen(from, to, 1).into_bytes());
    files
}

/// The element path of the node keyed `key` in the deck's evaluated tree.
fn path_of(files: &Files, key: &str) -> String {
    fn find(node: &typecore_registry::Node, key: &str) -> Option<String> {
        if node.key.as_deref() == Some(key) {
            return Some(node.path.to_string());
        }
        node.children.iter().find_map(|c| match c {
            typecore_registry::Child::Node(n) => find(n, key),
            _ => None,
        })
    }
    let tree = run(files, ENTRY, None).tree.expect("the deck evaluates");
    find(&tree, key).expect("the key is in the deck")
}

fn widen_points(files: &Files) -> AstEdit {
    AstEdit::SetValue {
        target: Target::Path {
            element: path_of(files, "points"),
        },
        path: vec!["frame".into(), "width".into()],
        value: "\"13cm\"".into(),
    }
}

const PLAN: &str = "slides/plan.tsx";

/// The quarterly deck with a row of two text boxes laid out on the plan slide.
fn with_row() -> Files {
    let files = replaced(
        quarterly(),
        PLAN,
        "<Title>다음 분기 계획</Title>",
        "<Title>다음 분기 계획</Title>\n      <Box key=\"row\" position=\"absolute\" inset=\"12cm auto auto 1cm\" width=\"20cm\" flexDirection=\"row\" gap=\"1cm\">\n        <TextBox key=\"left\" flexGrow={1}>왼쪽</TextBox>\n        <TextBox key=\"right\" flexGrow={1}>오른쪽</TextBox>\n      </Box>",
    );
    replaced(
        files,
        PLAN,
        "import { SmartArt,",
        "import { Box, TextBox, SmartArt,",
    )
}

#[test]
fn an_edit_by_element_path_is_kept_and_its_diff_names_what_moved() {
    let files = with_row();
    let grow = AstEdit::SetProp {
        target: Target::Path {
            element: path_of(&files, "left"),
        },
        prop: "flexGrow".into(),
        value: "3".into(),
    };
    let added = AstEdit::Append {
        target: Target::Path {
            element: path_of(&files, "row"),
        },
        tsx: "<TextBox key=\"third\" flexGrow={1}>셋째</TextBox>".into(),
    };
    let request = EditRequest {
        edits: Edits::Ast(vec![grow, added]),
        expect: None,
    };
    let (outcome, kept) = apply_edit(&files, ENTRY, None, &request, None).expect("applies");
    assert!(outcome.accepted, "{outcome:#?}");
    let kept = kept.expect("kept");
    let text = String::from_utf8(kept[PLAN].clone()).expect("UTF-8");
    assert!(
        text.contains("<TextBox key=\"left\" flexGrow={3}>"),
        "{text}"
    );
    let diff = outcome.diff.expect("a diff report");
    fn keys(list: Vec<Option<&str>>) -> Vec<&str> {
        let mut list: Vec<&str> = list.into_iter().flatten().collect();
        list.sort();
        list.dedup();
        list
    }
    let changed = keys(
        diff.changed
            .iter()
            .map(|c| c.element.key.as_deref())
            .collect(),
    );
    assert_eq!(changed, ["left", "right"], "{diff:#?}");
    // An element is named by its slide key and its element path, which ends in its key.
    let added: Vec<&str> = diff.added.iter().map(String::as_str).collect();
    assert_eq!(added.len(), 1, "{diff:#?}");
    assert!(added[0].ends_with("[\"third\"]"), "{diff:#?}");
    assert!(diff.removed.is_empty(), "{diff:#?}");
    assert!(diff.changed.iter().all(|c| c.slide == "plan"), "{diff:#?}");
}

#[test]
fn an_edit_outside_what_expect_keeps_is_refused() {
    let files = quarterly();
    let with = |expect: Expect| EditRequest {
        edits: Edits::Ast(vec![widen_points(&files)]),
        expect: Some(expect),
    };
    let points = with(Expect {
        slide: Some("summary".into()),
        keys: vec!["points".into()],
        content: None,
    });
    let (outcome, _) = apply_edit(&files, ENTRY, None, &points, None).expect("applies");
    assert!(outcome.accepted, "{:#?}", outcome.unexpected);
    let slide = with(Expect {
        slide: Some("summary".into()),
        ..Expect::default()
    });
    assert!(
        apply_edit(&files, ENTRY, None, &slide, None)
            .expect("applies")
            .0
            .accepted
    );

    let table = with(Expect {
        slide: Some("summary".into()),
        keys: vec!["table".into()],
        content: None,
    });
    let (outcome, kept) = apply_edit(&files, ENTRY, None, &table, None).expect("applies");
    assert!(!outcome.accepted);
    assert!(kept.is_none());
    assert!(
        outcome
            .unexpected
            .iter()
            .all(|d| d.path.0.starts_with("slide:summary/shape:points/")),
        "{:#?}",
        outcome.unexpected
    );
    assert!(!outcome.unexpected.is_empty());
    // An edit that stops the build is refused by its error, expectation or not.
    let broken = EditRequest {
        edits: Edits::Ast(vec![AstEdit::SetProp {
            target: Target::Path {
                element: path_of(&files, "points"),
            },
            prop: "colour".into(),
            value: "\"red\"".into(),
        }]),
        expect: Some(Expect {
            slide: Some("summary".into()),
            ..Expect::default()
        }),
    };
    let (outcome, _) = apply_edit(&files, ENTRY, None, &broken, None).expect("applies");
    assert!(
        !outcome.accepted && !outcome.refused_by.is_empty(),
        "{outcome:#?}"
    );
    let other = with(Expect {
        slide: Some("plan".into()),
        ..Expect::default()
    });
    assert!(
        !apply_edit(&files, ENTRY, None, &other, None)
            .expect("applies")
            .0
            .accepted
    );
}

#[test]
fn an_edit_that_keeps_the_original_content_is_kept_and_one_that_changes_text_is_not() {
    // The beautify flow: the deck is the import of a PPTX, and edits keep that PPTX's
    // content.
    let pptx = export_pptx(&quarterly(), ENTRY, None).expect("the deck exports");
    let files = import_pptx(&pptx).expect("the PPTX imports").files;
    let mut cache = ContentCache::default();
    let content = cache
        .summary(&pptx)
        .expect("the original summarises")
        .clone();
    let expect = Some(Expect {
        content: Some("original.pptx".into()),
        ..Expect::default()
    });
    let module = files
        .keys()
        .find(|p| p.starts_with("slides/") && String::from_utf8_lossy(&files[*p]).contains("요약"))
        .expect("the summary slide's module")
        .clone();
    let text = String::from_utf8(files[&module].clone()).expect("UTF-8");
    let at = text.find("요약").expect("the title text");
    let (line, column) = position(&text, at);
    let (end_line, end_column) = position(&text, at + "요약".len());
    let retitle = SourceEdit {
        file: module.clone(),
        line,
        column,
        end_line,
        end_column,
        text: "정리".into(),
        create: false,
        delete: false,
    };
    let request = EditRequest {
        edits: Edits::Source(vec![retitle]),
        expect: expect.clone(),
    };
    let (outcome, _) = apply_edit(&files, ENTRY, None, &request, Some(&content)).expect("applies");
    assert!(!outcome.accepted);
    assert_eq!(
        outcome
            .unexpected
            .iter()
            .map(|d| d.path.0.as_str())
            .collect::<Vec<_>>()
            .len(),
        1,
        "{:#?}",
        outcome.unexpected
    );
    assert!(outcome.unexpected[0].path.0.ends_with("/paragraphs"));
    // Replacing the text with itself keeps the content.
    let same = EditRequest {
        edits: Edits::Source(vec![SourceEdit {
            text: "요약".into(),
            ..match &request.edits {
                Edits::Source(e) => e[0].clone(),
                Edits::Ast(_) => unreachable!(),
            }
        }]),
        expect,
    };
    let (outcome, _) = apply_edit(&files, ENTRY, None, &same, Some(&content)).expect("applies");
    assert!(outcome.accepted, "{:#?}", outcome.unexpected);
}

#[test]
fn check_fix_applies_a_safe_fix_that_passes_its_judgement() {
    let files = replaced(
        quarterly(),
        MOTION,
        "fill={{ scheme: \"accent2\" }}",
        "fill=\"#ED7D31\"",
    );
    let before = run(&files, ENTRY, None).report;
    let hex: Vec<_> = before
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::HexTheme)
        .collect();
    assert_eq!(hex.len(), 1, "{before:#?}");
    assert_eq!(hex[0].fixes.len(), 1);
    assert_eq!(
        hex[0].fixes[0].applicability,
        Applicability::MachineApplicable
    );

    let (outcome, fixed) = fix_deck(&files, ENTRY, None);
    let fixed = fixed.expect("a fix was applied");
    assert_eq!(outcome.changed, [MOTION]);
    assert_eq!(outcome.fixes.len(), 1, "{:#?}", outcome.fixes);
    assert!(outcome.fixes[0].applied, "{:#?}", outcome.fixes[0]);
    let text = String::from_utf8(fixed[MOTION].clone()).expect("UTF-8");
    assert!(text.contains("fill={{ scheme: \"accent2\" }}"), "{text}");
    assert!(
        outcome
            .check
            .diagnostics
            .iter()
            .all(|d| d.code != Code::HexTheme)
    );

    // A colour two theme slots share is a choice, never applied unasked.
    let shared = replaced(
        quarterly(),
        MOTION,
        "fill={{ scheme: \"accent2\" }}",
        "fill=\"#1F4E79\"",
    );
    let (outcome, fixed) = fix_deck(&shared, ENTRY, None);
    assert!(fixed.is_none());
    assert!(outcome.fixes.is_empty(), "{:#?}", outcome.fixes);
}

#[test]
fn a_sound_past_the_last_click_is_offered_the_click_it_starts_on() {
    let files = replaced(
        quarterly(),
        PLAN,
        "<Title>다음 분기 계획</Title>",
        "<Title>다음 분기 계획</Title>\n      <Sound key=\"rain\" src=\"media/sound/rain.mp3\" start={{ step: 9, delay: 0.5 }} />",
    );
    let mut files = replaced(
        files,
        PLAN,
        "import { SmartArt,",
        "import { SmartArt, Sound,",
    );
    files.insert("media/sound/rain.mp3".into(), b"ID3 rain".to_vec());
    files.insert("media/sound/icon.png".into(), files["img/logo.png"].clone());
    let said = |files: &Files| {
        let mut found = run(files, ENTRY, None).report.diagnostics;
        found.retain(|d| d.code == Code::ValueRange);
        found
    };
    let found = said(&files);
    let [one] = &found[..] else {
        panic!("{found:#?}");
    };
    assert_eq!((one.is_error(), one.fixes.len()), (false, 1), "{one:#?}");
    assert_eq!(one.fixes[0].applicability, Applicability::MaybeIncorrect);
    let [edit] = &one.fixes[0].edits[..] else {
        panic!("{one:#?}");
    };
    // The start says the click it plays on already, so the file stays as it is.
    assert_eq!(edit.text, "1");
    let mended = replaced(files.clone(), PLAN, "step: 9,", "step: 1,");
    assert!(said(&mended).is_empty(), "{:#?}", said(&mended));
    let package = |files: &Files| export_pptx(files, ENTRY, None).expect("exports");
    assert!(package(&files) == package(&mended), "the file differs");
}

#[test]
fn a_title_edit_stays_under_its_slide() {
    let files = quarterly();
    let title = files_text(&files, PLAN)
        .find("다음 분기 계획")
        .expect("the title");
    let text = files_text(&files, PLAN);
    let (line, column) = position(&text, title);
    let (end_line, end_column) = position(&text, title + "다음 분기 계획".len());
    let request = EditRequest {
        edits: Edits::Source(vec![SourceEdit {
            file: PLAN.into(),
            line,
            column,
            end_line,
            end_column,
            text: "내년 계획".into(),
            create: false,
            delete: false,
        }]),
        expect: Some(Expect {
            slide: Some("plan".into()),
            ..Expect::default()
        }),
    };
    let (outcome, _) = apply_edit(&files, ENTRY, None, &request, None).expect("applies");
    assert!(outcome.accepted, "{:#?}", outcome.unexpected);
}

fn files_text(files: &Files, file: &str) -> String {
    String::from_utf8(files[file].clone()).expect("UTF-8")
}

#[test]
fn an_element_without_a_key_keeps_its_name_when_lines_are_added_above_it() {
    // The row's boxes have no key: they are named by their element paths, which a line
    // added above the row does not move.
    let files = replaced(
        replaced(
            with_row(),
            PLAN,
            "<TextBox key=\"left\" flexGrow={1}>",
            "<TextBox flexGrow={1}>",
        ),
        PLAN,
        "<TextBox key=\"right\" flexGrow={1}>",
        "<TextBox flexGrow={1}>",
    );
    let text = files_text(&files, PLAN);
    let at = text.find("      <Box key=\"row\"").expect("the row");
    let (line, column) = position(&text, at);
    let request = EditRequest {
        edits: Edits::Source(vec![SourceEdit {
            file: PLAN.into(),
            line,
            column,
            end_line: line,
            end_column: column,
            text: "{/* a note */}\n".into(),
            create: false,
            delete: false,
        }]),
        expect: None,
    };
    let (outcome, _) = apply_edit(&files, ENTRY, None, &request, None).expect("applies");
    assert!(outcome.accepted, "{outcome:#?}");
    let diff = outcome.diff.expect("a diff report");
    assert!(
        diff.added.is_empty() && diff.removed.is_empty() && diff.changed.is_empty(),
        "{diff:#?}"
    );
}

/// A source edit replacing the first `from` in `file` with `to`.
fn replace_edit(files: &Files, file: &str, from: &str, to: &str) -> SourceEdit {
    let text = String::from_utf8(files[file].clone()).expect("UTF-8");
    let at = text.find(from).expect("the text is in the file");
    let (line, column) = position(&text, at);
    let (end_line, end_column) = position(&text, at + from.len());
    SourceEdit {
        file: file.into(),
        line,
        column,
        end_line,
        end_column,
        text: to.into(),
        create: false,
        delete: false,
    }
}

#[test]
fn a_live_deck_comes_to_the_outcome_of_full_rebuilds_rebuilding_only_the_edited_slide() {
    let files = quarterly();
    let mut live = LiveDeck::new(files.clone(), ENTRY, None);
    let full_before = live.work();
    let kept_title = EditRequest::source(vec![replace_edit(
        &files,
        PLAN,
        "다음 분기 계획",
        "다음 계획",
    )]);
    let outcome = live.apply_edit(&[], &kept_title, None).expect("applies");
    let (full, kept) = apply_edit(&files, ENTRY, None, &kept_title, None).expect("applies");
    assert!(outcome.accepted && full.accepted);
    assert_eq!(outcome.check, full.check);
    assert_eq!(Some(live.files()), kept.as_ref());
    // One slide written again, every other taken from the build before.
    let work = live.work();
    assert_eq!(
        work.parts.parts_built - full_before.parts.parts_built,
        1,
        "{work:?}"
    );
    assert!(
        work.parts.parts_reused > full_before.parts.parts_reused,
        "{work:?}"
    );

    // A refused edit leaves the deck as it was, and the next edit is checked against it.
    let files = live.files().clone();
    let refused = EditRequest::source(vec![replace_edit(
        &files,
        PLAN,
        "<Title>",
        "<Title key=\"a\" frame={{ x: 2, y: \"1cm\", width: \"2cm\", height: \"1cm\" }}>",
    )]);
    let outcome = live.apply_edit(&[], &refused, None).expect("applies");
    let (full, _) = apply_edit(&files, ENTRY, None, &refused, None).expect("applies");
    assert!(!outcome.accepted);
    assert_eq!(outcome.refused_by, full.refused_by);
    assert_eq!(live.files(), &files);
    assert_eq!(live.run().report, run(&files, ENTRY, None).report);
}

#[test]
fn a_live_deck_adds_the_module_an_edit_creates_and_drops_it_when_the_edit_is_refused() {
    let files = quarterly();
    let mut live = LiveDeck::new(files, ENTRY, None);
    let write = |text: &str| {
        EditRequest::source(vec![SourceEdit {
            file: "slides/extra.tsx".into(),
            line: 1,
            column: 1,
            end_line: 1,
            end_column: 1,
            text: text.into(),
            create: false,
            delete: false,
        }])
    };
    let creates = ["slides/extra.tsx".to_string()];
    let outcome = live
        .apply_edit(&creates, &write("export default {;\n"), None)
        .expect("applies");
    assert!(!outcome.accepted);
    assert!(!live.files().contains_key("slides/extra.tsx"));
    let outcome = live
        .apply_edit(&creates, &write("export const unused = 1;\n"), None)
        .expect("applies");
    assert!(outcome.accepted, "{:?}", outcome.refused_by);
    assert!(live.files().contains_key("slides/extra.tsx"));
}

/// A request of one edit that writes `text` as the whole of `file`, set to create it or not.
fn write_file(file: &str, text: &str, create: bool) -> EditRequest {
    EditRequest::source(vec![SourceEdit {
        file: file.into(),
        line: 1,
        column: 1,
        end_line: 1,
        end_column: 1,
        text: text.into(),
        create,
        delete: false,
    }])
}

#[test]
fn a_live_deck_creates_a_module_only_for_an_edit_that_sets_create() {
    let files = quarterly();
    let mut live = LiveDeck::new(files.clone(), ENTRY, None);
    let built = live.work();

    // A mistyped path creates nothing: the edit is refused with the reason, the deck is as it was.
    let stray = write_file("slides/extr.tsx", "export const unused = 1;\n", false);
    let refused = live
        .apply_edit(&[], &stray, None)
        .expect_err("no such file");
    assert!(refused.to_string().contains("no such file"), "{refused}");
    assert_eq!(live.files(), &files);
    assert!(apply_edit(&files, ENTRY, None, &stray, None).is_err());

    // The marker creates it, and the live outcome is the full rebuild's.
    let created = write_file("slides/extra.tsx", "export const unused = 1;\n", true);
    let outcome = live.apply_edit(&[], &created, None).expect("applies");
    let (full, kept) = apply_edit(&files, ENTRY, None, &created, None).expect("applies");
    assert!(
        outcome.accepted && full.accepted,
        "{:?}",
        outcome.refused_by
    );
    assert_eq!(outcome.changed, ["slides/extra.tsx"]);
    assert_eq!(outcome.changed, full.changed);
    assert_eq!(outcome.check, full.check);
    assert_eq!(Some(live.files()), kept.as_ref());
    assert_eq!(live.run().report, run(live.files(), ENTRY, None).report);
    // No slide is written again for a module no slide imports.
    let work = live.work();
    assert_eq!(work.parts.parts_built, built.parts.parts_built, "{work:?}");

    // The marker overwrites nothing, and a refused creation leaves no file.
    let again = write_file("slides/extra.tsx", "export const other = 2;\n", true);
    assert!(live.apply_edit(&[], &again, None).is_err());
    let broken = write_file("slides/broken.tsx", "export default {;\n", true);
    let outcome = live.apply_edit(&[], &broken, None).expect("applies");
    assert!(!outcome.accepted);
    assert!(!live.files().contains_key("slides/broken.tsx"));
}
