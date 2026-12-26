//! What a copy writes for PowerPoint, against what PowerPoint 16.114 wrote when it copied the same
//! element of the same slide: `clips/slides` holds the slides and `clips/drawing` the elements
//! (`testing/powerpoint-probes/clipboard`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;
use std::slice;

use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::a;
use typecore_ooxml::value::{Angle, Emu};
use typecore_ooxml::{read_fragment, write_fragment};
use typecore_package::ReadLimits;
use typeslides_model::deck::Deck;
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;
use typeslides_pptx::clipboard::{
    ClipKind, ClipPage, DRAWING, TABLE, WriteClipError, WrittenClip, read_clip, write_clip,
};
use typeslides_pptx::{disassemble, read};

const DRAWING_PART: &str = "clipboard/drawings/drawing1.xml";
const DRAWING_RELS: &str = "clipboard/drawings/_rels/drawing1.xml.rels";
const THEME_PART: &str = "clipboard/theme/theme1.xml";

fn clip(kind: &str, name: &str) -> Vec<u8> {
    let clips = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/clipboard/clips");
    fs::read(clips.join(kind).join(format!("{name}.zip"))).expect("the clip reads")
}

/// The deck a clip reads as.
fn deck_of(kind: &str, name: &str) -> Deck {
    let clip = read_clip(&clip(kind, name)).expect("the clip reads");
    let package = read(&clip.package).expect("the package reads");
    disassemble(&package).expect("a deck").deck
}

fn unzipped(package: &[u8]) -> BTreeMap<String, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(package)).expect("a zip");
    (0..zip.len())
        .map(|at| {
            let mut entry = zip.by_index(at).expect("an entry");
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).expect("the entry reads");
            (
                entry.name().expect("a name").into_owned(),
                String::from_utf8_lossy(&bytes).into_owned(),
            )
        })
        .collect()
}

/// The relationships of a drawing part, by id: what kind each is.
fn kinds(parts: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let attr = |entry: &str, key: &str| {
        entry
            .split_once(&format!("{key}=\""))
            .and_then(|(_, rest)| rest.split_once('"'))
            .map_or(String::new(), |(value, _)| value.to_owned())
    };
    parts[DRAWING_RELS]
        .split("<Relationship ")
        .skip(1)
        .map(|entry| {
            let kind = attr(entry, "Type");
            let kind = kind.rsplit('/').next().unwrap_or_default().to_owned();
            (attr(entry, "Id"), kind)
        })
        .collect()
}

/// The drawing of a clip with each relationship written as its kind.
fn drawing(package: &[u8]) -> String {
    let parts = unzipped(package);
    let graphic: a::GraphicalObject =
        read_fragment(parts[DRAWING_PART].as_bytes()).expect("the drawing reads");
    let mut xml = write_fragment(&graphic, "a:graphic");
    for (id, kind) in kinds(&parts) {
        xml = xml.replace(&format!("=\"{id}\""), &format!("=\"{kind}\""));
    }
    xml
}

fn tree(deck: &Deck) -> &p::GroupShape {
    deck.slides[0]
        .slide
        .c_sld
        .as_deref()
        .and_then(|data| data.sp_tree.as_deref())
        .expect("a shape tree")
}

/// The first slide of `deck`, as elements are copied from it.
fn page(deck: &Deck) -> ClipPage<'_> {
    ClipPage {
        scope: Scope::slide(deck, 0).expect("the slide resolves"),
        tree: tree(deck),
        rels: &deck.slides[0].rels,
    }
}

fn number(element: &p::GroupShapeChoiceChoice) -> Option<i64> {
    type Choice = p::GroupShapeChoiceChoice;
    match element {
        Choice::Sp(s) => s.nv_sp_pr.as_deref()?.c_nv_pr.as_deref()?.id,
        Choice::Pic(s) => s.nv_pic_pr.as_deref()?.c_nv_pr.as_deref()?.id,
        Choice::CxnSp(s) => s.nv_cxn_sp_pr.as_deref()?.c_nv_pr.as_deref()?.id,
        Choice::GraphicFrame(s) => s.nv_graphic_frame_pr.as_deref()?.c_nv_pr.as_deref()?.id,
        Choice::GrpSp(s) => s.nv_grp_sp_pr.as_deref()?.c_nv_pr.as_deref()?.id,
        _ => None,
    }
}

