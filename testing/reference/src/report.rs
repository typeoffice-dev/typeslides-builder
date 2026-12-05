//! The report the comparison writes, in the format of `testing/powerpoint-open`'s: the
//! header keys come from its `report.py header`, so the two cannot drift, and the counts
//! and decks follow.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use serde_json::{Map, Value, json};

use crate::raster::{RASTERIZER, pdftocairo_version};

/// `testing/powerpoint-open/report.py`, which owns the header keys.
const REPORT_PY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../powerpoint-open/report.py");

/// The header keys: `PowerPoint`'s build, macOS, the commit, whether the work tree had
/// changes under the inputs, the inputs and the time.
pub fn header() -> Result<Map<String, Value>, String> {
    let output = Command::new("python3")
        .args(["-I", REPORT_PY, "header"])
        .output()
        .map_err(|e| format!("python3: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "report.py header failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    match serde_json::from_slice(&output.stdout) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err(String::from(
            "report.py header printed something other than an object",
        )),
        Err(e) => Err(format!("report.py header: {e}")),
    }
}

/// The reason the corpus data gives for each of `paths` it expects `PowerPoint` to repair,
/// from `report.py expected`, which `testing/powerpoint-open` classifies its own report by.
pub fn expected_repairs(paths: &[String]) -> Result<BTreeMap<String, String>, String> {
    let output = Command::new("python3")
        .args(["-I", REPORT_PY, "expected"])
        .args(paths)
        .output()
        .map_err(|e| format!("python3: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "report.py expected failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| format!("report.py expected: {e}"))
}

/// The first line `pdftocairo -v` prints, or why it could not be read.
fn rasterizer_version() -> String {
    pdftocairo_version().unwrap_or_else(|e| format!("unknown ({e})"))
}

/// Writes the report: `tool`, the header, the rasteriser, then `counts` of each result in
/// `results` order and the decks.
pub fn write(
    path: &Path,
    tool: &str,
    header: Map<String, Value>,
    results: &[&str],
    decks: Vec<Value>,
) -> Result<(), String> {
    let mut report = Map::new();
    report.insert("tool".into(), Value::from(tool));
    report.extend(header);
    report.insert("export".into(), Value::from("PowerPoint save as PDF"));
    report.insert("rasterizer".into(), Value::from(RASTERIZER));
    report.insert(
        "rasterizer_version".into(),
        Value::from(rasterizer_version()),
    );
    let mut counts = Map::new();
    for result in results {
        let n = decks.iter().filter(|d| d["result"] == *result).count();
        counts.insert((*result).into(), json!(n));
    }
    report.insert("counts".into(), Value::Object(counts));
    report.insert("decks".into(), Value::Array(decks));
    let mut text =
        serde_json::to_string_pretty(&Value::Object(report)).map_err(|e| e.to_string())?;
    text.push('\n');
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// A deck's path as the report records it: relative to `root` when it is under it, and as
/// given otherwise.
pub fn shown_path(deck: &Path, root: Option<&Path>) -> String {
    let under_root = root.and_then(|root| {
        let resolved = deck.canonicalize().ok()?;
        resolved.strip_prefix(root).ok().map(Path::to_path_buf)
    });
    under_root
        .as_deref()
        .unwrap_or(deck)
        .to_string_lossy()
        .into_owned()
}
