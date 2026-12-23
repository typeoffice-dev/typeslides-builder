//! What the writer's two refusals list: `child-not-allowed` names the authoring components the
//! parent takes that take the child, `text-not-allowed` the components it takes that hold text.
//! The lists come from the product's component records and library, so their text, field order
//! and list order are pinned here; the slide patterns the library adds to `Slide` come from the
//! library the registry answers from.

use std::collections::BTreeSet;
use typeslides_registry::contract::{Level, Library};

use typecore_registry::{Accepted, Child, Code, Node, ProductQueries, SchemaOnly};
use typeslides_registry::{PRESENTATION_COMPONENTS, Registry};

/// The refusals writing a `Group` with `child` gives, in their debug form.
fn refusals(registry: &Registry, child: Child) -> String {
    let mut group = Node::new(registry.component_name("p:CT_GroupShape"));
    group.children = vec![child].into();
    let findings = registry
        .xml_from_node("p:CT_GroupShape", "p:spTree", &group)
        .expect_err("the child is refused");
    format!("{findings:?}")
}

#[test]
fn a_child_a_group_refuses_lists_the_components_that_take_it() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    assert_eq!(
        refusals(&registry, Child::Node(Node::new("P").into())),
        "[Diagnostic { code: ChildNotAllowed, family: Source, severity: Error, source: None, \
         call_stack: [], element: Some(ElementRef { component: \"P\", key: None, path: \
         ElementPath([]) }), prop: None, message: \"P cannot be a child of Group\", expected: \
         [\"Callout\", \"CenteredTitle\", \"DateTime\", \"Footer\", \"Placeholder\", \"Shape\", \
         \"SlideNumber\", \"Subtitle\", \"TextBox\", \"Title\"], expected_range: None, actual: \
         None, measured: None, overflow: None, fixes: [] }]"
    );
}

#[test]
fn text_a_group_refuses_lists_the_components_that_hold_text_library_ones_included() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    assert_eq!(
        refusals(&registry, Child::Text("hi".into())),
        "[Diagnostic { code: TextNotAllowed, family: Source, severity: Error, source: None, \
         call_stack: [], element: None, prop: None, message: \"Group cannot hold text \\\"hi\\\"\", \
         expected: [\"Callout\", \"CenteredTitle\", \"DateTime\", \"Footer\", \"KeyMessage\", \
         \"Placeholder\", \"SlideNumber\", \"SourceNote\", \"Subtitle\", \"TakeawayBand\", \
         \"TextBox\", \"Title\"], expected_range: None, actual: Some(\"hi\"), measured: None, \
         overflow: None, fixes: [] }]"
    );
}

#[test]
fn a_slide_takes_the_slide_patterns_of_the_library_it_answers_from() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let taken = registry
        .accepted("Slide")
        .expect("Slide has a rule")
        .components;
    let patterns: Vec<&str> = registry
        .contracts()
        .filter(|c| c.level == Level::Slide)
        .map(|c| c.id)
        .collect();
    assert!(!patterns.is_empty());
    for pattern in &patterns {
        assert!(taken.contains(*pattern), "{pattern}");
    }
    // A library with one more slide pattern adds it to what a slide takes.
    let mut added = *registry
        .contracts()
        .find(|c| c.level == Level::Slide)
        .expect("a slide pattern");
    added.id = "AddedPattern";
    let swapped = Registry::new(&PRESENTATION_COMPONENTS)
        .using_library(Library::built_in().with_versions(vec![added], Vec::new()));
    assert!(!taken.contains("AddedPattern"));
    assert!(
        swapped
            .accepted("Slide")
            .expect("Slide has a rule")
            .components
            .contains("AddedPattern")
    );
}

/// A product that takes `P` only in `Wrapper`, an authoring component a `Group` takes.
struct OneWrapper;

impl ProductQueries for OneWrapper {
    fn accepted(&self, name: &str) -> Option<Accepted> {
        let components = match name {
            "Group" => BTreeSet::from(["Wrapper".to_string(), "Other".to_string()]),
            "Wrapper" => BTreeSet::from(["P".to_string()]),
            _ => BTreeSet::new(),
        };
        Some(Accepted {
            components,
            text: name == "Wrapper",
        })
    }

    fn is_authoring(&self, name: &str) -> bool {
        name == "Wrapper"
    }
}

/// What writing a `Group` with `child` lists, answered by `queries`.
fn listed(registry: &Registry, queries: &dyn ProductQueries, child: Child) -> Vec<String> {
    let mut group = Node::new(registry.component_name("p:CT_GroupShape"));
    group.children = vec![child].into();
    let findings = registry
        .xml_from_node_with(queries, "p:CT_GroupShape", "p:spTree", &group)
        .expect_err("the child is refused");
    assert_eq!(findings.len(), 1);
    assert!(matches!(
        findings[0].code,
        Code::ChildNotAllowed | Code::TextNotAllowed
    ));
    findings[0].expected.clone()
}

#[test]
fn the_refusals_list_what_the_products_queries_answer() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let p = || Child::Node(Node::new("P").into());
    let text = || Child::Text("hi".into());
    assert_eq!(listed(&registry, &OneWrapper, p()), ["Wrapper"]);
    assert_eq!(listed(&registry, &OneWrapper, text()), ["Wrapper"]);
    // The schema rules alone name no authoring component, and the components a group's
    // schema takes hold no text of their own.
    let schema = SchemaOnly(&registry);
    assert!(listed(&registry, &schema, p()).is_empty());
    assert_eq!(
        schema.accepted("Group").map(|a| a.text),
        Some(false),
        "a group holds no text"
    );
}
