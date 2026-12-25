//! The imports of a deck module's transform that link it to the modules it imports.

use std::collections::BTreeSet;

use typecore_author::{child_value_imports, element_type_imports};
use typeslides_author::transform;

fn imports(source: &str) -> BTreeSet<String> {
    let js = crate::linking::transform("deck.tsx", source).expect("the module transforms");
    element_type_imports("deck.tsx", &js)
}

#[test]
fn a_component_written_only_as_a_tag_is_an_element_type_import() {
    let found = imports(
        "import { Presentation } from \"@typeslides/components\";\nimport A from \"./slides/a\";\nimport B from \"./slides/b\";\nexport default <Presentation><A /><B /></Presentation>;\n",
    );
    assert!(found.contains("./slides/a"), "{found:?}");
    assert!(found.contains("./slides/b"), "{found:?}");
}

fn values(source: &str) -> BTreeSet<String> {
    let js = crate::linking::transform("deck.tsx", source).expect("the module transforms");
    child_value_imports("deck.tsx", &js)
}

#[test]
fn a_value_written_only_as_a_child_is_a_child_value_import() {
    let found = values(
        "import { Presentation, Section } from \"@typeslides/components\";\nimport a from \"./slides/a\";\nimport b from \"./slides/b\";\nimport c from \"./slides/c\";\nexport default <Presentation>{a}<Section>{b}{c}</Section></Presentation>;\n",
    );
    for specifier in ["./slides/a", "./slides/b", "./slides/c"] {
        assert!(found.contains(specifier), "{specifier}: {found:?}");
    }
}

#[test]
fn a_value_used_otherwise_is_not_a_child_value_import() {
    let found = values(
        "import { Presentation, Section } from \"@typeslides/components\";\nimport a from \"./slides/a\";\nimport b from \"./slides/b\";\nimport c from \"./slides/c\";\nimport D from \"./slides/d\";\nimport e from \"./slides/e\";\nconst list = [b];\nexport default <Presentation>{a}{a}{list}<Section>{c}{[c].map((x) => x)}<D />{e.title}</Section></Presentation>;\n",
    );
    // `a` is only ever a child, however often. `D` stands as an element type, which counts as
    // a child use too: its module's value is drawn where the element stands.
    for specifier in ["./slides/a", "./slides/d"] {
        assert!(found.contains(specifier), "{specifier}: {found:?}");
    }
    for specifier in ["./slides/b", "./slides/c", "./slides/e"] {
        assert!(!found.contains(specifier), "{specifier}: {found:?}");
    }
}

#[test]
fn a_binding_used_otherwise_is_not() {
    let found = imports(
        "import { Presentation } from \"@typeslides/components\";\nimport A, { title } from \"./slides/a\";\nimport B from \"./slides/b\";\nimport * as C from \"./slides/c\";\nconst list = [B];\nexport { default as D } from \"./slides/d\";\nexport default <Presentation><A />{title}{list.map((S) => <S />)}<C.X /></Presentation>;\n",
    );
    assert!(!found.contains("./slides/a"), "{found:?}");
    assert!(!found.contains("./slides/b"), "{found:?}");
    assert!(!found.contains("./slides/c"), "{found:?}");
    assert!(!found.contains("./slides/d"), "{found:?}");
}
