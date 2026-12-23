//! The runner's loop against a canned model: no request leaves the machine. The run's tools
//! act on the deck, its edits are recorded as a session that replays, and it stops on
//! `finish` or at its budget.

use crate::common;

use std::path::PathBuf;

use common::app_fonts;
use serde_json::{Value, json};
use typecore_registry::{Child, Node, Prop};
use typeslides_doc::{Code, ENTRY};
use typeslides_eval::EvalError;
use typeslides_eval::mistakes::starting_deck;
use typeslides_eval::runner::{Condition, Model, RunConfig, run_task};
use typeslides_eval::session::{Departure, final_files, replay};
use typeslides_eval::tasks::read_tasks;
use typeslides_lang::run;

/// Answers each request with the next canned response and keeps the requests.
struct Canned {
    responses: Vec<Value>,
    requests: Vec<Value>,
}

impl Model for Canned {
    fn respond(&mut self, request: &Value) -> Result<Value, EvalError> {
        self.requests.push(request.clone());
        if self.responses.is_empty() {
            return Err(EvalError::new("no canned response left"));
        }
        Ok(self.responses.remove(0))
    }
}

fn tool_use(id: &str, name: &str, input: Value, usage: Value) -> Value {
    json!({
        "type": "message", "role": "assistant", "stop_reason": "tool_use",
        "content": [{ "type": "tool_use", "id": id, "name": name, "input": input }],
        "usage": usage,
    })
}

fn usage(input: u64, output: u64) -> Value {
    json!({ "input_tokens": input, "output_tokens": output, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0, "service_tier": "standard" })
}

const AGENDA: &str = r#"import { Placeholder, Slide, Title } from "@typeslides/components";

export default function Agenda() {
  return (
    <Slide layout="obj" key="agenda">
      <Title>Agenda</Title>
      <Placeholder key="items" type="body" idx={1} items={["Results", "Customers", "Risks", "Plan"]} />
    </Slide>
  );
}
"#;

fn config(condition: Condition, budget_usd: f64) -> RunConfig {
    RunConfig {
        condition,
        model: "claude-opus-5-5".into(),
        effort: "high".into(),
        max_turns: 10,
        budget_usd,
        skill: None,
        tsc: None,
        cli: None,
        builder_commit: "test".into(),
        fallbacks: true,
        scratch: PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("eval-runner"),
    }
}

