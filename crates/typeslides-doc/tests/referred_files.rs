//! The files the parts of a deck refer to, each part in relationships of its own: they are imported
//! and built again with the part, and one given other bytes under its name marks the slides that
//! show the part and is told as a difference of them.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::{Changed, Files};
use typecore_image::corrections::encode_png;
use typecore_model::held::Held;
use typecore_model::parts::{ChartDrawing, Diagram, ExtendedChart, ThemeOverride};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::a;
use typecore_ooxml::Element;
use typecore_registry::part::PartChanges;
use typeslides_doc::{
    ChangeWork, DeckModel, ENTRY, Fresh, Memo, SlideKeys, build, changes_between, deck_diff,
    drawn_changes_between, import_pptx,
};
use typeslides_model::deck::{Deck, Notes, Slide};
use typeslides_model::read_part;
use typeslides_pptx::{assemble, disassemble, read, write};
use typeslides_registry::kinds::SLIDE;

/// The slides of [`deck`], in their order, by what each of them shows.
const SLIDES: [&str; 7] = [
    "own", "override", "chart", "extended", "diagram", "table", "layout",
];

/// The slides that show a part every slide takes from.
const EVERY: &[&str] = &SLIDES;

/// The parts of [`deck`] that refer to a picture, each to one of its own, with the slides that show
/// the part and the path a difference in it is told under, where the difference of two slides
/// reads it.
const PARTS: [(&str, &[&str], Option<&str>); 16] = [
    ("the master", EVERY, None),
    ("the master's theme", EVERY, None),
    ("the table styles", EVERY, None),
    ("the layout", &["layout"], None),
    ("the layout's override", &["layout"], None),
    ("the slide", &["own"], Some("cSld/bg/")),
    ("the notes", &["own"], Some("notes/")),
    (
        "the notes' override",
        &["own"],
        Some("notes/themeOverride/"),
    ),
    (
        "the slide's override",
        &["override"],
        Some("themeOverride/"),
    ),
    ("the chart", &["chart"], Some("chart/")),
    ("the chart's shapes", &["chart"], Some("chart/userShapes/")),
    (
        "the chart's override",
        &["chart"],
        Some("chart/themeOverride/"),
    ),
    ("the extended chart", &["extended"], Some("chartex/")),
    (
        "the extended chart's override",
        &["extended"],
        Some("chartex/themeOverride/"),
    ),
    ("the diagram's data", &["diagram"], Some("diagram/")),
    ("the diagram's drawing", &["diagram"], None),
];

/// The relationships of each of [`PARTS`] in `deck`, in their order.
fn lists(deck: &Deck) -> [&[Relationship]; PARTS.len()] {
    let of = |slide: &str| {
        let at = SLIDES.iter().position(|s| *s == slide);
        &deck.slides[at.expect("a slide of the deck")]
    };
    let master = &deck.masters[0];
    let layout = master.layouts.iter().find(|l| l.key == of("layout").layout);
    let [master, theme] = master.own_rels();
    let [layout, layout_override] = layout.expect("the slide's layout").all_rels();
    let [own, _, _, notes, notes_override] = of("own").all_rels();
    let [_, slide_override, ..] = of("override").all_rels();
    let [chart, shapes, chart_override] = deck.charts[0].all_rels();
    let [extended, extended_override] = deck.extended_charts[0].all_rels();
    let [data, drawing] = deck.diagrams[0].all_rels();
    [
        master,
        theme,
        &deck.table_styles_rels,
        layout,
        layout_override,
        own,
        notes,
        notes_override,
        slide_override,
        chart,
        shapes,
        chart_override,
        extended,
        extended_override,
        data,
        drawing,
    ]
}

/// The ID each part names its picture by.
const ID: &str = "rIdPicture";

/// A picture of one pixel for `part`: `before` it is given other bytes, or after.
fn picture(part: &str, before: bool) -> Vec<u8> {
    let at = PARTS.iter().position(|(name, ..)| *name == part);
    let shade = u8::try_from(at.expect("a part of the deck")).unwrap();
    encode_png(1, 1, &[shade, u8::from(before), 0, 255]).unwrap()
}

/// The relationship that leads to the picture of `part`, which it puts into `deck`.
fn related(deck: &mut Deck, part: &str) -> Relationship {
    let path = format!("media/{}.png", part.replace([' ', '\''], "-"));
    deck.assets.insert(path.clone(), picture(part, true));
    Relationship {
        id: ID.into(),
        kind: RelKind::Image,
        target: RelTarget::Asset(path),
    }
}

