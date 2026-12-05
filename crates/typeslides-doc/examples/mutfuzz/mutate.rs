//! The mutations of a PPTX package's parts.

use std::fmt::Write as _;

use crate::package::{
    Attr, Parts, all_attributes, apply, dedupe, is_numeric, is_text_part, unzip, zip_up,
};
use crate::tables::{EXTREME, ID_ATTRS, IDS, Rng, STRINGY, TARGETS};

pub(crate) fn mutate_zip(parts: &mut Parts, kind: usize, rng: &mut Rng) -> String {
    let attrs = all_attributes(parts);
    let value_of = |parts: &Parts, a: &Attr| {
        String::from_utf8_lossy(&parts[a.part].1)
            .get(a.start..a.end)
            .unwrap_or("")
            .to_string()
    };
    let numeric: Vec<&Attr> = attrs
        .iter()
        .filter(|a| is_numeric(&value_of(parts, a)))
        .collect();
    match kind {
        // Extreme values in one to three numeric attributes anywhere.
        0 => {
            let n = 1 + rng.below(3);
            let mut edits = Vec::new();
            for _ in 0..n {
                if numeric.is_empty() {
                    break;
                }
                let a = (*rng.pick(&numeric)).clone();
                edits.push((a, rng.pick(EXTREME).to_string()));
            }
            let note = edits
                .iter()
                .map(|(a, v)| format!("{}:{}={v}", parts[a.part].0, a.name))
                .collect::<Vec<_>>()
                .join(" ");
            apply(parts, dedupe(edits));
            format!("extreme {note}")
        }
        // Two attributes of one element together.
        1 => {
            if numeric.len() < 2 {
                return "pair none".into();
            }
            let first = (*rng.pick(&numeric)).clone();
            let near: Vec<&&Attr> = numeric
                .iter()
                .filter(|a| {
                    a.part == first.part
                        && a.start != first.start
                        && a.start.abs_diff(first.start) < 400
                })
                .collect();
            let second = if near.is_empty() {
                (*rng.pick(&numeric)).clone()
            } else {
                (***rng.pick(&near)).clone()
            };
            let (x, y) = (rng.pick(EXTREME).to_string(), rng.pick(EXTREME).to_string());
            let note = format!(
                "{}:{}={x} {}={y}",
                parts[first.part].0, first.name, second.name
            );
            apply(parts, dedupe(vec![(first, x), (second, y)]));
            format!("pair {note}")
        }
        // Numbers written as strings the reader may not expect.
        2 => {
            let n = 1 + rng.below(3);
            let mut edits = Vec::new();
            for _ in 0..n {
                if numeric.is_empty() {
                    break;
                }
                edits.push(((*rng.pick(&numeric)).clone(), rng.pick(STRINGY).to_string()));
            }
            let note = edits
                .iter()
                .map(|(a, v)| format!("{}:{}={v:?}", parts[a.part].0, a.name))
                .collect::<Vec<_>>()
                .join(" ");
            apply(parts, dedupe(edits));
            format!("stringy {note}")
        }
        // Identifiers and relationship ids written as other strings.
        3 => {
            let named: Vec<&Attr> = attrs
                .iter()
                .filter(|a| ID_ATTRS.contains(&a.name.as_str()))
                .collect();
            if named.is_empty() {
                return "ids none".into();
            }
            let n = 1 + rng.below(3);
            let mut edits = Vec::new();
            for _ in 0..n {
                edits.push(((*rng.pick(&named)).clone(), rng.pick(IDS).to_string()));
            }
            let note = edits
                .iter()
                .map(|(a, v)| format!("{}:{}={v:?}", parts[a.part].0, a.name))
                .collect::<Vec<_>>()
                .join(" ");
            apply(parts, dedupe(edits));
            format!("ids {note}")
        }
        // Relationship targets, types and modes.
        4 => {
            let rels: Vec<&Attr> = attrs
                .iter()
                .filter(|a| {
                    parts[a.part].0.ends_with(".rels")
                        && matches!(a.name.as_str(), "Target" | "TargetMode" | "Type" | "Id")
                })
                .collect();
            if rels.is_empty() {
                return "rels none".into();
            }
            let n = 1 + rng.below(2);
            let mut edits = Vec::new();
            for _ in 0..n {
                let a = (*rng.pick(&rels)).clone();
                let value = match a.name.as_str() {
                    "Target" => rng.pick(TARGETS).to_string(),
                    "TargetMode" => rng.pick(&["External", "Internal", "", "x"]).to_string(),
                    "Type" => rng.pick(&[
                        "",
                        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide",
                        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster",
                        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart",
                        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image",
                        "x",
                    ])
                    .to_string(),
                    _ => rng.pick(IDS).to_string(),
                };
                edits.push((a, value));
            }
            let note = edits
                .iter()
                .map(|(a, v)| format!("{}:{}={v:?}", parts[a.part].0, a.name))
                .collect::<Vec<_>>()
                .join(" ");
            apply(parts, dedupe(edits));
            format!("rels {note}")
        }
        // A part left out, or a content type changed or removed.
        5 => match rng.below(4) {
            0 => {
                if parts.is_empty() {
                    return "drop none".into();
                }
                let at = rng.below(parts.len());
                let gone = parts.remove(at).0;
                format!("drop {gone}")
            }
            1 => {
                parts.retain(|(n, _)| n != "[Content_Types].xml");
                "drop content types".into()
            }
            2 => {
                let at = parts.iter().position(|(n, _)| n == "[Content_Types].xml");
                let Some(at) = at else {
                    return "ct none".into();
                };
                let text = String::from_utf8_lossy(&parts[at].1).into_owned();
                let marks: Vec<usize> = text
                    .match_indices("ContentType=\"")
                    .map(|(i, _)| i + 13)
                    .collect();
                if marks.is_empty() {
                    return "ct none".into();
                }
                let start = *rng.pick(&marks);
                let end = start + text[start..].find('"').unwrap_or(0);
                let value = rng.pick(&["", "application/xml", "image/png", "text/plain", "x"]);
                let mut out = String::new();
                out.push_str(&text[..start]);
                out.push_str(value);
                out.push_str(&text[end..]);
                parts[at].1 = out.into_bytes();
                format!("ct {value:?}")
            }
            _ => {
                if parts.is_empty() {
                    return "dup none".into();
                }
                let at = rng.below(parts.len());
                let copy = parts[at].clone();
                parts.push(copy.clone());
                format!("duplicate {}", copy.0)
            }
        },
        // A text part truncated, or with bytes flipped.
        _ => {
            let texts: Vec<usize> = parts
                .iter()
                .enumerate()
                .filter(|(_, (n, d))| is_text_part(n) && !d.is_empty())
                .map(|(i, _)| i)
                .collect();
            if texts.is_empty() {
                return "bytes none".into();
            }
            let at = *rng.pick(&texts);
            let len = parts[at].1.len();
            if rng.below(2) == 0 {
                let cut = rng.below(len);
                parts[at].1.truncate(cut);
                format!("truncate {} at {cut}", parts[at].0)
            } else {
                let flips = 1 + rng.below(4);
                for _ in 0..flips {
                    let i = rng.below(len);
                    parts[at].1[i] ^= 1 << rng.below(8);
                }
                format!("flip {} x{flips}", parts[at].0)
            }
        }
    }
}

