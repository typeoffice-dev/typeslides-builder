//! A video's caption track (`p173:track`, a WebVTT file): its cues read into times and text,
//! so a viewer whose player draws none of the deck's tracks draws the cue a point of the
//! file shows (`docs/design/playback.md`, 「소리」 모델).

use crate::LONGEST_MS;

/// A cue: shown from `start` to `end` (ms of the file), its text lines joined by a line break,
/// markup taken out.
#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

/// The cues of a track, in start order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cues(pub Vec<Cue>);

impl Cues {
    /// The cues of the WebVTT file `text`; a file that does not start with `WEBVTT` holds
    /// none, and a cue whose timing line does not read is passed over.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let text = text.trim_start_matches('\u{feff}');
        let mut lines = text.lines();
        if !lines.next().is_some_and(|l| l.starts_with("WEBVTT")) {
            return Self::default();
        }
        let mut cues = Vec::new();
        let mut block: Vec<&str> = Vec::new();
        for line in lines.chain(std::iter::once("")) {
            if !line.trim().is_empty() {
                block.push(line);
                continue;
            }
            if let Some(cue) = cue(&block) {
                cues.push(cue);
            }
            block.clear();
        }
        cues.sort_by(|a, b| a.start.total_cmp(&b.start));
        Self(cues)
    }

    /// The text shown at `at` ms of the file: every cue covering it, in start order.
    #[must_use]
    pub fn at(&self, at: f64) -> Option<String> {
        let shown: Vec<&str> = self
            .0
            .iter()
            .filter(|c| c.start <= at && at < c.end)
            .map(|c| c.text.as_str())
            .collect();
        (!shown.is_empty()).then(|| shown.join("\n"))
    }
}

/// A block of lines as a cue: an optional identifier, the timing line, the text.
fn cue(block: &[&str]) -> Option<Cue> {
    let at = block.iter().position(|l| l.contains("-->"))?;
    let (start, rest) = block[at].split_once("-->")?;
    let end = rest.split_whitespace().next()?;
    let text: Vec<String> = block[at + 1..].iter().map(|l| plain(l)).collect();
    Some(Cue {
        start: timestamp(start.trim())?,
        end: timestamp(end.trim())?,
        text: text.join("\n"),
    })
}

/// `hh:mm:ss.ttt` or `mm:ss.ttt` in ms.
fn timestamp(text: &str) -> Option<f64> {
    let parts: Vec<&str> = text.split(':').collect();
    let (h, m, s) = match parts[..] {
        [h, m, s] => (h.parse::<f64>().ok()?, m.parse::<f64>().ok()?, s),
        [m, s] => (0.0, m.parse::<f64>().ok()?, s),
        _ => return None,
    };
    let s: f64 = s.parse().ok()?;
    let ms = ((h * 60.0 + m) * 60.0 + s) * 1000.0;
    // A cue time is digits; `inf`, `NaN` and a negative number are not one.
    (ms.is_finite() && ms >= 0.0).then_some(ms.min(LONGEST_MS))
}

/// A cue line with its tags (`<b>`, `<v Speaker>`, `<00:01.000>`) taken out and the character
/// references WebVTT names read.
fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_tag = false;
    for c in line.chars() {
        match (c, in_tag) {
            ('<', _) => in_tag = true,
            ('>', true) => in_tag = false,
            (c, false) => out.push(c),
            _ => {}
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", "\u{a0}")
        .replace("&lrm;", "\u{200e}")
        .replace("&rlm;", "\u{200f}")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_track_reads_into_cues_and_answers_the_text_at_a_point() {
        let vtt = "\u{feff}WEBVTT\n\nNOTE a comment\n\n1\n00:00:01.000 --> 00:00:02.500 line:90%\n<v Kim>Hello</v> &amp; welcome\nsecond line\n\n00:03.000 --> 00:04.000\n<b>Bold</b>\n\nbad --> timing\nnot a cue\n";
        let cues = Cues::parse(vtt);
        assert_eq!(cues.0.len(), 2);
        assert_eq!(cues.0[0].start, 1000.0);
        assert_eq!(cues.0[0].end, 2500.0);
        assert_eq!(
            cues.at(1500.0).as_deref(),
            Some("Hello & welcome\nsecond line")
        );
        assert_eq!(cues.at(2500.0), None, "the end is not shown");
        assert_eq!(cues.at(3500.0).as_deref(), Some("Bold"));
        assert_eq!(
            Cues::parse("1\n00:00:01.000 --> 00:00:02.000\nx"),
            Cues::default()
        );
    }
}
