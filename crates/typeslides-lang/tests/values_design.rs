//! A design made of the settings chosen over another (`docs/design/component-model.md`,
//! 「디자인 레코드」): the record it is, what a call of it draws, and what is refused.

use std::collections::BTreeMap;

use crate::previews::slide_xml;
use crate::swap_edits::{SUMMARY, deck_with_components, replaced, tree};
use typecore_doc::Files;
use typecore_lang::QueryError;
use typecore_registry::Prop;
use typeslides_doc::{DeckModel, ENTRY, build};
use typeslides_lang::{
    DesignRecord, ValuesDesign, deck_design_diagnostics, design_id_free, values_design,
};
use typeslides_registry::contract::DeckComponents;
use typeslides_registry::{Pins, Registry};

type Settings = BTreeMap<String, Prop>;

fn settings<const N: usize>(stated: [(&str, Prop); N]) -> Settings {
    let owned = stated.map(|(setting, value)| (setting.to_string(), value));
    BTreeMap::from(owned)
}

fn points(size: &str) -> Prop {
    Prop::String(size.to_string())
}

fn made(
    files: &Files,
    component: &str,
    design: &str,
    settings: &Settings,
    id: &str,
) -> Result<DesignRecord, QueryError> {
    let registry = Registry::shared();
    let components = DeckComponents::of_files(registry, files);
    values_design(
        registry,
        &components,
        &Pins::of_files(files),
        &ValuesDesign {
            component,
            design,
            settings,
            id,
            label: "차분하게",
        },
    )
}

/// The XML of the summary slide with `call` on it.
fn summary_with(files: &Files, call: &str) -> String {
    let files = replaced(
        files.clone(),
        SUMMARY,
        "import { BulletList,",
        "import { BulletList, KeyMessage,",
    );
    let files = replaced(
        files,
        SUMMARY,
        "      <DateTime key=\"date\" />",
        &format!("      {call}\n      <DateTime key=\"date\" />"),
    );
    let built = build(&files, ENTRY, None).expect("the deck builds");
    let slides = DeckModel::of(&built).deck.slides.len();
    (0..slides)
        .map(|at| slide_xml(&built, at))
        .find(|xml| xml.contains("한 줄로"))
        .expect("the slide of the call")
}

#[test]
fn a_design_of_chosen_settings_rests_on_what_draws_with_the_values_under_them() {
    let files = deck_with_components();
    // The library's `subtle` states the fill and the colour of `band`, which draws. The colour is
    // left to the component, the fill stays, the size is new.
    let chosen = settings([("size", points("24pt")), ("color", Prop::Null)]);
    let record = made(&files, "KeyMessage", "subtle", &chosen, "calm").expect("the record");
    assert_eq!(record.file, "components/KeyMessage/designs/calm.json");
    assert_eq!(
        record.text,
        r#"{
  "component": "KeyMessage",
  "id": "calm",
  "version": 1,
  "label": "차분하게",
  "form": {
    "values": {
      "base": "band",
      "values": {
        "fill": {
          "scheme": "bg2"
        },
        "size": "24pt"
      }
    }
  },
  "requiresContract": 1
}
"#
    );
    // The deck takes the record, whose design conforms, and a call of it draws what a call that
    // states the same draws.
    let mut held = files.clone();
    held.insert(record.file, record.text.into_bytes());
    let registry = Registry::shared();
    let components = DeckComponents::of_files(registry, &held);
    assert_eq!(components.findings(), &[]);
    assert_eq!(
        components.design_label("KeyMessage", "calm"),
        Some("차분하게")
    );
    let found = deck_design_diagnostics(registry, &held, &tree(&held), None, "KeyMessage", "calm");
    assert_eq!(found, []);
    let call = |stated: &str| {
        format!(
            "<KeyMessage key=\"takeaway\" {stated} frame={{{{ x: \"2cm\", y: \"14cm\", width: \"20cm\", height: \"2cm\" }}}}>한 줄로</KeyMessage>"
        )
    };
    assert_eq!(
        summary_with(&held, &call("design=\"calm\"")),
        summary_with(
            &held,
            &call("design=\"band\" fill={{ scheme: \"bg2\" }} size=\"24pt\"")
        )
    );
}

#[test]
fn a_design_of_the_deck_and_a_component_of_the_deck_take_designs_of_their_own() {
    let files = deck_with_components();
    // `boxed` is a tree design of the deck: the new one names it.
    let chosen = settings([("valueSize", points("30pt"))]);
    let record = made(&files, "KpiTile", "boxed", &chosen, "boxedSmall").expect("the record");
    assert!(
        record.text.contains("\"base\": \"boxed\""),
        "{}",
        record.text
    );
    // A whole number is written as one, and the least contract version with the settings is
    // the one the record takes.
    let chosen = settings([
        ("doughnut", Prop::Bool(true)),
        ("holeSize", Prop::Number(60.0)),
    ]);
    let record = made(&files, "PieChart", "basic", &chosen, "ring").expect("the record");
    assert!(
        record.text.contains("\"holeSize\": 60\n"),
        "{}",
        record.text
    );
    assert!(
        record.text.contains("\"requiresContract\": 1\n"),
        "{}",
        record.text
    );
    let chosen = settings([("descr", points("몫"))]);
    let record = made(&files, "PieChart", "basic", &chosen, "told").expect("the record");
    assert!(
        record.text.contains("\"requiresContract\": 2\n"),
        "{}",
        record.text
    );
}

#[test]
fn a_design_without_a_value_or_an_id_of_its_own_is_refused() {
    let files = deck_with_components();
    let registry = Registry::shared();
    let components = DeckComponents::of_files(registry, &files);
    let size = settings([("valueSize", points("30pt"))]);
    let refused = |component: &str, design: &str, settings: &Settings, id: &str| {
        made(&files, component, design, settings, id)
            .expect_err("refused")
            .to_string()
    };
    // The library's designs, the deck's, and an id that differs from one in letter case alone.
    for id in ["headline", "boxed", "Boxed"] {
        assert!(!design_id_free(registry, &components, "KpiTile", id));
        let why = refused("KpiTile", "basic", &size, id);
        assert!(why.contains("an id of its own"), "{why}");
    }
    assert!(design_id_free(registry, &components, "KpiTile", "큰숫자"));
    assert!(made(&files, "KpiTile", "basic", &size, "큰숫자").is_ok());
    let why = refused("KpiTile", "basic", &size, "two words");
    assert!(why.contains("not a design name"), "{why}");
    let why = refused(
        "KpiTile",
        "basic",
        &settings([("size", points("30pt"))]),
        "small",
    );
    assert!(why.contains("no setting size"), "{why}");
    let none = settings([("valueSize", Prop::Null)]);
    let why = refused("KpiTile", "basic", &none, "small");
    assert!(why.contains("no value"), "{why}");
    refused("KpiTile", "nowhere", &size, "small");
    refused("Nowhere", "basic", &size, "small");
}
