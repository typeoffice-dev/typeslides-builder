use std::io::{Cursor, Write};
use std::rc::Rc;
use std::slice;
use std::sync::Arc;

use typecore_package::limits::{Limit, ReadLimits};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::pages::own_shapes;
use super::{Added, Copies, Copy, Older};
use crate::binary::escher::{Props, prop};
use crate::binary::held::Held;
use crate::binary::record::{Record, kind};
use crate::binary::sheet::{Placeholder, Scheme, Shape};
use crate::binary::test_records::{atom, container, record, words};
use crate::binary::text::Text;
use crate::binary::xml::Rels;

pub(super) const MAIN: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const COPY: &str = "http://schemas.microsoft.com/office/2006/relationships";
const PLACE: &str = "<a:xfrm><a:off x=\"1\" y=\"2\"/><a:ext cx=\"3\" cy=\"4\"/></a:xfrm>";
/// The older shape beside a copy, held whole and as a picture.
const HELD: Older<'_> = Older {
    place: PLACE,
    pictured: false,
    number: "3",
};
const PICTURED: Older<'_> = Older {
    pictured: true,
    ..HELD
};

/// The relationships of a part: the identifier, the type and the target of each.
fn relationships(rels: &[(&str, String, &str)]) -> Vec<u8> {
    let entries: String = rels
        .iter()
        .map(|(id, kind, target)| {
            format!("<Relationship Id=\"{id}\" Type=\"{kind}\" Target=\"{target}\"/>")
        })
        .collect();
    format!("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{entries}</Relationships>").into_bytes()
}