/// Numbers written as the text of an element (`<c:v>3</c:v>`, `<c:ptCount .../>` aside).
pub(crate) fn mutate_texts(parts: &mut Parts, rng: &mut Rng) -> String {
    let mut spots: Vec<(usize, usize, usize)> = Vec::new();
    for (i, (name, data)) in parts.iter().enumerate() {
        if !is_text_part(name) {
            continue;
        }
        let Ok(text) = std::str::from_utf8(data) else {
            continue;
        };
        let bytes = text.as_bytes();
        let mut at = 0;
        while let Some(open) = text[at..].find('>') {
            let start = at + open + 1;
            let Some(len) = text[start..].find('<') else {
                break;
            };
            if len > 0 && is_numeric(&text[start..start + len]) {
                spots.push((i, start, start + len));
            }
            at = start + len.max(1);
            if at >= bytes.len() {
                break;
            }
        }
    }
    if spots.is_empty() {
        return "text none".into();
    }
    let n = 1 + rng.below(3);
    let mut done = String::new();
    let mut chosen: Vec<(usize, usize, usize, String)> = Vec::new();
    for _ in 0..n {
        let (i, a, b) = *rng.pick(&spots);
        let value = if rng.below(2) == 0 {
            rng.pick(EXTREME)
        } else {
            rng.pick(STRINGY)
        };
        chosen.push((i, a, b, value.to_string()));
    }
    chosen.sort_by_key(|x| std::cmp::Reverse((x.0, x.1)));
    chosen.dedup_by(|x, y| x.0 == y.0 && x.1 == y.1);
    for (i, a, b, value) in chosen {
        let mut text = String::from_utf8_lossy(&parts[i].1).into_owned();
        if b <= text.len() && text.is_char_boundary(a) && text.is_char_boundary(b) {
            text.replace_range(a..b, &value);
            parts[i].1 = text.into_bytes();
            let _ = write!(done, "{}={value:?} ", parts[i].0);
        }
    }
    format!("text {done}")
}

/// A mutation inside an embedded workbook (a package of its own).
pub(crate) fn mutate_embedded(parts: &mut Parts, rng: &mut Rng) -> String {
    let books: Vec<usize> = parts
        .iter()
        .enumerate()
        .filter(|(_, (n, _))| n.ends_with(".xlsx") || n.ends_with(".docx"))
        .map(|(i, _)| i)
        .collect();
    if books.is_empty() {
        return "embedded none".into();
    }
    let at = *rng.pick(&books);
    let Some(mut inner) = unzip(&parts[at].1) else {
        return "embedded unreadable".into();
    };
    let kind = rng.below(7);
    let note = mutate_zip(&mut inner, kind, rng);
    parts[at].1 = zip_up(&inner);
    format!("embedded {} {note}", parts[at].0)
}
