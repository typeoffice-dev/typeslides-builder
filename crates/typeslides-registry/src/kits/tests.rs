use std::path::Path;

use super::*;
use crate::PRESENTATION_COMPONENTS;
use crate::contract::DeckComponents;

/// The files of the kit folder `testing/kits/harbor`, by path from it.
fn harbor() -> BTreeMap<String, Vec<u8>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/kits/harbor");
    let mut out = BTreeMap::new();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("the kit folder reads") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let relative = path
                .strip_prefix(&root)
                .expect("under the kit")
                .to_string_lossy()
                .replace('\\', "/");
            out.insert(relative, std::fs::read(&path).expect("the file reads"));
        }
    }
    out
}

fn kit(files: &BTreeMap<String, Vec<u8>>) -> Kit {
    Kit::of_paths(files.iter().map(|(p, b)| (p.as_str(), b.as_slice())))
}

fn reasons(found: &[KitFinding]) -> Vec<KitReason> {
    found.iter().map(|f| f.reason).collect()
}

/// `files` with the JSON file at `path` changed by `change`.
fn edited(
    mut files: BTreeMap<String, Vec<u8>>,
    path: &str,
    change: impl FnOnce(&mut serde_json::Value),
) -> BTreeMap<String, Vec<u8>> {
    let mut value: serde_json::Value =
        serde_json::from_slice(&files[path]).expect("the file is JSON");
    change(&mut value);
    files.insert(path.to_string(), value.to_string().into_bytes());
    files
}

#[test]
fn the_harbor_kit_breaks_no_rule_and_publishes_its_version() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let kit = kit(&harbor());
    assert_eq!(kit.name(), Some("harbor"));
    assert_eq!(kit.findings(&registry), []);
    assert_eq!(kit.version_findings(), []);
    let copy = kit.copy();
    assert!(
        copy.contains_key(KIT_FILE) && copy.contains_key(MASTER),
        "{copy:?}"
    );
    assert!(copy.keys().all(|p| published_of(p).is_none()), "{copy:?}");
    assert_eq!(copy.len(), kit.current().len());
}

#[test]
fn a_call_is_swapped_to_the_design_that_replaces_its_own_else_to_the_kit_default() {
    let kit = kit(&harbor());
    assert_eq!(
        kit.design_for("ProcessSteps", "chevron")
            .map(|d| d.id.as_str()),
        Some("flow")
    );
    assert_eq!(
        kit.design_for("KpiTile", "headline").map(|d| d.id.as_str()),
        Some("figure")
    );
    assert_eq!(
        kit.design_for("KpiTile", "basic").map(|d| d.id.as_str()),
        Some("tile")
    );
    assert!(kit.design_for("BulletList", "basic").is_none());
}

#[test]
fn each_record_rule_a_kit_breaks_is_named_by_its_reason() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let base = harbor();
    let cases: Vec<(BTreeMap<String, Vec<u8>>, KitReason)> = vec![
        (
            edited(base.clone(), "components/KpiTile/designs/tile.json", |v| {
                v["replaces"] = serde_json::json!(["headline"]);
            }),
            KitReason::ReplacesOverlap,
        ),
        (
            edited(
                base.clone(),
                "components/ProcessSteps/designs/flow.json",
                |v| {
                    v["replaces"] = serde_json::json!(["arrow"]);
                },
            ),
            KitReason::ReplacesUnknown,
        ),
        (
            edited(base.clone(), KIT_FILE, |v| {
                v["defaults"]["ProcessSteps"] = serde_json::json!("ring");
            }),
            KitReason::DefaultUnknown,
        ),
        (
            edited(base.clone(), KIT_FILE, |v| {
                v["requires"]
                    .as_object_mut()
                    .expect("requires")
                    .remove("Cover");
            }),
            KitReason::RequiresMissing,
        ),
        (
            edited(base.clone(), KIT_FILE, |v| {
                v["requires"]["Cover"] = serde_json::json!(9);
            }),
            KitReason::RequiresUnknown,
        ),
        (
            edited(base.clone(), "patterns/Cover/designs/plain.json", |v| {
                v["requiresContract"] = serde_json::json!(2);
            }),
            KitReason::RequiresBelow,
        ),
        (
            edited(base.clone(), KIT_FILE, |v| {
                v["cover"]["design"] = serde_json::json!("flow");
            }),
            KitReason::CoverInvalid,
        ),
        (
            edited(base.clone(), KIT_FILE, |v| {
                v["name"] = serde_json::json!("Harbor");
            }),
            KitReason::NameInvalid,
        ),
        (
            edited(base.clone(), KIT_FILE, |v| {
                v["sourceLocale"] = serde_json::json!("de");
            }),
            KitReason::LocaleMissing,
        ),
    ];
    for (files, reason) in cases {
        let found = kit(&files).findings(&registry);
        assert_eq!(reasons(&found), [reason], "{found:#?}");
        let d = found[0].diagnostic();
        assert_eq!(d.code, Code::KitInvalid);
        assert_eq!(d.actual.as_deref(), Some(reason.as_str()));
        assert!(!d.message.contains('{'), "{}", d.message);
    }
}

