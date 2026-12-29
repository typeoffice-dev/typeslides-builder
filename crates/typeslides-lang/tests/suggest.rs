//! The cleanup items of an imported deck (`docs/design/deck-inputs.md`, 「가져오기 정리 항목」):
//! a deck exported and imported back, its slide's module still marked, gives each kind of item
//! with edits that apply, and a second query of the same deck finds no slide again.

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;
use typeslides_lang::SLIDES_LANG;

use typecore_doc::Files;
use typecore_doc::Tier;
use typecore_lang::ast::{AstEdit, lower};
use typecore_registry::IMPORT_MARKER;
use typeslides_doc::{
    ENTRY, ImportOptions, import_pptx_with_options, read_folder, same_deck, write_pptx,
};
use typeslides_lang::{
    BuildSources, Equality, SuggestOptions, Suggestion, SuggestionCache, SuggestionKind, built, run,
};

/// The example master's deck with one slide: two shapes of one form but for their fill, whose
/// tops differ by 0.05cm, the first filled with a theme color (`dk2` and `accent1`) written as
/// hex, each with a paragraph stating the alignment it inherits and a run its language; and a
/// shape whose style matrix reference no convenience writes, which keeps the module marked.
fn deck() -> Files {
    let shape = |key: &str, fill: &str, x: &str, y: &str, text: &str| {
        format!(
            "      <Shape key=\"{key}\" geometry=\"rect\" fill=\"{fill}\" frame={{{{ x: \"{x}\", y: \"{y}\", width: \"8cm\", height: \"2cm\" }}}}><P align=\"left\"><R lang=\"en-US\">{text}</R></P></Shape>\n"
        )
    };
    deck_of(
        "P, R, Shape",
        &format!(
            "{}{}",
            shape("left", "#1F4E79", "2cm", "5cm", "Left"),
            shape("right", "#C00000", "11cm", "5.05cm", "Right")
        ),
    )
}

/// The example master's deck with one slide that holds `entries`, written with `tags`, and the
/// shape that keeps the module marked.
fn deck_of(tags: &str, entries: &str) -> Files {
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/components");
    let mut files: Files = read_folder(&package.join("catalog/examples/_shared"))
        .expect("the master")
        .into_iter()
        .map(|(path, bytes)| (format!("_shared/{path}"), bytes))
        .collect();
    let mut tags: BTreeSet<&str> = tags.split(", ").collect();
    tags.extend(["Presentation", "Shape", "Slide"]);
    let tags: Vec<&str> = tags.into_iter().collect();
    let entry = format!(
        "import {{ {} }} from \"@typeslides/components\";\nimport {{ ExampleMaster }} from \"./_shared/master\";\n\nexport default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <ExampleMaster />\n    <Slide layout=\"blank\" key=\"only\">\n{entries}      <Shape key=\"styled\" geometry=\"rect\" frame={{{{ x: \"2cm\", y: \"12cm\", width: \"4cm\", height: \"2cm\" }}}} style={{{{ lnRef: {{ idx: 2, schemeClr: {{ val: \"accent1\" }} }}, fillRef: {{ idx: 1, schemeClr: {{ val: \"accent1\" }} }}, effectRef: {{ idx: 0, schemeClr: {{ val: \"accent1\" }} }}, fontRef: {{ idx: \"minor\", schemeClr: {{ val: \"lt1\" }} }} }}}} />\n    </Slide>\n  </Presentation>\n);\n",
        tags.join(", ")
    );
    files.insert(ENTRY.into(), entry.into_bytes());
    files
}

/// The deck exported and imported back in the default form.
fn imported() -> Files {
    imported_from(&deck())
}

fn imported_from(deck: &Files) -> Files {
    let (exported, _) = built(run(deck, ENTRY, None)).expect("the deck builds");
    let pptx = write_pptx(&exported).expect("the deck exports").bytes;
    import_pptx_with_options(&pptx, &ImportOptions::default())
        .expect("the PPTX imports")
        .files
}

fn of(items: &[Suggestion], kind: SuggestionKind) -> Vec<&Suggestion> {
    items.iter().filter(|s| s.kind == kind).collect()
}