fn package(parts: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in parts {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// A copy whose main part, of the relationship type `kind`, is `xml`, with the relationships
/// `rels` and the further parts `parts`.
pub(super) fn copy(
    kind: &str,
    xml: &str,
    rels: &[(&str, String, &str)],
    parts: &[(&str, Vec<u8>)],
) -> Vec<u8> {
    let mut all = vec![
        (
            "_rels/.rels",
            relationships(&[("rId1", format!("{COPY}/{kind}"), "drs/main.xml")]),
        ),
        ("drs/main.xml", xml.as_bytes().to_vec()),
        ("drs/_rels/main.xml.rels", relationships(rels)),
    ];
    all.extend(parts.iter().cloned());
    package(&all)
}

fn glowing() -> String {
    format!(
        "<p:sp {MAIN}><p:nvSpPr><p:cNvPr id=\"7\" name=\"Seven\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"9\" y=\"9\"/><a:ext cx=\"9\" cy=\"9\"/></a:xfrm><a:prstGeom prst=\"hexagon\"><a:avLst/></a:prstGeom><a:effectLst><a:glow rad=\"63500\"><a:schemeClr val=\"accent5\"/></a:glow></a:effectLst></p:spPr><p:txBody><a:bodyPr/><a:p><a:r><a:t>newer</a:t></a:r></a:p></p:txBody></p:sp>"
    )
}

#[test]
fn a_shape_looks_as_its_copy_does_where_the_older_shape_stands() {
    let copies = Copies::default();
    let data = copy("shapeXml", &glowing(), &[], &[]);
    let Some(Copy::Look {
        properties,
        picture: None,
        words: Some(_),
    }) = copies.shape(&data, &HELD, &mut Rels::default())
    else {
        panic!("no look");
    };
    assert!(properties.starts_with("<p:spPr"), "{properties}");
    assert!(properties.contains(PLACE), "{properties}");
    assert_eq!(properties.matches("<a:xfrm").count(), 1, "{properties}");
    assert!(properties.contains("prst=\"hexagon\""), "{properties}");
    assert!(
        properties.contains("<a:glow rad=\"63500\">"),
        "{properties}"
    );
    assert!(properties.ends_with("</p:spPr>"), "{properties}");
}

#[test]
fn a_picture_that_stands_for_a_shape_becomes_the_shape_with_its_text() {
    let copies = Copies::default();
    let data = copy("shapeXml", &glowing(), &[], &[]);
    let Some(Copy::Shape { properties, text }) =
        copies.shape(&data, &PICTURED, &mut Rels::default())
    else {
        panic!("no shape");
    };
    assert!(properties.contains(PLACE), "{properties}");
    assert!(text.contains("<a:t>newer</a:t>"), "{text}");
}

#[test]
fn a_field_for_the_number_of_the_slide_shows_that_of_the_page() {
    let field = |kind: &str| {
        format!(
            "<a:fld id=\"{{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}}\" type=\"{kind}\"><a:t>\u{200b}</a:t></a:fld>"
        )
    };
    let fields = [field("slidenum"), field("datetime1")].concat();
    let shape = glowing().replace("<a:r><a:t>newer</a:t></a:r>", &fields);
    let data = copy("shapeXml", &shape, &[], &[]);
    let copy = Copies::default().shape(&data, &PICTURED, &mut Rels::default());
    let Some(Copy::Shape { text, .. }) = copy else {
        panic!("no shape");
    };
    let (number, date) = text.split_once("datetime1").unwrap();
    assert!(number.contains("<a:t>3</a:t>"), "{number}");
    assert!(date.contains("<a:t>\u{200b}</a:t>"), "{date}");
}

/// The graphic frame of a diagram, and the parts it is made of.
fn diagram() -> Vec<u8> {
    let frame = format!(
        "<p:E2oFrame {MAIN}><p:nvGraphicFramePr><p:cNvPr id=\"4\" name=\"Diagram\"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"5\" cy=\"5\"/></p:xfrm><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/diagram\"><dgm:relIds xmlns:dgm=\"http://schemas.openxmlformats.org/drawingml/2006/diagram\" r:dm=\"rId2\" r:lo=\"rId3\" r:qs=\"rId4\" r:cs=\"rId5\"/></a:graphicData></a:graphic></p:E2oFrame>"
    );
    let data = "<dgm:dataModel xmlns:dgm=\"http://schemas.openxmlformats.org/drawingml/2006/diagram\"><dsp:dataModelExt xmlns:dsp=\"http://schemas.microsoft.com/office/drawing/2008/diagram\" relId=\"rId6\"/></dgm:dataModel>";
    let kinds = [
        (
            "rId2",
            format!("{OFFICE}/diagramData"),
            "diagrams/data1.xml",
        ),
        (
            "rId3",
            format!("{OFFICE}/diagramLayout"),
            "diagrams/layout1.xml",
        ),
        (
            "rId4",
            format!("{OFFICE}/diagramQuickStyle"),
            "diagrams/quickStyle1.xml",
        ),
        (
            "rId5",
            format!("{OFFICE}/diagramColors"),
            "diagrams/colors1.xml",
        ),
        (
            "rId6",
            "http://schemas.microsoft.com/office/2007/relationships/diagramDrawing".to_string(),
            "diagrams/drawing1.xml",
        ),
    ];
    copy(
        "graphicFrameDoc",
        &frame,
        &kinds,
        &[
            ("drs/diagrams/data1.xml", data.into()),
            ("drs/diagrams/layout1.xml", b"<layout/>".to_vec()),
            ("drs/diagrams/quickStyle1.xml", b"<style/>".to_vec()),
            ("drs/diagrams/colors1.xml", b"<colors/>".to_vec()),
            ("drs/diagrams/drawing1.xml", b"<drawing/>".to_vec()),
        ],
    )
}

#[test]
fn a_picture_that_stands_for_a_diagram_becomes_the_diagram_with_its_parts() {
    let copies = Copies::default();
    let mut rels = Rels::default();
    // The page has relationships of its own, so the copy's identifiers are taken.
    for n in 1..=6 {
        rels.add(
            &format!("{OFFICE}/image"),
            &format!("../media/{n}.png"),
            false,
        );
    }
    let Some(Copy::Frame(graphic)) = copies.shape(&diagram(), &PICTURED, &mut rels) else {
        panic!("no frame");
    };
    let named = |kind: &str| {
        let (id, _, target, _) = rels
            .entries
            .iter()
            .find(|(_, k, _, _)| k.ends_with(kind))
            .unwrap();
        (id.clone(), target.replace("../", "ppt/"))
    };
    for (attribute, kind) in [
        ("dm", "/diagramData"),
        ("lo", "/diagramLayout"),
        ("qs", "/diagramQuickStyle"),
        ("cs", "/diagramColors"),
    ] {
        let id = named(kind).0;
        assert!(
            graphic.contains(&format!("r:{attribute}=\"{id}\"")),
            "{kind}: {graphic}"
        );
    }
    let Added {
        parts,
        content_types: types,
        ..
    } = copies.take().unwrap();
    let (drawing, _) = named("/diagramDrawing");
    let data = &parts
        .iter()
        .find(|(name, _)| *name == named("/diagramData").1)
        .unwrap()
        .1;
    let data = std::str::from_utf8(data).unwrap();
    assert!(data.contains(&format!("relId=\"{drawing}\"")), "{data}");
    assert_eq!((parts.len(), types.len()), (5, 5));
}

#[test]
fn a_copy_that_cannot_be_read_leaves_the_older_shape() {
    let picture = format!(
        "<p:pic {MAIN}><p:nvPicPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"rId1\"/><a:stretch/></p:blipFill><p:spPr/></p:pic>"
    );
    let shows = |rels: &[(&str, String, &str)], parts: &[(&str, Vec<u8>)]| {
        copy("pictureXml", &picture, rels, parts)
    };
    let macros = shows(
        &[("rId1", format!("{COPY}/vbaProject"), "vbaProject.bin")],
        &[("drs/vbaProject.bin", b"x".to_vec())],
    );
    let image = ("rId1", format!("{OFFICE}/image"), "media/image1.png");
    let absent = shows(slice::from_ref(&image), &[]);
    let content = [("drs/media/image1.png", b"x".to_vec())];
    let unnamed = shows(&[("rId2", image.1.clone(), image.2)], &content);
    let many = shows(&vec![image; 257], &content);
    let copies = Copies::default();
    let mut rels = Rels::default();
    for (what, data) in [
        ("no package", b"PK\x03\x04 cut".to_vec()),
        ("another part", copy("other", "<a/>", &[], &[])),
        ("no XML", copy("shapeXml", "<p:sp", &[], &[])),
        ("a part of a kind no picture has", macros),
        ("a picture that is not there", absent),
        ("a picture without its relationship", unnamed),
        ("more relationships than a copy states", many),
    ] {
        assert_eq!(copies.shape(&data, &HELD, &mut rels), None, "{what}");
    }
    let sums = copy("downRev", "<a/>", &[], &[]);
    assert_eq!(copies.shape(&sums, &HELD, &mut rels), Some(Copy::Sums));
    let parts = copies.take().unwrap().parts;
    assert!(parts.is_empty());
}

#[test]
fn the_copies_together_unpack_to_no_more_than_a_package_may_hold() {
    let limits = ReadLimits {
        total_bytes: 3_000,
        ..ReadLimits::default()
    };
    let copies = Copies::new(Rc::new(Held::new(&limits, 0)));
    let data = copy("shapeXml", &glowing(), &[], &[]);
    let mut rels = Rels::default();
    let read = (0..10)
        .take_while(|_| copies.shape(&data, &HELD, &mut rels).is_some())
        .count();
    assert!((1..10).contains(&read), "{read}");
    let limit = copies.take().unwrap_err();
    assert_eq!((limit.limit, limit.bound), (Limit::TotalBytes, 3_000));
}

#[test]
fn one_part_named_many_times_is_added_once() {
    let ids: Vec<String> = (0..200).map(|n| format!("rId{n}")).collect();
    let rels: Vec<(&str, String, &str)> = ids
        .iter()
        .map(|id| {
            (
                id.as_str(),
                format!("{OFFICE}/diagramColors"),
                "colors1.xml",
            )
        })
        .collect();
    let names: String = ids.iter().map(|id| format!("<a r:id=\"{id}\"/>")).collect();
    let frame = format!(
        "<p:E2oFrame {MAIN}><p:nvGraphicFramePr><p:cNvPr id=\"4\" name=\"\"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm/><a:graphic><a:graphicData uri=\"other\">{names}</a:graphicData></a:graphic></p:E2oFrame>"
    );
    let copies = Copies::default();
    let data = copy(
        "graphicFrameDoc",
        &frame,
        &rels,
        &[("drs/colors1.xml", vec![b' '; 10_000])],
    );
    let mut rels = Rels::default();
    let Some(Copy::Frame(graphic)) = copies.shape(&data, &PICTURED, &mut rels) else {
        panic!("no frame");
    };
    assert_eq!(graphic.matches("r:id=\"rId1\"").count(), 200, "{graphic}");
    assert_eq!(copies.take().unwrap().parts.len(), 1);
}

const COLORS: [(&str, &str); 12] = [
    ("dk1", "101010"),
    ("lt1", "FFFFFF"),
    ("dk2", "202020"),
    ("lt2", "EEEEEE"),
    ("accent1", "A10000"),
    ("accent2", "A20000"),
    ("accent3", "A30000"),
    ("accent4", "A40000"),
    ("accent5", "A50000"),
    ("accent6", "A60000"),
    ("hlink", "0000FF"),
    ("folHlink", "FF00FF"),
];

/// A main master with a theme, a colour map that shows light text on a dark ground, and the
/// layouts `layouts`.
fn master(layouts: &[Vec<u8>]) -> Vec<u8> {
    let colors: String = COLORS
        .iter()
        .map(|(name, rgb)| format!("<a:{name}><a:srgbClr val=\"{rgb}\"/></a:{name}>"))
        .collect();
    let fonts = "<a:latin typeface=\"Calibri\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/>";
    let theme = format!(
        "<a:theme {MAIN} name=\"Night\"><a:themeElements><a:clrScheme name=\"Night\">{colors}</a:clrScheme><a:fontScheme name=\"F\"><a:majorFont>{fonts}</a:majorFont><a:minorFont>{fonts}</a:minorFont></a:fontScheme><a:fmtScheme name=\"M\"><a:fillStyleLst/><a:lnStyleLst/><a:effectStyleLst/><a:bgFillStyleLst/></a:fmtScheme></a:themeElements></a:theme>"
    );
    let theme = package(&[
        (
            "_rels/.rels",
            relationships(&[(
                "rId1",
                format!("{OFFICE}/officeDocument"),
                "theme/theme/themeManager.xml",
            )]),
        ),
        ("theme/theme/themeManager.xml", b"<a/>".to_vec()),
        (
            "theme/theme/_rels/themeManager.xml.rels",
            relationships(&[("rId1", format!("{OFFICE}/theme"), "theme1.xml")]),
        ),
        ("theme/theme/theme1.xml", theme.into_bytes()),
    ]);
    let map = format!(
        "<a:clrMap {MAIN} bg1=\"dk1\" tx1=\"lt1\" bg2=\"dk2\" tx2=\"lt2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/>"
    );
    let mut records = vec![
        atom(kind::THEME, &theme),
        atom(kind::COLOR_MAPPING, map.as_bytes()),
        atom(kind::ORIGINAL_MASTER_ID, &words(&[5])),
    ];
    records.extend(layouts.iter().cloned());
    container(kind::MAIN_MASTER, &records)
}

const SCHEME: Scheme = [
    [0x10, 0x10, 0x10],
    [0xFF, 0xFF, 0xFF],
    [0x20, 0x20, 0x20],
    [0xEE, 0xEE, 0xEE],
    [0xA1, 0, 0],
    [0xA2, 0, 0],
    [0, 0, 0xFF],
    [0xFF, 0, 0xFF],
];

#[test]
fn a_master_takes_its_newer_theme_unless_an_older_version_changed_the_colours() {
    let bytes = master(&[]);
    let page = Record::read(&bytes).unwrap().0;
    let copies = Copies::default();
    let theme = copies.theme(&page, &SCHEME).unwrap();
    assert!(theme.xml.contains("name=\"Night\""));
    assert!(
        theme.color_map.starts_with("<p:clrMap"),
        "{}",
        theme.color_map
    );
    assert!(
        theme.color_map.contains("bg1=\"dk1\""),
        "{}",
        theme.color_map
    );
    let mut changed = SCHEME;
    changed[4] = [1, 2, 3];
    assert!(copies.theme(&page, &changed).is_none());
}

/// The layout `instance` named `name`, whose title states a place and whose text states none.
fn layout(instance: u16, name: &str) -> Vec<u8> {
    let placeholder = |id: u32, ph: &str, place: &str| {
        format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"\"/><p:cNvSpPr/><p:nvPr><p:ph {ph}/></p:nvPr></p:nvSpPr><p:spPr>{place}</p:spPr></p:sp>"
        )
    };
    let xml = format!(
        "<p:sldLayout {MAIN} type=\"title\"><p:cSld name=\"{name}\"><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{}{}</p:spTree></p:cSld></p:sldLayout>",
        placeholder(41, "type=\"title\"", PLACE),
        placeholder(42, "type=\"body\" sz=\"half\" idx=\"13\"", ""),
    );
    let bytes = package(&[
        (
            "_rels/.rels",
            relationships(&[(
                "rId1",
                format!("{OFFICE}/slideLayout"),
                "drs/slideLayouts/slideLayout1.xml",
            )]),
        ),
        ("drs/slideLayouts/slideLayout1.xml", xml.into_bytes()),
    ]);
    record(0, instance, kind::CONTENT_MASTER_INFO, &bytes)
}

#[test]
fn a_layout_takes_the_shapes_of_the_older_format_round_its_own() {
    let bytes = master(&[layout(3, "Opening"), layout(3, "Again"), layout(4, "Other")]);
    let page = Record::read(&bytes).unwrap().0;
    let (layouts, unread) = Copies::default().layouts(&page);
    assert_eq!((layouts.len(), unread), (2, 1));
    let opening = &layouts[0];
    assert!(opening.is_title());
    assert_eq!((opening.instance, opening.numbers()), (3, vec![41, 42]));
    let places = opening.places(&[("body", [5, 6, 7, 8])]);
    let told: Vec<_> = places
        .iter()
        .map(|p| (p.id, p.element.as_str(), p.index, p.rect_type, p.rect))
        .collect();
    assert_eq!(
        told,
        [
            (
                41,
                "<p:ph type=\"title\"/>",
                None,
                "title",
                Some([1, 2, 3, 4])
            ),
            (
                42,
                "<p:ph type=\"body\" sz=\"half\" idx=\"13\"/>",
                Some(13),
                "body",
                Some([5, 6, 7, 8]),
            ),
        ]
    );
    let bar = |id: u32| {
        format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"bar {id}\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp>"
        )
    };
    let xml = opening.written(&bar(2), &bar(3)).unwrap();
    let at = |text: &str| xml.find(text).unwrap_or_else(|| panic!("{text}: {xml}"));
    assert!(at("bar 2") < at("id=\"41\""));
    assert!(at("id=\"42\"") < at("bar 3"));
    assert!(xml.contains("name=\"Opening\""));
}

