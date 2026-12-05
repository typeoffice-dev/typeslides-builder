//! The runner (`docs/design/agent-authoring.md`, 「작성 평가」, 조건 and 실행): one task under
//! one condition, an agent loop over the Messages API whose tools are the builder's queries, its
//! edits recorded in order as a session the scorer and the replay read.
//!
//! - `A`: the authoring guide as the cached start of the system prompt, and the tools: edits
//!   through `apply_edit`, the deck context, the layout report, patterns, cards, the check and,
//!   given `typeslides`, renders.
//! - `B`: TSX written straight to files, with `tsc` errors and `typeslides export` errors only.
//! - `C`: structured output: one tool per slide pattern whose input is the pattern's schema,
//!   printed as a slide module.
//! - `A+S`: `A` with the authoring skill after the guide, at a commit the run records.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use typeslides_lang::SLIDES_LANG;

use serde_json::{Value, json};
use typecore_author::position;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_lang::Edits;
use typecore_lang::Wants;
use typecore_lang::ast::lower;
use typecore_lang::get_component;
use typeslides_doc::{ENTRY, SourceEdit, export};
use typeslides_lang::{
    EditRequest, LiveDeck, analyse, print_pattern_slide, search_components, search_patterns,
};
use typeslides_registry::Registry;

use crate::EvalError;
use crate::mistakes::starting_deck;
use crate::score::Usage;
use crate::session::{RunInfo, Session, Step, refusing_codes};
use crate::tasks::Task;
use typeslides_registry::PRESENTATION_COMPONENTS;

/// A model that answers Messages API requests.
pub trait Model {
    fn respond(&mut self, request: &Value) -> Result<Value, EvalError>;
}

/// The conditions a task runs under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    A,
    B,
    C,
    AS,
}

