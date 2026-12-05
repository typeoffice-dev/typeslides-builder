//! The generate step of `packages/library` (`docs/design/component-model.md`, the library
//! package and screen text): the committed tables are what the package generates, and a
//! package that breaks a rule of the design is refused with the check that names the rule.

use std::fs;
use std::path::{Path, PathBuf};

use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::Registry;
use typeslides_registry::package::{self, Finding, generate};

fn library() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/library")
}

fn natives() -> Vec<&'static str> {
    Registry::new(&PRESENTATION_COMPONENTS).native_designs()
}

#[test]
fn the_committed_tables_and_schemas_are_what_the_package_generates() {
    let output = generate(&library(), &natives()).unwrap_or_else(|f| panic!("{f:#?}"));
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let stale = "is stale: run `cargo run -p typeslides-registry --example generate`";
    assert!(
        fs::read_to_string(crate_dir.join(package::GENERATED)).ok() == Some(output.generated_rs),
        "{} {stale}",
        package::GENERATED
    );
    for (file, content) in [
        ("catalog/component.schema.json", output.component_schema),
        ("catalog/design.schema.json", output.design_schema),
    ] {
        assert!(
            fs::read_to_string(library().join(file)).ok() == Some(content),
            "packages/library/{file} {stale}"
        );
    }
}

/// A copy of the package in a folder of its own under the target directory, changed by
/// `change`, and what generating it reports.
fn generate_changed(name: &str, change: impl FnOnce(&Path)) -> Result<(), Vec<Finding>> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("library-{name}"));
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("the old copy is removed");
    }
    copy(&library(), &dir);
    change(&dir);
    let out = generate(&dir, &natives()).map(|_| ());
    fs::remove_dir_all(&dir).expect("the copy is removed");
    out
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("the folder is made");
    for entry in fs::read_dir(from).expect("the folder reads") {
        let entry = entry.expect("an entry reads");
        let path = entry.path();
        if path.file_name().is_some_and(|n| n == "node_modules") {
            continue;
        }
        let target = to.join(entry.file_name());
        if path.is_dir() {
            copy(&path, &target);
        } else {
            fs::copy(&path, &target).expect("the file copies");
        }
    }
}

fn edit(path: &Path, from: &str, to: &str) {
    let text = fs::read_to_string(path).expect("the file reads");
    assert!(text.contains(from), "{} holds {from:?}", path.display());
    fs::write(path, text.replacen(from, to, 1)).expect("the file writes");
}

fn checks(result: Result<(), Vec<Finding>>) -> Vec<(&'static str, String)> {
    result
        .err()
        .unwrap_or_default()
        .into_iter()
        .map(|f| (f.check, f.message))
        .collect()
}

#[test]
fn a_message_missing_in_one_locale_fails_the_step_and_its_return_passes_it() {
    let found = checks(generate_changed("missing-message", |dir| {
        edit(
            &dir.join("components/KpiTile/strings/ko.ftl"),
            "setting-valueSize = 수치 글자 크기\n",
            "",
        );
    }));
    assert_eq!(
        found,
        [(
            "library-text-missing",
            "message setting-valueSize is missing".to_string()
        )]
    );
    assert_eq!(checks(generate_changed("unchanged", |_| {})), []);
}

#[test]
fn a_message_naming_nothing_and_a_syntax_error_fail_the_step() {
    let found = checks(generate_changed("extra-message", |dir| {
        let path = dir.join("components/Venn/strings/en.ftl");
        let mut text = fs::read_to_string(&path).expect("reads");
        text.push_str("role-colour = Colour\n    .description = x\n    .sample = y\n");
        fs::write(&path, text).expect("writes");
    }));
    assert_eq!(
        found,
        [(
            "library-text-missing",
            "message role-colour names nothing of the component".to_string()
        )]
    );
    let found = checks(generate_changed("syntax", |dir| {
        edit(
            &dir.join("components/Venn/strings/en.ftl"),
            "component = Venn diagram",
            "component = {",
        );
    }));
    assert!(
        found
            .iter()
            .any(|(c, m)| *c == "library-text-missing" && m.starts_with("Fluent syntax")),
        "{found:?}"
    );
}

#[test]
fn a_published_version_changed_in_place_is_refused() {
    let found = checks(generate_changed("published", |dir| {
        edit(
            &dir.join("components/Quote/component.1.json"),
            "\"A quote and who said or wrote it.\"",
            "\"A quote.\"",
        );
    }));
    assert!(
        found
            .iter()
            .any(|(c, m)| *c == "contract-invalid" && m.contains("differs from its published file")),
        "{found:?}"
    );
}

