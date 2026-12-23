//! What the lang tests share: the app font set, a validator for the JSON schema keywords
//! the generated schemas use, source edits applied to a deck's files, and a deck built twice.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

pub mod two;
#[path = "../../../typeslides-model/tests/typecore/mod.rs"]
pub mod typecore;

use serde_json::Value;
use typecore_author::offset;
use typecore_doc::Files;
use typecore_font::{AppFonts, DirectorySource};
use typeslides_doc::SourceEdit;

/// The app font set: `$TYPECORE_FONTS`, or `target/fonts` where TypeCORE's `scripts/fetch-fonts.py`
/// puts it. A set that reads no face stops the test here with the reason: measuring text
/// through it takes minutes and shows nothing.
pub fn app_fonts() -> Arc<AppFonts> {
    let dir = typecore_font::env::FONTS.get().map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
        PathBuf::from,
    );
    let fonts = AppFonts::new(DirectorySource::new(dir)).expect("the app font set's lock reads");
    assert!(
        fonts.reads_a_face(),
        "the app font set reads no face; run TypeCORE's scripts/fetch-fonts.py: {}",
        fonts.failures().first().cloned().unwrap_or_default()
    );
    Arc::new(fonts)
}

/// Whether `value` is one `schema` describes, for the keywords the generated schemas use:
/// `$ref`, `type`, `enum`, `const`, `properties`, `required`, `additionalProperties`,
/// `items`, `minItems`, `maxItems`, `maxLength`, `anyOf` and `oneOf`. The reason it is not,
/// where it is not.
pub fn valid(root: &Value, schema: &Value, value: &Value, at: &str) -> Result<(), String> {
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        let name = reference.trim_start_matches("#/$defs/");
        return valid(root, &root["$defs"][name], value, at);
    }
    if let Some(any) = schema.get("anyOf").and_then(Value::as_array) {
        return if any.iter().any(|s| valid(root, s, value, at).is_ok()) {
            Ok(())
        } else {
            Err(format!("{at}: none of anyOf takes {value}"))
        };
    }
    if let Some(one) = schema.get("oneOf").and_then(Value::as_array) {
        let taking = one
            .iter()
            .filter(|s| valid(root, s, value, at).is_ok())
            .count();
        return if taking == 1 {
            Ok(())
        } else {
            Err(format!("{at}: {taking} of oneOf take {value}"))
        };
    }
    if let Some(c) = schema.get("const")
        && c != value
    {
        return Err(format!("{at}: {value} is not {c}"));
    }
    if let Some(values) = schema.get("enum").and_then(Value::as_array)
        && !values.contains(value)
    {
        return Err(format!("{at}: {value} is not one of the enum"));
    }
    if let Some(ty) = schema.get("type") {
        let types: Vec<&str> = match ty {
            Value::String(t) => vec![t.as_str()],
            Value::Array(ts) => ts.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        let is = |t: &str| match t {
            "object" => value.is_object(),
            "array" => value.is_array(),
            "string" => value.is_string(),
            "number" => value.is_number(),
            "integer" => value.is_i64() || value.is_u64(),
            "null" => value.is_null(),
            "boolean" => value.is_boolean(),
            _ => false,
        };
        if !types.iter().any(|t| is(t)) {
            return Err(format!("{at}: {value} is not {types:?}"));
        }
    }
    if let Some(fields) = value.as_object() {
        let properties = schema.get("properties").and_then(Value::as_object);
        for required in schema
            .get("required")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if !fields.contains_key(required) {
                return Err(format!("{at}: lacks {required}"));
            }
        }
        for (name, v) in fields {
            match properties.and_then(|p| p.get(name)) {
                Some(s) => valid(root, s, v, &format!("{at}.{name}"))?,
                None if schema.get("additionalProperties") == Some(&Value::Bool(false)) => {
                    return Err(format!("{at}: no property {name}"));
                }
                None => {}
            }
        }
    }
    if let (Some(items), Some(list)) = (schema.get("items"), value.as_array()) {
        for (i, v) in list.iter().enumerate() {
            valid(root, items, v, &format!("{at}[{i}]"))?;
        }
    }
    if let Some(list) = value.as_array() {
        let count = list.len() as u64;
        if schema
            .get("minItems")
            .and_then(Value::as_u64)
            .is_some_and(|m| count < m)
        {
            return Err(format!("{at}: {count} items, under minItems"));
        }
        if schema
            .get("maxItems")
            .and_then(Value::as_u64)
            .is_some_and(|m| count > m)
        {
            return Err(format!("{at}: {count} items, over maxItems"));
        }
    }
    if let (Some(most), Some(text)) = (
        schema.get("maxLength").and_then(Value::as_u64),
        value.as_str(),
    ) && text.chars().count() as u64 > most
    {
        return Err(format!("{at}: {text:?} is longer than maxLength {most}"));
    }
    Ok(())
}

/// `files` with `edits` applied, every range against the files before any edit; an edit that
/// creates a file makes it hold its text, and one that deletes a file takes it out.
pub fn applied(files: &Files, edits: &[SourceEdit]) -> Files {
    let mut out = files.clone();
    for e in edits.iter().filter(|e| e.create) {
        out.insert(e.file.clone(), e.text.clone().into_bytes());
    }
    for e in edits.iter().filter(|e| e.delete) {
        out.remove(&e.file);
    }
    let mut by_file: Vec<&SourceEdit> = edits.iter().filter(|e| !e.create && !e.delete).collect();
    by_file.sort_by_key(|e| (e.file.clone(), e.line, e.column));
    for e in by_file.into_iter().rev() {
        let text = String::from_utf8(out[&e.file].clone()).expect("UTF-8");
        let at = |l, c| offset(&text, l, c).expect("in the text");
        let (start, end) = (at(e.line, e.column), at(e.end_line, e.end_column));
        let mut text = text.clone();
        text.replace_range(start..end, &e.text);
        out.insert(e.file.clone(), text.into_bytes());
    }
    out
}

/// `payload` in an Embedded OpenType container, as PowerPoint writes a font part.
pub fn eot(payload: &[u8]) -> Vec<u8> {
    let header = 36_usize;
    let mut out = Vec::new();
    out.extend_from_slice(&((header + payload.len()) as u32).to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x0002_0002_u32.to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes());
    out.extend_from_slice(&[0_u8; 18]);
    out.extend_from_slice(&0x504C_u16.to_le_bytes());
    out.extend_from_slice(payload);
    out
}
