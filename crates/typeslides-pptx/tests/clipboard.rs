//! Clips PowerPoint 16.114 wrote (`testing/powerpoint-probes/clipboard/clips`) read as
//! presentation packages, against what PowerPoint itself made of each when it pasted the clip
//! alone (`clips/pasted`, the pasted slide and its relationships).

use std::collections::BTreeMap;
use std::path::Path;

use typecore_model::relationship::{ProductTarget, RelTarget};
use typecore_model::schema::a;
use typecore_package::ReadLimits;
use typeslides_model::deck::SLIDE_RELATIONSHIP;
use typeslides_model::read_part;
use typeslides_model::schema::p;
use typeslides_pptx::clipboard::{ClipKind, read_clip, read_clip_into};

fn clips() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/powerpoint-probes/clipboard/clips")
}

fn clip(kind: &str, name: &str) -> Vec<u8> {
    std::fs::read(clips().join(kind).join(format!("{name}.zip"))).expect("the clip reads")
}

/// The parts of a package by name.
fn parts(package: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let read = typeslides_pptx::read(package).expect("the package reads");
    let written = typeslides_pptx::write(&read).expect("the package writes");
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(written)).expect("a zip");
    let mut out = BTreeMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).expect("an entry");
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut data).expect("the entry reads");
        out.insert(f.name().expect("a name").to_string(), data);
    }
    out
}

/// A slide part's elements, and its relationship ids by the type each relates.
fn slide(xml: &[u8], rels: &[u8]) -> (Vec<p::GroupShapeChoiceChoice>, BTreeMap<String, String>) {
    let slide: p::Slide = read_part(xml).expect("the slide reads");
    let elements = slide
        .c_sld
        .and_then(|c| c.sp_tree)
        .map(|t| t.choice)
        .unwrap_or_default();
    let text = String::from_utf8_lossy(rels).into_owned();
    let mut ids = BTreeMap::new();
    for entry in text.split("<Relationship ").skip(1) {
        let attr = |key: &str| {
            entry
                .split(&format!("{key}=\""))
                .nth(1)
                .and_then(|r| r.split('"').next())
                .unwrap_or_default()
                .to_string()
        };
        let kind = attr("Type");
        ids.insert(
            attr("Id"),
            kind.rsplit('/').next().unwrap_or_default().to_string(),
        );
    }
    (elements, ids)
}

/// The elements as a text two pastes of the same clip share: shape numbers renumbered in
/// order and every connector's glue with them, names and the creation ids PowerPoint gives
/// pasted shapes left out, the top-level elements' offsets left out (PowerPoint centres a
/// foreign clip on the slide), and each relationship id written as the type it relates.
fn normal(elements: &[p::GroupShapeChoiceChoice], rels: &BTreeMap<String, String>) -> String {
    let mut elements = elements.to_vec();
    let mut map = BTreeMap::new();
    let mut next = 2;
    renumber(&mut elements, &mut map, &mut next);
    glue(&mut elements, &map);
    for e in &mut elements {
        let off = match e {
            p::GroupShapeChoiceChoice::Sp(s) => s
                .sp_pr
                .as_deref_mut()
                .and_then(|s| s.xfrm.as_deref_mut())
                .map(|x| &mut x.off),
            p::GroupShapeChoiceChoice::Pic(s) => s
                .sp_pr
                .as_deref_mut()
                .and_then(|s| s.xfrm.as_deref_mut())
                .map(|x| &mut x.off),
            p::GroupShapeChoiceChoice::CxnSp(s) => s
                .sp_pr
                .as_deref_mut()
                .and_then(|s| s.xfrm.as_deref_mut())
                .map(|x| &mut x.off),
            p::GroupShapeChoiceChoice::GraphicFrame(f) => f.xfrm.as_deref_mut().map(|x| &mut x.off),
            p::GroupShapeChoiceChoice::GrpSp(g) => g
                .grp_sp_pr
                .as_deref_mut()
                .and_then(|s| s.xfrm.as_deref_mut())
                .map(|x| &mut x.off),
            _ => None,
        };
        if let Some(off) = off {
            *off = None;
        }
    }
    let tree = p::GroupShape {
        choice: elements,
        ..p::GroupShape::default()
    };
    let mut xml = typecore_ooxml::write_fragment(&tree, "p:spTree");
    for (id, kind) in rels {
        xml = xml.replace(&format!("=\"{id}\""), &format!("=\"{kind}\""));
    }
    xml
}

