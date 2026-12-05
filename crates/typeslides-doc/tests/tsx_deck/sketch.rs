//! A shape or a picture whose line states a sketch style (`line.sketch`) is written as
//! PowerPoint 16.114 writes it once the style is picked, and a deck PowerPoint saved with
//! sketched shapes and pictures imports into the same setting, which writes them again
//! (`testing/powerpoint-probes/sketched-outlines`).

use std::fs;

use typecore_model::geometry::{ShapeSketch, sketched_own_geometry};
use typecore_model::schema::a;
use typeslides_doc::{ImportForm, ImportOptions, evaluate, import_pptx_with_options};
use typeslides_model::read_part;
use typeslides_model::schema::p;

use super::links::rewrite;
use super::preserved_and_geometry::with_box;
use super::*;
use typecore_doc::Files;
use typeslides_registry::PRESENTATION_COMPONENTS;

/// The probe's frame for every saved shape: (3, 2.5) in, 4 by 2.5 in.
const FRAME: &str = r#"frame={{ x: "3in", y: "2.5in", width: "4in", height: "2.5in" }}"#;

/// The own properties of a shape or a picture PowerPoint 16.114 saved after a sketch style
/// was picked.
fn saved(name: &str) -> a::ShapeProperties {
    let xml = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/powerpoint-probes/sketched-outlines/saved")
            .join(format!("{name}.xml")),
    )
    .unwrap();
    let sp_pr = if xml.starts_with(b"<p:pic") {
        read_part::<p::Picture>(&xml).unwrap().sp_pr
    } else {
        read_part::<p::Shape>(&xml).unwrap().sp_pr
    };
    *sp_pr.expect("shape properties")
}

