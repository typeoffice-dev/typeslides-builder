//! The deck config, `<deck>/.typeslides/config.json` (`docs/design/agent-authoring.md`,
//! deck policy and lint profiles): the path rules that choose a module's lint profile and
//! the deck policy the review diagnostics read their thresholds from.
//!
//! The file travels among the deck's files: [`crate::read_folder`] keeps it, and a build
//! reads it from them. A deck without one has no path rule and an empty policy, which runs
//! only the checks with a default threshold. Lengths are written in authored units
//! (`"0.2cm"`, `"12pt"`) and ratios as a decimal or a percent (`0.1`, `"10%"`).

use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};

use serde::Deserialize;
use serde_json::Value;
use typecore_registry::Diagnostic;
use typecore_registry::variants::VariantSettings;
use typecore_units::authored::length_emu;
use typeslides_registry::Pins;
use typeslides_registry::kits::KitPins;
use typeslides_registry::variants::SizeOption;

use crate::{DocumentFiles, EmbedFonts};
use typecore_doc::{ProfilePaths, ReviewSettings, read_config, variables_module};

/// Where the deck config is among a deck's files.
pub const CONFIG: &str = typeslides_registry::pins::CONFIG;

/// A deck's config.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeckConfig {
    #[serde(default)]
    pub profiles: ProfilePaths,
    #[serde(default)]
    pub policy: DeckPolicy,
    #[serde(default)]
    pub lint: LintSettings,
    #[serde(default)]
    pub review: ReviewSettings,
    /// The module of the deck's document variables, a deck-relative path; none for a deck
    /// without document variables.
    #[serde(default, deserialize_with = "variables_module")]
    pub variables: Option<String>,
    /// The versions of the library's contracts and designs the deck pins, by component or
    /// by component and design (`docs/design/deck-inputs.md`, the versions of library
    /// components); what is not pinned builds at version 1.
    #[serde(default)]
    pub library: Pins,
    /// The version of each kit the deck applies, by kit name, whose copy is `kits/<kit>/`
    /// (`docs/design/component-model.md`, 「키트」).
    #[serde(default)]
    pub kits: KitPins,
    /// The document variants' axes and options, as written: their own schema reads them
    /// (`crate::variant_settings`), so a mistake in them is `variant-invalid` and leaves the rest
    /// of the config in force.
    #[serde(default)]
    #[schemars(with = "Option<VariantSettings<SizeOption>>")]
    pub variants: Option<Value>,
    /// Whether an export embeds the faces the deck's text uses, and which of their
    /// characters (`docs/design/architecture.md`, 「글꼴」): `used` or `all`. None embeds
    /// nothing but the faces the deck lists itself.
    #[serde(default)]
    pub embed_fonts: Option<EmbedFonts>,
}

/// `catalog/config.schema.json`: the deck config as the build reads it.
pub fn config_schema() -> String {
    let schema = schemars::schema_for!(DeckConfig);
    format!("{:#}\n", schema.as_value())
}

/// Settings of the lint rules.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LintSettings {
    /// `library-first` offers its fix only when the library call's residue prints shorter
    /// than this share of the basic form; 0.5 when absent.
    pub library_first_residue: Option<Ratio>,
}

/// An authored length: `"0.2cm"`, `"12pt"`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Length(pub f64);

impl Length {
    pub fn emu(self) -> f64 {
        self.0
    }

    pub fn pt(self) -> f64 {
        self.0 / 12_700.0
    }
}

impl JsonSchema for Length {
    fn schema_name() -> Cow<'static, str> {
        "Length".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "An authored length: a number and its unit (`0.2cm`, `12pt`).",
            "type": "string",
            "pattern": "^\\s*-?[0-9.]+(e-?[0-9]+)?\\s*(in|cm|mm|pt|pc|pi|px|emu)\\s*$",
        })
    }
}

impl<'de> Deserialize<'de> for Length {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        length_emu(&s)
            .map(Length)
            .ok_or_else(|| serde::de::Error::custom(format!("{s:?} is not a length with a unit")))
    }
}

/// A ratio, written as a decimal (`0.1`) or a percent (`"10%"`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ratio(pub f64);

impl JsonSchema for Ratio {
    fn schema_name() -> Cow<'static, str> {
        "Ratio".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "A ratio: a decimal (`0.1`) or a percent (`\"10%\"`).",
            "anyOf": [
                { "type": "number" },
                { "type": "string", "pattern": "^\\s*-?[0-9.]+\\s*%\\s*$" },
            ],
        })
    }
}

