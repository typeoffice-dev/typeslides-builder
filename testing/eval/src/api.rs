//! The Messages API, called through `curl`: the builder has no HTTP client of its own, and a
//! run that spends a model budget is started by hand, never by CI. The key is read from the
//! environment when a run starts, handed to `curl` on its standard input so no process list
//! shows it, and never written anywhere.

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::EvalError;
use crate::runner::Model;

/// The endpoint and API version every request names.
const ENDPOINT: &str = "https://api.anthropic.com/v1/messages";
const VERSION: &str = "2023-06-01";

/// The beta that lets a request name `fallbacks: "default"`: a request a model's safeguards
/// decline is run again on the model the category routes to.
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

/// The Messages API with the key in `key_var`.
pub struct Api {
    key_var: String,
    /// Where request bodies are written for `curl` to read.
    scratch: std::path::PathBuf,
}

impl Api {
    /// A client reading its key from `key_var` when each request is sent. `scratch` is a
    /// folder of the caller's that holds request bodies (no key) while they are sent.
    pub fn new(key_var: &str, scratch: std::path::PathBuf) -> Self {
        Api {
            key_var: key_var.to_string(),
            scratch,
        }
    }
}

impl Model for Api {
    fn respond(&mut self, request: &Value) -> Result<Value, EvalError> {
        let key = std::env::var(&self.key_var)
            .map_err(|_| EvalError::new(format!("{} is not set", self.key_var)))?;
        std::fs::create_dir_all(&self.scratch)
            .map_err(|e| EvalError::new(format!("{}: {e}", self.scratch.display())))?;
        let body = self.scratch.join("request.json");
        std::fs::write(&body, request.to_string())
            .map_err(|e| EvalError::new(format!("{}: {e}", body.display())))?;
        let mut config = format!(
            "url = \"{ENDPOINT}\"\nheader = \"x-api-key: {key}\"\nheader = \"anthropic-version: {VERSION}\"\nheader = \"content-type: application/json\"\n"
        );
        if request.get("fallbacks").is_some() {
            config.push_str(&format!("header = \"anthropic-beta: {FALLBACK_BETA}\"\n"));
        }
        let mut child = Command::new("curl")
            .args(["--silent", "--show-error", "--config", "-", "--data-binary"])
            .arg(format!("@{}", body.display()))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| EvalError::new(format!("curl: {e}")))?;
        child
            .stdin
            .take()
            .ok_or_else(|| EvalError::new("curl took no standard input"))?
            .write_all(config.as_bytes())
            .map_err(|e| EvalError::new(format!("curl: {e}")))?;
        let out = child
            .wait_with_output()
            .map_err(|e| EvalError::new(format!("curl: {e}")))?;
        let _ = std::fs::remove_file(&body);
        if !out.status.success() {
            return Err(EvalError::new(format!(
                "curl: {}",
                String::from_utf8_lossy(&out.stderr)
            )));
        }
        let response: Value = serde_json::from_slice(&out.stdout)
            .map_err(|e| EvalError::new(format!("the response is no JSON: {e}")))?;
        if response.get("type").and_then(Value::as_str) == Some("error") {
            return Err(EvalError::new(format!("the API answered {response}")));
        }
        Ok(response)
    }
}