#[test]
fn a_merged_layout_keeps_only_the_shapes_the_master_does_not_hold() {
    let shape = |spid: u32, kind: Option<u8>, follows: Option<u32>| Shape {
        spid,
        placeholder: kind.map(|kind| Placeholder {
            kind,
            position: -1,
            size: 0,
        }),
        follows,
        ..Shape::default()
    };
    let composite = [
        shape(1, None, Some(1)),
        shape(2, None, None),
        shape(3, Some(1), None),
        shape(4, Some(2), None),
        shape(5, Some(8), None),
        shape(6, None, None),
    ];
    let numbers = |shapes: &[Shape]| shapes.iter().map(|s| s.spid).collect::<Vec<_>>();
    let (before, after) = own_shapes(&composite);
    assert_eq!((numbers(&before), numbers(&after)), (vec![2], vec![5, 6]));
}

/// Properties that state the copy `data`.
pub(super) fn with_copy(data: &[u8]) -> Props {
    let mut table = (0x8000 | prop::NEWER_COPY).to_le_bytes().to_vec();
    table.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
    table.extend(data);
    let table = record(3, 1, kind::FOPT, &table);
    Props::read(&Record::read(&table).unwrap().0)
}

/// A group as the older format holds a shape that glows: its picture and the box of its text. The
/// picture reaches 10 past the left edge of a shape 200 long, 20 past the right one, and 5 past
/// the edges of its height of 100.
fn drawn_in_pieces(rect: [i64; 4]) -> Shape {
    let reach = "<a:downRevStg xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:preciseEffectOffsets><a:l n=\"-10\" d=\"200\"/><a:t n=\"-5\" d=\"100\"/><a:r n=\"20\" d=\"200\"/><a:b n=\"5\" d=\"100\"/></a:preciseEffectOffsets></a:downRevStg>";
    let turned = glowing().replace("<a:xfrm>", "<a:xfrm rot=\"600000\">");
    let data = package(&[
        (
            "_rels/.rels",
            relationships(&[
                ("rId1", format!("{COPY}/downRev"), "drs/downrev.xml"),
                ("rId2", format!("{COPY}/shapeXml"), "drs/shapexml.xml"),
            ]),
        ),
        ("drs/downrev.xml", reach.into()),
        ("drs/shapexml.xml", turned.into_bytes()),
    ]);
    let piece = |spid, shape_type, text| Shape {
        spid,
        shape_type,
        text,
        ..Shape::default()
    };
    Shape {
        spid: 9,
        rect,
        props: with_copy(&data),
        children: vec![
            piece(7, 75, None),
            piece(8, 202, Some(Arc::new(Text::default()))),
        ],
        child_space: Some([0, 0, 1, 1]),
        ..Shape::default()
    }
}