/// Keeps `clip` for `testing/powerpoint-probes/clipboard`, whose `paste` gives it to PowerPoint.
fn keep(name: &str, clip: &WrittenClip) {
    let kept = Path::new(env!("CARGO_TARGET_TMPDIR")).join("clips-written");
    fs::create_dir_all(&kept).expect("the target's folder for tests");
    fs::write(kept.join(format!("{name}.zip")), &clip.package).expect("the clip is kept");
}

/// The clip of the element numbered `id` on the first slide of `deck`.
fn written(deck: &Deck, id: i64) -> WrittenClip {
    let at = tree(deck)
        .choice
        .iter()
        .position(|element| number(element) == Some(id))
        .expect("the element stands on the slide");
    let clip = write_clip(&page(deck), &[vec![at]], &ReadLimits::default()).expect("a clip");
    keep(&id.to_string(), &clip);
    clip
}

/// The elements PowerPoint copied from the slides it copied too, with their numbers there.
const COPIED: &[(&str, &str, i64)] = &[
    ("links", "connector", 1_450_359_140),
    ("links", "group-linked", 533_341_964),
    ("media", "picture", 2_039_106_909),
    ("media", "video", 1_765_684_507),
    ("media", "audio", 782_569_886),
    ("motion", "text", 258_723_500),
    ("motion", "autoshape", 1_237_787_146),
    ("motion", "group", 1_868_967_122),
    ("chart", "chart", 763_476_424),
];

/// The box of a clip that holds one straight line without a height, as PowerPoint writes it and
/// as it is written here. PowerPoint counts no element without an area, and puts a line it copied
/// that way off the middle of the page it is pasted on; here the clip states the line's own box.
const LINE_BOX: [&str; 2] = [
    "<a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/>",
    "<a:ext cx=\"3960000\" cy=\"0\"/><a:chOff x=\"3240000\" y=\"2700000\"/><a:chExt cx=\"3960000\" cy=\"0\"/>",
];

#[test]
fn an_element_is_written_as_powerpoint_copies_it() {
    for (slides, name, id) in COPIED {
        let ours = written(&deck_of("slides", slides), *id);
        assert_eq!(ours.format, DRAWING, "{name}");
        let theirs = clip("drawing", name);
        let copied = drawing(&theirs).replace(LINE_BOX[0], LINE_BOX[1]);
        assert_eq!(drawing(&ours.package), copied, "{name}");
        let (ours, theirs) = (unzipped(&ours.package), unzipped(&theirs));
        assert_eq!(
            read_fragment::<a::ClipboardStyleSheet>(ours[THEME_PART].as_bytes()).expect("a theme"),
            read_fragment::<a::ClipboardStyleSheet>(theirs[THEME_PART].as_bytes())
                .expect("a theme"),
            "{name}"
        );
        let mut related = [kinds(&ours), kinds(&theirs)]
            .map(|kinds| kinds.into_values().collect::<Vec<String>>());
        related.iter_mut().for_each(|kinds| kinds.sort());
        assert_eq!(related[0], related[1], "{name}");
    }
}

/// A link keeps its address, and a jump names its slide by its number in the deck copied from.
#[test]
fn a_jump_is_written_by_the_number_of_its_slide() {
    let mut deck = deck_of("slides", "media");
    let shape = 557_156_687;
    let first = deck.slides[0].key.clone();
    let xml = drawing(&written(&deck, shape).package);
    assert_eq!(xml.matches("r:id=\"hyperlink\"").count(), 1, "{xml}");
    assert!(!xml.contains("r:id=\"slide\""), "{xml}");
    // The slide jumps nowhere once it was copied alone: point its link at the slide itself.
    let slide = std::sync::Arc::make_mut(&mut deck.slides[0]);
    for rel in &mut slide.rels {
        if rel.kind == RelKind::Hyperlink {
            rel.kind = typeslides_model::deck::SLIDE_RELATIONSHIP;
            rel.target = RelTarget::Product(typecore_model::relationship::ProductTarget::Unit(
                first.clone(),
            ));
        }
    }
    let package = written(&deck, shape).package;
    let xml = drawing(&package);
    assert!(
        xml.contains("r:id=\"\" action=\"ppaction://hlinksldjump?num=1\""),
        "{xml}"
    );
    let related: BTreeSet<String> = kinds(&unzipped(&package)).into_values().collect();
    assert_eq!(related, BTreeSet::from(["theme".to_owned()]));
}

