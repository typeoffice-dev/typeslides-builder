//! The slide-show mode: a deck played as a slide show on the main display, a picture kept of each
//! still state its inputs leave (`testing/powerpoint-probes/slideshow`). A movie export plays a
//! deck's timings and never a trigger sequence, so a trigger, and anything else that waits for a
//! click on a shape, is read this way.
//!
//! `run.sh` holds the `PowerPoint` lock for the whole burst and brings `PowerPoint` to the front for
//! it; `drive.py` writes the pictures and `show.json`, the position the playback answers for each,
//! which this mode completes with the report header and the deck's path.

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

use crate::deck::sha256_file;
use crate::report;

/// The slide-show driver: `run.sh <deck> <plan> <out>`.
const DRIVE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../powerpoint-probes/slideshow/run.sh"
);

/// `deck` played as a slide show with `plan` (`testing/vrt/playback/make_deck.py --show`), its
/// pictures and `show.json` written to `out`. Returns how many pictures were kept.
pub fn run(deck: &Path, plan: &Path, out: &Path, repo_root: &Path) -> Result<usize, String> {
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for entry in fs::read_dir(out).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|e| e == "png") {
            fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    let output = Command::new(DRIVE)
        .arg(deck)
        .arg(plan)
        .arg(out)
        .output()
        .map_err(|e| format!("{DRIVE}: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "the slide show stopped: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let path = out.join("show.json");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let shown: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let Value::Object(shown) = shown else {
        return Err(String::from("show.json is not an object"));
    };
    let frames = shown
        .get("frames")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let mut header = report::header()?;
    header.insert(
        "export".into(),
        json!("slide show (testing/powerpoint-probes/slideshow/run.sh)"),
    );
    // The header's own readings (the PowerPoint build among them) win over the driver's.
    for (key, value) in shown {
        header.entry(key).or_insert(value);
    }
    let sha = sha256_file(deck).map_err(|e| format!("{}: {e}", deck.display()))?;
    header.insert(
        "deck".into(),
        json!({"path": report::shown_path(deck, Some(repo_root)), "sha256": sha}),
    );
    let text = serde_json::to_string_pretty(&Value::Object(header)).map_err(|e| e.to_string())?;
    fs::write(&path, text + "\n").map_err(|e| e.to_string())?;
    Ok(frames)
}
