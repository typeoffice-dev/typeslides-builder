//! A package as its parts, and the attributes of its XML parts.

use std::io::{Cursor, Read, Write};

#[derive(Clone)]
pub(crate) struct Attr {
    pub(crate) part: usize,
    pub(crate) name: String,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

pub(crate) fn attributes(part: usize, xml: &str) -> Vec<Attr> {
    let bytes = xml.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i + 2 < bytes.len() {
        if bytes[i] == b'=' && bytes[i + 1] == b'"' {
            let start = i + 2;
            let Some(len) = xml[start..].find('"') else {
                break;
            };
            let mut n = i;
            while n > 0 && !bytes[n - 1].is_ascii_whitespace() {
                n -= 1;
            }
            found.push(Attr {
                part,
                name: xml[n..i].to_string(),
                start,
                end: start + len,
            });
            i = start + len + 1;
        } else {
            i += 1;
        }
    }
    found
}

pub(crate) fn is_numeric(value: &str) -> bool {
    let digits = value.strip_prefix('-').unwrap_or(value);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

pub(crate) type Parts = Vec<(String, Vec<u8>)>;

pub(crate) fn unzip(bytes: &[u8]) -> Option<Parts> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    let mut parts = Vec::new();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).ok()?;
        let mut data = Vec::new();
        file.read_to_end(&mut data).ok()?;
        parts.push((file.name().ok()?.to_string(), data));
    }
    Some(parts)
}

pub(crate) fn zip_up(parts: &Parts) -> Vec<u8> {
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in parts {
        if out.start_file(name.as_str(), options).is_ok() {
            let _ = out.write_all(data);
        }
    }
    out.finish().map(|c| c.into_inner()).unwrap_or_default()
}

pub(crate) fn is_text_part(name: &str) -> bool {
    name.ends_with(".xml") || name.ends_with(".rels")
}

/// The attributes of every text part, as one list.
pub(crate) fn all_attributes(parts: &Parts) -> Vec<Attr> {
    let mut all = Vec::new();
    let only = std::env::var("MUTFUZZ_PARTS").unwrap_or_default();
    let only: Vec<&str> = only.split(',').filter(|p| !p.is_empty()).collect();
    for (i, (name, data)) in parts.iter().enumerate() {
        if (only.is_empty() || only.iter().any(|p| name.contains(p)))
            && is_text_part(name)
            && let Ok(text) = std::str::from_utf8(data)
        {
            all.extend(attributes(i, text));
        }
    }
    all
}

pub(crate) fn replace_attr(parts: &mut Parts, attr: &Attr, value: &str) {
    let text = String::from_utf8_lossy(&parts[attr.part].1).into_owned();
    if attr.end <= text.len()
        && text.is_char_boundary(attr.start)
        && text.is_char_boundary(attr.end)
    {
        let mut out = String::with_capacity(text.len() + value.len());
        out.push_str(&text[..attr.start]);
        out.push_str(value);
        out.push_str(&text[attr.end..]);
        parts[attr.part].1 = out.into_bytes();
    }
}

/// Applies replacements back to front inside one part so earlier offsets stay valid.
pub(crate) fn apply(parts: &mut Parts, mut edits: Vec<(Attr, String)>) {
    edits.sort_by_key(|a| std::cmp::Reverse((a.0.part, a.0.start)));
    for (attr, value) in edits {
        replace_attr(parts, &attr, &value);
    }
}

pub(crate) fn dedupe(mut edits: Vec<(Attr, String)>) -> Vec<(Attr, String)> {
    edits.sort_by_key(|a| (a.0.part, a.0.start));
    edits.dedup_by(|a, b| a.0.part == b.0.part && a.0.start == b.0.start);
    edits
}