impl Condition {
    pub fn parse(text: &str) -> Result<Condition, EvalError> {
        match text {
            "A" => Ok(Condition::A),
            "B" => Ok(Condition::B),
            "C" => Ok(Condition::C),
            "A+S" => Ok(Condition::AS),
            other => Err(EvalError::new(format!(
                "no condition {other:?}: A, B, C or A+S"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Condition::A => "A",
            Condition::B => "B",
            Condition::C => "C",
            Condition::AS => "A+S",
        }
    }
}

/// The authoring skill a condition `A+S` run gives the agent: its text and the commit it was
/// read at.
#[derive(Debug, Clone)]
pub struct Skill {
    pub text: String,
    pub commit: String,
}

/// What one run is given.
#[derive(Debug, Clone)]
pub struct RunConfig {
    pub condition: Condition,
    pub model: String,
    /// `output_config.effort`.
    pub effort: String,
    pub max_turns: usize,
    /// Dollars the run may spend; it stops at the first turn that reaches it.
    pub budget_usd: f64,
    pub skill: Option<Skill>,
    /// `tsc` (`packages/components/node_modules/.bin/tsc`), for condition `B`.
    pub tsc: Option<PathBuf>,
    /// The `typeslides` binary, for the render tool.
    pub cli: Option<PathBuf>,
    /// The builder commit the run builds with.
    pub builder_commit: String,
    /// Whether a request names `fallbacks: "default"`.
    pub fallbacks: bool,
    /// A folder of the run's own for the files `tsc` and `typeslides render` read.
    pub scratch: PathBuf,
}

/// Dollars per million tokens: input, output, cache write (five minutes), cache read.
pub fn prices(model: &str) -> Option<[f64; 4]> {
    match model {
        "claude-opus-5-5" => Some([4.0, 20.0, 5.0, 0.20]),
        "claude-sonnet-5-5" => Some([2.0, 10.0, 2.5, 0.20]),
        "claude-haiku-5-5" => Some([0.10, 0.50, 0.125, 0.01]),
        "claude-fable-5-1" => Some([10.0, 50.0, 12.5, 0.25]),
        _ => None,
    }
}

/// What `usage` costs on `model`.
pub fn cost(model: &str, usage: &Usage) -> Option<f64> {
    let [input, output, write, read] = prices(model)?;
    let m = 1_000_000.0;
    Some(
        usage.input_tokens as f64 * input / m
            + usage.output_tokens as f64 * output / m
            + usage.cache_creation_input_tokens as f64 * write / m
            + usage.cache_read_input_tokens as f64 * read / m,
    )
}

/// What a run came to.
#[derive(Debug, Clone)]
pub struct RunOutput {
    pub session: Session,
    pub usage: Vec<Usage>,
    /// Why the loop stopped: `finished`, `ended`, `refusal`, `max_tokens`, `turns`, `budget`.
    pub stop: String,
    pub cost_usd: f64,
    /// Every response, in order: with the instruction, the conversation it makes.
    pub transcript: Vec<Value>,
}

/// What a run writes for the scorer: its session, its usage, why it stopped and what it cost.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunRecord {
    pub session: Session,
    pub usage: Vec<Usage>,
    pub stop: String,
    pub cost_usd: f64,
}

/// `bytes` in standard base64 with padding.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The system prompt of a condition.
pub fn system_prompt(condition: Condition, skill: Option<&Skill>) -> Result<String, EvalError> {
    let guide = || {
        let path = crate::root().join("../../packages/components/catalog/guide.md");
        std::fs::read_to_string(&path)
            .map_err(|e| EvalError::new(format!("{}: {e}", path.display())))
    };
    Ok(match condition {
        Condition::A => guide()?,
        Condition::AS => {
            let skill = skill.ok_or_else(|| EvalError::new("condition A+S needs the skill"))?;
            format!("{}\n\n# Authoring skill\n\n{}", guide()?, skill.text)
        }
        Condition::B => "You write slides of a TypeSlides deck in TSX with the components of \
                         `@typeslides/components`. A deck's entry is `deck.tsx`. Each write \
                         returns what `tsc` and `typeslides export` report."
            .to_string(),
        Condition::C => "You add slides to a TypeSlides deck by calling the tool of the slide \
                         pattern that fits, with the slide as the pattern's schema describes it."
            .to_string(),
    })
}

fn tool(name: &str, description: &str, schema: Value) -> Value {
    json!({ "name": name, "description": description, "input_schema": schema })
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

/// The pattern schemas condition `C` offers, by pattern tag: each slide pattern's contract
/// schema in `@typeslides/library`, which a tool takes as the content of one pattern call
/// beside the new slide's key.
fn pattern_schemas() -> Result<Vec<(String, Value)>, EvalError> {
    let dir = crate::root().join("../../packages/library/catalog");
    let read = |file: &str| -> Result<Value, EvalError> {
        let path = dir.join(file);
        let text = std::fs::read_to_string(&path)
            .map_err(|e| EvalError::new(format!("{}: {e}", path.display())))?;
        serde_json::from_str(&text).map_err(|e| EvalError::new(format!("{}: {e}", path.display())))
    };
    let catalog = read("patterns.json")?;
    let mut out = Vec::new();
    for pattern in catalog["patterns"].as_array().into_iter().flatten() {
        let Some(id) = pattern["id"].as_str() else {
            continue;
        };
        let mut content = read(&format!("{id}.schema.json"))?;
        if let Some(o) = content.as_object_mut() {
            o.remove("$schema");
        }
        let schema = object(
            json!({ "key": { "type": "string" }, "content": content }),
            &["key", "content"],
        );
        out.push((id.to_string(), schema));
    }
    Ok(out)
}

/// The tools of a condition.
pub fn tools(config: &RunConfig) -> Result<Vec<Value>, EvalError> {
    let finish = tool(
        "finish",
        "End the task: the slide is in the deck.",
        object(json!({}), &[]),
    );
    let read = tool(
        "read_file",
        "Read a file of the deck by its deck path.",
        object(json!({ "path": { "type": "string" } }), &["path"]),
    );
    let mut out = match config.condition {
        Condition::A | Condition::AS => {
            let mut a = vec![
                tool(
                    "apply_edit",
                    "Apply edits to the deck: source edits ({file, line, column, end_line, end_column, text}, from 1, columns in UTF-16 units, the end exclusive) or element edits ({op, target, ...}). The edits are kept only when the deck has no mistake it did not have before; the answer says what refused them and what they changed.",
                    object(
                        json!({ "edits": { "type": "array", "items": { "type": "object" } }, "expect": { "type": "object" } }),
                        &["edits"],
                    ),
                ),
                tool(
                    "write_module",
                    "Write a module of the deck whole: a new slide module, or one replaced. It is applied through apply_edit, so it is kept only when the deck has no new mistake.",
                    object(
                        json!({ "path": { "type": "string" }, "text": { "type": "string" } }),
                        &["path", "text"],
                    ),
                ),
                read.clone(),
                tool(
                    "describe_deck",
                    "The deck's slide size, themes, masters, slide layouts with their placeholders, and slides.",
                    object(json!({}), &[]),
                ),
                tool(
                    "layout",
                    "Where the layout put each element, its lines and overflow.",
                    object(json!({}), &[]),
                ),
                tool(
                    "check",
                    "Every diagnostic of the deck.",
                    object(json!({}), &[]),
                ),
                tool(
                    "search_patterns",
                    "The slide patterns nearest a query: intent, TSX, the slide layout they need, capacity per slot.",
                    object(json!({ "query": { "type": "string" } }), &["query"]),
                ),
                tool(
                    "search_components",
                    "The components nearest a query.",
                    object(json!({ "query": { "type": "string" } }), &["query"]),
                ),
                tool(
                    "get_component",
                    "A component's card: intent, when to use it, child rules, props, example. A long card comes in pages, from 1.",
                    object(
                        json!({ "name": { "type": "string" }, "page": { "type": "integer" } }),
                        &["name"],
                    ),
                ),
            ];
            if config.cli.is_some() {
                a.push(tool(
                    "render",
                    "A picture of one slide, from 1.",
                    object(json!({ "slide": { "type": "integer" } }), &["slide"]),
                ));
            }
            a
        }
        Condition::B => vec![
            tool(
                "write_file",
                "Write a file of the deck whole. The answer is what tsc and typeslides export report.",
                object(
                    json!({ "path": { "type": "string" }, "text": { "type": "string" } }),
                    &["path", "text"],
                ),
            ),
            read,
        ],
        Condition::C => {
            let mut c = Vec::new();
            for (id, schema) in pattern_schemas()? {
                c.push(tool(
                    &format!("slide_{id}"),
                    &format!("Add a slide of the {id} pattern at the end of the deck."),
                    schema,
                ));
            }
            c
        }
    };
    out.push(finish);
    Ok(out)
}

/// The source edits that make `path` hold `text`: the whole file replaced, or a new file
/// written, which the step creates.
fn whole_file(files: &Files, path: &str, text: &str) -> (Vec<String>, Vec<SourceEdit>) {
    match files.get(path) {
        Some(bytes) => {
            let old = String::from_utf8_lossy(bytes);
            let (end_line, end_column) = position(&old, old.len());
            (
                Vec::new(),
                vec![SourceEdit {
                    file: path.to_string(),
                    line: 1,
                    column: 1,
                    end_line,
                    end_column,
                    text: text.to_string(),
                    create: false,
                    delete: false,
                }],
            )
        }
        None => (
            vec![path.to_string()],
            vec![SourceEdit {
                file: path.to_string(),
                line: 1,
                column: 1,
                end_line: 1,
                end_column: 1,
                text: text.to_string(),
                create: false,
                delete: false,
            }],
        ),
    }
}

/// The edits that put a slide module at `path` at the end of the deck, and its import after
/// the entry's last import: before the closing tag of the last `Section` when the deck has
/// sections (a deck that has sections takes no slide outside them), else before the closing
/// tag of the `Presentation`. The slide is `<Name />` for a module whose default export is a
/// component, `{Name}` for one that exports its slide element, as printed modules do.
fn deck_entry_edits(files: &Files, path: &str, source: &str) -> Result<Vec<SourceEdit>, EvalError> {
    let entry = files
        .get(ENTRY)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .ok_or_else(|| EvalError::new("the deck has no deck.tsx"))?;
    let stem = Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("slide");
    let name: String = stem
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect::<String>()
        + "Slide";
    let module = format!("./{}", path.trim_end_matches(".tsx"));
    let import_at = entry
        .match_indices("import ")
        .last()
        .and_then(|(i, _)| entry[i..].find('\n').map(|n| i + n + 1))
        .unwrap_or(0);
    let presentation_end = entry
        .rfind("</Presentation>")
        .ok_or_else(|| EvalError::new("deck.tsx has no </Presentation>"))?;
    let close_at = entry[..presentation_end]
        .rfind("</Section>")
        .unwrap_or(presentation_end);
    let at = |offset: usize| position(&entry, offset);
    let (il, ic) = at(import_at);
    let (cl, cc) = at(close_at);
    Ok(vec![
        SourceEdit {
            file: ENTRY.into(),
            line: il,
            column: ic,
            end_line: il,
            end_column: ic,
            text: format!("import {name} from \"{module}\";\n"),
            create: false,
            delete: false,
        },
        SourceEdit {
            file: ENTRY.into(),
            line: cl,
            column: cc,
            end_line: cl,
            end_column: cc,
            text: if source.contains("export default function") {
                format!("  <{name} />\n  ")
            } else {
                format!("  {{{name}}}\n  ")
            },
            create: false,
            delete: false,
        },
    ])
}

/// The state a run carries between tool calls.
struct State<'c> {
    config: &'c RunConfig,
    fonts: Option<&'c Arc<AppFonts>>,
    /// The deck as edit mode holds it: every checked edit goes through its incremental build.
    live: LiveDeck,
    /// The deck's files: the live deck's, or under condition `B` the files written.
    files: Files,
    steps: Vec<Step>,
    registry: Registry,
    finished: bool,
}

impl State<'_> {
    /// Applies a request through the live deck's `apply_edit` (one incremental build of the
    /// files it changes), records it as a step, and answers with the outcome.
    fn edit(&mut self, creates: Vec<String>, request: EditRequest) -> Result<Value, String> {
        // Element edits are recorded lowered, so the session replays without the tree; the
        // tree is the live deck's last run.
        let request = match &request.edits {
            Edits::Ast(edits) => {
                let tree = self.live.run().tree;
                let lowered = lower(&SLIDES_LANG, self.live.files(), tree.as_ref(), edits)
                    .map_err(|e| format!("{e:?}"))?;
                EditRequest {
                    edits: Edits::Source(lowered),
                    expect: request.expect.clone(),
                }
            }
            Edits::Source(_) => request,
        };
        let outcome = self
            .live
            .apply_edit(&creates, &request, None)
            .map_err(|e| format!("{e:?}"))?;
        self.steps.push(Step {
            creates,
            request,
            accepted: outcome.accepted,
            refused_by: refusing_codes(&outcome.refused_by)
                .iter()
                .map(|c| c.as_str().to_string())
                .collect(),
            note: None,
        });
        self.files = self.live.files().clone();
        serde_json::to_value(&outcome).map_err(|e| e.to_string())
    }

    /// A condition `B` write: made whatever it brings, answered with `tsc` and `typeslides export`.
    fn write(&mut self, path: &str, text: &str) -> Result<Value, String> {
        let (creates, edits) = whole_file(&self.files, path, text);
        self.files
            .insert(path.to_string(), text.as_bytes().to_vec());
        let tsc = self.tsc()?;
        let exported = match export(&self.files, ENTRY, self.fonts) {
            Ok(e) => json!({ "ok": true, "warnings": e.warnings }),
            Err(e) => {
                json!({ "ok": false, "error": e.to_string(), "diagnostics": e.diagnostics() })
            }
        };
        let clean = tsc.is_empty() && exported["ok"] == json!(true);
        self.steps.push(Step {
            creates,
            request: EditRequest::source(edits),
            accepted: clean,
            refused_by: Vec::new(),
            note: None,
        });
        Ok(json!({ "tsc": tsc, "export": exported }))
    }

    /// The deck's files written under the run's scratch folder.
    fn scratch_deck(&self) -> Result<PathBuf, String> {
        let dir = self.config.scratch.join("deck");
        let _ = std::fs::remove_dir_all(&dir);
        for (path, bytes) in &self.files {
            let p = dir.join(path);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&p, bytes).map_err(|e| e.to_string())?;
        }
        Ok(dir)
    }

