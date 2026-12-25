//! What a plan says of a slide as the deck has it: the slide's key and the words of its title
//! placeholder, wherever the top of its shape tree holds it. And what the check of the plan says
//! of the slides that do not stand in its order, found again only when the deck's slides or the
//! plan change.

use std::path::Path;

use typecore_doc::Files;
use typecore_registry::{Code, Diagnostic};
use typeslides_doc::{
    DeckModel, ENTRY, PLAN, PlanMemo, build, check_plan, planned_as, read_folder, slide_title,
    title_shape,
};
use typeslides_registry::plan::Rhythm;

/// The quarterly deck's master and theme with the slides `slides`, written in the deck module.
fn deck(slides: &str) -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly");
    let mut files: Files = read_folder(&root)
        .expect("the quarterly deck reads")
        .into_iter()
        .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
        .collect();
    files.insert(
        ENTRY.into(),
        format!(
            "import {{ Br, P, Presentation, Shape, Slide, Title }} from \"@typeslides/components\";\n\
             import {{ CorporateMaster }} from \"./masters/corporate\";\n\n\
             export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    \
             <CorporateMaster />\n{slides}  </Presentation>\n);\n"
        )
        .into_bytes(),
    );
    files
}

#[test]
fn a_slide_is_planned_by_its_key_and_the_words_of_its_title_placeholder() {
    let mark = "<Shape key=\"mark\" geometry=\"rect\" frame={{ x: \"1cm\", y: \"1cm\", width: \"1cm\", height: \"1cm\" }} />";
    let slides = [
        format!(
            "    <Slide key=\"late\" layout=\"title-content\">{mark}<Title>다음<Br /> 분기</Title></Slide>\n"
        ),
        "    <Slide key=\"cover\" layout=\"title-content\"><Shape key=\"t\" placeholder={{ type: \"ctrTitle\" }}><P>표지</P><P>부제</P></Shape></Slide>\n"
            .to_string(),
        format!("    <Slide key=\"none\" layout=\"title-content\">{mark}</Slide>\n"),
    ]
    .concat();
    let built = build(&deck(&slides), ENTRY, None).expect("the deck builds");
    let deck = &DeckModel::of(&built).deck;
    let read: Vec<_> = deck
        .slides
        .iter()
        .map(|s| {
            let planned = planned_as(&s.key, &s.slide);
            assert_eq!(
                (planned.core_message.as_str(), planned.rhythm),
                ("", Rhythm::Dense)
            );
            (
                title_shape(&s.slide).map(|(at, _)| at),
                slide_title(&s.slide),
                planned.key,
                planned.title,
            )
        })
        .collect();
    let some = |text: &str| Some(text.to_string());
    assert_eq!(
        read,
        [
            (
                Some(1),
                some("다음\n 분기"),
                "late".into(),
                "다음 분기".into()
            ),
            (
                Some(0),
                some("표지\n부제"),
                "cover".into(),
                "표지 부제".into()
            ),
            (None, None, "none".into(), String::new()),
        ]
    );
}

/// The deck of the slides `shown`, each titled by its key, with a plan of the slides `listed`.
fn listed_and_shown(listed: &[&str], shown: &[&str]) -> Files {
    let slides: String = shown
        .iter()
        .map(|key| {
            format!(
                "    <Slide key=\"{key}\" layout=\"title-content\"><Title>{key}</Title></Slide>\n"
            )
        })
        .collect();
    let rows: Vec<String> = listed
        .iter()
        .map(|key| {
            format!("    {{ \"key\": \"{key}\", \"title\": \"{key}\", \"coreMessage\": \"\" }}")
        })
        .collect();
    let mut files = deck(&slides);
    files.insert(
        PLAN.into(),
        format!(
            "{{\n  \"audience\": \"\", \"purpose\": \"\", \"outcome\": \"\", \"coreMessage\": \"\",\n  \
             \"delivery\": \"presented\", \"readingMode\": \"balanced\",\n  \"slides\": [\n{}\n  ]\n}}\n",
            rows.join(",\n")
        )
        .into_bytes(),
    );
    files
}

