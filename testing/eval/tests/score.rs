//! The scorer over recorded runs: the metrics of `docs/design/agent-authoring.md`, 「작성 평가」.

use crate::common;

use common::app_fonts;
use typeslides_doc::{ENTRY, SourceEdit};
use typeslides_eval::score::{Usage, score, score_files};
use typeslides_eval::session::{RunInfo, Session, Step, read_session, sessions_dir};
use typeslides_lang::EditRequest;

#[test]
fn a_seed_session_scores_no_mistake_and_counts_its_repairs_and_codes() {
    let fonts = app_fonts();
    let session = read_session(&sessions_dir().join("new-three-mistakes.json")).unwrap();
    let usage = [
        Usage {
            input_tokens: 10,
            output_tokens: 5,
            cache_creation_input_tokens: 4000,
            cache_read_input_tokens: 0,
        },
        Usage {
            input_tokens: 20,
            output_tokens: 7,
            cache_creation_input_tokens: 0,
            cache_read_input_tokens: 4000,
        },
    ];
    let scored = score(&session, &usage, Some(&fonts)).unwrap();
    assert_eq!(scored.mistakes.total, 0, "{scored:#?}");
    // Seven writes, four kept at once: the slide the session adds and the three fixes.
    assert_eq!(scored.first_write_acceptance, Some(4.0 / 7.0));
    assert_eq!(scored.repairs.get("slides/cover.tsx"), Some(&3));
    for code in ["unit-missing", "key-duplicate", "enum-invalid"] {
        assert_eq!(
            scored.codes.get(code),
            Some(&1),
            "{code}: {:?}",
            scored.codes
        );
    }
    let tokens = scored.context_tokens.unwrap();
    assert_eq!(tokens.cache_read_input_tokens, 4000);
    assert_eq!(tokens.output_tokens, 12);
    assert_eq!(scored.style_divergent, 0);
    // The cover's title, subtitle, two text boxes and shape and the added slide's title and
    // placeholder: every one an authoring-tier component.
    assert_eq!(scored.library_share, Some(1.0));
}

/// A condition `B` session whose one write leaves a length without its unit.
fn unchecked_session() -> Session {
    let start = Session {
        deck: "new".into(),
        files: Default::default(),
        run: Some(RunInfo {
            task: "cover/en/new".into(),
            condition: "B".into(),
            model: "claude-opus-5-5".into(),
            skill_commit: None,
            builder_commit: "test".into(),
        }),
        note: None,
        steps: Vec::new(),
    };
    let files = start.start().unwrap();
    let cover = String::from_utf8(files["slides/cover.tsx"].clone()).unwrap();
    let line = cover
        .lines()
        .position(|l| l.contains("<Subtitle>"))
        .map(|i| u32::try_from(i + 1).unwrap())
        .unwrap();
    let text = "      <Subtitle>Subtitle</Subtitle>\n      <SG.Shape key=\"x\" frame={{ x: 2, y: \"1cm\", width: \"2cm\", height: \"1cm\" }} geometry=\"rect\" />";
    let edit = SourceEdit {
        file: "slides/cover.tsx".into(),
        line,
        column: 1,
        end_line: line,
        end_column: 36,
        text: text.into(),
        create: false,
        delete: false,
    };
    let import = SourceEdit {
        file: "slides/cover.tsx".into(),
        line: 1,
        column: 1,
        end_line: 1,
        end_column: 1,
        text: "import * as SG from \"@typeslides/components\";\n".into(),
        create: false,
        delete: false,
    };
    Session {
        steps: vec![Step {
            creates: Vec::new(),
            request: EditRequest::source(vec![import, edit]),
            accepted: false,
            refused_by: Vec::new(),
            note: None,
        }],
        ..start
    }
}

#[test]
fn an_unchecked_write_reaches_the_output_and_is_counted() {
    let fonts = app_fonts();
    let session = unchecked_session();
    let scored = score(&session, &[], Some(&fonts)).unwrap();
    assert_eq!(scored.mistakes.errors, 1, "{scored:#?}");
    assert_eq!(scored.mistakes.total, 1);
    assert_eq!(scored.first_write_acceptance, Some(0.0));
    assert_eq!(scored.codes.get("unit-missing"), Some(&1));
    assert_eq!(scored.context_tokens, None);
}

#[test]
fn text_off_the_slide_is_a_layout_mistake_and_a_round_trip_is_checked() {
    let fonts = app_fonts();
    let mut session = unchecked_session();
    session.steps.clear();
    let mut files = session.start().unwrap();
    let cover = String::from_utf8(files["slides/cover.tsx"].clone()).unwrap();
    let cover = cover.replace(
        "      <Subtitle>Subtitle</Subtitle>",
        "      <Subtitle>Subtitle</Subtitle>\n      <TextBox key=\"far\" frame={{ x: \"40cm\", y: \"1cm\", width: \"4cm\", height: \"2cm\" }}>Far</TextBox>",
    )
    .replace("Slide, Subtitle }", "Slide, Subtitle, TextBox }");
    files.insert("slides/cover.tsx".into(), cover.into_bytes());
    let scored = score_files(&session, &files, &[], Some(&fonts)).unwrap();
    let off = scored.codes.get("layout-off-slide").copied().unwrap_or(0);
    assert_eq!(off, 1, "{scored:#?}");
    assert_eq!(
        scored.mistakes.errors + scored.mistakes.layout,
        1,
        "the element off the slide counts once: {scored:#?}"
    );
    assert_eq!(scored.mistakes.round_trip, 0);
    assert!(files.contains_key(ENTRY));
}