#[test]
fn the_membership_rule_is_checked_on_the_records() {
    // A design that renders a required role, limits a role that is no list, and takes a
    // design setting under a setting's name.
    let found = checks(generate_changed("membership", |dir| {
        for file in ["designs/basic.json", "designs/basic.1.json"] {
            let path = dir.join("components/Swatch").join(file);
            edit(
                &path,
                "\"renders\": [\n    \"value\"\n  ]",
                "\"renders\": [\n    \"value\",\n    \"label\"\n  ]",
            );
            edit(&path, "\"limits\": {}", "\"limits\": { \"label\": 2 }");
            edit(
                &path,
                "\"settings\": []",
                "\"settings\": [{ \"name\": \"chipHeight\", \"type\": \"Length\", \"description\": \"x\" }]",
            );
        }
    }));
    let refused: Vec<&str> = found
        .iter()
        .filter(|(c, _)| *c == "design-invalid")
        .map(|(_, m)| m.as_str())
        .collect();
    assert_eq!(
        refused,
        [
            "renders label, a required role every design draws",
            "limits label, which is no list or chart role",
            "design setting chipHeight takes the name of a role or a setting",
        ]
    );
}

#[test]
fn a_library_design_that_names_designs_it_replaces_is_refused() {
    let found = checks(generate_changed("replaces", |dir| {
        for file in ["designs/basic.json", "designs/basic.1.json"] {
            let path = dir.join("components/Swatch").join(file);
            edit(
                &path,
                "\"limits\": {}",
                "\"limits\": {},\n  \"replaces\": [\"basic\"]",
            );
        }
    }));
    let refused: Vec<&str> = found
        .iter()
        .filter(|(c, _)| *c == "design-invalid")
        .map(|(_, m)| m.as_str())
        .collect();
    assert_eq!(
        refused,
        ["names designs it replaces, which only a kit's design does"]
    );
}

/// The top-level keys of `record` a design schema refuses: those its `properties` do not name,
/// where it takes no other (`additionalProperties: false`).
fn keys_refused(schema: &serde_json::Value, record: &serde_json::Value) -> Vec<String> {
    assert_eq!(
        schema["additionalProperties"], false,
        "the schema refuses other keys"
    );
    let named = schema["properties"].as_object().expect("properties");
    record
        .as_object()
        .expect("a record")
        .keys()
        .filter(|k| !named.contains_key(*k))
        .cloned()
        .collect()
}

fn json_file(path: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(path).expect("the file reads")).expect("JSON")
}

#[test]
fn the_package_design_schema_refuses_replaces_as_the_generator_does_and_the_kit_schema_takes_it() {
    let package = json_file(&library().join("catalog/design.schema.json"));
    let kit = json_file(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/components/catalog/kit-design.schema.json"),
    );
    let mut record = json_file(&library().join("components/Swatch/designs/basic.json"));
    assert_eq!(keys_refused(&package, &record), Vec::<String>::new());
    record["replaces"] = serde_json::json!(["basic"]);
    assert_eq!(keys_refused(&package, &record), ["replaces"]);
    assert_eq!(keys_refused(&kit, &record), Vec::<String>::new());
    // Every design record of the kit fixture is one the kit schema takes.
    let harbor = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/kits/harbor");
    for folder in [
        "components/KpiTile",
        "components/ProcessSteps",
        "patterns/Cover",
    ] {
        for entry in fs::read_dir(harbor.join(folder).join("designs")).expect("designs") {
            let path = entry.expect("an entry").path();
            if path.extension().is_some_and(|e| e == "json") {
                let record = json_file(&path);
                assert_eq!(
                    keys_refused(&kit, &record),
                    Vec::<String>::new(),
                    "{path:?}"
                );
                assert!(
                    record["$schema"]
                        .as_str()
                        .is_some_and(|s| s.ends_with("catalog/kit-design.schema.json")),
                    "{path:?}"
                );
            }
        }
    }
}

#[test]
fn a_role_whose_type_holds_no_value_of_its_kind_is_refused() {
    let found = checks(generate_changed("kind", |dir| {
        for file in ["component.json", "component.1.json"] {
            edit(
                &dir.join("components/Swatch").join(file),
                "\"kind\": \"color\"",
                "\"kind\": \"number\"",
            );
        }
    }));
    assert!(
        found.iter().any(|(c, m)| *c == "contract-invalid"
            && m == "role color of kind number has a type that holds no number value"),
        "{found:?}"
    );
}

