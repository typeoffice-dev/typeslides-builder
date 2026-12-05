//! A layout's and a slide's theme override are written as theme override parts related
//! from them, and read back into the deck.

use std::path::Path;
use std::sync::Arc;

use typecore_model::schema::a;
use typeslides_model::read_part;
use typeslides_pptx::{assemble, disassemble, read, write};

const DECK: &str = "../../testing/corpus/decks/generated/latin-bullets.pptx";

fn theme_override(major: &str) -> a::BaseStylesOverride {
    read_part(
        format!(
        r#"<a:themeOverride xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:fontScheme name="o"><a:majorFont><a:latin typeface="{major}"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Georgia"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme></a:themeOverride>"#
        )
        .as_bytes(),
    )
    .expect("the override parses")
}

#[test]
fn a_layouts_and_a_slides_theme_override_read_back() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(DECK);
    let package = read(&std::fs::read(path).unwrap()).unwrap();
    let mut deck = disassemble(&package).unwrap().deck;
    assert!(deck.slides.iter().all(|s| s.theme_override.is_none()));
    deck.masters[0].layouts[0].theme_override = Some(theme_override("Impact"));
    Arc::make_mut(&mut deck.slides[0]).theme_override = Some(theme_override("Verdana"));

    let package = read(&write(&assemble(&deck).unwrap()).unwrap()).unwrap();
    let names: Vec<&str> = package.parts.iter().map(|p| p.name.as_str()).collect();
    assert!(names.contains(&"ppt/theme/themeOverride1.xml"), "{names:?}");
    assert!(names.contains(&"ppt/theme/themeOverride2.xml"), "{names:?}");

    let back = disassemble(&package).unwrap();
    assert!(back.dropped.is_empty(), "{:?}", back.dropped);
    assert_eq!(
        back.deck.masters[0].layouts[0].theme_override,
        Some(theme_override("Impact"))
    );
    assert_eq!(
        back.deck.slides[0].theme_override,
        Some(theme_override("Verdana"))
    );
    // The override's relationship is the writer's, not one of the slide's own.
    assert_eq!(back.deck.slides[0].rels, deck.slides[0].rels);
}

/// Shapecrawler's `005-chart` holds two charts PowerPoint kept a theme override for: each
/// reads into its chart and is written as a part the chart relates.
#[test]
fn a_charts_theme_override_reads_back() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/shapecrawler/005-chart.pptx");
    let read_back = disassemble(&read(&std::fs::read(path).unwrap()).unwrap()).unwrap();
    assert!(read_back.dropped.is_empty(), "{:?}", read_back.dropped);
    let deck = read_back.deck;
    assert!(deck.charts.iter().all(|c| c.theme_override.is_some()));

    let package = read(&write(&assemble(&deck).unwrap()).unwrap()).unwrap();
    let rels = package
        .parts
        .iter()
        .find(|p| p.name == "ppt/charts/_rels/chart1.xml.rels")
        .expect("the chart's relationships");
    let typeslides_pptx::Content::Xml(bytes) = &rels.content else {
        panic!("relationships are XML")
    };
    let text = String::from_utf8_lossy(bytes);
    assert!(
        text.contains(r#"relationships/themeOverride" Target="../theme/themeOverride1.xml""#),
        "{text}"
    );
    let back = disassemble(&package).unwrap();
    assert!(back.dropped.is_empty(), "{:?}", back.dropped);
    assert_eq!(back.deck.charts, deck.charts);
}
