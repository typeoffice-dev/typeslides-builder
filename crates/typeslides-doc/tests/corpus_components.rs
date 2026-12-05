//! Corpus decks whose parts come back through TSX as the deck read back writes them: tag
//! lists in their own order, a chart's theme override, and markup compatibility attributes
//! naming a namespace the components do not know.

use std::path::Path;

use typeslides_doc::{export_pptx, import_pptx};
use typeslides_pptx::{Content, Package};

/// The package the deck read from `relative` writes, and the one its TSX writes.
fn both(relative: &str) -> (Package, Package) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative);
    let bytes = std::fs::read(path).unwrap();
    let deck = typeslides_pptx::disassemble(&typeslides_pptx::read(&bytes).unwrap())
        .unwrap()
        .deck;
    let first = typeslides_pptx::write(&typeslides_pptx::assemble(&deck).unwrap()).unwrap();
    let imported = import_pptx(&first).unwrap();
    let exported = export_pptx(&imported.files, "deck.tsx", None).unwrap();
    (
        typeslides_pptx::read(&first).unwrap(),
        typeslides_pptx::read(&exported).unwrap(),
    )
}

fn xml(package: &Package, name: &str) -> String {
    match &package
        .parts
        .iter()
        .find(|p| p.name == name)
        .map(|p| &p.content)
    {
        Some(Content::Typed { root, .. }) => root.write(),
        Some(Content::Xml(b)) => String::from_utf8_lossy(b).into_owned(),
        other => panic!("{name}: {other:?}"),
    }
}

/// The names of the parts in `folder`.
fn parts_in<'p>(package: &'p Package, folder: &str) -> Vec<&'p str> {
    package
        .parts
        .iter()
        .map(|p| p.name.as_str())
        .filter(|n| n.starts_with(folder))
        .collect()
}

/// Shapecrawler's `014` holds tag lists PowerPoint add-ins wrote in an order of their own,
/// which PowerPoint keeps as the tags' indexes.
#[test]
fn tag_lists_come_back_in_their_own_order() {
    let (first, exported) = both("testing/corpus/decks/shapecrawler/014.pptx");
    let tags = parts_in(&first, "ppt/tags/");
    assert!(!tags.is_empty());
    assert_eq!(parts_in(&exported, "ppt/tags/"), tags);
    for name in tags {
        assert_eq!(xml(&exported, name), xml(&first, name), "{name}");
    }
}

/// Shapecrawler's `005-chart` holds charts with a theme override part each.
#[test]
fn a_charts_theme_override_comes_back() {
    let (first, exported) = both("testing/corpus/decks/shapecrawler/005-chart.pptx");
    let overrides = parts_in(&first, "ppt/theme/themeOverride");
    assert_eq!(overrides.len(), 2, "{overrides:?}");
    assert_eq!(parts_in(&exported, "ppt/theme/themeOverride"), overrides);
    for name in overrides {
        assert_eq!(xml(&exported, name), xml(&first, name), "{name}");
    }
}

/// Zenodo's `4933417` comes from Office for Mac, which lists the `mv` namespace as
/// ignorable on its parts' roots without using it.
#[test]
fn markup_compatibility_attributes_come_back_with_the_namespaces_they_name() {
    let (first, exported) = both("testing/corpus/decks/zenodo/4933417-Figure-1.pptx");
    for name in [
        "ppt/presentation.xml",
        "ppt/presProps.xml",
        "ppt/viewProps.xml",
        "ppt/slideMasters/slideMaster1.xml",
        "ppt/slides/slide1.xml",
    ] {
        for package in [&first, &exported] {
            let text = xml(package, name);
            let at = text.find("<p:").unwrap();
            let root = &text[at..at + text[at..].find('>').unwrap()];
            assert!(root.contains(r#"mc:Ignorable="mv""#), "{name}: {root}");
            assert!(
                root.contains(r#"mc:PreserveAttributes="mv:*""#),
                "{name}: {root}"
            );
            assert!(
                root.contains(r#"xmlns:mv="urn:schemas-microsoft-com:mac:vml""#),
                "{name}: {root}"
            );
        }
    }
}

/// PowerPoint 16.114 saves tag names in upper case in their list's order
/// (`testing/powerpoint-probes/tag-case`); a list of lower-case or mixed-case names comes back
/// through TSX the same way.
#[test]
fn tag_names_come_back_in_upper_case_in_their_lists_order() {
    use typeslides_model::schema::p;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/shapecrawler/014.pptx");
    let mut deck = typeslides_pptx::disassemble(
        &typeslides_pptx::read(&std::fs::read(path).unwrap()).unwrap(),
    )
    .unwrap()
    .deck;
    let lists: [&[&str]; 3] = [
        &["alpha", "beta", "delta"],
        &["beta", "alpha", "Gamma"],
        &["Zeta", "alpha", "mixedCase"],
    ];
    for (i, names) in lists.iter().enumerate() {
        deck.tags[i] = p::TagList {
            tag: names
                .iter()
                .map(|n| p::StringTag {
                    name: Some(n.to_string()),
                    val: Some(n.len().to_string()),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
    }
    let first = typeslides_pptx::write(&typeslides_pptx::assemble(&deck).unwrap()).unwrap();
    let imported = import_pptx(&first).unwrap();
    let exported =
        typeslides_pptx::read(&export_pptx(&imported.files, "deck.tsx", None).unwrap()).unwrap();
    for (i, names) in lists.iter().enumerate() {
        let text = xml(&exported, &format!("ppt/tags/tag{}.xml", i + 1));
        let written: Vec<&str> = text
            .split("name=\"")
            .skip(1)
            .filter_map(|t| t.split('"').next())
            .collect();
        let upper: Vec<String> = names.iter().map(|n| n.to_uppercase()).collect();
        assert_eq!(written, upper, "tag{}", i + 1);
    }
}
