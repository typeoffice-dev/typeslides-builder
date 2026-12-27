//! Pattern application on a real deck (`docs/design/deck-inputs.md`, 「패턴 적용」): the
//! quarterly deck's results slide, a title over two paragraphs, reads as its units, the
//! library's slide patterns that take them come back placed on the deck's layouts, and the
//! best one's mapping fills the slide into a call the deck builds.

use crate::common;
use crate::swap_edits::{SUMMARY, path_of};

use std::collections::BTreeMap;
use std::path::Path;
use typeslides_lang::SLIDES_LANG;

use typecore_doc::{Built, Files};
use typecore_lang::ast::lower;
use typeslides_doc::{DeckModel, ENTRY, read_folder};
use typeslides_lang::{
    FillRequest, PatternCandidate, UnitChoice, UnitKind, UnitTo, built, describe_deck,
    pattern_candidates, pattern_fill, patterns_by_name, run, slide_content_units,
};
use typeslides_registry::Registry;
use typeslides_registry::contract::{Level, RoleKind, SampleSpec};

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

/// The quarterly deck of `files` with a slide layout for a picture beside its one of a title and
/// contents.
fn with_a_picture_layout(mut files: Files) -> Files {
    let module = "masters/corporate.tsx";
    let master = String::from_utf8(files[module].clone()).expect("UTF-8");
    let picture = r#"      <Layout id="picture" name="그림" type="picTx">
        <Shape key="title" placeholder={{ type: "title" }} />
        <Shape key="picture" placeholder={{ type: "pic", idx: 1 }}
               frame={{ x: "1.27cm", y: "4.45cm", width: "15.4cm", height: "12.6cm" }} />
      </Layout>
    </Master>"#;
    assert_eq!(master.matches("    </Master>").count(), 1, "{master}");
    let master = master.replace("    </Master>", picture);
    files.insert(module.into(), master.into_bytes());
    files
}

/// The path of the results slide's element, as the build of `deck` recorded it.
fn results(deck: &Built) -> String {
    let slides = &DeckModel::of(deck).deck.slides;
    let index = slides.iter().position(|s| s.key == "results");
    let site = &deck.sites.units[index.expect("the results slide")];
    let element = site.element.as_ref().expect("the slide's element");
    element.path.to_string()
}

#[test]
fn the_library_slide_patterns_take_the_results_slide_and_the_best_fills_it() {
    let files = quarterly();
    let (deck, tree) = built(run(&files, ENTRY, None)).expect("the deck builds");
    let slide = results(&deck);
    let units = slide_content_units(&files, &tree, &slide).expect("the units");
    let kinds: Vec<UnitKind> = units.iter().map(|u| u.kind).collect();
    assert_eq!(
        kinds,
        [UnitKind::Title, UnitKind::TextItem, UnitKind::TextItem],
        "{units:#?}"
    );

    let registry = Registry::shared();
    let context = describe_deck(&deck, &tree, &files, None);
    let found = pattern_candidates(registry, &files, &deck, &tree, &context, &slide)
        .expect("the candidates");
    assert!(
        !found.is_empty(),
        "the library's slide patterns take the slide"
    );
    for c in &found {
        let contract = registry.contract(&c.pattern).expect("a library contract");
        assert_eq!(contract.level, Level::Slide, "{c:#?}");
    }
    let best = &found[0];
    assert_eq!(best.moved, units.len(), "{found:#?}");
    assert!(
        best.layout.is_some(),
        "placed on a layout of the deck: {best:#?}"
    );
    // The patterns a required role of which nothing on the slide fills are left out.
    assert!(
        found
            .iter()
            .all(|c| c.pattern != "QuoteSlide" && c.pattern != "ChartCommentary"),
        "{found:#?}"
    );

    let fill = pattern_fill(
        registry,
        &files,
        &deck,
        &tree,
        &FillRequest {
            slide: slide.clone(),
            pattern: best.pattern.clone(),
            design: Some(best.design.clone()),
            units: best.mapping.clone(),
        },
        &SampleSpec::default(),
    )
    .expect("the best candidate's mapping fills the slide");
    assert_eq!(Some(&fill.layout), best.layout.as_ref());
    let edits = lower(&SLIDES_LANG, &files, Some(&tree), &fill.edits).expect("the edits lower");
    let after = common::applied(&files, &edits);
    built(run(&after, ENTRY, None)).expect("the filled deck builds");
}

