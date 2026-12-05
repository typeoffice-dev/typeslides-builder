//! The evaluation's tasks (`testing/eval/tasks/tasks.json`): every slide kind of
//! 「작성 평가」 in every language, on every starting deck, with its strings and numbers fixed
//! so runs compare.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::Value;

use crate::EvalError;

/// Where a starting deck comes from.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckSource {
    pub from: String,
    #[serde(default)]
    pub through: Option<String>,
    pub note: String,
}

/// One slide kind: what to make, and its content in each language.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kind {
    pub id: String,
    pub brief: String,
    pub content: BTreeMap<String, Value>,
}

/// The task file.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskFile {
    pub decks: BTreeMap<String, DeckSource>,
    pub languages: Vec<String>,
    pub kinds: Vec<Kind>,
}

/// One task: a kind in a language on a deck.
#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    /// `<kind>/<language>/<deck>`.
    pub id: String,
    pub kind: String,
    pub language: String,
    pub deck: String,
    pub brief: String,
    pub content: Value,
}

impl Task {
    /// What the agent is told: the slide to add and the strings and numbers to use as they are.
    pub fn instruction(&self) -> String {
        let content = serde_json::to_string_pretty(&self.content).unwrap_or_default();
        format!(
            "Add one slide at the end of the deck. {}\n\nUse these strings and numbers exactly as \
             they are, every one of them, and no others:\n\n{content}\n\nWhen the slide is in the \
             deck and the deck checks with no error, call finish.",
            self.brief
        )
    }
}

/// Reads the task file.
pub fn read_tasks() -> Result<TaskFile, EvalError> {
    let path = crate::root().join("tasks/tasks.json");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| EvalError::new(format!("{}: {e}", path.display())))?;
    serde_json::from_str(&text).map_err(|e| EvalError::new(format!("{}: {e}", path.display())))
}

/// The files the `picture` keys under `value` name.
fn pictures_in(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Array(items) => items.iter().for_each(|v| pictures_in(v, out)),
        Value::Object(map) => {
            for (key, v) in map {
                match v.as_str() {
                    Some(path) if key == "picture" => {
                        out.insert(path.to_string());
                    }
                    _ => pictures_in(v, out),
                }
            }
        }
        _ => {}
    }
}

impl TaskFile {
    /// The deck files the tasks name as their picture; every starting deck holds them.
    pub fn pictures(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for kind in &self.kinds {
            kind.content.values().for_each(|c| pictures_in(c, &mut out));
        }
        out
    }

    /// Every task, kinds in file order, then languages, then decks.
    pub fn tasks(&self) -> Result<Vec<Task>, EvalError> {
        let mut out = Vec::new();
        for kind in &self.kinds {
            for language in &self.languages {
                let content = kind.content.get(language).ok_or_else(|| {
                    EvalError::new(format!("{}: no content in {language}", kind.id))
                })?;
                for deck in self.decks.keys() {
                    out.push(Task {
                        id: format!("{}/{language}/{deck}", kind.id),
                        kind: kind.id.clone(),
                        language: language.clone(),
                        deck: deck.clone(),
                        brief: kind.brief.clone(),
                        content: content.clone(),
                    });
                }
            }
        }
        Ok(out)
    }

    /// The task `id` names.
    pub fn task(&self, id: &str) -> Result<Task, EvalError> {
        self.tasks()?
            .into_iter()
            .find(|t| t.id == id)
            .ok_or_else(|| EvalError::new(format!("no task {id}")))
    }
}