#[test]
fn a_run_records_its_kept_and_refused_edits_as_a_session_that_replays() {
    let fonts = app_fonts();
    let task = read_tasks().unwrap().task("agenda/en/new").unwrap();
    let broken = AGENDA.replace(
        "      <Title>Agenda</Title>",
        "      <Title>Agenda</Title>\n      <Placeholder key=\"note\" type=\"body\" idx={1} frame={{ x: 2, y: \"1cm\", width: \"2cm\", height: \"1cm\" }} />",
    );
    let mut model = Canned {
        responses: vec![
            tool_use(
                "t1",
                "write_module",
                json!({ "path": "slides/agenda.tsx", "text": broken }),
                usage(3000, 200),
            ),
            tool_use(
                "t2",
                "write_module",
                json!({ "path": "slides/agenda.tsx", "text": AGENDA }),
                usage(3300, 180),
            ),
            tool_use("t3", "finish", json!({}), usage(3500, 20)),
        ],
        requests: Vec::new(),
    };
    let out = run_task(&task, &config(Condition::A, 5.0), &mut model, Some(&fonts)).unwrap();
    assert_eq!(out.stop, "finished");
    let steps = &out.session.steps;
    assert_eq!(steps.len(), 2, "{steps:#?}");
    assert!(!steps[0].accepted);
    assert!(
        steps[0].refused_by.contains(&"unit-missing".to_string()),
        "{:?}",
        model.requests[1]["messages"][2]
    );
    assert!(steps[1].accepted);
    assert_eq!(steps[1].creates, ["slides/agenda.tsx"]);
    assert_eq!(out.usage.len(), 3);
    // 9,800 input and 400 output tokens at $4 and $20 per million.
    assert!((out.cost_usd - 0.0472).abs() < 1e-9, "{}", out.cost_usd);
    // The guide is the cached start of every request, beside the tools and the fallbacks.
    let first = &model.requests[0];
    assert_eq!(first["system"][0]["cache_control"]["type"], "ephemeral");
    assert!(
        first["system"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with("# TypeSlides authoring guide")
    );
    assert!(
        first["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "apply_edit")
    );
    assert_eq!(first["fallbacks"], "default");
    // The refusal reached the model as the second request's tool result.
    let answer = model.requests[1]["messages"][2]["content"][0]["content"]
        .as_str()
        .unwrap();
    assert!(answer.contains("\"accepted\":false"), "{answer}");
    let departures = replay(&out.session, Some(&fonts)).unwrap();
    assert!(departures.is_empty(), "{departures:#?}");
}

#[test]
fn a_run_stops_at_its_budget() {
    let fonts = app_fonts();
    let task = read_tasks().unwrap().task("cover/en/new").unwrap();
    let mut model = Canned {
        responses: vec![
            tool_use("t1", "check", json!({}), usage(1_000_000, 0)),
            tool_use("t2", "check", json!({}), usage(10, 0)),
        ],
        requests: Vec::new(),
    };
    let out = run_task(&task, &config(Condition::A, 1.0), &mut model, Some(&fonts)).unwrap();
    assert_eq!(out.stop, "budget");
    assert_eq!(model.requests.len(), 1);
}

#[test]
fn a_card_asked_for_without_a_page_is_its_first_page() {
    let fonts = app_fonts();
    let task = read_tasks().unwrap().task("cover/en/new").unwrap();
    let mut model = Canned {
        responses: vec![
            tool_use(
                "t1",
                "get_component",
                json!({ "name": "Title" }),
                usage(10, 0),
            ),
            tool_use("t2", "finish", json!({}), usage(10, 0)),
        ],
        requests: Vec::new(),
    };
    let out = run_task(&task, &config(Condition::A, 5.0), &mut model, Some(&fonts)).unwrap();
    assert_eq!(out.stop, "finished");
    let result = &model.requests[1]["messages"][2]["content"][0];
    assert_eq!(result["is_error"], Value::Null, "{result}");
    assert!(
        result["content"].as_str().unwrap().contains("\"page\":1"),
        "{result}"
    );
}

#[test]
fn a_structured_slide_is_printed_into_a_module_and_added_to_the_deck() {
    let fonts = app_fonts();
    let task = read_tasks().unwrap().task("quote/en/new").unwrap();
    let tools = typeslides_eval::runner::tools(&config(Condition::C, 1.0)).unwrap();
    assert!(tools.iter().any(|t| t["name"] == "slide_QuoteSlide"));
    // The content of one call of the quote pattern, under its contract's schema.
    let slide = json!({
        "key": "quote",
        "content": {
            "quote": "We moved to the new system in a weekend and nobody noticed",
            "source": "Dana Kim, operations lead",
        },
    });
    let mut model = Canned {
        responses: vec![
            tool_use("t1", "slide_QuoteSlide", slide, usage(10, 1)),
            tool_use("t2", "finish", json!({}), usage(10, 1)),
        ],
        requests: Vec::new(),
    };
    let out = run_task(&task, &config(Condition::C, 1.0), &mut model, Some(&fonts)).unwrap();
    assert_eq!(out.stop, "finished");
    let steps = &out.session.steps;
    assert_eq!(steps.len(), 1);
    assert!(steps[0].accepted, "{:?}", model.requests[1]["messages"][2]);
    assert_eq!(steps[0].creates, ["slides/quote.tsx"]);
    assert!(
        model.requests[0]["system"][0]["text"]
            .as_str()
            .unwrap()
            .contains("slide pattern")
    );
    // The quote pattern is a blank-layout slide with no title placeholder, so the one
    // diagnostic beyond the starting deck's is that slide's `slide-title-missing`.
    let departures = replay(&out.session, Some(&fonts)).unwrap();
    let [Departure::Final { left }] = departures.as_slice() else {
        panic!("{departures:#?}");
    };
    assert!(
        left.iter().all(|d| d.code == Code::SlideTitleMissing),
        "{left:#?}"
    );
    assert_eq!(left.len(), 1, "{left:#?}");
}

/// The layout of the first slide in `node`.
fn first_layout(node: &Node) -> Option<String> {
    if node.component == "Slide" {
        return match node.props.get("layout") {
            Some(Prop::String(layout)) => Some(layout.clone()),
            _ => None,
        };
    }
    node.children.iter().find_map(|child| match child {
        Child::Node(n) => first_layout(n),
        Child::Text(_) => None,
    })
}

/// A slide module with no content on the layout the first slide of `deck` uses, which every
/// starting deck has under its own name.
fn empty_slide_on_the_layout_of(deck: &str) -> String {
    let files = starting_deck(deck).unwrap();
    let tree = run(&files, ENTRY, None).tree.unwrap();
    let layout = first_layout(&tree).unwrap();
    format!(
        "import {{ Slide }} from \"@typeslides/components\";\n\nexport default function Agenda() {{\n  return <Slide layout=\"{layout}\" key=\"agenda\" />;\n}}\n"
    )
}

/// A deck that has sections takes no slide outside them, so a slide module a run adds is
/// placed at the end of the last section, in every starting deck that has one.
#[test]
fn a_slide_module_joins_the_last_section_of_a_deck_that_has_sections() {
    let fonts = app_fonts();
    for deck in ["new", "standard", "quarterly", "imported"] {
        let task = read_tasks()
            .unwrap()
            .task(&format!("agenda/en/{deck}"))
            .unwrap();
        let mut model = Canned {
            responses: vec![
                tool_use(
                    "t1",
                    "write_module",
                    json!({ "path": "slides/agenda.tsx", "text": empty_slide_on_the_layout_of(deck) }),
                    usage(10, 1),
                ),
                tool_use("t2", "finish", json!({}), usage(10, 1)),
            ],
            requests: Vec::new(),
        };
        let out = run_task(&task, &config(Condition::A, 1.0), &mut model, Some(&fonts)).unwrap();
        let steps = &out.session.steps;
        assert_eq!(steps.len(), 1, "{deck}: {steps:#?}");
        assert!(
            steps[0].accepted,
            "{deck}: refused by {:?}",
            steps[0].refused_by
        );
        let files = final_files(&out.session, Some(&fonts)).unwrap();
        let entry = String::from_utf8(files[ENTRY].clone()).unwrap();
        let slide = entry
            .find("<AgendaSlide />")
            .unwrap_or_else(|| panic!("{deck}: the slide is not in deck.tsx:\n{entry}"));
        let last_section = entry
            .rfind("</Section>")
            .unwrap_or_else(|| panic!("{deck}: the starting deck has no section:\n{entry}"));
        assert!(
            slide < last_section,
            "{deck}: the slide stands after the last section:\n{entry}"
        );
    }
}
