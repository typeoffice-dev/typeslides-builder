//! Writing a pin into the `library` object of the deck config, `.typeslides/config.json`,
//! as a patch of the file's text that leaves everything else as the author wrote it.

use std::collections::BTreeMap;
use std::ops::Range;

use typecore_author::edit::JsonStep::Key;
use typecore_author::edit::{EditError, JsonText, Patch};
use typecore_doc::Files;
use typeslides_doc::CONFIG;
use typeslides_registry::pins::Pins;

use typecore_lang::QueryError;

/// The patch of `config` that sets the member `key` of its object `name` to `version`: in place,
/// or as the last member, `name` itself added where the config has none.
fn versioned(
    config: &JsonText<'_>,
    name: &str,
    key: &str,
    version: u32,
) -> Result<Patch, EditError> {
    match config.at(&[Key(name)])? {
        Some(_) => config.set(&[Key(name), Key(key)], &version),
        None => config.set(&[Key(name)], &BTreeMap::from([(key, version)])),
    }
}

/// Why a config takes an edit no further.
fn refused(error: EditError) -> QueryError {
    QueryError::edit(error.0)
}

/// The change to `text`, a deck config, that pins `key` of its `library` to `version`: the
/// version put in place when `key` is pinned already (a team pin keeps its team), the pin
/// added to the `library` object, or the `library` object added to the config.
fn pin_in(text: &str, key: &str, version: u32) -> Result<(Range<usize>, String), QueryError> {
    let config = JsonText::of(CONFIG, text).map_err(refused)?;
    let pin = [Key("library"), Key(key), Key("version")];
    let holder = config.at(&pin[..2]).map_err(refused)?;
    let of_a_team = holder.is_some_and(|pin| text[pin].starts_with('{'));
    if of_a_team && config.at(&pin).map_err(refused)?.is_none() {
        return Err(QueryError::edit(format!(
            "{CONFIG}: the pin of {key} has no version"
        )));
    }
    let patch = match of_a_team {
        true => config.set(&pin, &version),
        false => versioned(&config, "library", key, version),
    }
    .map_err(refused)?;
    Ok((patch.range, patch.text))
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
    let mut text = text.to_string();
    for (kit, version) in kits {
        let config = JsonText::of(CONFIG, &text).map_err(refused)?;
        let patch = match version {
            Some(version) => versioned(&config, "kits", kit, *version).map(Some),
            None => config.remove(&[Key("kits"), Key(kit)]),
        };
        if let Some(patch) = patch.map_err(refused)? {
            text.replace_range(patch.range, &patch.text);
        }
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