    /// What `tsc` reports for the deck, one line each.
    fn tsc(&self) -> Result<Vec<String>, String> {
        let tsc = self
            .config
            .tsc
            .as_ref()
            .ok_or("condition B needs tsc (pnpm install, then --tsc)")?;
        let dir = self.scratch_deck()?;
        let components = crate::root().join("../../packages/components/src");
        let components = components
            .canonicalize()
            .map_err(|e| format!("{}: {e}", components.display()))?;
        let config = json!({
            "compilerOptions": {
                "target": "ES2024", "module": "ESNext", "moduleResolution": "Bundler",
                "strict": true, "jsx": "react-jsx", "jsxImportSource": "@typeslides/components",
                "noEmit": true,
                "paths": {
                    "@typeslides/components": [components.join("index.d.ts")],
                    "@typeslides/components/*": [format!("{}/*.d.ts", components.display())],
                    "@typeslides/library": [components.join("../../library/src/index.d.ts")],
                },
            },
            "include": ["**/*.ts", "**/*.tsx"],
        });
        std::fs::write(dir.join("tsconfig.json"), config.to_string()).map_err(|e| e.to_string())?;
        let out = Command::new(tsc)
            .args(["-p", "tsconfig.json", "--pretty", "false"])
            .current_dir(&dir)
            .output()
            .map_err(|e| format!("{}: {e}", tsc.display()))?;
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(str::to_string)
            .collect())
    }

    /// A picture of slide `n` from 1, drawn by `typeslides render`, as a base64 PNG.
    fn render(&self, n: u64) -> Result<Value, String> {
        let cli = self
            .config
            .cli
            .as_ref()
            .ok_or("no typeslides to render with")?;
        let dir = self.scratch_deck()?;
        let out = self.config.scratch.join("render");
        let _ = std::fs::remove_dir_all(&out);
        let status = Command::new(cli)
            .arg("render")
            .arg(&dir)
            .arg("--out")
            .arg(&out)
            .args(["--format", "png"])
            .output()
            .map_err(|e| format!("{}: {e}", cli.display()))?;
        if !status.status.success() {
            return Err(String::from_utf8_lossy(&status.stderr).into_owned());
        }
        let png = std::fs::read(out.join(format!("slide-{n}.png"))).map_err(|e| e.to_string())?;
        Ok(json!({ "png": base64(&png) }))
    }

    /// Runs one tool call and answers with its result, or the reason it failed.
    fn call(&mut self, name: &str, input: &Value) -> Result<Value, String> {
        let text = |key: &str| {
            input
                .get(key)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or(format!("{name} takes {key}"))
        };
        match name {
            "finish" => {
                self.finished = true;
                Ok(json!({ "finished": true }))
            }
            "read_file" => {
                let path = text("path")?;
                self.files
                    .get(&path)
                    .map(|b| json!(String::from_utf8_lossy(b)))
                    .ok_or(format!("{path}: not in the deck"))
            }
            "apply_edit" => {
                let request: EditRequest =
                    serde_json::from_value(input.clone()).map_err(|e| e.to_string())?;
                self.edit(Vec::new(), request)
            }
            "write_module" => {
                let (path, body) = (text("path")?, text("text")?);
                let (creates, mut edits) = whole_file(&self.files, &path, &body);
                // A new slide module joins the deck at its end.
                if !creates.is_empty() && path.starts_with("slides/") {
                    edits.extend(deck_entry_edits(&self.files, &path, &body).map_err(|e| e.0)?);
                }
                self.edit(creates, EditRequest::source(edits))
            }
            "write_file" => self.write(&text("path")?, &text("text")?),
            "describe_deck" | "layout" | "check" => {
                let wants = Wants {
                    layout: name == "layout",
                    context: name == "describe_deck",
                };
                let analysis = analyse(&self.files, ENTRY, self.fonts, wants);
                let value = match name {
                    "describe_deck" => serde_json::to_value(&analysis.context),
                    "layout" => serde_json::to_value(&analysis.layout),
                    _ => serde_json::to_value(&analysis.run.report),
                };
                value.map_err(|e| e.to_string())
            }
            "search_patterns" => serde_json::to_value(search_patterns(&text("query")?, None, 3))
                .map_err(|e| e.to_string()),
            "search_components" => serde_json::to_value(search_components(
                &self.registry,
                &text("query")?,
                None,
                false,
                10,
            ))
            .map_err(|e| e.to_string()),
            "get_component" => {
                // Pages count from 1, as `get_component` takes them; a call without one asks
                // for the first.
                let page = input.get("page").and_then(Value::as_u64).unwrap_or(1);
                get_component(&self.registry, &text("name")?, page as usize)
                    .map_err(|e| format!("{e:?}"))
                    .and_then(|c| serde_json::to_value(c).map_err(|e| e.to_string()))
            }
            "render" => self.render(input.get("slide").and_then(Value::as_u64).unwrap_or(1)),
            pattern if pattern.starts_with("slide_") => {
                let id = pattern.trim_start_matches("slide_");
                let key = input["key"].as_str().ok_or("the slide has no key")?;
                let (path, module) =
                    print_pattern_slide(&self.registry, id, key, &input["content"])
                        .map_err(|e| format!("{e:?}"))?;
                let (creates, mut edits) = whole_file(&self.files, &path, &module);
                edits.extend(deck_entry_edits(&self.files, &path, &module).map_err(|e| e.0)?);
                self.edit(creates, EditRequest::source(edits))
            }
            other => Err(format!("no tool {other}")),
        }
    }
}