#[test]
fn a_contract_whose_component_role_accepts_itself_is_refused() {
    let found = checks(generate_changed("accepts-cycle", |dir| {
        for file in ["component.json", "component.1.json"] {
            edit(
                &dir.join("patterns/ChartCommentary").join(file),
                "\"accepts\": [\n        \"BarChart\",",
                "\"accepts\": [\n        \"ChartCommentary\",\n        \"BarChart\",",
            );
        }
    }));
    assert!(
        found.iter().any(|(c, m)| *c == "contract-invalid"
            && m == "its component roles accept a call of itself: ChartCommentary → ChartCommentary"),
        "{found:?}"
    );
}

#[test]
fn a_design_version_of_another_form_than_the_one_before_is_refused() {
    let found = checks(generate_changed("form-changed", |dir| {
        let designs = dir.join("components/PieChart/designs");
        for file in ["basic.json", "basic.2.json"] {
            edit(
                &designs.join(file),
                "\"native\": \"pie_chart\"",
                "\"tree\": \"basic.tsx\"",
            );
        }
        for file in ["basic.tsx", "basic.2.tsx"] {
            fs::write(
                designs.join(file),
                "export default function Basic() { return null; }\n",
            )
            .expect("writes");
        }
    }));
    assert!(
        found.iter().any(|(c, m)| *c == "design-invalid"
            && m == "is a tree design and version 1 a native design: every version of a design is of one form"),
        "{found:?}"
    );
}

#[test]
fn a_tree_designs_module_is_its_own_and_its_published_version_never_changes() {
    let changed = checks(generate_changed("tree-changed", |dir| {
        fs::write(
            dir.join("components/NumberBadge/designs/ring.tsx"),
            "export default function Ring() { return null; }\n",
        )
        .expect("writes");
    }));
    assert_eq!(
        changed,
        [(
            "design-invalid",
            "version 1 is published and designs/ring.tsx differs from designs/ring.1.tsx, which never changes".to_string()
        )]
    );
    let stray = checks(generate_changed("tree-stray", |dir| {
        fs::write(
            dir.join("components/NumberBadge/designs/square.tsx"),
            "export default function Square() { return null; }\n",
        )
        .expect("writes");
    }));
    assert_eq!(
        stray,
        [(
            "design-invalid",
            "is the module of no tree design".to_string()
        )]
    );
    let missing = checks(generate_changed("tree-missing", |dir| {
        fs::remove_file(dir.join("components/NumberBadge/designs/ring.1.tsx")).expect("removes");
    }));
    assert_eq!(
        missing,
        [(
            "design-invalid",
            "version 1 is published and designs/ring.1.tsx is missing".to_string()
        )]
    );
    let named = checks(generate_changed("tree-named", |dir| {
        for file in ["ring.json", "ring.1.json"] {
            edit(
                &dir.join("components/NumberBadge/designs").join(file),
                "\"tree\": \"ring.tsx\"",
                "\"tree\": \"circle.tsx\"",
            );
        }
    }));
    assert!(
        named
            .iter()
            .any(|(c, m)| *c == "design-invalid"
                && m == "names module circle.tsx, not its own ring.tsx"),
        "{named:?}"
    );
}

/// Publishes version 2 of the contract `KpiTile`, `changes` being the JSON of its `changes`
/// field (none when empty), and the messages that name the version in both locales.
fn publish_kpi_tile_v2(dir: &Path, changes: &str) {
    let component = dir.join("components/KpiTile/component.json");
    let text = if changes.is_empty() {
        String::new()
    } else {
        format!("  \"changes\": {changes},\n")
    };
    edit(
        &component,
        "  \"version\": 1,\n",
        &format!("  \"version\": 2,\n{text}"),
    );
    for (locale, line) in [
        ("en", "version-2 = Second.\n"),
        ("ko", "version-2 = 둘째.\n"),
    ] {
        let path = dir.join(format!("components/KpiTile/strings/{locale}.ftl"));
        let mut ftl = fs::read_to_string(&path).expect("reads");
        ftl.push_str(line);
        fs::write(&path, ftl).expect("writes");
    }
}

#[test]
fn a_new_contract_version_without_changes_is_refused_and_with_them_it_generates() {
    let found = checks(generate_changed("no-changes", |dir| {
        publish_kpi_tile_v2(dir, "");
    }));
    assert_eq!(
        found,
        [(
            "contract-invalid",
            "version 2 states no `changes`: a version states what it changed against version 1"
                .to_string()
        )]
    );
    let found = checks(generate_changed("with-changes", |dir| {
        publish_kpi_tile_v2(
            dir,
            r#"{ "summary": "Nothing the expansion reads changed.", "values": [{ "prop": "trend", "from": "up", "to": "rising" }] }"#,
        );
    }));
    assert_eq!(found, []);
}

