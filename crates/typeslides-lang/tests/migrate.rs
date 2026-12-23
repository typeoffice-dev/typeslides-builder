//! `migrate_designs` (`docs/design/component-model.md`, 「원문 형식」): every alias tag becomes
//! its component's tag with its design, the component is imported once and the alias's import
//! is taken out, and the migrated deck builds the same model.

use std::path::Path;

use typecore_doc::Files;
use typeslides_doc::{DeckModel, ENTRY, build, evaluate, read_folder};
use typeslides_lang::migrate_designs;
use typeslides_registry::Registry;

use crate::common;
use common::applied;
use typeslides_registry::PRESENTATION_COMPONENTS;

const SUMMARY: &str = "slides/summary.tsx";

/// The quarterly deck with alias calls on its summary slide: one written once and run twice
/// through a `map`, another written twice.
fn deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let text = String::from_utf8(files[SUMMARY].clone()).expect("UTF-8");
    let text = text
        .replacen(
            "import { BulletList,",
            "import { BulletList, ChevronSteps, TakeawayBand,",
            1,
        )
        .replacen(
            "      <DateTime key=\"date\" />",
            "      {[\"a\", \"b\"].map((k, i) => <ChevronSteps key={k} position=\"absolute\" inset={`${13 + i * 2}cm auto auto 2cm`} width=\"12cm\" stepHeight=\"1.5cm\" items={[\"접수\", \"검토\", \"승인\"]} />)}\n      <TakeawayBand key=\"band\" frame={{ x: \"16cm\", y: \"13cm\", width: \"16cm\", height: \"2cm\" }}>신규 고객이 성장을 이끈다</TakeawayBand>\n      <TakeawayBand key=\"band2\" frame={{ x: \"16cm\", y: \"15.5cm\", width: \"16cm\", height: \"2cm\" }}>재고가 줄었다</TakeawayBand>\n      <DateTime key=\"date\" />",
            1,
        );
    files.insert(SUMMARY.into(), text.into_bytes());
    files.insert(
        ".typeslides/config.json".into(),
        format!(
            r#"{{ "library": {}, "variants": {{ "audience": [{{ "id": "exec", "label": "Executives" }}] }} }}"#,
            typeslides_registry::Registry::shared().newest_pins().to_json()
        )
        .into_bytes(),
    );
    files.insert(
        "variants/audience/exec.json".into(),
        br#"{ "values": { "slides/summary.tsx#default/Slide[\"summary\"]/TakeawayBand[\"band2\"]@frame.y": "16cm" } }"#
            .to_vec(),
    );
    files
}

#[test]
fn every_alias_becomes_its_component_and_design_and_builds_the_same_model() {
    let files = deck();
    let tree = evaluate(&files, ENTRY).expect("the deck evaluates").root;
    let migration = migrate_designs(&Registry::new(&PRESENTATION_COMPONENTS), &files, &tree)
        .expect("the migration");
    let rows: Vec<(&str, &str, &str)> = migration
        .migrated
        .iter()
        .map(|m| (m.alias.as_str(), m.component.as_str(), m.design.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("ChevronSteps", "ProcessSteps", "chevron"),
            ("TakeawayBand", "KeyMessage", "band"),
            ("TakeawayBand", "KeyMessage", "band"),
        ],
        "one row per JSX element"
    );
    assert_eq!(
        migration
            .rekeyed
            .iter()
            .map(|k| k.to.as_str())
            .collect::<Vec<_>>(),
        ["slides/summary.tsx#default/Slide[\"summary\"]/KeyMessage[\"band2\"]@frame.y"]
    );
    let out = applied(&files, &migration.edits);
    assert!(
        String::from_utf8_lossy(&out["variants/audience/exec.json"]).contains("KeyMessage"),
        "the variant file is rewritten in the same run"
    );
    let text = String::from_utf8(out[SUMMARY].clone()).expect("UTF-8");
    assert!(
        text.contains("<ProcessSteps design=\"chevron\" key={k}"),
        "{text}"
    );
    assert!(
        text.contains("<KeyMessage design=\"band\" key=\"band\""),
        "{text}"
    );
    assert!(
        text.contains("신규 고객이 성장을 이끈다</KeyMessage>"),
        "{text}"
    );
    assert!(
        !text.contains("ChevronSteps") && !text.contains("TakeawayBand"),
        "the aliases leave the imports: {text}"
    );
    assert!(
        text.contains("ProcessSteps, KeyMessage }") || text.contains("KeyMessage, ProcessSteps }"),
        "{text}"
    );
    let before = build(&files, ENTRY, None).expect("the deck builds");
    let after = build(&out, ENTRY, None).expect("the migrated deck builds");
    let (before_model, after_model) = (DeckModel::of(&before), DeckModel::of(&after));
    assert!(
        before_model.deck == after_model.deck,
        "the migrated deck is the same model"
    );
    // A deck without an alias has nothing to migrate.
    let tree = evaluate(&out, ENTRY).expect("the deck evaluates").root;
    let again = migrate_designs(&Registry::new(&PRESENTATION_COMPONENTS), &out, &tree)
        .expect("the migration");
    assert!(again.migrated.is_empty() && again.edits.is_empty());
}
