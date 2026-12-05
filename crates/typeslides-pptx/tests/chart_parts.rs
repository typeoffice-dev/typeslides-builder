//! A chart part comes back with the parts beside it, its chart style, its chart colors and
//! the drawing of its user shapes, as typed deck values, and is written back as read.
//!
//! The user shapes are those of the feature deck's `charts/user-shapes` slide.

#[path = "../../../testing/feature-deck/slides.rs"]
mod feature_deck;

use std::fs;
use std::path::Path;

use typecore_model::relationship::{RelKind, RelTarget};
use typecore_model::schema::a;
use typecore_package::DrawingRoot;
use typeslides_model::deck::Deck;
use typeslides_model::schema::p;
use typeslides_pptx::{Content, Disassembled, Package, Root, assemble, disassemble, read, write};

fn package(relative: &str) -> Package {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative);
    read(&fs::read(path).unwrap()).unwrap()
}

/// The feature deck.
fn feature_deck() -> Package {
    read(&fs::read(feature_deck::deck_path(env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap()
}

/// The slide of the feature deck that draws user shapes over its chart.
const USER_SHAPES: &str = "charts/user-shapes";

/// The index into `deck.charts` of the chart the feature deck's slide `key` shows.
fn chart_of(deck: &Deck, key: &str) -> usize {
    feature_deck::chart_of(env!("CARGO_MANIFEST_DIR"), deck, key)
}

/// The deck written and read back.
fn again(deck: &Deck) -> Disassembled {
    let written = write(&assemble(deck).unwrap()).unwrap();
    disassemble(&read(&written).unwrap()).unwrap()
}

#[test]
fn a_charts_user_shapes_are_its_drawing_with_its_pictures() {
    let back = disassemble(&feature_deck()).unwrap();
    assert!(
        back.dropped.iter().all(|d| !d.contains("drawing")),
        "{:?}",
        back.dropped
    );
    let chart = &back.deck.charts[chart_of(&back.deck, USER_SHAPES)];
    let shapes = chart.user_shapes.as_ref().expect("the user shapes part");
    assert_eq!(shapes.drawing.choice.len(), 6);
    let picture = shapes
        .rels
        .iter()
        .find(|r| r.kind == RelKind::Image)
        .expect("the swatch picture");
    assert_eq!(
        picture.target,
        RelTarget::Asset("media/charts-swatch.png".into())
    );
    assert!(back.deck.assets.contains_key("media/charts-swatch.png"));

    let written = assemble(&back.deck).unwrap();
    let names: Vec<&str> = written.parts.iter().map(|p| p.name.as_str()).collect();
    for name in [
        "ppt/drawings/drawing1.xml",
        "ppt/drawings/_rels/drawing1.xml.rels",
    ] {
        assert!(names.contains(&name), "{name} in {names:?}");
    }
    let again = again(&back.deck);
    assert_eq!(again.deck.charts, back.deck.charts);
}

/// A drawing the chart relates without naming it in `c:userShapes` is not read as its user
/// shapes, since PowerPoint 16.113.4 for Mac drew none of it
/// (`testing/powerpoint-probes/vrt-variants`, `user-shapes`); the drop is listed.
#[test]
fn a_drawing_the_chart_does_not_name_is_not_its_user_shapes() {
    let mut package = feature_deck();
    // The one chart part of the deck that names a user shapes drawing.
    let mut naming: Vec<_> = package
        .parts
        .iter_mut()
        .filter_map(|p| match &mut p.content {
            Content::Typed {
                root: Root::Drawing(DrawingRoot::Chart(space)),
                ..
            } if space.user_shapes.is_some() => Some(space),
            _ => None,
        })
        .collect();
    assert_eq!(naming.len(), 1, "one chart names its user shapes");
    naming[0].user_shapes = None;
    let back = disassemble(&package).unwrap();
    assert_eq!(
        back.deck.charts[chart_of(&back.deck, USER_SHAPES)].user_shapes,
        None
    );
    assert!(
        back.dropped
            .iter()
            .any(|d| d.contains("ppt/drawings/drawing1.xml") && d.contains("does not name")),
        "{:?}",
        back.dropped
    );
}

#[test]
fn a_chart_without_user_shapes_writes_no_reference_to_them() {
    let mut back = disassemble(&feature_deck()).unwrap();
    let at = chart_of(&back.deck, USER_SHAPES);
    back.deck.charts[at].user_shapes = None;
    let again = again(&back.deck);
    assert_eq!(again.deck.charts[at].user_shapes, None);
    assert_eq!(again.deck.charts[at].chart.user_shapes, None);
}

#[test]
fn a_charts_style_and_colors_parts_are_written_beside_it_and_read_back() {
    let chartex = disassemble(&package(
        "testing/corpus/decks/first-product/chartex-box.pptx",
    ))
    .unwrap();
    let style = chartex.deck.extended_charts[0].style.clone();
    let colors = chartex.deck.extended_charts[0].colors.clone();
    assert!(style.is_some() && colors.is_some());
    let mut back = again(&feature_deck::chart_slide_deck(
        env!("CARGO_MANIFEST_DIR"),
        USER_SHAPES,
    ));
    back.deck.charts[0].style = style;
    back.deck.charts[0].colors = colors;
    // Numbered after the extended charts', which take style1 and colors1 here.
    back.deck.extended_charts = chartex.deck.extended_charts.clone();
    let written = assemble(&back.deck).unwrap();
    let names: Vec<&str> = written.parts.iter().map(|p| p.name.as_str()).collect();
    for name in [
        "ppt/charts/style1.xml",
        "ppt/charts/colors1.xml",
        "ppt/charts/style2.xml",
        "ppt/charts/colors2.xml",
    ] {
        assert!(names.contains(&name), "{name} in {names:?}");
    }
    // No slide shows the extended charts here, so only the chart reads back.
    let again = again(&back.deck);
    assert_eq!(again.deck.charts, back.deck.charts);
}

/// The graphic frames of `tree` and its groups that show an extended chart, by the
/// relationship id each names.
fn extended_chart_frames(tree: &p::GroupShape, out: &mut Vec<String>) {
    for child in &tree.choice {
        match child {
            p::GroupShapeChoiceChoice::GrpSp(group) => extended_chart_frames(group, out),
            p::GroupShapeChoiceChoice::GraphicFrame(frame) => out.extend(
                frame
                    .graphic
                    .as_deref()
                    .and_then(|g| g.graphic_data.as_deref())
                    .into_iter()
                    .flat_map(|d| &d.content)
                    .filter_map(|c| match c {
                        a::GraphicalObjectDataContentChoice::ChartEx(id) => id.r_id.clone(),
                        _ => None,
                    }),
            ),
            _ => {}
        }
    }
}

/// PowerPoint writes an extended chart's frame in an `mc:Choice` requiring the chartex
/// version namespace (`cx1`, or `cx2` for a funnel), which the model reads as the frame it
/// holds: each frame stands in its slide's shape tree and names its extended chart part.
#[test]
fn an_extended_charts_frame_stands_in_its_slides_shape_tree() {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/decks/first-product");
    let mut decks: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("chartex-"))
        })
        .collect();
    decks.sort();
    assert_eq!(decks.len(), 8);
    for path in decks {
        let back = disassemble(&read(&fs::read(&path).unwrap()).unwrap()).unwrap();
        for slide in &back.deck.slides {
            let tree = slide
                .slide
                .c_sld
                .as_deref()
                .and_then(|c| c.sp_tree.as_deref())
                .expect("a shape tree");
            let mut ids = Vec::new();
            extended_chart_frames(tree, &mut ids);
            assert_eq!(ids.len(), 1, "{} {}", path.display(), slide.key);
            let rel = slide
                .rels
                .iter()
                .find(|r| r.id == ids[0])
                .expect("its relationship");
            assert!(
                matches!(rel.target, RelTarget::ExtendedChart(i) if i < back.deck.extended_charts.len()),
                "{} {}: {:?}",
                path.display(),
                slide.key,
                rel.target
            );
        }
    }
}

