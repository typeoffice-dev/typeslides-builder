//! The case list: `cases.tsv` beside the manifest.
//!
//! One line per case, tab separated: the case name, the deck's path from
//! the repository root, the slides it selects (comma separated, empty for
//! every slide), its status and a note saying what the case covers. The
//! status is `powerpoint` for a case compared against PowerPoint's render
//! (its tolerance in `powerpoint.tsv`) and against `typecore-svg`'s
//! (`svg.tsv`), `snapshot` for a case PowerPoint gives no render of,
//! pinned to the render committed under `snapshots/`, or `playback` for a
//! deck compared frame by frame with PowerPoint's movie of it.

use std::error::Error;
use std::fmt;
use std::path::Path;

/// Which comparisons a case takes part in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Compared against PowerPoint's render and against `typecore-svg`'s.
    PowerPoint,
    /// Compared against its own committed render: a regression pin, not an
    /// oracle.
    Snapshot,
    /// Compared frame by frame against PowerPoint's movie of the deck
    /// (`cases/<case>/playback/`), its tolerances in `playback.tsv`.
    Playback,
}

/// One case of `cases.tsv`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    pub name: String,
    pub deck: String,
    /// 1-based slide numbers; empty for every slide.
    pub slides: Vec<u32>,
    pub status: Status,
    /// What the case covers.
    pub reason: String,
}

/// Why `cases.tsv` could not be read.
#[derive(Debug)]
pub struct CasesError(pub String);

impl fmt::Display for CasesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for CasesError {}

/// The cases of the file at `path`; a line starting with `#` is a comment.
pub fn read(path: &Path) -> Result<Vec<Case>, CasesError> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| CasesError(format!("{}: {e}", path.display())))?;
    parse(&text)
}

/// The cases `text` holds.
pub fn parse(text: &str) -> Result<Vec<Case>, CasesError> {
    let mut out = Vec::new();
    for (number, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [name, deck, slides, status, reason] = cols[..] else {
            return Err(CasesError(format!(
                "line {}: five tab-separated columns expected, {} found",
                number + 1,
                cols.len()
            )));
        };
        let slides = slides
            .split(',')
            .filter(|s| !s.is_empty())
            .map(|s| {
                s.trim()
                    .parse::<u32>()
                    .map_err(|e| CasesError(format!("line {}: slide {s:?}: {e}", number + 1)))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let status = match status {
            "powerpoint" => Status::PowerPoint,
            "snapshot" => Status::Snapshot,
            "playback" => Status::Playback,
            other => {
                return Err(CasesError(format!(
                    "line {}: status {other:?} is not powerpoint, snapshot or playback",
                    number + 1
                )));
            }
        };
        out.push(Case {
            name: name.to_owned(),
            deck: deck.to_owned(),
            slides,
            status,
            reason: reason.to_owned(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_holds_five_columns() {
        let cases = parse(
            "# comment\ndeck\ttesting/feature-deck/feature-deck.pptx\t\tpowerpoint\tthe deck\nole\ttesting/fixtures/embedded-objects.pptx\t1,2\tsnapshot\tOLE frames\n",
        )
        .expect("cases");
        assert_eq!(cases.len(), 2);
        assert!(cases[0].slides.is_empty() && cases[0].status == Status::PowerPoint);
        assert_eq!(cases[1].slides, [1, 2]);
        assert_eq!(cases[1].status, Status::Snapshot);
    }

    #[test]
    fn a_short_line_or_an_unknown_status_is_refused() {
        assert!(parse("a\tb\t\tpowerpoint\n").is_err());
        assert!(parse("a\tb\t\tcompare\tr\n").is_err());
        assert!(parse("a\tb\t\tpowerpoint\tr\tdejavu\n").is_err());
    }
}