#[test]
fn a_design_of_no_library_contract_or_in_the_wrong_folder_is_named() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let mut files = harbor();
    files.insert(
        "components/Card/designs/plain.json".into(),
        br#"{ "component": "Card", "id": "plain", "version": 1, "form": { "tree": "plain.tsx" }, "requiresContract": 1 }"#.to_vec(),
    );
    let bytes = files
        .remove("patterns/Cover/designs/plain.json")
        .expect("the cover");
    files.insert("components/Cover/designs/plain.json".into(), bytes);
    let found = kit(&files).findings(&registry);
    let mut got = reasons(&found);
    got.sort();
    // The cover now names a design outside `patterns`.
    assert_eq!(
        got,
        [
            KitReason::ContractUnknown,
            KitReason::FolderLevel,
            KitReason::CoverInvalid
        ],
        "{found:#?}"
    );
}

#[test]
fn a_kit_without_its_record_or_master_or_with_a_font_is_named() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let mut files = harbor();
    files.remove(KIT_FILE);
    assert_eq!(
        reasons(&kit(&files).findings(&registry)),
        [KitReason::RecordMissing]
    );
    files.insert(KIT_FILE.into(), b"{ \"name\": ".to_vec());
    assert_eq!(
        reasons(&kit(&files).findings(&registry)),
        [KitReason::RecordUnreadable]
    );
    let mut files = harbor();
    files.remove(MASTER);
    files.insert("fonts/Harbor.ttf".into(), b"font".to_vec());
    let mut got = reasons(&kit(&files).findings(&registry));
    got.sort();
    assert_eq!(got, [KitReason::MasterMissing, KitReason::FontFile]);
}

#[test]
fn the_published_version_holds_every_current_file_unchanged() {
    let mut files = harbor();
    files.insert(
        "components/ProcessSteps/designs/flow.tsx".into(),
        b"// changed\n".to_vec(),
    );
    files.remove("strings/ko.1.ftl");
    files.insert(
        "kit.1.json".into(),
        String::from_utf8(files["kit.1.json"].clone())
            .expect("UTF-8")
            .replace("\"version\": 1", "\"version\": 2")
            .into_bytes(),
    );
    let found = kit(&files).version_findings();
    let mut got: Vec<(KitReason, &str)> =
        found.iter().map(|f| (f.reason, f.file.as_str())).collect();
    got.sort();
    assert_eq!(
        got,
        [
            (KitReason::VersionUnpublished, "strings/ko.ftl"),
            (
                KitReason::VersionChanged,
                "components/ProcessSteps/designs/flow.tsx"
            ),
            (KitReason::VersionChanged, "kit.json"),
            (KitReason::VersionStated, "kit.1.json"),
        ],
        "{found:#?}"
    );
}

#[test]
fn names_and_published_files_read_as_the_format_writes_them() {
    assert_eq!(master_export("harbor"), "HarborMaster");
    assert_eq!(master_export("harbor-blue"), "HarborBlueMaster");
    assert!(is_kit_name("harbor-2"));
    assert!(!is_kit_name("Harbor") && !is_kit_name("2harbor") && !is_kit_name("harbor-"));
    assert!(!is_kit_name("con") && !is_kit_name("lpt1") && is_kit_name("console"));
    assert_eq!(split_design("harbor/flow"), Some(("harbor", "flow")));
    assert_eq!(split_design("flow"), None);
    assert_eq!(split_design("Harbor/flow"), None);
    assert_eq!(
        published_of("components/KpiTile/designs/tile.3.json"),
        Some(("components/KpiTile/designs/tile.json".into(), 3))
    );
    assert_eq!(published_of("kit.json"), None);
    assert_eq!(published_of("kit.x.json"), None);
    assert_eq!(published_of("kit.0.json"), None);
    assert_eq!(published_of("kit.01.json"), None);
    assert_eq!(
        kit_entry("patterns/Cover/designs/plain.tsx"),
        Some(KitEntry::Design {
            folder: "patterns",
            component: "Cover",
            design: "plain",
            module: true
        })
    );
    assert_eq!(kit_entry("README.md"), None);
    for out in [
        "components/../designs/plain.json",
        "components/..\\..\\x/designs/plain.json",
        "components/c:x/designs/plain.json",
        "components/Card/designs/a\\b.json",
        "strings/..\\ko.ftl",
        "strings/c:ko.ftl",
        "strings/NUL.ftl",
        "strings/.ftl",
        "components/Card/designs/con.json",
        "components/Aux/designs/plain.json",
        "components/Card/designs/com1.tsx",
        "components/Card/designs/a b.json",
        "components/Card/designs/-a.json",
        "components/Card/designs/a\"}.json",
        "components/Card/designs/\u{ff0e}\u{ff0e}.json",
    ] {
        assert_eq!(kit_entry(out), None, "{out}");
        assert!(!is_kit_file(out), "{out}");
    }
    assert!(is_kit_file("strings/pt-BR.2.ftl") && is_kit_file("kit.3.json"));
    assert!(is_kit_file("components/Card/designs/com10.json"));
}