/// The own properties of every shape and picture of every slide of the package `bytes` whose
/// line states a sketch, slide by slide.
fn sketched_shapes(bytes: &[u8]) -> Vec<(String, a::ShapeProperties)> {
    fn walk(tree: &p::GroupShape, out: &mut Vec<a::ShapeProperties>) {
        for entry in &tree.choice {
            let sp_pr = match entry {
                p::GroupShapeChoiceChoice::Sp(sp) => sp.sp_pr.as_deref(),
                p::GroupShapeChoiceChoice::Pic(pic) => pic.sp_pr.as_deref(),
                p::GroupShapeChoiceChoice::GrpSp(g) => {
                    walk(g, out);
                    None
                }
                _ => None,
            };
            if let Some(sp_pr) = sp_pr.filter(|sp| ShapeSketch::of(sp).is_some()) {
                out.push(sp_pr.clone());
            }
        }
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
    let mut names: Vec<(u32, usize, String)> = (0..zip.len())
        .filter_map(|i| {
            let name = String::from_utf8_lossy(zip.by_index(i).unwrap().name_raw()).into_owned();
            let number = name
                .strip_prefix("ppt/slides/slide")?
                .strip_suffix(".xml")?
                .parse::<u32>()
                .ok()?;
            Some((number, i, name))
        })
        .collect();
    names.sort();
    let mut out = Vec::new();
    for (_, i, name) in names {
        let mut xml = Vec::new();
        zip.by_index(i).unwrap().read_to_end(&mut xml).unwrap();
        let slide: p::Slide = read_part(&xml).unwrap();
        let mut found = Vec::new();
        if let Some(tree) = slide.c_sld.as_deref().and_then(|c| c.sp_tree.as_deref()) {
            walk(tree, &mut found);
        }
        out.extend(found.into_iter().map(|s| (name.clone(), s)));
    }
    out
}

/// What of an element's own properties its sketch writes: its frame, its geometry, its fill
/// and its line.
type Drawn = (
    Option<Box<a::Transform2D>>,
    Option<a::ShapePropertiesChoiceChoice>,
    Option<a::ShapePropertiesChoice2Choice>,
    Option<Box<a::LineProperties>>,
);

fn drawn(sp_pr: &a::ShapeProperties) -> Drawn {
    (
        sp_pr.xfrm.clone(),
        sp_pr.choice.clone(),
        sp_pr.choice_2.clone(),
        sp_pr.ln.clone(),
    )
}

/// The shapes and pictures of the probe authored as PowerPoint 16.114 saved them, with the
/// style and seed the sketch states: the source carries no path, and the package holds the
/// geometry and line PowerPoint wrote, its sketched path to the EMU. A picture counts as
/// filled, as its own properties state no `a:noFill`.
#[test]
fn a_sketched_shape_or_picture_is_written_as_powerpoint_saved_it() {
    for (name, shape) in [
        (
            "sk-vrt-1",
            format!(
                r##"<Shape key="box" {FRAME} fill="#4472C4" line={{{{ width: "2pt", color: "#C00000", sketch: "curved" }}}} />"##
            ),
        ),
        (
            "sk-matrix-30",
            format!(
                r##"<Shape key="box" {FRAME} geometry="triangle" fill="#4472C4" line={{{{ width: "2pt", color: "#C00000", sketch: {{ style: "scribble", seed: 5 }} }}}} />"##
            ),
        ),
        (
            "sk-vrt-5",
            format!(
                r##"<Picture key="box" {FRAME} src="img/logo.png" geometry="roundRect" line={{{{ width: "2pt", color: "#C00000", sketch: "freehand" }}}} />"##
            ),
        ),
        (
            "sk-picture-1-1",
            format!(
                r##"<Picture key="box" {FRAME} src="img/logo.png" line={{{{ width: "2pt", color: "#C00000", sketch: "curved" }}}} />"##
            ),
        ),
    ] {
        let bytes = export_pptx(&with_box(&shape), ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
        assert!(!holds_an_empty_path_list(&bytes), "{name}");
        let written = sketched_shapes(&bytes);
        let [(_, ours)] = written.as_slice() else {
            panic!("{name}: {} sketched shapes written", written.len());
        };
        let theirs = saved(name);
        let (o, t) = (drawn(ours), drawn(&theirs));
        assert_eq!(o.0, t.0, "{name}: the frame");
        assert!(o.1 == t.1, "{name}: the geometry differs");
        assert_eq!(o.2, t.2, "{name}: the fill");
        assert_eq!(o.3, t.3, "{name}: the line");
    }
}

/// PowerPoint 16.114 offers no sketch style for a connector or for a shape whose geometry is
/// the line preset: a deck stating one does not build, and the build says why.
#[test]
fn a_sketch_powerpoint_does_not_offer_does_not_build() {
    for (shape, why) in [
        (
            format!(r#"<Connector key="box" {FRAME} line={{{{ sketch: "curved" }}}} />"#),
            "connector",
        ),
        (
            format!(
                r#"<Shape key="box" {FRAME} geometry="line" line={{{{ sketch: "curved" }}}} />"#
            ),
            "line preset",
        ),
    ] {
        let mut sources = with_box(&shape);
        let motion = sources.get_mut("slides/motion.tsx").unwrap();
        let text = String::from_utf8(motion.clone()).unwrap();
        *motion = text
            .replacen(
                "import {\n  Animate,",
                "import {\n  Animate,\n  Connector,",
                1,
            )
            .into_bytes();
        let error = export_pptx(&sources, ENTRY, None).expect_err(why);
        assert!(error.to_string().contains(why), "{why}: {error}");
    }
}

/// The deck PowerPoint 16.114 saved with one sketched shape per style, a sketched picture and a
/// sketched text box (the VRT case `sketched-outlines`) imports into `geometry` and
/// `line.sketch`, its seed stated where it is not the one a pick writes, and the imported source
/// writes each shape, the picture and the text box as PowerPoint saved them.
#[test]
fn a_deck_powerpoint_saved_sketched_imports_into_sketch_settings_that_write_it_again() {
    let bytes = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/vrt/cases/sketched-outlines/deck.pptx"),
    )
    .unwrap();
    let options = ImportOptions {
        form: ImportForm::Identity,
        ..ImportOptions::default()
    };
    let imported = import_pptx_with_options(&bytes, &options).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        imported.report.reverted.is_empty(),
        "{:#?}",
        imported.report.reverted
    );
    let sources: Vec<String> = imported
        .files
        .iter()
        .filter(|(path, _)| path.ends_with(".tsx") || path.ends_with(".ts"))
        .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
        .collect();
    // A value the import shares between elements stands in `styles.ts` (the picture's line is
    // the ellipse's), so every source counts, and no sketch or path stays a schema prop.
    let stating = |what: &str| {
        sources
            .iter()
            .map(|s| s.matches(what).count())
            .sum::<usize>()
    };
    assert!(stating("sketch: ") >= 4, "{sources:#?}");
    assert!(stating("textBox") >= 1, "{sources:#?}");
    assert_eq!(stating("seed: 5"), 1, "{sources:#?}");
    assert_eq!(stating("custGeom"), 0, "{sources:#?}");
    assert_eq!(stating("lineSketchStyleProps"), 0, "{sources:#?}");
    let rebuilt = export_pptx(&imported.files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(!holds_an_empty_path_list(&rebuilt));
    let read = sketched_shapes(&bytes);
    let written = sketched_shapes(&rebuilt);
    assert_eq!(read.len(), 6);
    assert_eq!(written.len(), read.len());
    for ((slide, theirs), (_, ours)) in read.iter().zip(&written) {
        let (o, t) = (drawn(ours), drawn(theirs));
        assert_eq!(o.0, t.0, "{slide}: the frame");
        assert!(o.1 == t.1, "{slide}: the geometry differs");
        assert_eq!(o.2, t.2, "{slide}: the fill");
        assert_eq!(o.3, t.3, "{slide}: the line");
    }
}

/// Whether some part of the package `bytes` holds a custom geometry with an empty path list,
/// what a sketched shape is written with until its size is known.
fn holds_an_empty_path_list(bytes: &[u8]) -> bool {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
    (0..zip.len()).any(|i| {
        let mut f = zip.by_index(i).unwrap();
        let mut xml = String::new();
        f.read_to_string(&mut xml).is_ok() && xml.contains("<a:pathLst/>")
    })
}

/// A sketched shape whose size or inherited geometry only a layout writes is refused where no
/// layout visits it (a notes page) or addresses it (alternate content), and a group member
/// fitted to its text with no height yet is written with its stored geometry: no package holds
/// a custom geometry awaiting its path.
#[test]
fn a_sketched_shape_no_layout_sizes_states_its_frame() {
    let sketched = r#"geometry="rect" line={{ sketch: "curved" }}"#;
    for (inserted, imports) in [
        (
            format!(
                r#"<Shape key="box" {FRAME} />
      <Notes><Shape key="drawn" placeholder={{{{ type: "body", idx: 1 }}}} {sketched} /></Notes>"#
            ),
            "import {\n  Animate,\n  Notes,",
        ),
        (
            format!(
                r#"<Shape key="box" {FRAME} />
      <Notes><Shape key="drawn" placeholder={{{{ type: "body", idx: 1 }}}} {FRAME} line={{{{ sketch: "curved" }}}} /></Notes>"#
            ),
            "import {\n  Animate,\n  Notes,",
        ),
        (
            format!(
                r#"<Shape key="box" {FRAME} />
      <AlternateContent>
        <Choice requires="a14"><Shape key="drawn" {sketched} /></Choice>
        <Fallback><Shape key="plain" {FRAME} /></Fallback>
      </AlternateContent>"#
            ),
            "import { AlternateContent, Choice, Fallback } from \"@typeslides/components/preserved\";\nimport {\n  Animate,",
        ),
    ] {
        let mut sources = with_box(&inserted);
        let motion = sources.get_mut("slides/motion.tsx").unwrap();
        let text = String::from_utf8(motion.clone()).unwrap();
        *motion = text
            .replacen("import {\n  Animate,", imports, 1)
            .into_bytes();
        let error = export_pptx(&sources, ENTRY, None).expect_err(&inserted);
        assert!(
            error
                .to_string()
                .contains("a sketched shape here states its frame"),
            "{inserted}: {error}"
        );
    }
    let member = format!(
        r#"<Group key="box" {FRAME}>
        <Shape key="member" autofit="shape" frame={{{{ x: "3in", y: "2.5in", width: "4in" }}}} {sketched}
               txBody={{{{ p: [{{ r: [{{ t: "글" }}] }}] }}}} />
      </Group>"#
    );
    let bytes = export_pptx(&with_box(&member), ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(!holds_an_empty_path_list(&bytes));
    let written = sketched_shapes(&bytes);
    let [(_, sp_pr)] = written.as_slice() else {
        panic!("{} sketched shapes written", written.len());
    };
    assert!(matches!(
        sp_pr.choice,
        Some(a::ShapePropertiesChoiceChoice::PrstGeom(_))
    ));
}

/// `sources` with `name` imported from the components package in the motion slide, which
/// [`with_box`] writes the probe's element into.
fn importing(mut sources: Files, name: &str) -> Files {
    let motion = sources.get_mut("slides/motion.tsx").unwrap();
    let text = String::from_utf8(motion.clone()).unwrap();
    *motion = text
        .replacen(
            "import {\n  Animate,",
            &format!("import {{\n  Animate,\n  {name},"),
            1,
        )
        .into_bytes();
    sources
}

/// Text boxes and speech bubbles sketched as PowerPoint 16.114 saved them, both its save of a
/// hand-written element (`sk-box`) and its own pick of 곡선 on screen (`sk-kinds`): a text box
/// with no fill holds one path, a text box stating no fill and a filled one two, as any shape
/// whose own properties state no `a:noFill`; the source carries no path, and the package
/// holds the geometry and line PowerPoint wrote, its sketched path to the EMU.
#[test]
fn a_sketched_text_box_or_speech_bubble_is_written_as_powerpoint_saved_it() {
    let line = |sketch: &str| {
        format!(r##"line={{{{ width: "2pt", color: "#C00000", sketch: {sketch} }}}}"##)
    };
    for (name, component, element) in [
        (
            "sk-box-1",
            "TextBox",
            format!(
                r#"<TextBox key="box" {FRAME} fill="none" {}>Text box</TextBox>"#,
                line(r#""curved""#)
            ),
        ),
        (
            "sk-box-2",
            "TextBox",
            format!(
                r#"<TextBox key="box" {FRAME} {}>Text box</TextBox>"#,
                line(r#""curved""#)
            ),
        ),
        (
            "sk-box-3",
            "TextBox",
            format!(
                r##"<TextBox key="box" {FRAME} fill="#FFE699" {}>Filled text box</TextBox>"##,
                line(r#""curved""#)
            ),
        ),
        (
            "sk-box-4",
            "Callout",
            format!(
                r##"<Callout key="box" {FRAME} fill="#FFFFFF" {}>Callout</Callout>"##,
                line(r#""freehand""#)
            ),
        ),
        (
            "sk-box-5",
            "Callout",
            format!(
                r##"<Callout key="box" {FRAME} rounded tailOffset={{0.3}} fill="#FFFFFF" {}>Callout</Callout>"##,
                line(r#"{ style: "scribble", seed: 5 }"#)
            ),
        ),
        (
            "sk-kinds-1-1",
            "TextBox",
            format!(
                r#"<TextBox key="box" {FRAME} fill="none" {}>Text box</TextBox>"#,
                line(r#""curved""#)
            ),
        ),
        (
            "sk-kinds-2-2",
            "TextBox",
            format!(
                r##"<TextBox key="box" {FRAME} fill="#FFE699" {}>Filled text box</TextBox>"##,
                line(r#""curved""#)
            ),
        ),
        (
            "sk-kinds-9-9",
            "Callout",
            format!(
                r##"<Callout key="box" {FRAME} fill="#FFFFFF" {}>Callout</Callout>"##,
                line(r#""curved""#)
            ),
        ),
    ] {
        let mut sources = with_box(&element);
        if component == "Callout" {
            sources = importing(sources, component);
        }
        let bytes = export_pptx(&sources, ENTRY, None).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(!holds_an_empty_path_list(&bytes), "{name}");
        let written = sketched_shapes(&bytes);
        let [(_, ours)] = written.as_slice() else {
            panic!("{name}: {} sketched shapes written", written.len());
        };
        let theirs = saved(name);
        let (o, t) = (drawn(ours), drawn(&theirs));
        assert_eq!(o.0, t.0, "{name}: the frame");
        assert!(o.1 == t.1, "{name}: the geometry differs");
        assert_eq!(o.2, t.2, "{name}: the fill");
        assert_eq!(o.3, t.3, "{name}: the line");
    }
}

/// Every component that expands to a shape and takes a `line` (the registry's list,
/// `the_shape_components_taking_a_line_are_the_sketched_kinds`) builds with a sketch, each
/// holding the sketched path of its stored geometry at the size it is written with, or, for a
/// placeholder stating no geometry, a path the layout wrote from the geometry it inherits.
#[test]
fn every_shape_component_taking_a_line_builds_sketched() {
    let mut files = read_folder(&deck_folder()).unwrap();
    let sketch = r#"line={{ width: "2pt", sketch: "curved" }}"#;
    let at =
        |x: f64| format!(r#"frame={{{{ x: "{x}cm", y: "12cm", width: "3cm", height: "2cm" }}}}"#);
    let slide = format!(
        r#"import {{ BulletList, Callout, CenteredTitle, DateTime, Footer, Placeholder, Slide, SlideNumber, Subtitle, TextBox, Title }} from "@typeslides/components";

export default function Summary() {{
  return (
    <Slide layout="title-content" key="summary">
      <Title {sketch}>요약</Title>
      <Placeholder key="body" type="body" idx={{1}} {sketch} items={{["하나", "둘"]}} />
      <TextBox key="box" autofit="shape" frame={{{{ x: "1cm", y: "15cm", width: "6cm" }}}} {sketch}>글에 맞춘 상자</TextBox>
      <BulletList key="points" {} {sketch} items={{["매출", "고객"]}} />
      <Callout key="bubble" {} {sketch}>여기</Callout>
      <CenteredTitle key="centred" {} {sketch}>가운데</CenteredTitle>
      <Subtitle key="sub" {} {sketch}>부제</Subtitle>
      <DateTime key="date" {sketch} />
      <Footer key="footer" {sketch}>바닥글</Footer>
      <SlideNumber key="number" {sketch} />
    </Slide>
  );
}}
"#,
        at(8.0),
        at(12.0),
        at(16.0),
        at(20.0)
    );
    files.insert("slides/summary.tsx".into(), slide.into_bytes());
    let bytes = export_pptx(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(!holds_an_empty_path_list(&bytes));
    let package = typeslides_pptx::read(&bytes).unwrap();
    assert!(package.findings.is_empty(), "{:?}", package.findings);
    let summary = sketched_shapes(&bytes);
    // The deck's other slides state no sketch: the ten are the summary's.
    assert_eq!(summary.len(), 10, "{summary:#?}");
    for (slide, sp) in &summary {
        assert!(
            matches!(sp.choice, Some(a::ShapePropertiesChoiceChoice::CustGeom(_))),
            "{slide}: a sketched element holds its path"
        );
        if let Some(ext) = sp.xfrm.as_deref().and_then(|x| x.ext.as_deref())
            && ShapeSketch::of(sp).is_some_and(|s| s.stored.is_some())
        {
            let (w, h) = (ext.cx.map_or(0, |v| v.0), ext.cy.map_or(0, |v| v.0));
            assert!(
                sp.choice == sketched_own_geometry(sp, w, h),
                "{slide}: the path of a {w} by {h} EMU element"
            );
        }
    }
}

/// A sketched text box whose height follows its words takes its path from the layout alone,
/// after the fit: the registry writes its custom geometry awaiting the path even where it
/// states a height, and the built package holds the path of the fitted size. A member of a
/// group, which no layout fits, keeps the path the registry writes at the size it states.
#[test]
fn a_fitted_sketched_text_box_takes_its_path_once_after_the_fit() {
    let element = r#"<TextBox key="box" autofit="shape" frame={{ x: "3in", y: "2.5in", width: "4in", height: "2.5in" }} fill="none" line={{ width: "2pt", sketch: "curved" }}>Text box</TextBox>
      <Group key="fitted-pair" frame={{ x: "1in", y: "6in", width: "2in", height: "1in" }}>
        <TextBox key="member" autofit="shape" frame={{ x: "1in", y: "6in", width: "2in", height: "1in" }} line={{ sketch: "scribble" }}>Member</TextBox>
      </Group>"#;
    let sources = with_box(element);
    let evaluated = evaluate(&sources, ENTRY).unwrap_or_else(|e| panic!("{e}"));
    let registry = typeslides_registry::Registry::new(&PRESENTATION_COMPONENTS);
    let built = typeslides_registry::build_deck(&registry, &evaluated.root, &sources)
        .unwrap_or_else(|e| panic!("{e:?}"));
    let mut awaiting = 0;
    let mut sized = 0;
    for slide in &built.deck.slides {
        let Some(tree) = slide
            .slide
            .c_sld
            .as_deref()
            .and_then(|c| c.sp_tree.as_deref())
        else {
            continue;
        };
        let mut stack = vec![tree];
        while let Some(t) = stack.pop() {
            for entry in &t.choice {
                match entry {
                    p::GroupShapeChoiceChoice::Sp(sp) => {
                        let Some(sp_pr) = sp.sp_pr.as_deref() else {
                            continue;
                        };
                        if ShapeSketch::of(sp_pr).is_none() {
                            continue;
                        }
                        let Some(a::ShapePropertiesChoiceChoice::CustGeom(g)) = &sp_pr.choice
                        else {
                            panic!("a sketched text box holds a custom geometry");
                        };
                        if g.path_lst.as_deref().is_none_or(|l| l.path.is_empty()) {
                            awaiting += 1;
                        } else {
                            sized += 1;
                        }
                    }
                    p::GroupShapeChoiceChoice::GrpSp(g) => stack.push(g),
                    _ => {}
                }
            }
        }
    }
    assert_eq!(
        (awaiting, sized),
        (1, 1),
        "the fitted box awaits, the member holds its path"
    );
    let bytes = export_pptx(&sources, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(!holds_an_empty_path_list(&bytes));
    let written = sketched_shapes(&bytes);
    assert_eq!(written.len(), 2);
    for (slide, sp) in &written {
        let ext = sp
            .xfrm
            .as_deref()
            .and_then(|x| x.ext.as_deref())
            .expect("a size");
        let (w, h) = (ext.cx.map_or(0, |v| v.0), ext.cy.map_or(0, |v| v.0));
        assert!(
            sp.choice == sketched_own_geometry(sp, w, h),
            "{slide}: {w} by {h}"
        );
    }
    let fitted = written
        .iter()
        .filter_map(|(_, sp)| sp.xfrm.as_deref()?.ext.as_deref()?.cy)
        .any(|cy| cy.0 != 2_286_000 && cy.0 != 914_400);
    assert!(fitted, "the box is fitted to its words");
}

/// The summary slide of the quarterly deck with its placeholders sketched (곡선), stating no
/// frame and no geometry of their own: each takes both from its slide layout and master.
fn sketched_placeholders() -> Files {
    let mut files = read_folder(&deck_folder()).unwrap();
    let sketch = r#"line={{ width: "2pt", sketch: "curved" }}"#;
    let slide = format!(
        r#"import {{ DateTime, Footer, Placeholder, Slide, SlideNumber, Title }} from "@typeslides/components";

export default function Summary() {{
  return (
    <Slide layout="title-content" key="summary">
      <Title {sketch}>요약</Title>
      <Placeholder key="body" type="body" idx={{1}} {sketch} items={{["하나", "둘"]}} />
      <DateTime key="date" {sketch} />
      <Footer key="footer" {sketch}>바닥글</Footer>
      <SlideNumber key="number" {sketch} />
    </Slide>
  );
}}
"#
    );
    files.insert("slides/summary.tsx".into(), slide.into_bytes());
    files
}

/// `files` with the master's title placeholder stating an ellipse, which the slide's title
/// inherits.
fn under_an_elliptic_title(mut files: Files) -> Files {
    let master = files.get_mut("masters/corporate.tsx").unwrap();
    let text = String::from_utf8(master.clone()).unwrap();
    let old = r#"<Shape key="title" placeholder={{ type: "title" }}
             frame="#;
    assert!(text.contains(old));
    *master = text
        .replacen(
            old,
            r#"<Shape key="title" placeholder={{ type: "title" }} geometry="ellipse"
             frame="#,
            1,
        )
        .into_bytes();
    files
}

/// The sources of an import of `bytes` in the identity form, its report sending nothing back.
fn imported_sources(bytes: &[u8]) -> (Files, Vec<String>) {
    let options = ImportOptions {
        form: ImportForm::Identity,
        ..ImportOptions::default()
    };
    let imported = import_pptx_with_options(bytes, &options).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        imported.report.reverted.is_empty(),
        "{:#?}",
        imported.report.reverted
    );
    let sources = imported
        .files
        .iter()
        .filter(|(path, _)| path.ends_with(".tsx") || path.ends_with(".ts"))
        .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
        .collect();
    (imported.files, sources)
}

/// A slide's sketched placeholders, whose sketch stores no geometry and whose path PowerPoint
/// 16.114 makes from the geometry they inherit (`sk-kinds`, `sk-ph-ellipse`), import into
/// `line.sketch` alone, under a master whose title is a rectangle and one whose title is an
/// ellipse; the imported source writes each path again to the EMU.
#[test]
fn a_sketched_placeholder_imports_into_its_sketch_and_writes_its_inherited_path_again() {
    for (case, files) in [
        ("rectangle", sketched_placeholders()),
        ("ellipse", under_an_elliptic_title(sketched_placeholders())),
    ] {
        let bytes = export_pptx(&files, ENTRY, None).unwrap_or_else(|e| panic!("{case}: {e}"));
        let read = sketched_shapes(&bytes);
        assert_eq!(read.len(), 5, "{case}: {read:#?}");
        let (imported, sources) = imported_sources(&bytes);
        let stating = |what: &str| {
            sources
                .iter()
                .map(|s| s.matches(what).count())
                .sum::<usize>()
        };
        // The five share one line, which the import states once in `styles.ts`.
        assert!(stating("sketch: \"curved\"") >= 1, "{case}: {sources:#?}");
        assert_eq!(stating("custGeom"), 0, "{case}: {sources:#?}");
        assert_eq!(stating("lineSketchStyleProps"), 0, "{case}: {sources:#?}");
        let rebuilt = export_pptx(&imported, ENTRY, None).unwrap_or_else(|e| panic!("{case}: {e}"));
        let written = sketched_shapes(&rebuilt);
        assert_eq!(written.len(), read.len(), "{case}");
        for ((slide, theirs), (_, ours)) in read.iter().zip(&written) {
            assert!(
                drawn(ours) == drawn(theirs),
                "{case} {slide}: the element is written otherwise"
            );
        }
    }
    // The title under the ellipse holds another path than the one under the rectangle, so the
    // import read the geometry the master states.
    let title = |files| {
        sketched_shapes(&export_pptx(&files, ENTRY, None).unwrap())
            .into_iter()
            .next()
            .unwrap()
            .1
            .choice
    };
    assert!(
        title(sketched_placeholders()) != title(under_an_elliptic_title(sketched_placeholders()))
    );
}

/// A sketched placeholder whose stated path is not the one its inherited geometry makes keeps
/// its schema props: one point of the title's path moved, and the title's path made from the
/// ellipse while its master states a rectangle. The import writes each path as it read it.
#[test]
fn a_sketched_placeholder_holding_another_path_keeps_its_schema_props() {
    let plain = export_pptx(&sketched_placeholders(), ENTRY, None).unwrap();
    let elliptic = export_pptx(
        &under_an_elliptic_title(sketched_placeholders()),
        ENTRY,
        None,
    )
    .unwrap();
    // The slide that holds the sketched placeholders, by its title's text.
    let summary = |bytes: &[u8]| -> (String, String) {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).unwrap();
            let name = String::from_utf8_lossy(f.name_raw()).into_owned();
            let mut xml = String::new();
            if name.starts_with("ppt/slides/slide")
                && f.read_to_string(&mut xml).is_ok()
                && xml.contains("요약")
            {
                return (name, xml);
            }
        }
        panic!("no slide holds the summary");
    };
    let (name, xml) = summary(&plain);
    let title_path = |xml: &str| -> String {
        let at = xml.find("<a:custGeom>").unwrap();
        let end = at + xml[at..].find("</a:custGeom>").unwrap() + "</a:custGeom>".len();
        xml[at..end].to_owned()
    };
    let path = title_path(&xml);
    let moved = path.replacen("<a:pt x=\"0\" y=\"0\"/>", "<a:pt x=\"10\" y=\"0\"/>", 1);
    assert_ne!(moved, path, "the title's path starts at its corner");
    let (_, elliptic_xml) = summary(&elliptic);
    for (case, other) in [("moved", moved), ("ellipse", title_path(&elliptic_xml))] {
        let bytes = rewrite(&plain, |entry, text| {
            (entry == name).then(|| text.replacen(&path, &other, 1))
        });
        let (imported, sources) = imported_sources(&bytes);
        assert!(
            sources.iter().any(|s| s.contains("custGeom")),
            "{case}: {sources:#?}"
        );
        let rebuilt = export_pptx(&imported, ENTRY, None).unwrap_or_else(|e| panic!("{case}: {e}"));
        let (_, written) = summary(&rebuilt);
        assert_eq!(title_path(&written), other, "{case}");
    }
}