#[test]
fn an_imported_slide_gives_each_kind_of_cleanup_item_with_edits_that_apply() {
    let files = imported();
    let slide = files
        .iter()
        .find(|(p, _)| p.starts_with("slides/"))
        .map(|(_, b)| String::from_utf8(b.clone()).unwrap())
        .expect("a slide module");
    assert!(
        slide.starts_with(IMPORT_MARKER),
        "the slide keeps residue, so its module stays marked:\n{slide}"
    );
    let (built_deck, tree) = built(run(&files, ENTRY, None)).expect("the import builds");
    let src = BuildSources {
        files: &files,
        built: &built_deck,
        tree: &tree,
    };
    let mut cache = SuggestionCache::default();
    let items = cache.suggestions(&src, &SuggestOptions::default());

    let layout = of(&items, SuggestionKind::Layout);
    let [run_item] = layout.as_slice() else {
        panic!("one near run: {items:#?}")
    };
    assert_eq!(run_item.elements, ["left", "right"]);
    assert_eq!(run_item.equality, None);
    assert_eq!(run_item.moved.as_deref(), Some("0.05cm"), "{run_item:#?}");

    let component = of(&items, SuggestionKind::Component);
    let [form] = component.as_slice() else {
        panic!("one form: {items:#?}")
    };
    assert_eq!(form.elements, ["left", "right"]);
    assert_eq!(form.equality, Some(Equality::A));
    // The fill they differ in is a prop of the component.
    assert!(
        form.edits.iter().any(|e| matches!(e,
            AstEdit::MakeComponent { params, .. } if params.iter().any(|p| p.name == "fill"))),
        "{form:#?}"
    );

    let colour = of(&items, SuggestionKind::ThemeColour);
    assert!(
        colour
            .iter()
            .any(|s| s.elements.contains(&"left".to_string())),
        "{items:#?}"
    );
    // The runs' language, and the stated alignment.
    for kind in [SuggestionKind::Normalise, SuggestionKind::Inherit] {
        let found = of(&items, kind);
        let [item] = found.as_slice() else {
            panic!("one {kind:?}: {items:#?}")
        };
        assert_eq!(item.elements, ["left", "right"], "{item:#?}");
    }
    // Each item applied alone gives a deck that builds; a layout item places its run in a `Box`
    // and a theme colour item names the slot.
    for item in &items {
        let lowered = lower(&SLIDES_LANG, &files, Some(&tree), &item.edits)
            .unwrap_or_else(|e| panic!("{:?} lowers: {e}", item.kind));
        let after = common::applied(&files, &lowered);
        let (edited, _) = built(run(&after, ENTRY, None))
            .unwrap_or_else(|e| panic!("{:?} applied builds: {e}", item.kind));
        let module = |files: &Files| {
            files
                .iter()
                .filter(|(p, _)| p.starts_with("slides/"))
                .map(|(_, b)| String::from_utf8(b.clone()).unwrap())
                .collect::<String>()
        };
        match item.kind {
            SuggestionKind::Layout => {
                assert!(module(&after).contains("<Box"), "{}", module(&after))
            }
            SuggestionKind::ThemeColour => {
                assert!(
                    module(&after).contains("fill={{ scheme: "),
                    "{}",
                    module(&after)
                )
            }
            _ => {}
        }
        // A component item builds the deck it was asked of.
        if item.kind == SuggestionKind::Component {
            assert!(
                same_deck(&built_deck, &edited, &Tier::Package).is_ok(),
                "{}",
                module(&after)
            );
        }
    }

    // Asked again, the deck's slides are taken from the cache.
    let again = cache.suggestions(&src, &SuggestOptions::default());
    assert_eq!(again, items);
    assert_eq!(cache.found(), 1, "one slide, found once");
}

#[test]
fn an_item_applied_is_offered_no_more_though_the_slide_draws_the_same() {
    let files = imported();
    let (built_deck, tree) = built(run(&files, ENTRY, None)).expect("the import builds");
    let mut cache = SuggestionCache::default();
    let mut found = |files: &Files, built: &_, tree: &_| {
        let src = BuildSources { files, built, tree };
        cache.suggestions(&src, &SuggestOptions::default())
    };
    let items = found(&files, &built_deck, &tree);
    let component = of(&items, SuggestionKind::Component);
    let [form] = component.as_slice() else {
        panic!("one form: {items:#?}")
    };
    let lowered = lower(&SLIDES_LANG, &files, Some(&tree), &form.edits).expect("it lowers");
    let after = common::applied(&files, &lowered);
    let (edited, edited_tree) = built(run(&after, ENTRY, None)).expect("the edited deck builds");
    assert_eq!(
        built_deck.parts.hash_at(0),
        edited.parts.hash_at(0),
        "the slide draws what it drew"
    );
    // The component draws both from one source, which an edit made for either would change.
    let items = found(&after, &edited, &edited_tree);
    assert!(items.is_empty(), "{items:#?}");
}