#[test]
fn a_pattern_chosen_by_name_holds_its_sample_where_no_unit_fills_a_required_role() {
    let files = with_a_picture_layout(quarterly());
    let (deck, tree) = built(run(&files, ENTRY, None)).expect("the deck builds");
    let slide = results(&deck);
    let units = slide_content_units(&files, &tree, &slide).expect("the units");
    let title = units.iter().find(|u| u.kind == UnitKind::Title);
    let title = title.expect("the slide's title").element.clone();
    let filled = |files: &Files, pattern: &str| {
        let request = FillRequest {
            slide: slide.clone(),
            pattern: pattern.into(),
            design: None,
            units: vec![UnitChoice {
                element: title.clone(),
                path: Vec::new(),
                to: UnitTo::Role {
                    role: "title".into(),
                },
            }],
        };
        let example = SampleSpec {
            texts: BTreeMap::from([("alt".to_string(), "What the picture shows".to_string())]),
            ..SampleSpec::default()
        };
        pattern_fill(Registry::shared(), files, &deck, &tree, &request, &example)
    };
    let written = |pattern: &str| {
        let fill = filled(&files, pattern).unwrap_or_else(|e| panic!("{pattern}: {e}"));
        let edits = lower(&SLIDES_LANG, &files, Some(&tree), &fill.edits).expect("the edits lower");
        let after = common::applied(&files, &edits);
        built(run(&after, ENTRY, None)).unwrap_or_else(|e| panic!("{pattern}: {e:?}"));
        let text = String::from_utf8(after["slides/results.tsx"].clone()).expect("UTF-8");
        (fill.sampled, text)
    };
    // An optional role stays empty and is not named.
    let (sampled, text) = written("SectionBreak");
    assert!(sampled.is_empty(), "{sampled:?}");
    assert!(!text.contains("subtitle"), "{text}");
    let (sampled, text) = written("ChartCommentary");
    assert_eq!(sampled, ["chart", "points"], "{text}");
    let (sampled, text) = written("PictureCaption");
    assert_eq!(sampled, ["picture", "alt"]);
    assert!(text.contains("alt=\"What the picture shows\""), "{text}");

    // A deck that holds no picture has none for a picture role.
    let bare = files.iter().filter(|(path, _)| !path.ends_with(".png"));
    let bare: Files = bare
        .map(|(path, file)| (path.clone(), file.clone()))
        .collect();
    let refused = filled(&bare, "PictureCaption").expect_err("no picture in the deck");
    assert!(
        refused.to_string().contains("requires the role picture"),
        "{refused}"
    );
}

/// An element that stands at a place of the slide goes into a pattern as an item its design lays
/// out, which states no place of its own.
#[test]
fn an_element_goes_into_a_pattern_without_its_place_on_the_slide() {
    let files = quarterly();
    let (deck, tree) = built(run(&files, ENTRY, None)).expect("the deck builds");
    let registry = Registry::shared();
    let context = describe_deck(&deck, &tree, &files, None);
    let patterns: Vec<_> = registry
        .contracts()
        .filter(|c| c.level == Level::Slide)
        .filter(|c| c.roles.iter().any(|r| r.kind == RoleKind::Component))
        .map(|c| c.id)
        .collect();
    assert!(
        !patterns.is_empty(),
        "the library has patterns of an element"
    );
    let slides = [
        ("charts", "<BarChart"),
        ("media", "<Picture"),
        ("motion", "<Picture"),
    ];
    for (key, tag) in slides {
        let module = format!("slides/{key}.tsx");
        let slide = path_of(&tree, "Slide", key);
        let named = patterns_by_name(registry, &files, &deck, &tree, &context, &slide);
        let named = named.expect("the patterns of the slide");
        for candidate in named.iter().filter(|c| patterns.contains(&&*c.pattern)) {
            let id = format!(
                "{key} as {} drawn by {}",
                candidate.pattern, candidate.design
            );
            let request = FillRequest {
                slide: slide.clone(),
                pattern: candidate.pattern.clone(),
                design: Some(candidate.design.clone()),
                units: candidate.mapping.clone(),
            };
            let sample = SampleSpec::default();
            let fill = pattern_fill(registry, &files, &deck, &tree, &request, &sample);
            let fill = fill.unwrap_or_else(|e| panic!("{id}: {e}"));
            let edits = lower(&SLIDES_LANG, &files, Some(&tree), &fill.edits).expect("they lower");
            let after = common::applied(&files, &edits);
            let text = String::from_utf8(after[&module].clone()).expect("UTF-8");
            let call = text.split(&format!("<{}", candidate.pattern)).nth(1);
            let call =
                call.and_then(|rest| rest.split(&format!("</{}>", candidate.pattern)).next());
            let call = call.unwrap_or_else(|| panic!("{id}: {text}"));
            assert!(
                call.contains(tag) && call.contains("descr="),
                "{id}: {text}"
            );
            assert!(!call.contains("frame="), "{id}: {text}");
            built(run(&after, ENTRY, None)).unwrap_or_else(|e| panic!("{id}: {e:?}\n{text}"));
        }
    }
}

