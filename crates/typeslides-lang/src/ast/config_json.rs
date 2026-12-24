//! Writing a pin into the `library` object of the deck config, `.typeslides/config.json`,
//! as a patch of the file's text that leaves everything else as the author wrote it.

use std::ops::Range;

use typecore_author::edit::Patch;
use typecore_doc::Files;
use typeslides_doc::CONFIG;
use typeslides_registry::pins::Pins;

use typecore_lang::QueryError;

/// One member of a JSON object: its key, where the key starts and where its value stands.
struct Member {
    key: String,
    start: usize,
    value: Range<usize>,
}

/// The byte after the whitespace that starts at `at`.
fn skip_space(text: &str, mut at: usize) -> usize {
    let bytes = text.as_bytes();
    while at < bytes.len() && bytes[at].is_ascii_whitespace() {
        at += 1;
    }
    at
}

/// The end of the string that starts at `at`, which is a quote.
fn string_end(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut i = at + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => return Some(i + 1),
            _ => i += 1,
        }
    }
    None
}

/// The end of the value that starts at `at`.
fn value_end(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    match *bytes.get(at)? {
        b'"' => string_end(text, at),
        b'{' | b'[' => {
            let mut depth = 0usize;
            let mut i = at;
            while i < bytes.len() {
                match bytes[i] {
                    b'"' => {
                        i = string_end(text, i)?;
                        continue;
                    }
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(i + 1);
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            None
        }
        _ => {
            let mut i = at;
            while i < bytes.len() && !matches!(bytes[i], b',' | b'}' | b']') {
                i += 1;
            }
            Some(text[..i].trim_end().len())
        }
    }
}

/// The members of the object that spans `object`, braces included.
fn members(text: &str, object: &Range<usize>) -> Option<Vec<Member>> {
    let mut out = Vec::new();
    let mut at = skip_space(text, object.start + 1);
    while at < object.end - 1 {
        if text.as_bytes()[at] != b'"' {
            return None;
        }
        let key_end = string_end(text, at)?;
        let key: String = serde_json::from_str(&text[at..key_end]).ok()?;
        let colon = skip_space(text, key_end);
        if text.as_bytes().get(colon) != Some(&b':') {
            return None;
        }
        let start = skip_space(text, colon + 1);
        let end = value_end(text, start)?;
        out.push(Member {
            key,
            start: at,
            value: start..end,
        });
        at = skip_space(text, end);
        if text.as_bytes().get(at) == Some(&b',') {
            at = skip_space(text, at + 1);
        }
    }
    Some(out)
}

/// The indent the members of the object at `object` are written with, and the one the
/// object's own line has.
fn indents(text: &str, object: &Range<usize>, first: Option<&Member>) -> (String, String) {
    let line_start = text[..object.start].rfind('\n').map_or(0, |i| i + 1);
    let outer: String = text[line_start..]
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    let inner = match first {
        Some(m) => {
            let key = text[..m.value.start].rfind('"').unwrap_or(0);
            let key = text[..key].rfind('"').unwrap_or(0);
            let start = text[..key].rfind('\n').map_or(0, |i| i + 1);
            text[start..key].to_string()
        }
        None => format!("{outer}  "),
    };
    (inner, outer)
}

/// The change that adds `member` (`"key": value`) to the object at `object`, last.
fn append(
    text: &str,
    object: &Range<usize>,
    members: &[Member],
    member: &str,
) -> (Range<usize>, String) {
    let (inner, outer) = indents(text, object, members.first());
    let on_one_line = !text[object.clone()].contains('\n');
    match members.last() {
        Some(last) if on_one_line => (last.value.end..last.value.end, format!(", {member}")),
        Some(last) => (
            last.value.end..last.value.end,
            format!(",\n{inner}{member}"),
        ),
        None => (object.clone(), format!("{{\n{inner}{member}\n{outer}}}")),
    }
}

/// The change to `text`, a deck config, that pins `key` of its `library` to `version`: the
/// version put in place when `key` is pinned already (a team pin keeps its team), the pin
/// added to the `library` object, or the `library` object added to the config.
fn pin_in(text: &str, key: &str, version: u32) -> Result<(Range<usize>, String), QueryError> {
    let quoted = serde_json::Value::String(key.into()).to_string();
    let unreadable = || QueryError::edit(format!("{CONFIG}: is not a JSON object of members"));
    let open = skip_space(text, 0);
    if text.as_bytes().get(open) != Some(&b'{') {
        return Err(unreadable());
    }
    let whole = open..value_end(text, open).ok_or_else(unreadable)?;
    let top = members(text, &whole).ok_or_else(unreadable)?;
    let member = format!("{quoted}: {version}");
    let Some(library) = top.iter().find(|m| m.key == "library") else {
        let entry = format!("\"library\": {{ {member} }}");
        return Ok(append(text, &whole, &top, &entry));
    };
    if text.as_bytes()[library.value.start] != b'{' {
        return Err(QueryError::edit(format!(
            "{CONFIG}: `library` is not an object of pins"
        )));
    }
    let pins = members(text, &library.value).ok_or_else(unreadable)?;
    let Some(pin) = pins.iter().find(|m| m.key == key) else {
        return Ok(append(text, &library.value, &pins, &member));
    };
    match text.as_bytes()[pin.value.start] {
        b'{' => {
            let inner = members(text, &pin.value).ok_or_else(unreadable)?;
            let version_at = inner.iter().find(|m| m.key == "version").ok_or_else(|| {
                QueryError::edit(format!("{CONFIG}: the pin of {key} has no version"))
            })?;
            Ok((version_at.value.clone(), version.to_string()))
        }
        _ => Ok((pin.value.clone(), version.to_string())),
    }
}

/// `config`, the text of a deck config or `None` for a deck without one, with each
/// `(key, version)` of `pins` in its `library`: only the pins of a config change.
pub(crate) fn pinned(config: Option<&str>, pins: &[(String, u32)]) -> Result<String, QueryError> {
    let Some(config) = config else {
        let members: Vec<String> = pins
            .iter()
            .map(|(k, v)| format!("    {}: {v}", serde_json::Value::String(k.clone())))
            .collect();
        return Ok(format!(
            "{{\n  \"library\": {{\n{}\n  }}\n}}\n",
            members.join(",\n")
        ));
    };
    let mut text = config.to_string();
    for (key, version) in pins {
        let (range, replacement) = pin_in(&text, key, *version)?;
        text.replace_range(range, &replacement);
    }
    Ok(text)
}

/// The patch that pins each `(key, version)` of `pins` in the deck config's `library`: a
/// new config file with the pins when the deck has none, otherwise one patch of the file
/// that changes only the pins.
pub(crate) fn set_pins(files: &Files, pins: &[(String, u32)]) -> Result<Patch, QueryError> {
    let Some(bytes) = files.get(CONFIG) else {
        return Ok(Patch::create(CONFIG, pinned(None, pins)?));
    };
    let before =
        std::str::from_utf8(bytes).map_err(|_| QueryError::edit(format!("{CONFIG}: not UTF-8")))?;
    Ok(Patch::new(
        CONFIG,
        0..before.len(),
        pinned(Some(before), pins)?,
    ))
}

/// `text`, a deck config, with each `(kit, version)` of `kits` in its `kits` object: the version
/// put in place or added, the member taken out where there is no version, and the `kits`
/// object added when the config has none.
pub(crate) fn kits_in(text: &str, kits: &[(String, Option<u32>)]) -> Result<String, QueryError> {
    let unreadable = || QueryError::edit(format!("{CONFIG}: is not a JSON object of members"));
    let mut text = text.to_string();
    for (kit, version) in kits {
        let quoted = serde_json::Value::String(kit.clone()).to_string();
        let open = skip_space(&text, 0);
        if text.as_bytes().get(open) != Some(&b'{') {
            return Err(unreadable());
        }
        let whole = open..value_end(&text, open).ok_or_else(unreadable)?;
        let top = members(&text, &whole).ok_or_else(unreadable)?;
        let Some(object) = top.iter().find(|m| m.key == "kits") else {
            if let Some(version) = version {
                let entry = format!("\"kits\": {{ {quoted}: {version} }}");
                let (range, replacement) = append(&text, &whole, &top, &entry);
                text.replace_range(range, &replacement);
            }
            continue;
        };
        if text.as_bytes()[object.value.start] != b'{' {
            return Err(QueryError::edit(format!(
                "{CONFIG}: `kits` is not an object of kit versions"
            )));
        }
        let entries = members(&text, &object.value).ok_or_else(unreadable)?;
        let at = entries.iter().position(|m| m.key == *kit);
        let (range, replacement) = match (at, version) {
            (Some(i), Some(v)) => (entries[i].value.clone(), v.to_string()),
            (None, Some(v)) => append(&text, &object.value, &entries, &format!("{quoted}: {v}")),
            (Some(i), None) => {
                let range = match (i.checked_sub(1), entries.get(i + 1)) {
                    (_, Some(next)) => entries[i].start..next.start,
                    (Some(before), None) => entries[before].value.end..entries[i].value.end,
                    (None, None) => object.value.start..object.value.end,
                };
                let replacement = if range == object.value { "{}" } else { "" };
                (range, replacement.to_string())
            }
            (None, None) => continue,
        };
        text.replace_range(range, &replacement);
    }
    Ok(text)
}

/// The pins `files` state, for the edits that read them.
pub(crate) fn pins_of(files: &Files) -> Pins {
    files
        .get(CONFIG)
        .and_then(|b| std::str::from_utf8(b).ok())
        .map(Pins::of_config)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kits(text: &str, kits: &[(&str, Option<u32>)]) -> String {
        let kits: Vec<(String, Option<u32>)> =
            kits.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        kits_in(text, &kits).expect("the config reads")
    }

    #[test]
    fn a_kit_version_is_set_added_and_taken_out_leaving_the_rest_as_written() {
        let config = "{\n  \"library\": { \"PieChart\": 2 }\n}\n";
        let one = kits(config, &[("harbor", Some(1))]);
        assert_eq!(
            one,
            "{\n  \"library\": { \"PieChart\": 2 },\n  \"kits\": { \"harbor\": 1 }\n}\n"
        );
        let two = kits(&one, &[("harbor", Some(2)), ("port", Some(1))]);
        assert_eq!(
            two,
            "{\n  \"library\": { \"PieChart\": 2 },\n  \"kits\": { \"harbor\": 2, \"port\": 1 }\n}\n"
        );
        assert_eq!(
            kits(&two, &[("harbor", None)]),
            "{\n  \"library\": { \"PieChart\": 2 },\n  \"kits\": { \"port\": 1 }\n}\n"
        );
        assert_eq!(
            kits(&two, &[("port", None)]),
            "{\n  \"library\": { \"PieChart\": 2 },\n  \"kits\": { \"harbor\": 2 }\n}\n"
        );
        assert_eq!(
            kits(&one, &[("harbor", None)]),
            "{\n  \"library\": { \"PieChart\": 2 },\n  \"kits\": {}\n}\n"
        );
        assert_eq!(
            kits("{}\n", &[("harbor", Some(1))]),
            "{\n  \"kits\": { \"harbor\": 1 }\n}\n"
        );
        assert_eq!(kits(config, &[("harbor", None)]), config);
    }
}