/// The deck of one slide that holds `entries`, its module marked as an import's and starting with
/// `head`, and the items it gives.
fn marked(tags: &str, head: &str, entries: &str) -> (Files, Vec<Suggestion>) {
    let mut files = deck_of(tags, entries);
    let entry = String::from_utf8(files[ENTRY].clone()).expect("a module is text");
    let (imports, deck) = entry
        .split_once("export default")
        .expect("a deck is exported");
    let entry = format!("{IMPORT_MARKER}\n{imports}{head}\nexport default{deck}");
    files.insert(ENTRY.into(), entry.into_bytes());
    let items = items_of(&files);
    (files, items)
}

fn items_of(files: &Files) -> Vec<Suggestion> {
    let (built, tree) = built(run(files, ENTRY, None)).expect("the deck builds");
    let src = BuildSources {
        files,
        built: &built,
        tree: &tree,
    };
    SuggestionCache::default().suggestions(&src, &SuggestOptions::default())
}

/// The files `item` leaves of `files`.
fn with_item(files: &Files, item: &Suggestion) -> Files {
    let (_, tree) = built(run(files, ENTRY, None)).expect("the deck builds");
    let lowered = lower(&SLIDES_LANG, files, Some(&tree), &item.edits)
        .unwrap_or_else(|e| panic!("{:?} lowers: {e}", item.kind));
    common::applied(files, &lowered)
}

#[test]
fn what_a_component_or_a_map_draws_is_no_candidate() {
    let shape = |key: &str, x: &str| {
        format!(
            "<Shape key={key} geometry=\"rect\" fill=\"#1F4E79\" frame={{{{ x: {x}, y: \"5cm\", width: \"8cm\", height: \"2cm\" }}}}><P align=\"left\"><R lang=\"en-US\">Step</R></P></Shape>"
        )
    };
    let written = format!(
        "{}{}",
        shape("\"a\"", "\"2cm\""),
        shape("\"b\"", "\"11cm\"")
    );
    let mapped = format!(
        "{{[[\"a\", \"2cm\"], [\"b\", \"11cm\"]].map(([key, x]) => ({}))}}",
        shape("{key}", "x")
    );
    let step = format!(
        "function Step({{ id, x }}) {{ return ({}); }}",
        shape("{id}", "x")
    );
    let called = "<Step id=\"a\" x=\"2cm\" /><Step id=\"b\" x=\"11cm\" />";
    let held = format!(
        "const marks = [{}, {}];",
        shape("\"a\"", "\"2cm\""),
        shape("\"b\"", "\"11cm\"")
    );
    let kinds = |head: &str, entries: &str| {
        let (_, items) = marked("P, R", head, entries);
        items.iter().map(|item| item.kind).collect::<Vec<_>>()
    };
    let all = [
        SuggestionKind::Component,
        SuggestionKind::Layout,
        SuggestionKind::ThemeColour,
        SuggestionKind::Inherit,
        SuggestionKind::Normalise,
    ];
    assert_eq!(kinds("", &written), all);
    // An element the module holds in a constant is drawn once as well.
    assert_eq!(kinds(&held, "{marks}"), all);
    assert_eq!(kinds("", &mapped), []);
    assert_eq!(kinds(&step, called), []);
}

/// The files of `deck` with its slide in a component of a module of its own, marked as an import's,
/// and one call of the component for each key of `calls`.
fn drawn_by_a_component(deck: &Files, calls: &[&str]) -> Files {
    let entry = String::from_utf8(deck[ENTRY].clone()).expect("a module is text");
    let (imports, _) = entry
        .split_once("import { ExampleMaster }")
        .expect("the imports");
    let (before, slide) = entry.split_once("    <Slide").expect("a slide");
    let (slide, after) = slide.split_once("</Slide>\n").expect("its end");
    let slide = format!("<Slide{slide}</Slide>").replace("key=\"only\"", "key={id}");
    let module = format!(
        "{IMPORT_MARKER}\n{imports}\nexport default function One({{ id }}) {{\n  return (\n    {slide}\n  );\n}}\n"
    );
    let calls: String = calls
        .iter()
        .map(|id| format!("    <One id=\"{id}\" />\n"))
        .collect();
    let before = before.replace(
        "\nexport default",
        "import One from \"./slides/one\";\n\nexport default",
    );
    let mut files = deck.clone();
    files.insert(ENTRY.into(), format!("{before}{calls}{after}").into_bytes());
    files.insert("slides/one.tsx".into(), module.into_bytes());
    files
}