fn renumber(
    elements: &mut [p::GroupShapeChoiceChoice],
    map: &mut BTreeMap<i64, i64>,
    next: &mut i64,
) {
    for e in elements {
        let nv = match e {
            p::GroupShapeChoiceChoice::Sp(s) => s
                .nv_sp_pr
                .as_deref_mut()
                .and_then(|n| n.c_nv_pr.as_deref_mut()),
            p::GroupShapeChoiceChoice::Pic(s) => s
                .nv_pic_pr
                .as_deref_mut()
                .and_then(|n| n.c_nv_pr.as_deref_mut()),
            p::GroupShapeChoiceChoice::CxnSp(s) => s
                .nv_cxn_sp_pr
                .as_deref_mut()
                .and_then(|n| n.c_nv_pr.as_deref_mut()),
            p::GroupShapeChoiceChoice::GraphicFrame(f) => f
                .nv_graphic_frame_pr
                .as_deref_mut()
                .and_then(|n| n.c_nv_pr.as_deref_mut()),
            p::GroupShapeChoiceChoice::GrpSp(g) => {
                if let Some(nv) = g
                    .nv_grp_sp_pr
                    .as_deref_mut()
                    .and_then(|n| n.c_nv_pr.as_deref_mut())
                {
                    plain(nv, map, next);
                }
                renumber(&mut g.choice, map, next);
                continue;
            }
            _ => None,
        };
        if let Some(nv) = nv {
            plain(nv, map, next);
        }
    }
}

fn plain(nv: &mut a::NonVisualDrawingProps, map: &mut BTreeMap<i64, i64>, next: &mut i64) {
    if let Some(id) = nv.id {
        map.insert(id, *next);
    }
    nv.id = Some(*next);
    *next += 1;
    nv.name = None;
    nv.ext_lst = None;
}

fn glue(elements: &mut [p::GroupShapeChoiceChoice], map: &BTreeMap<i64, i64>) {
    for e in elements {
        match e {
            p::GroupShapeChoiceChoice::CxnSp(c) => {
                if let Some(props) = c
                    .nv_cxn_sp_pr
                    .as_deref_mut()
                    .and_then(|n| n.c_nv_cxn_sp_pr.as_deref_mut())
                {
                    for end in [&mut props.st_cxn, &mut props.end_cxn]
                        .into_iter()
                        .flatten()
                    {
                        end.id = end.id.map(|id| map.get(&id).copied().unwrap_or(id));
                    }
                }
            }
            p::GroupShapeChoiceChoice::GrpSp(g) => glue(&mut g.choice, map),
            _ => {}
        }
    }
}

/// The drawing clips whose paste PowerPoint changes only by placement, numbering and names.
/// `hyperlinks` is left out: PowerPoint resolves a slide jump's `num` to a slide of the deck it
/// pastes into, which a clip read alone has none of.
const AS_PASTED: &[&str] = &[
    "text",
    "autoshape",
    "placeholder",
    "bullets",
    "picture",
    "video",
    "audio",
    "chart",
    "smartart",
    "connector",
    "group",
    "group-linked",
];