/// A placeholder leaves its slide with the place, the size and the text styles it inherits, and
/// is none in the clip.
#[test]
fn a_placeholder_is_written_as_powerpoint_copies_it() {
    let deck = deck_of("slides", "links");
    let theirs = drawing(&clip("drawing", "placeholder"));
    let ours = drawing(&written(&deck, 559_756_767).package);
    // PowerPoint's clip holds the title of another slide of the same deck.
    let normal = |xml: &str| {
        let (head, rest) = xml.split_once("<a:sp>").expect("a shape");
        let (_, rest) = rest.split_once("<a:cNvSpPr>").expect("its properties");
        let (body, rest) = rest.split_once("<a:p>").expect("its words");
        let (_, tail) = rest.split_once("</a:p>").expect("one paragraph");
        format!("{head}{body}{tail}")
    };
    assert_eq!(normal(&ours), normal(&theirs));
}

/// A table alone goes under its own format, without a frame.
#[test]
fn a_table_alone_is_written_as_a_table() {
    let theirs = clip("table", "table");
    let deck = deck_of("table", "table");
    let ours = write_clip(&page(&deck), &[vec![0]], &ReadLimits::default()).expect("a clip");
    keep("table", &ours);
    assert_eq!(ours.format, TABLE);
    assert_eq!(drawing(&ours.package), drawing(&theirs));
    assert_eq!(
        read_clip(&ours.package).expect("the clip reads").kind,
        ClipKind::Table
    );
}

/// Several elements stand in one canvas as large as all of them; what the deck holds besides is
/// not in the package.
#[test]
fn elements_are_written_in_one_canvas_with_their_parts_alone() {
    let deck = deck_of("slides", "chart");
    let all: Vec<Vec<usize>> = (0..tree(&deck).choice.len()).map(|at| vec![at]).collect();
    let clip = write_clip(&page(&deck), &all, &ReadLimits::default()).expect("a clip");
    keep("several", &clip);
    let parts = unzipped(&clip.package);
    let charts = |parts: &BTreeMap<String, String>| {
        parts
            .keys()
            .filter(|name| name.starts_with("clipboard/charts/chart"))
            .count()
    };
    assert_eq!(charts(&parts), 2);
    assert!(parts.keys().all(|name| !name.starts_with("ppt/")));
    let words = write_clip(&page(&deck), &all[..1], &ReadLimits::default()).expect("a clip");
    assert_eq!(charts(&unzipped(&words.package)), 0);
    let again = read_clip(&clip.package).expect("the clip reads");
    let package = read(&again.package).expect("the package reads");
    let read_back = disassemble(&package).expect("a deck").deck;
    assert_eq!(tree(&read_back).choice.len(), all.len());
    assert_eq!(read_back.charts.len(), 2);
}

fn transform(element: &mut p::GroupShapeChoiceChoice) -> &mut a::Transform2D {
    match element {
        p::GroupShapeChoiceChoice::Sp(s) => s
            .sp_pr
            .as_deref_mut()
            .and_then(|props| props.xfrm.as_deref_mut())
            .expect("a place"),
        _ => panic!("a shape"),
    }
}