/// A kit whose files another system would write elsewhere, or over one another, is refused with
/// the files named, and so is a publisher no screen can show in its line.
#[test]
fn a_kit_whose_names_do_not_hold_on_every_system_is_refused() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let found = |change: &dyn Fn(&mut BTreeMap<String, Vec<u8>>)| {
        let mut files = harbor();
        change(&mut files);
        kit(&files)
            .findings(&registry)
            .into_iter()
            .map(|f| (f.reason, f.file))
            .collect::<Vec<_>>()
    };
    assert_eq!(found(&|_| {}), []);
    for path in [
        "components/..\\..\\x/designs/plain.json",
        "components/KpiTile/designs/nul.json",
        "strings/a:b.1.ftl",
    ] {
        assert_eq!(
            found(&|files| drop(files.insert(path.into(), b"{}".to_vec()))),
            [(KitReason::FileName, path.to_string())]
        );
    }
    let of_case = found(&|files| {
        let same = files["strings/ko.ftl"].clone();
        files.insert("strings/KO.ftl".into(), same);
    });
    assert_eq!(
        of_case,
        [(KitReason::FileTwice, "strings/ko.ftl".to_string())]
    );
    // What the format does not name is no part of the kit.
    assert_eq!(
        found(&|files| drop(files.insert("nul".into(), Vec::new()))),
        []
    );
    for publisher in [
        "a".repeat(PUBLISHER_CHARS + 1),
        "Team\nVerified".into(),
        "\u{202e}maeT".into(),
    ] {
        assert!(!is_publisher(&publisher), "{publisher:?}");
        let refused = found(&|files| {
            let mut record: serde_json::Value =
                serde_json::from_slice(&files[KIT_FILE]).expect("a record");
            record["publisher"] = publisher.clone().into();
            files.insert(KIT_FILE.into(), record.to_string().into_bytes());
        });
        assert_eq!(
            refused,
            [(KitReason::PublisherInvalid, KIT_FILE.to_string())]
        );
    }
    assert!(is_publisher(&"가".repeat(PUBLISHER_CHARS)));
}

#[test]
fn every_reason_has_its_own_identifier_and_fills_its_values() {
    let ids: BTreeSet<&str> = KitReason::ALL.iter().map(|r| r.as_str()).collect();
    assert_eq!(ids.len(), KitReason::ALL.len());
    for r in KitReason::ALL {
        assert!(!r.template().is_empty(), "{r:?}");
    }
}

/// A deck's files: its config and a copy of the harbor kit at `kits/<folder>/`.
fn deck_with_copy(folder: &str, config: Option<&str>) -> BTreeMap<String, Vec<u8>> {
    let kit = kit(&harbor());
    let mut files: BTreeMap<String, Vec<u8>> = kit
        .copy()
        .into_iter()
        .map(|(p, b)| (format!("{KITS}/{folder}/{p}"), b))
        .collect();
    if let Some(config) = config {
        files.insert(CONFIG.into(), config.as_bytes().to_vec());
    }
    files
}