/// Runs `task` under `config` with `model`, measuring text in `fonts`.
pub fn run_task(
    task: &Task,
    config: &RunConfig,
    model: &mut dyn Model,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<RunOutput, EvalError> {
    if prices(&config.model).is_none() {
        return Err(EvalError::new(format!(
            "no prices for {}: the budget cannot be kept",
            config.model
        )));
    }
    let system = system_prompt(config.condition, config.skill.as_ref())?;
    let tools = tools(config)?;
    let start = starting_deck(&task.deck)?;
    let mut state = State {
        config,
        fonts,
        live: LiveDeck::new(start.clone(), ENTRY, fonts),
        files: start,
        steps: Vec::new(),
        registry: Registry::new(&PRESENTATION_COMPONENTS),
        finished: false,
    };
    let mut messages = vec![json!({ "role": "user", "content": task.instruction() })];
    let mut usage = Vec::new();
    let mut transcript = Vec::new();
    let mut spent = 0.0;
    let mut stop = "turns".to_string();
    for _ in 0..config.max_turns {
        let mut request = json!({
            "model": config.model,
            "max_tokens": 16000,
            "system": [{ "type": "text", "text": system, "cache_control": { "type": "ephemeral" } }],
            "tools": tools,
            "messages": messages,
            "output_config": { "effort": config.effort },
        });
        if config.fallbacks {
            request["fallbacks"] = json!("default");
        }
        let response = model.respond(&request)?;
        transcript.push(response.clone());
        let turn: Usage = serde_json::from_value(
            response
                .get("usage")
                .cloned()
                .map(|mut u| {
                    // Only the token counts are read.
                    if let Some(o) = u.as_object_mut() {
                        o.retain(|k, _| {
                            matches!(
                                k.as_str(),
                                "input_tokens"
                                    | "output_tokens"
                                    | "cache_creation_input_tokens"
                                    | "cache_read_input_tokens"
                            )
                        });
                    }
                    u
                })
                .unwrap_or_else(|| json!({ "input_tokens": 0, "output_tokens": 0 })),
        )
        .map_err(|e| EvalError::new(format!("usage: {e}")))?;
        spent += cost(&config.model, &turn).unwrap_or(0.0);
        usage.push(turn);
        let content = response
            .get("content")
            .cloned()
            .unwrap_or_else(|| json!([]));
        messages.push(json!({ "role": "assistant", "content": content }));
        let reason = response
            .get("stop_reason")
            .and_then(Value::as_str)
            .unwrap_or("");
        if reason != "tool_use" {
            stop = match reason {
                "end_turn" => "ended",
                other => other,
            }
            .to_string();
            break;
        }
        let mut results = Vec::new();
        for block in content.as_array().into_iter().flatten() {
            if block.get("type").and_then(Value::as_str) != Some("tool_use") {
                continue;
            }
            let id = block.get("id").cloned().unwrap_or(Value::Null);
            let name = block.get("name").and_then(Value::as_str).unwrap_or("");
            let input = block.get("input").cloned().unwrap_or_else(|| json!({}));
            let result = match state.call(name, &input) {
                Ok(v) if name == "render" => json!({
                    "type": "tool_result", "tool_use_id": id,
                    "content": [{ "type": "image", "source": { "type": "base64", "media_type": "image/png", "data": v["png"] } }],
                }),
                Ok(v) => {
                    json!({ "type": "tool_result", "tool_use_id": id, "content": v.to_string() })
                }
                Err(e) => {
                    json!({ "type": "tool_result", "tool_use_id": id, "content": e, "is_error": true })
                }
            };
            results.push(result);
        }
        messages.push(json!({ "role": "user", "content": results }));
        if state.finished {
            stop = "finished".into();
            break;
        }
        if spent >= config.budget_usd {
            stop = "budget".into();
            break;
        }
    }
    let session = Session {
        deck: task.deck.clone(),
        files: Default::default(),
        run: Some(RunInfo {
            task: task.id.clone(),
            condition: config.condition.as_str().to_string(),
            model: config.model.clone(),
            skill_commit: config.skill.as_ref().map(|s| s.commit.clone()),
            builder_commit: config.builder_commit.clone(),
        }),
        note: None,
        steps: state.steps,
    };
    Ok(RunOutput {
        session,
        usage,
        stop,
        cost_usd: spent,
        transcript,
    })
}
