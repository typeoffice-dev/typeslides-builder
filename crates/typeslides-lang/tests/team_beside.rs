//! What a team library offers a deck that took nothing of it (`docs/design/component-model.md`,
//! library components and document components): its newest versions as a deck would hold them,
//! and the copy of one beside a deck's files.

use typecore_doc::Files;
use typecore_model::assets::DocumentFiles;
use typecore_registry::Diagnostic;
use typeslides_doc::{CONFIG, ENTRY, build, evaluate};
use typeslides_lang::{
    SampleDeck, TeamOffers, beside_team, needs_component_update, offered_files, takes_name,
    team_copy_edits, team_item_checks, team_raise_edits,
};
use typeslides_registry::Registry;

use super::team_library::{
    BEYOND, CONTRACT_V1, DESIGN_V1, MODULE_V1, NO_NAMES, apply, deck, quarterly, raised, team,
    text, with_design,
};

const INDEX: &str = "components/index.ts";

fn offers(team: Files) -> TeamOffers {
    TeamOffers::read(Registry::shared(), "acme".into(), team)
}

fn items(offers: &TeamOffers) -> Vec<(&str, u32)> {
    let items = offers.items().iter();
    items
        .map(|(item, version)| (item.as_str(), *version))
        .collect()
}

/// `team` with the file at `path` holding `text`.
fn with(mut team: Files, path: &str, text: &str) -> Files {
    team.insert(path.into(), text.as_bytes().to_vec());
    team
}

/// The library `team` with the design `boxed` a deck made for the library's `KpiTile`.
fn with_boxed() -> Files {
    let mut files = team();
    let raise = team_raise_edits(&with_design(), "acme", &files, "KpiTile/boxed", "Boxed.");
    apply(&mut files, &raise.expect("it is published").team);
    files
}

/// Every file of `beside`, as a deck that wrote them would hold them.
fn whole(beside: &dyn DocumentFiles) -> Files {
    let read = |path: &str| beside.read(path).expect("the file reads").to_vec();
    let paths = beside.paths();
    paths.map(|path| (path.to_owned(), read(path))).collect()
}

#[test]
fn a_library_offers_its_items_at_their_newest_versions() {
    let offered = offers(with_boxed());
    assert_eq!(items(&offered), [("Badge", 1), ("KpiTile/boxed", 1)]);
    let of = offered.components();
    assert_eq!(of.label("Badge"), Some("배지"));
    assert_eq!(of.design_label("KpiTile", "boxed"), Some("상자"));

    let offered = offers(raised(with_boxed()));
    assert_eq!(items(&offered), [("Badge", 2), ("KpiTile/boxed", 1)]);
    // What stands in the folder unpublished is somebody's work in progress.
    let half = with(team(), "components/Badge/component.json", "{ half");
    assert_eq!(items(&offers(half)), [("Badge", 1)]);
}

#[test]
fn a_library_is_offered_from_the_newest_files_of_its_items() {
    let every = raised(with_boxed());
    let every = with(
        every,
        "components/Badge/strings/en.ftl",
        "component = Badge\n",
    );
    // Nothing reads the texts of a component the library does not have.
    let every = with(
        every,
        "components/KpiTile/strings/ko.ftl",
        "component = x\n",
    );
    let every = with(every, "components/KpiTile/designs/boxed.ten.json", "{}");
    let read = offered_files(every.keys().map(String::as_str));
    assert_eq!(
        read,
        [
            "components/Badge/component.2.json",
            "components/Badge/designs/basic.2.json",
            "components/Badge/designs/basic.2.tsx",
            "components/Badge/strings/en.ftl",
            "components/KpiTile/designs/boxed.1.json",
            "components/KpiTile/designs/boxed.1.tsx",
        ]
    );
    let held = |path: &str| read.contains(&path);
    let newest: Files = every
        .clone()
        .into_iter()
        .filter(|(path, _)| held(path))
        .collect();
    let (whole, part) = (offers(every), offers(newest));
    assert_eq!(items(&whole), items(&part));
    assert_eq!(whole.components(), part.components());
    let copy = |of: &TeamOffers| {
        let copy = team_copy_edits(&deck(), "acme", of.files(), "Badge", 2);
        copy.expect("it is copied").edits
    };
    assert_eq!(copy(&whole), copy(&part));
}