#[test]
fn a_drawing_clip_reads_as_powerpoint_pastes_it() {
    for name in AS_PASTED {
        let read = read_clip(&clip("drawing", name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(read.kind, ClipKind::Shapes, "{name}");
        let parts = parts(&read.package);
        let (ours, our_rels) = slide(
            &parts["ppt/slides/slide1.xml"],
            &parts["ppt/slides/_rels/slide1.xml.rels"],
        );
        let pasted = clips().join("pasted");
        let (theirs, their_rels) = slide(
            &std::fs::read(pasted.join(format!("{name}.xml"))).expect("the paste reads"),
            &std::fs::read(pasted.join(format!("{name}.xml.rels"))).expect("the paste reads"),
        );
        assert_eq!(
            normal(&ours, &our_rels),
            normal(&theirs, &their_rels),
            "{name}"
        );
    }
}

#[test]
fn a_placeholder_pastes_as_a_plain_shape() {
    let read = read_clip(&clip("drawing", "placeholder")).expect("the clip reads");
    let parts = parts(&read.package);
    let slide = String::from_utf8_lossy(&parts["ppt/slides/slide1.xml"]).into_owned();
    assert!(!slide.contains("<p:ph"), "{slide}");
    assert!(slide.contains("<p:nvPr/>"), "{slide}");
}

#[test]
fn glue_to_a_shape_outside_the_clip_is_left_out_and_said() {
    let read = read_clip(&clip("drawing", "connector")).expect("the clip reads");
    let outside = parts(&read.package);
    let slide = String::from_utf8_lossy(&outside["ppt/slides/slide1.xml"]).into_owned();
    assert!(
        !slide.contains("stCxn") && !slide.contains("endCxn"),
        "{slide}"
    );
    assert_eq!(read.findings.len(), 2, "{:?}", read.findings);
    assert!(read.findings.iter().all(|f| f.contains("does not hold")));

    let inside = read_clip(&clip("drawing", "group-linked")).expect("the clip reads");
    let held = parts(&inside.package);
    let slide = String::from_utf8_lossy(&held["ppt/slides/slide1.xml"]).into_owned();
    assert!(
        slide.contains("stCxn") && slide.contains("endCxn"),
        "{slide}"
    );
    assert!(inside.findings.is_empty(), "{:?}", inside.findings);
}

#[test]
fn a_blank_slide_stands_for_each_slide_the_elements_jump_to() {
    let read = read_clip(&clip("drawing", "hyperlinks")).expect("the clip reads");
    assert_eq!(read.jumps, [1]);
    let deck = typeslides_pptx::disassemble(&typeslides_pptx::read(&read.package).unwrap())
        .unwrap()
        .deck;
    let [elements, jumped] = deck.slides.as_slice() else {
        panic!("two slides: {}", deck.slides.len());
    };
    let to: Vec<&RelTarget> = elements
        .rels
        .iter()
        .filter(|r| r.kind == SLIDE_RELATIONSHIP)
        .map(|r| &r.target)
        .collect();
    let named = RelTarget::Product(ProductTarget::Unit(jumped.key.clone()));
    assert_eq!(to, [&named]);

    // A presentation without the slide: the jump goes nowhere.
    let limits = ReadLimits::default();
    let later =
        read_clip_into(&clip("drawing", "hyperlinks"), &limits, Some(0)).expect("the clip reads");
    assert!(later.jumps.is_empty(), "{:?}", later.jumps);
    let parts = parts(&later.package);
    let slide = String::from_utf8_lossy(&parts["ppt/slides/slide1.xml"]).into_owned();
    assert!(slide.contains("ppaction://noaction"), "{slide}");

    let none = read_clip(&clip("drawing", "text")).expect("the clip reads");
    assert!(none.jumps.is_empty(), "{:?}", none.jumps);
}

#[test]
fn a_table_clip_takes_a_frame_as_large_as_its_grid() {
    let read = read_clip(&clip("table", "table")).expect("the clip reads");
    assert_eq!(read.kind, ClipKind::Table);
    let parts = parts(&read.package);
    let (elements, _) = slide(
        &parts["ppt/slides/slide1.xml"],
        &parts["ppt/slides/_rels/slide1.xml.rels"],
    );
    let [p::GroupShapeChoiceChoice::GraphicFrame(frame)] = elements.as_slice() else {
        panic!("one graphic frame: {elements:?}");
    };
    let xfrm = frame.xfrm.as_deref().expect("a frame");
    let ext = xfrm.ext.as_deref().expect("a size");
    // Three columns of 2,160,000 EMU and four rows of 360,000 EMU.
    assert_eq!(
        (ext.cx.map(|v| v.0), ext.cy.map(|v| v.0)),
        (Some(6_480_000), Some(1_440_000))
    );
    let off = xfrm.off.as_deref().expect("an offset");
    assert_eq!((off.x.map(|v| v.0), off.y.map(|v| v.0)), (Some(0), Some(0)));
}

#[test]
fn a_slides_clip_keeps_its_parts_under_ppt() {
    for name in ["links", "media", "chart", "motion"] {
        let read = read_clip(&clip("slides", name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(read.kind, ClipKind::Slides, "{name}");
        let parts = parts(&read.package);
        assert!(parts.contains_key("ppt/presentation.xml"), "{name}");
        assert!(
            parts.keys().all(|n| !n.starts_with("clipboard/")),
            "{name}: {:?}",
            parts.keys().collect::<Vec<_>>()
        );
        let root = String::from_utf8_lossy(&parts["_rels/.rels"]).into_owned();
        assert!(root.contains("Target=\"ppt/presentation.xml\""), "{root}");
    }
}

#[test]
fn a_drawing_clip_keeps_its_files_under_ppt() {
    let read = read_clip(&clip("drawing", "chart")).expect("the clip reads");
    let parts = parts(&read.package);
    assert!(parts.contains_key("ppt/charts/chart1.xml"));
    assert!(parts.contains_key("ppt/embeddings/Microsoft_Excel_____.xlsx"));
    assert!(parts.keys().all(|n| !n.starts_with("clipboard/")));
}

#[test]
fn a_presentation_reads_as_slides_and_other_bytes_are_refused() {
    let deck = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/fixtures/content-parts.pptx"),
    )
    .expect("the fixture reads");
    // A whole presentation reads as slides: PowerPoint's slides package is one.
    assert_eq!(
        read_clip(&deck).expect("a presentation reads").kind,
        ClipKind::Slides
    );
    assert!(read_clip(b"not a zip").is_err());
}