#[test]
fn a_slide_one_component_draws_gives_the_items_of_what_it_writes() {
    let deck = deck();
    let once = drawn_by_a_component(&deck, &["first"]);
    let items = items_of(&once);
    let kinds: Vec<_> = items.iter().map(|item| item.kind).collect();
    assert_eq!(
        kinds,
        [
            SuggestionKind::Component,
            SuggestionKind::Layout,
            SuggestionKind::ThemeColour,
            SuggestionKind::Inherit,
            SuggestionKind::Normalise,
        ]
    );
    // Each applies in the component's module, and is offered no more.
    for item in &items {
        let after = with_item(&once, item);
        assert_eq!(after[ENTRY], once[ENTRY], "{:?}", item.kind);
        assert_ne!(after["slides/one.tsx"], once["slides/one.tsx"]);
        let left = items_of(&after);
        assert!(
            of(&left, item.kind).is_empty(),
            "{:?}: {left:#?}",
            item.kind
        );
    }
    // Called for two slides, the source draws both.
    let twice = drawn_by_a_component(&deck, &["first", "second"]);
    assert_eq!(items_of(&twice), []);
}

#[test]
fn a_second_call_of_the_component_takes_the_items_of_its_slide_away() {
    let deck = deck();
    let mut cache = SuggestionCache::default();
    let mut found = |files: &Files| {
        let (built, tree) = built(run(files, ENTRY, None)).expect("the deck builds");
        let src = BuildSources {
            files,
            built: &built,
            tree: &tree,
        };
        cache.suggestions(&src, &SuggestOptions::default()).len()
    };
    let once = drawn_by_a_component(&deck, &["first"]);
    assert_eq!(found(&once), 5);
    assert_eq!(found(&drawn_by_a_component(&deck, &["first", "second"])), 0);
    assert_eq!(found(&once), 5);
}

#[test]
fn an_element_written_anew_has_the_changes_of_what_it_holds() {
    // The fill is no attribute of the tag, so the item writes the whole shape.
    let head = "const look = { fill: \"#1F4E79\", geometry: \"rect\" };";
    let entries = "<Shape key=\"a\" {...look} frame={{ x: \"2cm\", y: \"5cm\", width: \"8cm\", height: \"2cm\" }}><P><R color=\"#1F4E79\">Step</R></P></Shape>";
    let (files, items) = marked("P, R", head, entries);
    let found = of(&items, SuggestionKind::ThemeColour);
    let [item] = found.as_slice() else {
        panic!("one item: {items:#?}")
    };
    assert_eq!(item.elements, ["a"]);
    let after = with_item(&files, item);
    assert!(
        of(&items_of(&after), SuggestionKind::ThemeColour).is_empty(),
        "{}",
        String::from_utf8_lossy(&after[ENTRY])
    );
}

#[test]
fn an_item_names_a_color_by_the_slot_that_gives_it_on_its_slide() {
    let slots = [
        "dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5",
        "accent6", "hlink", "folHlink",
    ];
    // The theme gives the color by `dk2`, the slide's own scheme by `accent5` alone.
    let own = slots.map(|slot| {
        let hex = if slot == "accent5" {
            "1F4E79"
        } else {
            "808080"
        };
        format!("{slot}: {{ srgbClr: {{ val: \"{hex}\" }} }}")
    });
    let own = format!(
        "<ThemeOverride clrScheme={{{{ name: \"Own\", {} }}}} />",
        own.join(", ")
    );
    let shape = "<Shape key=\"a\" geometry=\"rect\" fill=\"#1F4E79\" frame={{ x: \"2cm\", y: \"5cm\", width: \"8cm\", height: \"2cm\" }} />";
    for (held, slot) in [(String::new(), "dk2"), (own, "accent5")] {
        let (files, items) = marked("ThemeOverride", "", &(held + shape));
        let found = of(&items, SuggestionKind::ThemeColour);
        let [item] = found.as_slice() else {
            panic!("one item: {items:#?}")
        };
        let after = with_item(&files, item);
        let source = String::from_utf8_lossy(&after[ENTRY]).into_owned();
        assert!(
            source.contains(&format!("fill={{{{ scheme: \"{slot}\" }}}}")),
            "{slot}: {source}"
        );
    }
}