#[test]
fn an_item_whose_records_break_a_rule_is_offered_nowhere() {
    let badge = |tag: &str, team: Files| {
        let contract = CONTRACT_V1.replace("Badge", tag);
        let design = DESIGN_V1.replace("Badge", tag);
        let team = with(
            team,
            &format!("components/{tag}/component.1.json"),
            &contract,
        );
        let team = with(
            team,
            &format!("components/{tag}/designs/basic.1.json"),
            &design,
        );
        let module = format!("components/{tag}/designs/basic.1.tsx");
        with(team, &module, MODULE_V1)
    };
    // Its own sound components stand beside each of these.
    let kept = [("Badge", 1), ("KpiTile/boxed", 1)];
    // A name of the library's own, one no tag has, and code in place of one.
    for tag in ["BarChart", "badge2", "Two words", "X = 1; const Y"] {
        assert_eq!(items(&offers(badge(tag, with_boxed()))), kept, "{tag}");
    }
    assert_eq!(
        items(&offers(badge("Seal", team()))),
        [("Badge", 1), ("Seal", 1)]
    );
    for name in NO_NAMES {
        let quoted = serde_json::Value::from(name).to_string();
        let contract = CONTRACT_V1
            .replace("Badge", "Seal")
            .replace("\"tone\"", &quoted);
        let seal = badge("Seal", with_boxed());
        let team = with(seal, "components/Seal/component.1.json", &contract);
        assert_eq!(items(&offers(team)), kept, "{name:?}");
    }
    // A design that imports what no copy of it brings.
    for (import, _) in BEYOND {
        let module = format!("{import}\n{MODULE_V1}");
        let seal = badge("Seal", with_boxed());
        let team = with(seal, "components/Seal/designs/basic.1.tsx", &module);
        assert_eq!(items(&offers(team)), kept, "{import}");
        let team = with(
            with_boxed(),
            "components/KpiTile/designs/boxed.1.tsx",
            &module,
        );
        assert_eq!(items(&offers(team)), kept[..1], "{import}");
    }
    // A record that does not read, and a design of a component there is none of.
    let seal = badge("Seal", with_boxed());
    let team = with(seal, "components/Seal/component.1.json", "{");
    assert_eq!(items(&offers(team)), kept);
    let design = DESIGN_V1.replace("Badge", "Nothing");
    let team = with(
        with_boxed(),
        "components/Nothing/designs/basic.1.json",
        &design,
    );
    let team = with(team, "components/Nothing/designs/basic.1.tsx", MODULE_V1);
    assert_eq!(items(&offers(team)), kept);
    // A design made for a library component that takes the name of one of its own.
    let shipped = Registry::shared().designs("KpiTile")[0].id;
    let own = DESIGN_V1
        .replace("Badge", "KpiTile")
        .replace("\"basic\"", &format!("{shipped:?}"));
    let path = format!("components/KpiTile/designs/{shipped}.1");
    let team = with(with_boxed(), &format!("{path}.json"), &own);
    assert_eq!(
        items(&offers(with(team, &format!("{path}.tsx"), MODULE_V1))),
        kept
    );
}