/// Each finding's slide, the line of the plan it stands at, what it expects, and the key of the
/// slide element it names.
fn found(findings: &[Diagnostic]) -> Vec<(&str, u32, Vec<&str>, Option<&str>)> {
    findings
        .iter()
        .map(|d| {
            assert_eq!(d.code, Code::PlanSlideMissing, "{d:?}");
            (
                d.actual.as_deref().expect("a slide key"),
                d.source.as_ref().expect("a place in the plan").line,
                d.expected.iter().map(String::as_str).collect(),
                d.element.as_ref().and_then(|e| e.key.as_deref()),
            )
        })
        .collect()
}

#[test]
fn a_slide_that_stands_out_of_the_plans_order_is_told_with_the_slide_it_belongs_beside() {
    let mut memo = PlanMemo::default();
    let mut check = |listed: &[&str], shown: &[&str]| {
        let files = listed_and_shown(listed, shown);
        let built = build(&files, ENTRY, None).expect("the deck builds");
        let findings = check_plan(&files, &built).diagnostics;
        // The check kept between edits says what a check of its own says.
        assert_eq!(memo.check(&files, &built), findings);
        findings
    };
    let plan = ["a", "b", "c", "d"];
    assert_eq!(check(&plan, &["a", "b", "c", "d"]), []);
    // One slide moved is the only one told, at its row of the plan: `b` belongs before `c`.
    let moved = check(&plan, &["a", "c", "d", "b"]);
    assert_eq!(found(&moved), [("b", 6, vec!["c"], Some("b"))]);
    assert!(moved[0].message.contains("\"b\" (\"b\") before \"c\""));
    let first = check(&plan, &["d", "a", "b", "c"]);
    assert_eq!(found(&first), [("d", 8, vec!["c"], Some("d"))]);
    assert!(first[0].message.contains("after \"c\""));
    // Of two blocks that changed places one is told, each slide by one it stands wrong of.
    let blocks = check(&plan, &["c", "d", "a", "b"]);
    assert_eq!(
        found(&blocks),
        [
            ("a", 5, vec!["c"], Some("a")),
            ("b", 6, vec!["c"], Some("b")),
        ]
    );
    // A slide the deck lacks is told by the slides it has, and is out of no order.
    let lacks = check(&["a", "x", "b", "c", "d"], &["a", "b", "c", "d"]);
    assert_eq!(found(&lacks), [("x", 6, plan.to_vec(), None)]);
    let both = check(&["a", "x", "b", "c", "d"], &["d", "a", "b", "c"]);
    assert_eq!(
        found(&both),
        [
            ("x", 6, vec!["d", "a", "b", "c"], None),
            ("d", 9, vec!["c"], Some("d")),
        ]
    );
}

#[test]
fn a_slide_out_of_order_is_named_where_it_stands_once_its_deck_has_sections() {
    let mut files = listed_and_shown(&["a", "b", "c"], &["b", "c", "a"]);
    let mut memo = PlanMemo::default();
    let built = build(&files, ENTRY, None).expect("the deck builds");
    assert_eq!(found(&memo.check(&files, &built))[0].3, Some("a"));
    let made = memo.findings_made();
    memo.check(&files, &built);
    assert_eq!(memo.findings_made(), made, "nothing changed");

    // The slides stay as they are, each at another place in the tree of elements.
    let entry = String::from_utf8(files[ENTRY].clone()).expect("the deck module is text");
    let sectioned = entry
        .replace(
            "    <Slide key=\"b\"",
            "    <Section name=\"One\">\n    <Slide key=\"b\"",
        )
        .replace("  </Presentation>", "    </Section>\n  </Presentation>")
        .replace("Presentation, Shape,", "Presentation, Section, Shape,");
    assert_ne!(sectioned, entry);
    files.insert(ENTRY.into(), sectioned.into_bytes());
    let built = build(&files, ENTRY, None).expect("the deck builds");
    let findings = memo.check(&files, &built);
    assert_eq!(findings, check_plan(&files, &built).diagnostics);
    assert_eq!(findings[0].element, built.sites.units[2].element);
}