#[test]
fn an_item_reaches_what_a_group_a_box_and_a_component_of_the_deck_hold() {
    let shape = |key: &str, place: &str| {
        format!("<Shape key=\"{key}\" geometry=\"rect\" fill=\"#1F4E79\" {place} />")
    };
    let at = |x: &str| {
        format!("frame={{{{ x: \"{x}\", y: \"2cm\", width: \"4cm\", height: \"2cm\" }}}}")
    };
    let entries = format!(
        "<Group key=\"pair\" {}>{}</Group><Box key=\"row\" position=\"absolute\" inset=\"6cm auto auto 2cm\" width=\"9cm\" height=\"2cm\" gap=\"1cm\">{}{}</Box>",
        at("2cm"),
        shape("member", &at("2cm")),
        shape("first", "width=\"4cm\" height=\"2cm\""),
        shape("second", "width=\"4cm\" height=\"2cm\""),
    );
    let (files, items) = marked("Box, Group", "", &entries);
    let found = of(&items, SuggestionKind::ThemeColour);
    let [item] = found.as_slice() else {
        panic!("one item: {items:#?}")
    };
    assert_eq!(item.elements, ["member", "first", "second"]);
    let after = with_item(&files, item);
    let source = String::from_utf8_lossy(&after[ENTRY]).into_owned();
    assert!(!source.contains("#1F4E79"), "{source}");

    // The import writes a form the deck repeats as a component, and each text in its call.
    let steps = ["2cm", "10cm", "18cm"].map(|x| {
        format!(
            "<Shape key=\"at-{x}\" geometry=\"ellipse\" fill={{{{ scheme: \"accent2\" }}}} line=\"none\" {}><P><R lang=\"en-US\">Step {x}</R></P></Shape>",
            at(x)
        )
    });
    let files = imported_from(&deck_of("P, R", &steps.concat()));
    let source = slides(&files);
    assert_eq!(source.matches("<Card").count(), 3, "{source}");
    let items = items_of(&files);
    let found = of(&items, SuggestionKind::Normalise);
    let [item] = found.as_slice() else {
        panic!("one item: {items:#?}\n{source}")
    };
    assert_eq!(item.elements.len(), 3, "{item:#?}");
    let source = slides(&with_item(&files, item));
    assert_eq!(source.matches("<Card").count(), 3, "{source}");
    assert!(!source.contains("en-US"), "{source}");
}

#[test]
fn an_authored_deck_has_no_cleanup_item() {
    let files = deck();
    let (built_deck, tree) = built(run(&files, ENTRY, None)).expect("the deck builds");
    let items = SuggestionCache::default().suggestions(
        &BuildSources {
            files: &files,
            built: &built_deck,
            tree: &tree,
        },
        &SuggestOptions::default(),
    );
    assert!(items.is_empty(), "{items:#?}");
}

/// The `library` items of the deck of `entries` exported and imported back, with its files.
fn library_items(tags: &str, entries: &str) -> (Files, Vec<Suggestion>) {
    let files = imported_from(&deck_of(tags, entries));
    let items = library_items_of(&files);
    (files, items)
}

fn library_items_of(files: &Files) -> Vec<Suggestion> {
    let mut items = items_of(files);
    items.retain(|item| item.kind == SuggestionKind::Library);
    items
}

/// The source of the slides of `files`.
fn slides(files: &Files) -> String {
    files
        .iter()
        .filter(|(path, _)| path.starts_with("slides/"))
        .map(|(_, bytes)| String::from_utf8(bytes.clone()).expect("a module is text"))
        .collect()
}