impl<'de> Deserialize<'de> for Ratio {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Written {
            Number(f64),
            Text(String),
        }
        match Written::deserialize(d)? {
            Written::Number(n) => Ok(Ratio(n)),
            Written::Text(s) => s
                .trim()
                .strip_suffix('%')
                .and_then(|n| n.trim().parse::<f64>().ok())
                .map(|n| Ratio(n / 100.0))
                .ok_or_else(|| serde::de::Error::custom(format!("{s:?} is not a percent"))),
        }
    }
}

/// The deck policy (`docs/design/agent-authoring.md`, deck policy): a missing key turns
/// off the check that reads it. The contrast thresholds alone have defaults.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeckPolicy {
    /// The smallest applied text size (`density`).
    pub min_font_size: Option<Length>,
    /// The most lines a placeholder's text takes (`density`).
    pub max_lines: Option<usize>,
    /// The overlap allowed between two elements (`layout-overlap`): two frames that share
    /// no more than this across either side are not reported.
    pub overlap: Option<Length>,
    #[serde(default)]
    pub contrast: Contrast,
    /// The largest letter spacing of a Hangul, Han or Japanese run, as a share of its
    /// applied size (`letter-spacing-cjk`).
    pub cjk_letter_spacing: Option<Ratio>,
    /// The smallest measured line pitch, as a share of the applied size
    /// (`line-pitch-tight`).
    pub line_pitch_min: Option<Ratio>,
    /// The largest distance two edges may differ by and still be read as one alignment
    /// (`alignment-drift`).
    pub alignment_tolerance: Option<Length>,
    #[serde(default)]
    pub typography: Typography,
    /// Spacing tokens by name: lengths PPTX has no slot for, read by no check.
    #[serde(default)]
    pub spacing: BTreeMap<String, Length>,
    #[serde(default)]
    pub repetition: Repetition,
    #[serde(default)]
    pub rhythm: Rhythm,
}

/// Contrast thresholds, WCAG 2's by default.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Contrast {
    pub normal: Option<f64>,
    pub large: Option<f64>,
    pub large_size: Option<Length>,
    pub large_bold_size: Option<Length>,
}

impl Contrast {
    pub fn normal(&self) -> f64 {
        self.normal.unwrap_or(4.5)
    }

    pub fn large(&self) -> f64 {
        self.large.unwrap_or(3.0)
    }

    /// The applied size in points from which text is large.
    pub fn large_size_pt(&self) -> f64 {
        self.large_size.map_or(18.0, Length::pt)
    }

    /// The applied size in points from which bold text is large.
    pub fn large_bold_size_pt(&self) -> f64 {
        self.large_bold_size.map_or(14.0, Length::pt)
    }
}

/// The deck's text roles.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Typography {
    #[serde(default)]
    pub roles: BTreeMap<String, TextRole>,
    /// How many times the deck may use one size that fits no role (`size-unanchored`).
    pub sparse_allowance: Option<usize>,
}

