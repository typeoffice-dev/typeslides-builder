//! The theme overrides of layouts, slides, notes pages, charts and extended charts are written as
//! theme override parts related from them, and read back with the files they relate. PowerPoint
//! 16.114 keeps such files and draws with them (`testing/powerpoint-probes/theme-overrides`).

use std::fs;
use std::path::Path;
use std::sync::Arc;

use typecore_model::held::Held;
use typecore_model::parts::{ExtendedChart, ThemeOverride};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::a;
use typeslides_model::deck::Deck;
use typeslides_model::read_part;
use typeslides_pptx::{Content, Disassembled, Package, assemble, disassemble, read, write};

use crate::package_files::edited;

/// A slide with a notes page.
const DECK: &str = "shapecrawler/autoshape-case012.pptx";
const CHARTS: &str = "shapecrawler/005-chart.pptx";

/// The file the pictures of [`theme_override`] are of.
const PICTURE: &str = "media/weave.png";
const BYTES: &[u8] = b"a picture";

/// The deck `name` of the corpus.
fn deck(name: &str) -> Deck {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks")
        .join(name);
    let read_back = disassemble(&read(&fs::read(path).unwrap()).unwrap()).unwrap();
    assert!(read_back.dropped.is_empty(), "{:?}", read_back.dropped);
    read_back.deck
}

/// A theme override with the major font `major` and a format scheme whose third fill is the
/// picture its relationship leads to.
fn theme_override(major: &str) -> ThemeOverride {
    let styles: a::BaseStylesOverride = read_part(
        format!(
            r#"<a:themeOverride xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><a:fontScheme name="o"><a:majorFont><a:latin typeface="{major}"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Georgia"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme><a:fmtScheme name="o"><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:blipFill><a:blip r:embed="rId1"/><a:stretch/></a:blipFill></a:fillStyleLst></a:fmtScheme></a:themeOverride>"#
        )
        .as_bytes(),
    )
    .expect("the override parses");
    ThemeOverride {
        styles,
        rels: vec![Relationship {
            id: "rId1".into(),
            kind: RelKind::Image,
            target: RelTarget::Asset(PICTURE.into()),
        }],
    }
}

/// The package `deck` is written as, and what is read back from it.
fn through_a_package(deck: &Deck) -> (Package, Disassembled) {
    let package = read(&write(&assemble(deck).unwrap()).unwrap()).unwrap();
    let back = disassemble(&package).unwrap();
    (package, back)
}

/// Whether `held`, read back in `deck`, is `stated` with its picture.
#[track_caller]
fn assert_held(deck: &Deck, held: Option<&ThemeOverride>, stated: &ThemeOverride) {
    let held = held.expect("a theme override");
    assert_eq!(held.styles, stated.styles);
    let [rel] = &held.rels[..] else {
        panic!("one relationship: {:?}", held.rels);
    };
    assert_eq!((rel.id.as_str(), rel.kind), ("rId1", RelKind::Image));
    let RelTarget::Asset(path) = &rel.target else {
        panic!("a file of the deck: {rel:?}");
    };
    assert_eq!(&deck.assets.load(path).unwrap()[..], BYTES);
}

/// The names of the package's theme override parts.
fn override_parts(package: &Package) -> Vec<&str> {
    let names = package.parts.iter().map(|p| p.name.as_str());
    names
        .filter(|name| name.starts_with("ppt/theme/themeOverride"))
        .collect()
}

#[test]
fn the_overrides_of_a_layout_a_slide_and_its_notes_read_back_with_their_pictures() {
    let mut deck = deck(DECK);
    deck.assets.insert(PICTURE.into(), BYTES.to_vec());
    let slide = deck
        .slides
        .iter()
        .position(|slide| slide.notes.is_some())
        .expect("a slide with notes");
    deck.masters[0].layouts[0].theme_override = Some(theme_override("Impact"));
    let page = Arc::make_mut(&mut deck.slides[slide]);
    page.theme_override = Some(theme_override("Verdana"));
    let notes = page.notes.as_mut().expect("notes");
    notes.theme_override = Some(theme_override("Rockwell"));

    let (package, back) = through_a_package(&deck);
    assert_eq!(override_parts(&package).len(), 3);
    assert!(back.dropped.is_empty(), "{:?}", back.dropped);
    let read = &back.deck;
    let layout = &read.masters[0].layouts[0];
    assert_held(
        read,
        layout.theme_override.as_ref(),
        &theme_override("Impact"),
    );
    let page = &read.slides[slide];
    assert_held(
        read,
        page.theme_override.as_ref(),
        &theme_override("Verdana"),
    );
    let notes = page.notes.as_ref().expect("notes");
    assert_held(
        read,
        notes.theme_override.as_ref(),
        &theme_override("Rockwell"),
    );
    // The overrides' relationships are the writer's, not among the parts' own.
    assert_eq!(page.rels, deck.slides[slide].rels);
    assert_eq!(
        notes.rels,
        deck.slides[slide].notes.as_ref().expect("notes").rels
    );
}