#[test]
fn a_deck_with_an_item_beside_it_is_the_deck_that_took_it() {
    let deck = deck();
    let offered = offers(with_boxed());
    for item in ["Badge", "KpiTile/boxed"] {
        let beside = beside_team(&deck, &offered, item).expect("nothing keeps it out");
        let mut took = deck.clone();
        let copy = team_copy_edits(&deck, "acme", offered.files(), item, 1).unwrap();
        apply(&mut took, &copy.edits);
        assert_eq!(whole(&beside), took, "{item}");
        let written: Vec<&String> = beside.own().keys().collect();
        let mut edited: Vec<&String> = copy.edits.iter().map(|edit| &edit.file).collect();
        edited.sort();
        assert_eq!(written, edited, "the edit writes no more");
    }
    // The call of the slide names the component the copy brings.
    let beside = beside_team(&deck, &offered, "Badge").unwrap();
    build(&whole(&beside), ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let none = beside_team(&deck, &offered, "Seal")
        .err()
        .expect("the library has none");
    assert!(
        !takes_name(&none) && !needs_component_update(&none),
        "{none}"
    );
}

#[test]
fn a_name_the_deck_has_is_not_taken_from_it() {
    let offered = offers(with_boxed());
    let refused = |deck: &Files, item: &str| {
        let refused = beside_team(deck, &offered, item).err().expect("refused");
        assert!(takes_name(&refused), "{refused}");
    };
    let held = |path: &str, text: &str| with(deck(), path, text);
    refused(
        &held("components/Badge/component.json", CONTRACT_V1),
        "Badge",
    );
    // One folder on a disk that tells the case of letters not apart.
    refused(
        &held("components/badge/component.json", CONTRACT_V1),
        "Badge",
    );
    refused(
        &held("components/KpiTile/designs/boxed.json", "{}"),
        "KpiTile/boxed",
    );
    refused(
        &held("components/KpiTile/designs/Boxed.tsx", ""),
        "KpiTile/boxed",
    );
    refused(
        &held(INDEX, "export function Badge() {\n  return null;\n}\n"),
        "Badge",
    );
    refused(
        &held(INDEX, "export { Badge } from \"./badge\";\n"),
        "Badge",
    );
    // The deck's copy of the item itself, which its author may have changed.
    let mut took = deck();
    let copy = team_copy_edits(&took, "acme", offered.files(), "Badge", 1).unwrap();
    apply(&mut took, &copy.edits);
    refused(&took, "Badge");

    let free = |deck: &Files, item: &str| {
        let beside = beside_team(deck, &offered, item).expect("the name is free");
        whole(&beside)
    };
    free(
        &held("components/KpiTile/designs/boxed2.json", "{}"),
        "KpiTile/boxed",
    );
    free(
        &held("components/Badges/component.json", CONTRACT_V1),
        "Badge",
    );
    // The line that names the tag is all that is left of a component taken away.
    let left = held(INDEX, "export const Badge = \"Badge\";\n");
    assert_eq!(text(&free(&left, "Badge"), INDEX), text(&left, INDEX));
}

#[test]
fn a_design_waits_for_the_version_of_its_component_it_takes() {
    // Two designs for a component the library has two versions of.
    let library =
        [("early", 1), ("late", 2)]
            .into_iter()
            .fold(team(), |library, (design, takes)| {
                let path = format!("components/KeyMessage/designs/{design}.1");
                let takes = format!("\"requiresContract\": {takes}");
                let record = DESIGN_V1
                    .replace("Badge", "KeyMessage")
                    .replace("basic", design)
                    .replace("\"requiresContract\": 1", &takes);
                let library = with(library, &format!("{path}.json"), &record);
                with(library, &format!("{path}.tsx"), MODULE_V1)
            });
    let offered = offers(library);
    let deck = with(deck(), CONFIG, "{ \"library\": { \"KeyMessage\": 1 } }\n");
    let refused = beside_team(&deck, &offered, "KeyMessage/late")
        .err()
        .expect("refused");
    assert!(needs_component_update(&refused), "{refused}");
    let updated = with(
        deck.clone(),
        CONFIG,
        "{ \"library\": { \"KeyMessage\": 2 } }\n",
    );
    assert!(beside_team(&updated, &offered, "KeyMessage/late").is_ok());

    // Named as the component, every design a call of it can be drawn through stands beside.
    let of = |deck: &Files| {
        let beside = beside_team(deck, &offered, "KeyMessage").expect("it has designs");
        let designs = beside.own().keys().filter(|path| path.ends_with(".json"));
        let designs =
            designs.filter_map(|path| path.strip_prefix("components/KeyMessage/designs/"));
        designs.map(str::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(of(&deck), ["early.json"]);
    assert_eq!(of(&updated), ["early.json", "late.json"]);
    let taken = with(updated, "components/KeyMessage/designs/early.json", "{}");
    assert_eq!(of(&taken), ["late.json"]);
    let beside = beside_team(&taken, &offered, "KeyMessage").unwrap();
    let config: serde_json::Value = serde_json::from_str(&text(&whole(&beside), CONFIG)).unwrap();
    assert_eq!(
        config["library"],
        serde_json::json!({
            "KeyMessage": 2,
            "KeyMessage/late": { "team": "acme", "version": 1 },
        })
    );
}

#[test]
fn the_designs_of_an_item_pass_the_checks_of_a_deck_s_own_or_are_told() {
    let deck = quarterly();
    let tree = evaluate(&deck, ENTRY).expect("the deck evaluates").root;
    let checks = |team: Files, item: &str| {
        let deck = SampleDeck {
            files: &deck,
            tree: &tree,
            fonts: None,
        };
        team_item_checks(Registry::shared(), &deck, &offers(team), item).expect("it is checked")
    };
    for (item, design) in [("Badge", "basic"), ("KpiTile/boxed", "boxed")] {
        let found = checks(with_boxed(), item);
        let [(id, found)] = &found[..] else {
            panic!("{found:?}");
        };
        assert_eq!(id, design);
        let errors: Vec<&Diagnostic> = found.iter().filter(|d| d.is_error()).collect();
        assert!(errors.is_empty(), "{item}: {errors:?}");
    }
    // One that does not end and one that throws.
    for module in [
        MODULE_V1.replace("  return (", "  for (;;) {}\n  return ("),
        MODULE_V1.replace("  return (", "  throw new Error(label);\n  return ("),
    ] {
        let team = with(team(), "components/Badge/designs/basic.1.tsx", &module);
        let found = checks(team, "Badge");
        assert!(found[0].1.iter().any(Diagnostic::is_error), "{module}");
    }
}