#[test]
fn a_decks_copy_stands_in_its_name_at_the_version_its_config_pins() {
    let found = |files: &BTreeMap<String, Vec<u8>>| -> Vec<(String, String)> {
        deck_findings(files)
            .into_iter()
            .map(|d| {
                (
                    d.actual.unwrap_or_default(),
                    d.source.map(|s| s.file).unwrap_or_default(),
                )
            })
            .collect()
    };
    assert_eq!(
        found(&deck_with_copy(
            "harbor",
            Some("{ \"kits\": { \"harbor\": 1 } }")
        )),
        []
    );
    assert_eq!(
        found(&deck_with_copy("harbor", None)),
        [("config-missing".into(), "kits/harbor/kit.json".into())]
    );
    assert_eq!(
        found(&deck_with_copy(
            "harbor",
            Some("{ \"kits\": { \"harbor\": 2 } }")
        )),
        [("version-mismatch".into(), "kits/harbor/kit.json".into())]
    );
    let mut got = found(&deck_with_copy(
        "port",
        Some("{ \"kits\": { \"harbor\": 1 } }"),
    ));
    got.sort();
    assert_eq!(
        got,
        [
            ("config-missing".into(), "kits/port/kit.json".into()),
            ("copy-missing".into(), CONFIG.into()),
            ("folder-mismatch".into(), "kits/port/kit.json".into()),
        ]
    );
}

#[cfg(feature = "package")]
#[test]
fn the_kits_text_holds_every_message_in_every_language_it_states() {
    use crate::package::kit_strings;
    assert_eq!(kit_strings(&kit(&harbor())), []);
    let mut files = harbor();
    let ko = String::from_utf8(files["strings/ko.ftl"].clone()).expect("UTF-8");
    files.insert(
        "strings/ko.ftl".into(),
        ko.replace("design-ProcessSteps-flow = 하버 흐름\n    .description = 단계를 한 줄의 둥근 상자로 보인다.\n", "")
            .into_bytes(),
    );
    files.remove("strings/en.ftl");
    let found = kit_strings(&kit(&files));
    let got: Vec<(&str, Vec<String>)> = found
        .iter()
        .map(|f| (f.file.as_str(), f.expected.clone()))
        .collect();
    assert_eq!(
        got,
        [
            ("strings/en.ftl", vec!["en".to_string()]),
            (
                "strings/ko.ftl",
                vec!["ko".to_string(), "design-ProcessSteps-flow".to_string()]
            ),
        ],
        "{found:#?}"
    );
    assert!(found.iter().all(|f| f.check == "library-text-missing"));
}

#[test]
fn a_build_parses_a_copys_record_once_per_identity() {
    let cache = RecordCache::default();
    let mut files = deck_with_copy("harbor", Some("{ \"kits\": { \"harbor\": 1 } }"));
    files.insert("slides/a.tsx".into(), b"export default 1;\n".to_vec());
    assert_eq!(deck_findings_in(&files, &cache), []);
    assert_eq!(cache.parsed(), 1);
    // A slide edit touches no kit.json: nothing is parsed.
    files.insert("slides/a.tsx".into(), b"export default 2;\n".to_vec());
    assert_eq!(deck_findings_in(&files, &cache), []);
    assert_eq!(cache.parsed(), 1);
    // A kit.json edit parses that record alone.
    let path = format!("{KITS}/harbor/{KIT_FILE}");
    let text = String::from_utf8(files[&path].clone()).expect("UTF-8");
    files.insert(
        path,
        text.replace("\"version\": 1", "\"version\": 2")
            .into_bytes(),
    );
    let found = deck_findings_in(&files, &cache);
    assert_eq!(cache.parsed(), 2);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].actual.as_deref(), Some("version-mismatch"));
}

#[test]
fn a_decks_records_hold_what_its_kit_copies_say_of_themselves() {
    let cache = RecordCache::default();
    let mut files = deck_with_copy("harbor", Some("{ \"kits\": { \"harbor\": 1 } }"));
    let of = |files: &BTreeMap<String, Vec<u8>>| {
        DeckComponents::of_files_in(Registry::shared(), files, &cache)
    };
    let components = of(&files);
    let kits: Vec<&str> = components.kits().map(|(name, _)| name).collect();
    assert_eq!(kits, ["harbor"]);
    let harbor = components.kit("harbor").expect("the copy");
    let record = harbor.record.as_ref().expect("its record");
    assert_eq!((record.name.as_str(), record.version), ("harbor", 1));
    for (component, design) in &record.defaults {
        assert_eq!(harbor.default_design(component), Some(design.as_str()));
    }
    assert_eq!(harbor.default_design("NoSuchComponent"), None);
    assert_eq!(
        harbor.strings.keys().collect::<Vec<_>>(),
        record.locales.iter().collect::<Vec<_>>()
    );

    // A copy whose record does not read stays, with its strings: the deck's findings say why.
    files.insert(format!("{KITS}/harbor/{KIT_FILE}"), b"{".to_vec());
    let components = of(&files);
    let harbor = components.kit("harbor").expect("the copy");
    assert!(harbor.record.is_none() && !harbor.strings.is_empty());
    assert_eq!(components.findings(), []);
}