/// `xml`, whose root element takes the namespaces it uses.
fn part<T: Element>(xml: &str) -> T {
    let names = [
        ("a", "http://schemas.openxmlformats.org/drawingml/2006/main"),
        (
            "r",
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
        ),
        (
            "p",
            "http://schemas.openxmlformats.org/presentationml/2006/main",
        ),
        (
            "c",
            "http://schemas.openxmlformats.org/drawingml/2006/chart",
        ),
        (
            "cdr",
            "http://schemas.openxmlformats.org/drawingml/2006/chartDrawing",
        ),
        (
            "cx",
            "http://schemas.microsoft.com/office/drawing/2014/chartex",
        ),
        (
            "dgm",
            "http://schemas.openxmlformats.org/drawingml/2006/diagram",
        ),
        (
            "dsp",
            "http://schemas.microsoft.com/office/drawing/2008/diagram",
        ),
    ];
    let names: String = names
        .iter()
        .map(|(prefix, uri)| format!(r#" xmlns:{prefix}="{uri}""#))
        .collect();
    let (name, rest) = xml.split_at(xml.find([' ', '/', '>']).expect("a root element"));
    let xml = format!("{name}{names}{rest}");
    read_part(xml.as_bytes()).unwrap_or_else(|e| panic!("{e:?}: {xml}"))
}

fn fill() -> String {
    format!(r#"<a:blipFill><a:blip r:embed="{ID}"/><a:stretch/></a:blipFill>"#)
}

/// A theme override whose third fill is the picture of `part`.
fn theme_override(deck: &mut Deck, of: &str) -> ThemeOverride {
    let plain = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#;
    let effects = "<a:effectStyle><a:effectLst/></a:effectStyle>".repeat(3);
    let xml = format!(
        r#"<a:themeOverride><a:fmtScheme name="o"><a:fillStyleLst>{plain}{plain}{}</a:fillStyleLst><a:lnStyleLst><a:ln/><a:ln/><a:ln/></a:lnStyleLst><a:effectStyleLst>{effects}</a:effectStyleLst><a:bgFillStyleLst>{plain}{plain}{plain}</a:bgFillStyleLst></a:fmtScheme></a:themeOverride>"#,
        fill()
    );
    ThemeOverride {
        styles: part(&xml),
        rels: vec![related(deck, of)],
    }
}

const TREE: &str =
    r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"#;

fn background() -> String {
    format!("<p:bg><p:bgPr>{}<a:effectLst/></p:bgPr></p:bg>", fill())
}

/// A rectangle in the theme's third fill.
const SHAPE: &str = r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="Shape"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:style><a:lnRef idx="0"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="3"><a:schemeClr val="accent1"/></a:fillRef><a:effectRef idx="0"><a:schemeClr val="accent1"/></a:effectRef><a:fontRef idx="minor"/></p:style></p:sp>"#;

/// A frame that shows `content`, whose kind `uri` names.
fn frame(uri: &str, content: &str) -> String {
    format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="3" name="Frame"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="0" y="0"/><a:ext cx="4572000" cy="2743200"/></p:xfrm><a:graphic><a:graphicData uri="{uri}">{content}</a:graphicData></a:graphic></p:graphicFrame>"#
    )
}

/// The relationship of `kind` a frame names the part `target` by.
fn shown(kind: RelKind, target: RelTarget) -> Relationship {
    Relationship {
        id: format!("rId{kind:?}"),
        kind,
        target,
    }
}

/// A deck with [`SLIDES`], whose [`PARTS`] refer to a picture each.
fn deck() -> Deck {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/shapecrawler/005-chart.pptx");
    let mut deck = disassemble(&read(&std::fs::read(base).unwrap()).unwrap())
        .unwrap()
        .deck;
    let deck = &mut deck;

    // What the slides inherit.
    let of_master = related(deck, "the master");
    let of_theme = related(deck, "the master's theme");
    let of_layout = related(deck, "the layout");
    let layout_override = theme_override(deck, "the layout's override");
    let of_styles = related(deck, "the table styles");
    let master = &mut deck.masters[0];
    let sheet: typeslides_model::schema::p::SlideMaster = part(&format!(
        "<p:sldMaster><p:cSld>{}<p:spTree>{TREE}</p:spTree></p:cSld></p:sldMaster>",
        background()
    ));
    let bg = sheet.c_sld.expect("a sheet").bg;
    master.master.c_sld.as_deref_mut().expect("a sheet").bg = bg.clone();
    master.rels.push(of_master);
    let formats = master
        .theme
        .theme_elements
        .as_deref_mut()
        .and_then(|elements| elements.fmt_scheme.as_deref_mut())
        .and_then(|formats| formats.fill_style_lst.as_deref_mut())
        .expect("the theme's fills");
    formats.choice[2] = a::FillStyleListChoiceChoice::BlipFill(Box::new(part(&fill())));
    master.theme_rels.push(of_theme);
    let [plain, pictured] = [0, 1].map(|i| master.layouts[i].key.clone());
    let layout = &mut master.layouts[1];
    layout.layout.c_sld.as_deref_mut().expect("a sheet").bg = bg;
    layout.rels.push(of_layout);
    layout.theme_override = Some(layout_override);
    let style = "{11111111-2222-3333-4444-555555555555}";
    let styles = deck.table_styles.as_mut().expect("table styles");
    styles.tbl_style.push(part(&format!(
        r#"<a:tblStyle styleId="{style}" styleName="Pictured"><a:tblBg><a:fill>{}</a:fill></a:tblBg></a:tblStyle>"#,
        fill()
    )));
    deck.table_styles_rels.push(of_styles);

    // The parts the frames show.
    let mut chart = (*deck.charts[0]).clone();
    chart.chart.sp_pr = Some(Box::new(part(&format!("<c:spPr>{}</c:spPr>", fill()))));
    chart.rels.push(related(deck, "the chart"));
    chart.user_shapes = Some(ChartDrawing {
        drawing: part(&format!(
            r#"<c:userShapes><cdr:relSizeAnchor><cdr:from><cdr:x>0</cdr:x><cdr:y>0</cdr:y></cdr:from><cdr:to><cdr:x>0.5</cdr:x><cdr:y>0.5</cdr:y></cdr:to><cdr:sp macro="" textlink=""><cdr:nvSpPr><cdr:cNvPr id="2" name="Over"/><cdr:cNvSpPr/></cdr:nvSpPr><cdr:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{}</cdr:spPr></cdr:sp></cdr:relSizeAnchor></c:userShapes>"#,
            fill()
        )),
        rels: vec![related(deck, "the chart's shapes")],
    });
    chart.theme_override = Some(theme_override(deck, "the chart's override"));
    deck.charts = vec![Held::new(chart)];
    let extended = ExtendedChart {
        chart: part(&format!(
            r#"<cx:chartSpace><cx:chartData><cx:data id="0"><cx:strDim type="cat"><cx:lvl ptCount="1"><cx:pt idx="0">A</cx:pt></cx:lvl></cx:strDim><cx:numDim type="size"><cx:lvl ptCount="1" formatCode="General"><cx:pt idx="0">1</cx:pt></cx:lvl></cx:numDim></cx:data></cx:chartData><cx:chart><cx:plotArea><cx:plotAreaRegion><cx:series layoutId="treemap" uniqueId="{{00000000-0000-0000-0000-000000000001}}"><cx:dataId val="0"/></cx:series></cx:plotAreaRegion></cx:plotArea></cx:chart><cx:spPr>{}</cx:spPr></cx:chartSpace>"#,
            fill()
        )),
        rels: vec![related(deck, "the extended chart")],
        theme_override: Some(theme_override(deck, "the extended chart's override")),
        ..ExtendedChart::default()
    };
    deck.extended_charts.push(Held::new(extended));
    let diagram = Diagram {
        data: part(&format!(
            "<dgm:dataModel><dgm:ptLst/><dgm:cxnLst/><dgm:bg>{}</dgm:bg><dgm:whole/></dgm:dataModel>",
            fill()
        )),
        data_rels: vec![related(deck, "the diagram's data")],
        drawing: Some(part(&format!(
            r#"<dsp:drawing><dsp:spTree><dsp:nvGrpSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvGrpSpPr/></dsp:nvGrpSpPr><dsp:grpSpPr/><dsp:sp modelId="{{00000000-0000-0000-0000-000000000002}}"><dsp:nvSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvSpPr/></dsp:nvSpPr><dsp:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{}</dsp:spPr></dsp:sp></dsp:spTree></dsp:drawing>"#,
            fill()
        ))),
        drawing_rels: vec![related(deck, "the diagram's drawing")],
        layout: Some(part(
            r#"<dgm:layoutDef uniqueId="urn:example:layout"><dgm:layoutNode/></dgm:layoutDef>"#,
        )),
        style: Some(part(
            r#"<dgm:styleDef uniqueId="urn:example:style"><dgm:styleLbl name="node1"/></dgm:styleDef>"#,
        )),
        colors: Some(part(r#"<dgm:colorsDef uniqueId="urn:example:colors"/>"#)),
    };
    deck.diagrams.push(diagram.into());

    // The slides.
    let own = related(deck, "the slide");
    let of_notes = related(deck, "the notes");
    let notes = Notes {
        notes: part(&format!(
            "<p:notes><p:cSld>{}<p:spTree>{TREE}</p:spTree></p:cSld></p:notes>",
            background()
        )),
        rels: vec![of_notes],
        theme_override: Some(theme_override(deck, "the notes' override")),
    };
    let slide_override = theme_override(deck, "the slide's override");
    let slide = |key: &str, layout: &str, bg: &str, shapes: &str, rels: Vec<Relationship>| Slide {
        key: key.into(),
        layout: layout.into(),
        slide: part(&format!(
            "<p:sld><p:cSld>{bg}<p:spTree>{TREE}{shapes}</p:spTree></p:cSld></p:sld>"
        )),
        rels,
        theme_override: None,
        notes: None,
        comments: Vec::new(),
        comment_rels: Vec::new(),
        legacy_comments: Vec::new(),
    };
    let shows = |key: &str, uri: &str, content: &str, rels: Vec<Relationship>| {
        slide(key, &plain, "", &frame(uri, content), rels)
    };
    let main = "http://schemas.openxmlformats.org/drawingml/2006";
    let extended = "http://schemas.microsoft.com/office/drawing/2014/chartex";
    let slides = [
        Slide {
            notes: Some(notes),
            ..slide("own", &plain, &background(), "", vec![own])
        },
        Slide {
            theme_override: Some(slide_override),
            ..slide("override", &plain, "", SHAPE, Vec::new())
        },
        shows(
            "chart",
            &format!("{main}/chart"),
            r#"<c:chart r:id="rIdChart"/>"#,
            vec![shown(RelKind::Chart, RelTarget::Chart(0))],
        ),
        shows(
            "extended",
            extended,
            r#"<cx:chart r:id="rIdExtendedChart"/>"#,
            vec![shown(RelKind::ExtendedChart, RelTarget::ExtendedChart(0))],
        ),
        shows(
            "diagram",
            &format!("{main}/diagram"),
            r#"<dgm:relIds r:dm="rIdDiagramData" r:lo="rIdDiagramLayout" r:qs="rIdDiagramStyle" r:cs="rIdDiagramColors"/>"#,
            vec![
                shown(RelKind::DiagramData, RelTarget::Diagram(0)),
                shown(RelKind::DiagramLayout, RelTarget::Diagram(0)),
                shown(RelKind::DiagramStyle, RelTarget::Diagram(0)),
                shown(RelKind::DiagramColors, RelTarget::Diagram(0)),
            ],
        ),
        shows(
            "table",
            &format!("{main}/table"),
            &format!(
                r#"<a:tbl><a:tblPr><a:tableStyleId>{style}</a:tableStyleId></a:tblPr><a:tblGrid><a:gridCol w="914400"/></a:tblGrid><a:tr h="370840"><a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p/></a:txBody><a:tcPr/></a:tc></a:tr></a:tbl>"#
            ),
            Vec::new(),
        ),
        slide("layout", &pictured, "", SHAPE, Vec::new()),
    ];
    assert_eq!(slides.each_ref().map(|slide| &slide.key[..]), SLIDES);
    deck.slides = slides.map(Slide::shared).into();
    std::mem::take(deck)
}

/// The deck folder [`deck`] is imported as.
fn folder() -> Files {
    let package = write(&assemble(&deck()).unwrap()).unwrap();
    let imported = import_pptx(&package).unwrap();
    for lines in [&imported.findings, &imported.dropped, &imported.problems] {
        assert_eq!(*lines, [""; 0]);
    }
    imported.files
}

#[test]
fn every_file_a_part_refers_to_is_imported_and_built_again() {
    let built = build(&folder(), ENTRY, None).unwrap();
    let deck = &DeckModel::of(&built).deck;
    for ((part, ..), list) in PARTS.into_iter().zip(lists(deck)) {
        let files: Vec<&str> = list
            .iter()
            .filter(|rel| rel.kind == RelKind::Image)
            .map(|rel| match &rel.target {
                RelTarget::Asset(path) => path.as_str(),
                other => panic!("{part}: {other:?}"),
            })
            .collect();
        let bytes = files.iter().map(|path| deck.assets.load(path).unwrap());
        let held: Vec<Vec<u8>> = bytes.map(|bytes| bytes.to_vec()).collect();
        assert!(held.contains(&picture(part, true)), "{part}: {files:?}");
    }
}

/// PowerPoint names the files of a deck anew when it saves it.
#[test]
fn a_file_that_takes_another_name_is_no_difference_of_the_slides() {
    let mut files = folder();
    let before = build(&files, ENTRY, None).unwrap();
    let pictures: Vec<String> = files
        .keys()
        .filter(|path| path.starts_with("media/"))
        .cloned()
        .collect();
    assert!(pictures.len() >= PARTS.len(), "{pictures:?}");
    for (at, path) in pictures.iter().enumerate() {
        let named = format!("media/again{at}.png");
        let bytes = files.remove(path).unwrap();
        files.insert(named.clone(), bytes);
        for (_, module) in files.iter_mut().filter(|(path, _)| path.ends_with(".tsx")) {
            let text = String::from_utf8(module.clone()).unwrap();
            *module = text
                .replace(&format!("{path}\""), &format!("{named}\""))
                .into();
        }
    }
    let after = build(&files, ENTRY, None).unwrap();
    let deck = &DeckModel::of(&after).deck;
    assert!(
        deck.assets
            .paths()
            .all(|path| !pictures.iter().any(|old| old == path))
    );
    assert_eq!(deck_diff(&before, &after).slides, []);
}

#[test]
fn a_file_given_other_bytes_marks_and_differs_the_slides_that_show_its_part() {
    let mut files = folder();
    let mut memo = Memo::default();
    let mut before = memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    let keys = Arc::new(SlideKeys::of(&DeckModel::of(&before).deck));
    let mut marks = Vec::new();
    for (part, _, told) in PARTS {
        let held = picture(part, true);
        let of_part: Vec<String> = files
            .iter()
            .filter(|(_, bytes)| **bytes == held)
            .map(|(path, _)| path.clone())
            .collect();
        let [path] = &of_part[..] else {
            panic!("{part}: {of_part:?}");
        };
        files.insert(path.clone(), picture(part, false));
        let changed = Changed::Files(BTreeSet::from([path.clone()]));
        let after = memo.build(&files, ENTRY, None, &changed).unwrap();
        assert!(after == build(&files, ENTRY, None).unwrap(), "{part}");

        let read = Fresh {
            old: &before,
            new: &after,
            fresh: memo.fresh_slides(),
            old_keys: &keys,
            new_keys: &keys,
        };
        let mut work = ChangeWork::default();
        let applied = read.between(&mut work);
        let drawn = read.drawn_between(&applied, &mut work);
        let applied = changes_between(&before, &after);
        let whole = drawn_changes_between(&before, &after, &applied);
        let deck = &DeckModel::of(&after).deck;
        let marked = |changes: &PartChanges| -> Vec<&str> {
            SLIDES
                .into_iter()
                .zip(&deck.slides)
                .filter(|(_, slide)| changes.all || changes.contains(SLIDE, &slide.key))
                .map(|(name, _)| name)
                .collect()
        };
        marks.push((part, marked(&drawn), marked(&whole)));

        let paths: Vec<String> = deck_diff(&before, &after)
            .slides
            .into_iter()
            .flat_map(|slide| {
                let elements = slide.changed.into_iter().flat_map(|element| element.fields);
                slide.fields.into_iter().chain(elements)
            })
            .map(|field| field.difference.path.0)
            .collect();
        match (told, &paths[..]) {
            (None, []) => {}
            (Some(under), [path]) => {
                assert!(path.starts_with(under), "{part}: {path}");
                assert!(path.ends_with("blip@r:embed"), "{part}: {path}");
            }
            _ => panic!("{part}: {paths:?}"),
        }
        before = after;
    }
    let expected = PARTS.map(|(part, on, _)| (part, on.to_vec(), on.to_vec()));
    assert_eq!(marks, expected);
}