#[test]
fn shapes_a_diagram_of_the_library_draws_are_offered_as_its_call() {
    let at =
        "key=\"d\" position=\"absolute\" inset=\"3cm auto auto 3cm\" width=\"12cm\" height=\"6cm\"";
    let round = "key=\"d\" position=\"absolute\" inset=\"1cm auto auto 9cm\"";
    let three = "items={[\"Plan\", \"Build\", \"Ship\"]}";
    let cases = [
        (
            format!("<ProcessSteps {at} stepHeight=\"2cm\" {three} />"),
            "ProcessSteps",
            3,
            "stepHeight=\"2cm\"",
        ),
        (
            format!("<Cycle {round} diameter=\"6cm\" {three} />"),
            "Cycle",
            6,
            "diameter=\"6cm\"",
        ),
        (
            format!("<HubSpoke {round} radius=\"4cm\" center=\"Team\" {three} />"),
            "HubSpoke",
            7,
            "center=\"Team\"",
        ),
        (
            format!("<Venn {round} size=\"5cm\" shared=\"Both\" {three} />"),
            "Venn",
            4,
            "shared=\"Both\"",
        ),
        (
            format!("<Pyramid {round} width=\"9cm\" layerHeight=\"2cm\" {three} />"),
            "Pyramid",
            3,
            "layerHeight=\"2cm\"",
        ),
        (
            format!("<Quadrant {at} items={{[\"A\", \"B\", \"C\", \"D\"]}} />"),
            "Quadrant",
            4,
            "\"D\"",
        ),
        (
            format!(
                "<Lanes {at} lanes={{[\"Design\", \"Code\"]}} steps={{2}} items={{[{{ lane: 0, step: 0, text: \"Draw\" }}, {{ lane: 1, step: 1, text: \"Write\" }}]}} />"
            ),
            "Lanes",
            4,
            "\"Write\"",
        ),
    ];
    for (call, component, shapes, written) in cases {
        let (files, items) = library_items(component, &format!("      {call}\n"));
        let [item] = items.as_slice() else {
            panic!("{component} is found once: {items:#?}\n{}", slides(&files))
        };
        assert_eq!(item.component.as_deref(), Some(component));
        assert_eq!(item.elements.len(), shapes, "{item:#?}");
        assert_eq!(
            (item.equality, item.moved.as_deref()),
            (Some(Equality::C), None),
            "{item:#?}"
        );
        // The look the diagram chooses by itself is not written.
        let after = with_item(&files, item);
        let source = slides(&after);
        assert!(source.contains(&format!("<{component}")), "{source}");
        assert!(source.contains(written), "{source}");
        assert!(!source.contains("textSize="), "{source}");
        assert!(library_items_of(&after).is_empty(), "{source}");
    }
}

/// Three steps drawn as shapes: `second` is what the second states besides its place, which is
/// `x` from the left. The import names each by its text.
fn steps(x: &str, second: &str) -> String {
    let step = |key: &str, preset: &str, x: &str, more: &str, text: &str| {
        format!(
            "      <Shape key=\"{key}\" geometry={{{{ preset: \"{preset}\", adjust: {{ adj: 50000 }} }}}} fill={{{{ scheme: \"accent1\" }}}} line=\"none\" frame={{{{ x: \"{x}\", y: \"5cm\", width: \"6cm\", height: \"2cm\" }}}} txBody={{{{ bodyPr: {{ anchor: \"ctr\", lIns: 45720, tIns: 45720, rIns: 45720, bIns: 45720 }} }}}} {more}><P align=\"ctr\"><R color={{{{ scheme: \"bg1\" }}}} size=\"14pt\">{text}</R></P></Shape>\n"
        )
    };
    format!(
        "{}{}{}",
        step("one", "homePlate", "2cm", "", "Plan"),
        step("two", "chevron", x, second, "Build"),
        step("three", "chevron", "12cm", "", "Ship"),
    )
}

#[test]
fn steps_drawn_by_hand_are_offered_with_how_far_they_move() {
    let (_, items) = library_items("P, R", &steps("7.05cm", ""));
    let [item] = items.as_slice() else {
        panic!("one item: {items:#?}")
    };
    assert_eq!(item.elements, ["plan", "build", "ship"]);
    assert_eq!(item.design.as_deref(), Some("chevron"));
    assert_eq!(
        (item.equality, item.moved.as_deref()),
        (None, Some("0.05cm")),
        "{item:#?}"
    );
}

#[test]
fn shapes_no_design_draws_are_left_as_they_are() {
    // Farther than the tolerance, and with a description a step of the diagram has not.
    for (x, second) in [("7.5cm", ""), ("7cm", "descr=\"The second step\"")] {
        let (files, items) = library_items("P, R", &steps(x, second));
        assert!(items.is_empty(), "{items:#?}\n{}", slides(&files));
    }
}

#[test]
fn shapes_something_else_names_are_left_as_they_are() {
    let connector = "      <Connector key=\"to\" geometry=\"straightConnector1\" from={{ shape: \"three\", site: 0 }} to={{ shape: \"styled\", site: 0 }} />\n";
    let entries = format!("{}{connector}", steps("7cm", ""));
    let (files, items) = library_items("Connector, P, R", &entries);
    let source = slides(&files);
    assert!(source.contains("from={{ shape: \"ship\""), "{source}");
    assert!(items.is_empty(), "{items:#?}");
}