/// What names an element that a pattern draws anew leaves the slide with it, so that the slide
/// builds: its effects, the click on it that starts another one, the hold of a connector.
#[test]
fn nothing_of_the_slide_names_an_element_a_pattern_took_the_words_of() {
    let mut files = quarterly();
    let module = "slides/motion.tsx";
    let source = String::from_utf8(files[module].clone()).expect("UTF-8");
    let held = r#"<Kept effect={{ cTn: { presetClass: "entr", presetId: 3, presetSubtype: 10, fill: "hold", stCondLst: { cond: { delay: 0 } }, childTnLst: { set: { cBhvr: { cTn: { dur: 1, fill: "hold" }, tgtEl: { spTgt: { spid: "KEY" } }, attrNameLst: { attrName: ["style.visibility"] } }, to: { strVal: { val: "visible" } } } } } }} />"#;
    let added = [
        ("  Animate,\n", "  Animate,\n  Connector,\n".to_string()),
        (
            "      <Animate>\n",
            r#"      <Connector key="line" frame={{ x: "9cm", y: "6cm", width: "1cm", height: "0cm" }} geometry="straightConnector1" from={{ shape: "title", site: 3 }} to={{ shape: "box", site: 1 }} />
      <Animate>
"#
            .to_string(),
        ),
        (
            "      </Animate>\n",
            format!(
                "        <Zoom target=\"box\" trigger=\"title\" />\n        {}\n        {}\n      </Animate>\n",
                held.replace("KEY", "title"),
                held.replace("KEY", "box")
            ),
        ),
    ];
    let source = added.iter().fold(source, |source, (from, to)| {
        assert_eq!(source.matches(from).count(), 1, "{source}");
        source.replace(from, to)
    });
    // An effect kept as imported stands in an imported module.
    let source = format!(
        "// typecore: imported\nimport {{ Kept }} from \"@typeslides/components/preserved\";\n{source}"
    );
    files.insert(module.into(), source.into_bytes());
    let (deck, tree) = built(run(&files, ENTRY, None)).expect("the deck builds");
    let slide = path_of(&tree, "Slide", "motion");
    let registry = Registry::shared();
    let context = describe_deck(&deck, &tree, &files, None);
    let named = patterns_by_name(registry, &files, &deck, &tree, &context, &slide);
    let named = named.expect("the patterns of the slide");
    let title = |candidate: &PatternCandidate| {
        let mut roles = candidate.mapping.iter().map(|u| &u.to);
        roles.any(|to| matches!(to, UnitTo::Role { role } if role == "title"))
    };
    let mut filled = 0;
    for candidate in named.iter().filter(|c| c.layout.is_some() && title(c)) {
        let id = format!("{} drawn by {}", candidate.pattern, candidate.design);
        let request = FillRequest {
            slide: slide.clone(),
            pattern: candidate.pattern.clone(),
            design: Some(candidate.design.clone()),
            units: candidate.mapping.clone(),
        };
        let fill = pattern_fill(
            registry,
            &files,
            &deck,
            &tree,
            &request,
            &SampleSpec::default(),
        );
        let fill = fill.unwrap_or_else(|e| panic!("{id}: {e}"));
        let edits = lower(&SLIDES_LANG, &files, Some(&tree), &fill.edits).expect("they lower");
        let after = common::applied(&files, &edits);
        let text = String::from_utf8(after[module].clone()).expect("UTF-8");
        assert!(!text.contains(r#""title""#), "{id}: {text}");
        assert!(text.contains(r#"spid: "box""#), "{id}: {text}");
        // The slide's own zoom of the box, and the one the title's click started.
        let zooms = text.matches(r#"<Zoom target="box" />"#).count();
        assert_eq!(zooms, 2, "{id}: {text}");
        // That one plays after the slide's own effects.
        let started = text.rfind(r#"<Zoom target="box" />"#);
        assert!(started > text.find(r#"spid: "box""#), "{id}: {text}");
        assert!(
            text.contains(r#"geometry="straightConnector1" to={{ shape: "box", site: 1 }}"#),
            "{id}: {text}"
        );
        built(run(&after, ENTRY, None)).unwrap_or_else(|e| panic!("{id}: {e:?}\n{text}"));
        filled += 1;
    }
    assert!(filled > 0, "patterns take the slide's title");
}

#[test]
fn a_table_goes_into_a_table_pattern_with_its_rows_and_the_widths_of_its_columns() {
    let files = quarterly();
    let (deck, tree) = built(run(&files, ENTRY, None)).expect("the deck builds");
    let slide = path_of(&tree, "Slide", "summary");
    let units = slide_content_units(&files, &tree, &slide).expect("the units");
    let tables: Vec<_> = units.iter().filter(|u| u.kind == UnitKind::Table).collect();
    let [table] = tables[..] else {
        panic!("the slide holds one table: {units:#?}");
    };
    let title = units.iter().find(|u| u.kind == UnitKind::Title);
    let registry = Registry::shared();
    let chosen = |element: &str, role: &str| UnitChoice {
        element: element.into(),
        path: Vec::new(),
        to: UnitTo::Role { role: role.into() },
    };
    let filled = |pattern: &str, units: Vec<UnitChoice>| {
        let request = FillRequest {
            slide: slide.clone(),
            pattern: pattern.into(),
            design: None,
            units,
        };
        let sample = SampleSpec::default();
        pattern_fill(registry, &files, &deck, &tree, &request, &sample)
    };
    let title = chosen(&title.expect("the slide's title").element, "title");
    let rows = chosen(&table.element, "table");
    let mut patterns = 0;
    for pattern in registry.contracts().filter(|c| c.level == Level::Slide) {
        if !pattern.roles.iter().any(|r| r.kind == RoleKind::Table) {
            continue;
        }
        patterns += 1;
        let id = pattern.id;
        let fill = filled(id, vec![title.clone(), rows.clone()]);
        let fill = fill.unwrap_or_else(|e| panic!("{id}: {e}"));
        assert!(fill.sampled.is_empty(), "{id}: {:?}", fill.sampled);
        let edits = lower(&SLIDES_LANG, &files, Some(&tree), &fill.edits).expect("the edits lower");
        let after = common::applied(&files, &edits);
        let text = String::from_utf8(after[SUMMARY].clone()).expect("UTF-8");
        assert!(!text.contains("<DataTable"), "{id}: {text}");
        for kept in [
            "columns={[\"6cm\", \"6cm\", \"6cm\"]}",
            "[{ text: \"제품 A\", rowSpan: 2 }, \"12\", \"15\"],",
        ] {
            assert_eq!(text.matches(kept).count(), 1, "{id}: {text}");
        }
        built(run(&after, ENTRY, None)).unwrap_or_else(|e| panic!("{id}: {e:?}"));
    }
    assert!(patterns > 0, "the library has patterns of a table");

    let twice = filled("TableComparison", vec![title, rows.clone(), rows]);
    let refused = twice.expect_err("a role of a table takes one");
    assert!(refused.to_string().contains("takes one table"), "{refused}");
}
