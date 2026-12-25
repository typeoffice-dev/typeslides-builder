//! The cleanup items of an imported deck (`docs/design/deck-inputs.md`, 「가져오기 정리 항목」):
//! a deck exported and imported back, its slide's module still marked, gives each kind of item
//! with edits that apply, and a second query of the same deck finds no slide again.

use crate::common;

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
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/components");
    let mut files: Files = read_folder(&package.join("catalog/examples/_shared"))
        .expect("the master")
        .into_iter()
        .map(|(path, bytes)| (format!("_shared/{path}"), bytes))
        .collect();
    let shape = |key: &str, fill: &str, x: &str, y: &str, text: &str| {
        format!(
            "      <Shape key=\"{key}\" geometry=\"rect\" fill=\"{fill}\" frame={{{{ x: \"{x}\", y: \"{y}\", width: \"8cm\", height: \"2cm\" }}}}><P align=\"left\"><R lang=\"en-US\">{text}</R></P></Shape>\n"
        )
    };
    let entry = format!(
        "import {{ P, Presentation, R, Shape, Slide }} from \"@typeslides/components\";\nimport {{ ExampleMaster }} from \"./_shared/master\";\n\nexport default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <ExampleMaster />\n    <Slide layout=\"blank\" key=\"only\">\n{}{}      <Shape key=\"styled\" geometry=\"rect\" frame={{{{ x: \"2cm\", y: \"12cm\", width: \"4cm\", height: \"2cm\" }}}} style={{{{ lnRef: {{ idx: 2, schemeClr: {{ val: \"accent1\" }} }}, fillRef: {{ idx: 1, schemeClr: {{ val: \"accent1\" }} }}, effectRef: {{ idx: 0, schemeClr: {{ val: \"accent1\" }} }}, fontRef: {{ idx: \"minor\", schemeClr: {{ val: \"lt1\" }} }} }}}} />\n    </Slide>\n  </Presentation>\n);\n",
        shape("left", "#1F4E79", "2cm", "5cm", "Left"),
        shape("right", "#C00000", "11cm", "5.05cm", "Right"),
    );
    files.insert(ENTRY.into(), entry.into_bytes());
    files
}

/// The deck exported and imported back in the default form.
fn imported() -> Files {
    let (exported, _) = built(run(&deck(), ENTRY, None)).expect("the deck builds");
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
    assert!(
        !of(&items, SuggestionKind::Normalise).is_empty(),
        "the runs' language: {items:#?}"
    );
    assert!(
        !of(&items, SuggestionKind::Inherit).is_empty(),
        "the stated alignment: {items:#?}"
    );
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
    let items = found(&after, &edited, &edited_tree);
    assert!(
        of(&items, SuggestionKind::Component).is_empty(),
        "{items:#?}"
    );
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