/// Each corpus deck's extended charts read, under the slide that shows them, as the kind
/// the deck is named for, every series with its points.
#[test]
fn every_corpus_extended_chart_reads_as_the_kind_its_deck_is_named_for() {
    use typecore_model::chartex::{ChartExKind, SeriesLayout, read as read_chartex};
    use typeslides_model::resolve::Scope;
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/decks/first-product");
    let kinds = [
        ("chartex-box", ChartExKind::BoxWhisker),
        ("chartex-funnel", ChartExKind::Funnel),
        ("chartex-histogram", ChartExKind::Histogram),
        ("chartex-offset", ChartExKind::Waterfall),
        ("chartex-pareto", ChartExKind::Pareto),
        ("chartex-sunburst", ChartExKind::Sunburst),
        ("chartex-treemap", ChartExKind::Treemap),
        ("chartex-waterfall", ChartExKind::Waterfall),
    ];
    for (name, kind) in kinds {
        let path = dir.join(format!("{name}.pptx"));
        let back = disassemble(&read(&fs::read(&path).unwrap()).unwrap()).unwrap();
        for (i, slide) in back.deck.slides.iter().enumerate() {
            let scope = Scope::slide(&back.deck, i).expect("the slide");
            for rel in &slide.rels {
                let RelTarget::ExtendedChart(at) = rel.target else {
                    continue;
                };
                let chart = read_chartex(&scope.theme(), &back.deck.extended_charts[at].chart)
                    .expect("its colours resolve")
                    .expect("a chart");
                assert_eq!(chart.kind(), Some(kind), "{name} {}", slide.key);
                // A Pareto line reads its owner's points rather than a data of its own.
                assert!(
                    chart
                        .series
                        .iter()
                        .filter(|s| s.layout != SeriesLayout::ParetoLine)
                        .all(|s| !s.points.is_empty()),
                    "{name} {}: every series reads its points",
                    slide.key
                );
            }
        }
    }
}