#[test]
fn the_changes_of_a_version_name_props_of_the_versions_they_sit_between() {
    let found = checks(generate_changed("bad-changes", |dir| {
        publish_kpi_tile_v2(
            dir,
            r#"{ "summary": " ", "renames": [{ "from": "ghost", "to": "label" }], "removed": ["label"], "values": [{ "prop": "ghost", "from": 1, "to": 2 }] }"#,
        );
    }));
    let messages: Vec<&str> = found.iter().map(|(_, m)| m.as_str()).collect();
    assert!(
        found.iter().all(|(c, _)| *c == "contract-invalid"),
        "{found:?}"
    );
    for wanted in [
        "the summary of `changes` is empty",
        "renames ghost to label, and version 1 has no prop ghost or already has label",
        "removes label, and version 1 has no such prop or version 2 still has it",
        "maps values of ghost, which version 2 lacks",
    ] {
        assert!(messages.contains(&wanted), "{wanted:?} in {messages:#?}");
    }
}

#[test]
fn version_one_states_no_changes_and_a_new_design_version_states_them() {
    let found = checks(generate_changed("first-changes", |dir| {
        for file in ["component.json", "component.1.json"] {
            edit(
                &dir.join("components/KpiTile").join(file),
                "  \"version\": 1,\n",
                "  \"version\": 1,\n  \"changes\": { \"summary\": \"x\" },\n",
            );
        }
    }));
    assert!(
        found.iter().any(|(c, m)| *c == "contract-invalid"
            && m == "version 1 has no earlier version, so it states no changes"),
        "{found:?}"
    );
    let found = checks(generate_changed("design-version", |dir| {
        edit(
            &dir.join("components/KpiTile/designs/headline.json"),
            "\"version\": 1,",
            "\"version\": 2,",
        );
        for (locale, line) in [
            ("en", "design-headline-version-2 = Second.\n"),
            ("ko", "design-headline-version-2 = 둘째.\n"),
        ] {
            let path = dir.join(format!("components/KpiTile/strings/{locale}.ftl"));
            let mut ftl = fs::read_to_string(&path).expect("reads");
            ftl.push_str(line);
            fs::write(&path, ftl).expect("writes");
        }
    }));
    assert_eq!(
        found,
        [(
            "design-invalid",
            "version 2 states no `changes`: a version states what it changed against version 1"
                .to_string()
        )]
    );
}

#[test]
fn a_finding_is_a_diagnostic_of_its_check() {
    use typecore_registry::{Code, Severity};
    let text = generate_changed("diagnostic-text", |dir| {
        edit(
            &dir.join("components/KpiTile/strings/ko.ftl"),
            "setting-valueSize = 수치 글자 크기\n",
            "",
        );
    })
    .expect_err("refused");
    let missing = text[0].diagnostic();
    assert_eq!(missing.code, Code::LibraryTextMissing);
    assert_eq!(missing.severity, Severity::Warning);
    assert_eq!(missing.expected, ["ko", "setting-valueSize"]);
    assert_eq!(
        missing.source.as_ref().map(|s| s.file.as_str()),
        Some("components/KpiTile/strings/ko.ftl")
    );
    let contract = generate_changed("diagnostic-contract", |dir| {
        edit(
            &dir.join("components/Quote/component.json"),
            "\"A quote and who said or wrote it.\"",
            "\"\"",
        );
    })
    .expect_err("refused");
    let invalid = contract[0].diagnostic();
    assert_eq!(invalid.code, Code::LibraryInvalid);
    assert_eq!(invalid.severity, Severity::Error);
    assert_eq!(invalid.actual.as_deref(), Some("contract-invalid"));
}

/// The package's settings are read under `typeslides`, under `slideglance` (the field earlier
/// versions read) while `typeslides` is absent, and refused when neither is there.
#[test]
fn the_settings_are_read_under_the_earlier_field_too() {
    let rename = |to: &'static str| {
        move |dir: &Path| {
            let file = dir.join("package.json");
            let text = fs::read_to_string(&file).expect("package.json reads");
            let moved = text.replacen("\"typeslides\": {", &format!("\"{to}\": {{"), 1);
            assert_ne!(moved, text, "package.json holds the typeslides field");
            fs::write(&file, moved).expect("package.json is written");
        }
    };
    assert!(generate_changed("earlier-field", rename("slideglance")).is_ok());
    let refused = generate_changed("no-field", rename("other")).expect_err("no settings");
    assert_eq!(refused[0].check, "contract-invalid");
    assert!(
        refused[0].message.contains("typeslides"),
        "{}",
        refused[0].message
    );
}