/// Shapecrawler's `005-chart` holds two charts PowerPoint kept a theme override for: each reads
/// into its chart and is written as a part the chart relates.
#[test]
fn a_charts_theme_override_reads_back() {
    let deck = deck(CHARTS);
    assert!(deck.charts.iter().all(|c| c.theme_override.is_some()));

    let (package, back) = through_a_package(&deck);
    let rels = package
        .parts
        .iter()
        .find(|p| p.name == "ppt/charts/_rels/chart1.xml.rels")
        .expect("the chart's relationships");
    let Content::Xml(bytes) = &rels.content else {
        panic!("relationships are XML")
    };
    let text = String::from_utf8_lossy(bytes);
    assert!(
        text.contains(r#"relationships/themeOverride" Target="../theme/themeOverride1.xml""#),
        "{text}"
    );
    assert!(back.dropped.is_empty(), "{:?}", back.dropped);
    assert_eq!(back.deck.charts, deck.charts);
}

/// PowerPoint 16.114 reads and writes a theme override of an extended chart as it does one of a
/// chart, though [MS-ODRAWXML] 2.1.5 names no such relationship.
#[test]
fn the_overrides_of_charts_and_extended_charts_read_back_with_their_pictures() {
    let mut deck = deck(CHARTS);
    deck.assets.insert(PICTURE.into(), BYTES.to_vec());
    let mut chart = (*deck.charts[0]).clone();
    chart.theme_override = Some(theme_override("Impact"));
    deck.charts[0] = Held::new(chart);
    deck.extended_charts.push(Held::new(ExtendedChart {
        theme_override: Some(theme_override("Verdana")),
        ..ExtendedChart::default()
    }));
    Arc::make_mut(&mut deck.slides[0]).rels.push(Relationship {
        id: "rIdExtended".into(),
        kind: RelKind::ExtendedChart,
        target: RelTarget::ExtendedChart(0),
    });

    let (package, back) = through_a_package(&deck);
    assert_eq!(override_parts(&package).len(), deck.charts.len() + 1);
    assert!(back.dropped.is_empty(), "{:?}", back.dropped);
    let read = &back.deck;
    assert_held(
        read,
        read.charts[0].theme_override.as_ref(),
        &theme_override("Impact"),
    );
    assert_held(
        read,
        read.extended_charts[0].theme_override.as_ref(),
        &theme_override("Verdana"),
    );
}

/// The fill whose picture is gone stays and names nothing, as PowerPoint 16.114 leaves it
/// (`testing/powerpoint-probes/theme-overrides`, `lost`).
#[test]
fn a_picture_the_package_lacks_leaves_its_override_with_an_empty_fill() {
    let mut deck = deck(DECK);
    deck.assets.insert(PICTURE.into(), BYTES.to_vec());
    Arc::make_mut(&mut deck.slides[0]).theme_override = Some(theme_override("Verdana"));
    let bytes = write(&assemble(&deck).unwrap()).unwrap();
    let mut picture = String::new();
    let bytes = edited(&bytes, |files| {
        let found = files.iter().find(|(_, data)| data.as_slice() == BYTES);
        picture = found.expect("the picture").0.clone();
        files.remove(&picture);
    });

    let back = disassemble(&read(&bytes).unwrap()).unwrap();
    let part = "ppt/theme/themeOverride1.xml";
    let told = format!("{part}: a relationship to {picture}, which the package lacks");
    assert_eq!(back.dropped, [told]);
    let held = back.deck.slides[0].theme_override.as_ref();
    let held = held.expect("a theme override");
    assert_eq!(held.rels, []);
    let mut stated = theme_override("Verdana").styles;
    let formats = stated.fmt_scheme.as_deref_mut().expect("formats");
    let fills = formats.fill_style_lst.as_deref_mut().expect("fills");
    let Some(a::FillStyleListChoiceChoice::BlipFill(fill)) = fills.choice.last_mut() else {
        panic!("a picture fill")
    };
    fill.blip.as_deref_mut().expect("a blip").r_embed = None;
    assert_eq!(held.styles, stated);
    // It is written as a package PowerPoint opens: nothing in it names what is not there.
    let (_, again) = through_a_package(&back.deck);
    assert_eq!(again.dropped, [""; 0]);
}