#[test]
fn a_group_that_holds_a_shape_in_pieces_is_the_shape() {
    let copies = Copies::default();
    // Inside a group of shapes, and on a page twice as large as when it was saved.
    let mut page = [
        Shape {
            children: vec![drawn_in_pieces([990, 995, 230, 110])],
            ..Shape::default()
        },
        drawn_in_pieces([0, 0, 460, 220]),
    ];
    copies.join(&mut page);
    let [group, large] = page;
    let [small] = &group.children[..] else {
        panic!("{:?}", group.children);
    };
    assert_eq!(small.rect, [1000, 1000, 200, 100]);
    assert_eq!(large.rect, [20, 10, 400, 200]);
    for whole in [small, &large] {
        assert_eq!((whole.spid, whole.shape_type), (9, 1));
        assert!((whole.rotation - 10.0).abs() < 1e-9, "{}", whole.rotation);
        assert!(whole.text.is_some());
        assert!(whole.children.is_empty() && whole.child_space.is_none());
        assert!(whole.props.complex(prop::NEWER_COPY).is_some());
    }
}

#[test]
fn a_group_whose_picture_reaches_nowhere_stays_a_group() {
    let copies = Copies::default();
    // Without a word on how far the picture reaches, and with one no shape can have.
    let mut silent = drawn_in_pieces([0, 0, 230, 110]);
    silent.props = with_copy(&copy("shapeXml", &glowing(), &[], &[]));
    let flat = drawn_in_pieces([0, 0, 0, 0]);
    let mut page = [silent, flat];
    copies.join(&mut page);
    assert!(page.iter().all(|shape| shape.children.len() == 2));
}