/// A named text size outside the placeholder styles, with the theme font slot it is set in.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextRole {
    pub size: Length,
    pub font: FontSlot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum FontSlot {
    /// The theme's heading font.
    Major,
    /// The theme's body font.
    Minor,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Repetition {
    /// How many consecutive slides of one structure fingerprint make a `repetition-run`.
    pub run_length: Option<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rhythm {
    #[serde(default)]
    pub breathing: Breathing,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Breathing {
    pub max_lines: Option<usize>,
    pub max_groups: Option<usize>,
}

/// The deck config among `files`: the default when the deck has none, and a
/// `value-invalid` diagnostic at the file when it does not read.
pub fn deck_config(files: &dyn DocumentFiles) -> Result<DeckConfig, Box<Diagnostic>> {
    read_config(files, CONFIG)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::Value;
    use typeslides_registry::variants::Fit;

    use super::*;
    use typecore_doc::Files;
    use typecore_doc::variants::variant_settings;
    use typecore_registry::{Code, Source};

    fn read(json: &str) -> Result<DeckConfig, Box<Diagnostic>> {
        deck_config(&Files::from([(
            CONFIG.to_string(),
            json.as_bytes().to_vec(),
        )]))
    }

    #[test]
    fn a_deck_without_a_config_has_no_rule_and_the_default_contrast() {
        let config = deck_config(&Files::new()).unwrap();
        assert_eq!(config, DeckConfig::default());
        assert_eq!(config.policy.contrast.normal(), 4.5);
        assert_eq!(config.policy.contrast.large(), 3.0);
        assert_eq!(config.policy.contrast.large_size_pt(), 18.0);
        assert_eq!(config.policy.contrast.large_bold_size_pt(), 14.0);
        assert_eq!(config.policy.max_lines, None);
    }

    #[test]
    fn lengths_take_authored_units_and_ratios_a_decimal_or_a_percent() {
        let config = read(
            r#"{ "profiles": { "imported": ["slides/old/**"] },
                 "policy": { "minFontSize": "12pt", "alignmentTolerance": "0.2cm",
                             "cjkLetterSpacing": "10%", "linePitchMin": 1.1,
                             "typography": { "roles": { "kpi": { "size": "40pt", "font": "major" } },
                                             "sparseAllowance": 2 },
                             "repetition": { "runLength": 3 },
                             "rhythm": { "breathing": { "maxLines": 6, "maxGroups": 2 } } } }"#,
        )
        .unwrap();
        let policy = &config.policy;
        assert_eq!(policy.min_font_size.map(Length::pt), Some(12.0));
        assert_eq!(policy.alignment_tolerance.map(Length::emu), Some(72_000.0));
        assert_eq!(policy.cjk_letter_spacing, Some(Ratio(0.1)));
        assert_eq!(policy.line_pitch_min, Some(Ratio(1.1)));
        assert_eq!(policy.typography.roles["kpi"].font, FontSlot::Major);
        assert_eq!(policy.repetition.run_length, Some(3));
        assert_eq!(policy.rhythm.breathing.max_groups, Some(2));
        assert_eq!(config.profiles.imported, ["slides/old/**"]);
    }

    #[test]
    fn a_kept_finding_names_a_code_a_module_and_a_reason() {
        let config = read(
            r#"{ "review": { "kept": [ { "code": "layout-overflow", "file": "sections/fills/patterns.tsx",
                                         "reason": "the source deck's label" } ] } }"#,
        )
        .unwrap();
        let kept = &config.review.kept[0];
        assert_eq!(kept.code, Code::LayoutOverflow);
        let at = |file: &str| Source {
            file: file.into(),
            line: 1,
            column: 1,
            end_line: 1,
            end_column: 2,
        };
        let mut d = Diagnostic::new(Code::LayoutOverflow, "over");
        d.source = Some(at("check.tsx"));
        assert!(!kept.keeps(&d));
        // Built inside a call written in a matching module.
        d.call_stack = vec![at("sections/fills/patterns.tsx")];
        assert!(kept.keeps(&d));
        d.code = Code::ContrastLow;
        assert!(!kept.keeps(&d));
        let d = read(r#"{ "review": { "kept": [ { "code": "layout-overflowing", "file": "*", "reason": "" } ] } }"#)
            .unwrap_err();
        assert!(d.message.contains("layout-overflowing"), "{}", d.message);
        // A pattern would keep findings in bulk.
        for file in ["sections/fills/*.tsx", "**", "slide?.tsx"] {
            let d = read(&format!(
                r#"{{ "review": {{ "kept": [ {{ "code": "contrast-low", "file": "{file}", "reason": "r" }} ] }} }}"#
            ))
            .unwrap_err();
            assert_eq!(d.code, Code::ValueInvalid);
            assert!(d.message.contains("names one module"), "{}", d.message);
        }
    }

    #[test]
    fn a_config_that_does_not_read_is_value_invalid_at_the_file() {
        let d = read(r#"{ "policy": { "minFontSize": 12 } }"#).unwrap_err();
        assert_eq!(d.code, Code::ValueInvalid);
        assert_eq!(d.source.unwrap().file, CONFIG);
        let d = read(r#"{ "polcy": {} }"#).unwrap_err();
        assert!(d.message.contains("polcy"), "{}", d.message);
    }

    /// A config that writes every key the build reads.
    const EVERY_KEY: &str = r#"{
      "profiles": { "imported": ["slides/old/**"], "authored": ["slides/new/**"] },
      "policy": {
        "minFontSize": "12pt", "maxLines": 6, "overlap": "0.1cm",
        "contrast": { "normal": 4.5, "large": 3, "largeSize": "18pt", "largeBoldSize": "14pt" },
        "cjkLetterSpacing": "10%", "linePitchMin": 1.1, "alignmentTolerance": "0.2cm",
        "typography": { "roles": { "kpi": { "size": "40pt", "font": "major" } }, "sparseAllowance": 2 },
        "spacing": { "gap": "0.4cm" },
        "repetition": { "runLength": 3 },
        "rhythm": { "breathing": { "maxLines": 6, "maxGroups": 2 } }
      },
      "lint": { "libraryFirstResidue": 0.5 },
      "review": { "kept": [ { "code": "layout-overflow", "file": "slides/a.tsx", "reason": "r" } ] },
      "variables": "variables.ts",
      "embedFonts": "used",
      "variants": {
        "size": [ { "id": "a4", "label": "A4", "width": "29.7cm", "height": "21cm", "fit": "cover" } ],
        "language": [ { "id": "en", "label": "English", "lang": "en-US" } ],
        "audience": [ { "id": "exec", "label": "Executives" } ]
      },
      "library": { "KpiTile": 1, "Badge": { "team": "acme", "version": 1 } },
      "kits": { "harbor": 1 }
    }"#;

    /// Every object key path of a JSON value, `[]` standing for any key of a map or item of a
    /// list.
    fn key_paths(value: &Value, at: &str, out: &mut BTreeSet<String>) {
        match value {
            Value::Object(map) => {
                for (k, v) in map {
                    let path = format!("{at}/{k}");
                    out.insert(path.clone());
                    key_paths(v, &path, out);
                }
            }
            Value::Array(items) => {
                for item in items {
                    key_paths(item, &format!("{at}/[]"), out);
                }
            }
            _ => {}
        }
    }

    /// Every property path a schema names, `$ref`s followed; a map's own keys stand as `[]`
    /// beside the names of the properties its values take.
    fn schema_paths(
        schema: &Value,
        root: &Value,
        at: &str,
        out: &mut BTreeSet<String>,
        depth: usize,
    ) {
        if depth > 12 {
            return;
        }
        if let Some(r) = schema.get("$ref").and_then(|r| r.as_str()) {
            let name = r.trim_start_matches("#/$defs/");
            if let Some(def) = root["$defs"].get(name) {
                schema_paths(def, root, at, out, depth + 1);
            }
            return;
        }
        for key in ["anyOf", "oneOf", "allOf"] {
            for s in schema
                .get(key)
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
            {
                schema_paths(s, root, at, out, depth + 1);
            }
        }
        if let Some(props) = schema.get("properties").and_then(|p| p.as_object()) {
            for (k, v) in props {
                let path = format!("{at}/{k}");
                out.insert(path.clone());
                schema_paths(v, root, &path, out, depth + 1);
            }
        }
        if let Some(items) = schema.get("items") {
            schema_paths(items, root, &format!("{at}/[]"), out, depth + 1);
        }
        if let Some(values) = schema.get("additionalProperties").filter(|v| v.is_object()) {
            out.insert(format!("{at}/[]"));
            schema_paths(values, root, &format!("{at}/[]"), out, depth + 1);
        }
    }

    #[test]
    fn the_config_schema_names_every_key_the_build_reads_and_no_other() {
        let config = read(EVERY_KEY).expect("every key reads");
        assert!(config.variants.is_some() && config.variables.is_some());
        assert_eq!(config.embed_fonts, Some(EmbedFonts::Used));
        assert_eq!(config.policy.spacing.len(), 1);
        let files = Files::from([(CONFIG.to_string(), EVERY_KEY.as_bytes().to_vec())]);
        let settings = variant_settings(
            &files,
            &crate::PRESENTATION_VARIANTS,
            config.variants.as_ref(),
        )
        .expect("the variants read");
        assert_eq!(settings.size[0].fit, Fit::Cover);

        let sample: Value = serde_json::from_str(EVERY_KEY).unwrap();
        let mut written = BTreeSet::new();
        key_paths(&sample, "", &mut written);
        // The names a map's keys take are the author's: they stand as `[]`.
        let maps = [
            "/policy/typography/roles/",
            "/policy/spacing/",
            "/library/",
            "/kits/",
        ];
        let written: BTreeSet<String> = written
            .into_iter()
            .map(|p| {
                maps.iter().fold(p, |p, m| match p.strip_prefix(m) {
                    Some(rest) => {
                        let tail = rest
                            .split_once('/')
                            .map_or(String::new(), |(_, t)| format!("/{t}"));
                        format!("{m}[]{tail}")
                    }
                    None => p,
                })
            })
            .collect();
        let schema: Value = serde_json::from_str(&config_schema()).unwrap();
        let mut named = BTreeSet::new();
        schema_paths(&schema, &schema, "", &mut named, 0);
        let missing: Vec<&String> = written.iter().filter(|p| !named.contains(*p)).collect();
        let unwritten: Vec<&String> = named.iter().filter(|p| !written.contains(*p)).collect();
        assert!(
            missing.is_empty(),
            "keys the schema does not name: {missing:?}"
        );
        assert!(
            unwritten.is_empty(),
            "keys the schema names that the sample does not write: {unwritten:?}"
        );
        // A key the config does not take is refused by the reader and by the schema.
        assert!(read(r#"{ "varients": {} }"#).is_err());
        assert_eq!(schema["additionalProperties"], false);
    }
}