/// A member copied out of its group stands where the group showed it: scaled, mirrored and turned
/// with it.
#[test]
fn a_member_is_written_where_its_group_shows_it() {
    let mut deck = deck_of("slides", "motion");
    let group_number = 1_868_967_122;
    let slide = std::sync::Arc::make_mut(&mut deck.slides[0]);
    let choice = &mut slide
        .slide
        .c_sld
        .as_deref_mut()
        .and_then(|data| data.sp_tree.as_deref_mut())
        .expect("a shape tree")
        .choice;
    let at = choice
        .iter()
        .position(|element| number(element) == Some(group_number))
        .expect("the group");
    let p::GroupShapeChoiceChoice::GrpSp(group) = &mut choice[at] else {
        panic!("a group");
    };
    let point = |x, y| {
        Some(Box::new(a::Point2D {
            x: Some(Emu(x)),
            y: Some(Emu(y)),
            ..a::Point2D::default()
        }))
    };
    let size = |cx, cy| {
        Some(Box::new(a::PositiveSize2D {
            cx: Some(Emu(cx)),
            cy: Some(Emu(cy)),
            ..a::PositiveSize2D::default()
        }))
    };
    let quarter = Angle(90 * 60_000);
    let own = group
        .grp_sp_pr
        .as_deref_mut()
        .and_then(|props| props.xfrm.as_deref_mut())
        .expect("the group's place");
    // Twice as large as its members' coordinates, mirrored and turned by a quarter.
    (own.off, own.ext) = (point(1_000, 1_000), size(2_000, 1_000));
    (own.ch_off, own.ch_ext) = (point(0, 0), size(1_000, 500));
    (own.rot, own.flip_h) = (Some(quarter), Some(true));
    let member = transform(&mut group.choice[0]);
    (member.off, member.ext) = (point(0, 0), size(100, 200));
    (member.rot, member.flip_h, member.flip_v) = (None, None, None);

    let clip = write_clip(&page(&deck), &[vec![at, 0]], &ReadLimits::default()).expect("a clip");
    let parts = unzipped(&clip.package);
    let graphic: a::GraphicalObject =
        read_fragment(parts[DRAWING_PART].as_bytes()).expect("the drawing reads");
    let shape = graphic
        .graphic_data
        .as_deref()
        .and_then(|data| match data.content.as_slice() {
            [a::GraphicalObjectDataContentChoice::LockedCanvas(canvas)] => {
                match canvas.choice.as_slice() {
                    [a::GvmlGroupShapeChoiceChoice::Sp(shape)] => Some(shape.clone()),
                    _ => None,
                }
            }
            _ => None,
        })
        .expect("one shape");
    let place = shape
        .sp_pr
        .and_then(|props| props.xfrm)
        .expect("the shape's place");
    // The member's centre stands 900 left of and 300 above the group's; mirrored 900 right of
    // it, and turned 300 right of and 900 below it, about (2000, 1500).
    assert_eq!(
        (place.off, place.ext),
        (point(2_200, 2_200), size(200, 400))
    );
    assert_eq!((place.rot, place.flip_h), (Some(quarter), Some(true)));
}

/// What a placeholder takes from its layout names the layout's own files: they come along under
/// ids of their own.
#[test]
fn a_picture_a_placeholder_is_filled_with_by_its_layout_comes_along() {
    let mut deck = deck_of("slides", "media");
    let picture = deck.slides[0]
        .rels
        .iter()
        .find(|rel| rel.kind == RelKind::Image)
        .expect("a picture")
        .clone();
    let title = 1_718_875_324;
    let layout = &mut deck.masters[0].layouts[0];
    let same_id = deck.slides[0].rels[0].id.clone();
    layout.rels.push(Relationship {
        id: "rIdOfTheLayout".to_owned(),
        ..picture.clone()
    });
    assert_ne!(same_id, "rIdOfTheLayout");
    let shapes = &mut layout
        .layout
        .c_sld
        .as_deref_mut()
        .and_then(|data| data.sp_tree.as_deref_mut())
        .expect("a shape tree")
        .choice;
    let p::GroupShapeChoiceChoice::Sp(of_layout) = &mut shapes[0] else {
        panic!("the layout's title");
    };
    of_layout.sp_pr.get_or_insert_default().choice_2 = Some(
        a::ShapePropertiesChoice2Choice::BlipFill(Box::new(a::BlipFillProperties {
            blip: Some(Box::new(a::Blip {
                r_embed: Some("rIdOfTheLayout".to_owned()),
                ..a::Blip::default()
            })),
            ..a::BlipFillProperties::default()
        })),
    );
    let package = written(&deck, title).package;
    let xml = drawing(&package);
    assert!(xml.contains("<a:blip r:embed=\"image\"/>"), "{xml}");
    let files = unzipped(&package)
        .into_keys()
        .filter(|name| name.starts_with("clipboard/media/"))
        .count();
    assert_eq!(files, 1);
}

#[test]
fn a_place_without_an_element_is_refused() {
    let deck = deck_of("slides", "links");
    let limits = ReadLimits::default();
    for path in [vec![], vec![99], vec![0, 0]] {
        let refused = write_clip(&page(&deck), slice::from_ref(&path), &limits);
        assert!(
            matches!(&refused, Err(WriteClipError::NoElement(at)) if *at == path),
            "{refused:?}"
        );
    }
}
