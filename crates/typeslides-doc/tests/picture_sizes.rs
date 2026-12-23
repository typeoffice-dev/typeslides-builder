//! An authored `Picture` of each format whose header states a size keeps the proportions
//! of its file inside a `Box`.

use crate::common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::theme;
use typecore_doc::Built;
use typecore_doc::Sources;
use typecore_model::assets::AssetSource;
use typecore_registry::{Node, Profiles};
use typeslides_doc::{DeckModel, lay_out};
use typeslides_model::schema::p;
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck, build_deck_with};

/// The picture's width in EMU; its height follows from the file's proportions.
const WIDTH_EMU: i64 = 1_440_000;

fn deck(picture: Node) -> Node {
    let master = Node::new("Master")
        .prop("id", "m".into())
        .child(theme())
        .child(Node::new("Layout").prop("id", "l".into()));
    // `start` keeps the flex container from stretching the picture across its own
    // proportions, which the aspect ratio would otherwise lose to.
    let slide = Node::new("Slide")
        .prop("layout", "l".into())
        .prop("alignItems", "start".into())
        .child(
            Node::new("Box")
                .prop("width", "10cm".into())
                .prop("alignItems", "start".into())
                .child(picture),
        );
    Node::new("Presentation").child(master).child(slide)
}

fn laid(root: &Node, files: &BTreeMap<String, Vec<u8>>) -> Built {
    let built = build_deck(&Registry::new(&PRESENTATION_COMPONENTS), root, files)
        .unwrap_or_else(|f| panic!("{f:?}"));
    lay_out(built, files, None).unwrap_or_else(|e| panic!("{e}"))
}

/// The frame size of the only picture on the slide, for a picture of `bytes` stated
/// 4 cm wide.
fn size_of_picture(path: &str, bytes: Vec<u8>) -> (i64, i64) {
    let mut files = BTreeMap::new();
    files.insert(path.to_owned(), bytes);
    let picture = Node::new("Picture")
        .keyed("pic")
        .prop("src", path.into())
        .prop("width", "4cm".into());
    let built = laid(&deck(picture), &files);
    let deck_model = DeckModel::of(&built);
    let tree = deck_model.deck.slides[0]
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
        .expect("the slide has a shape tree");
    let [p::GroupShapeChoiceChoice::Pic(pic)] = tree.choice.as_slice() else {
        panic!("{:?} is not one picture", tree.choice);
    };
    let ext = pic
        .sp_pr
        .as_deref()
        .and_then(|s| s.xfrm.as_deref())
        .and_then(|x| x.ext.as_deref())
        .expect("the picture has an extent");
    (
        ext.cx.expect("the extent has a cx").0,
        ext.cy.expect("the extent has a cy").0,
    )
}

/// A 2 to 1 picture of each format, so a swapped width and height doubles the height
/// instead of halving the width.
const HALF: (i64, i64) = (WIDTH_EMU, WIDTH_EMU / 2);

fn emf() -> Vec<u8> {
    // The frame is 25.4 by 12.7 mm: 1 by 0.5 inch, 96 by 48 px.
    let mut b = Vec::new();
    b.extend(1u32.to_le_bytes());
    b.extend(88u32.to_le_bytes());
    b.extend([0u8; 16]);
    for v in [0i32, 0, 2540, 1270] {
        b.extend(v.to_le_bytes());
    }
    b.extend(b" EMF");
    b
}

fn wmf() -> Vec<u8> {
    // The box is 1440 by 720 units at 1440 units per inch.
    let mut b = vec![0xD7, 0xCD, 0xC6, 0x9A, 0, 0];
    for v in [0i16, 0, 1440, 720] {
        b.extend(v.to_le_bytes());
    }
    b.extend(1440u16.to_le_bytes());
    b.extend([0u8; 6]);
    b
}

fn tiff() -> Vec<u8> {
    // Big endian, `ImageWidth` 40 and `ImageLength` 20 as SHORT values.
    let mut b = b"MM\0*\0\0\0\x08".to_vec();
    b.extend(2u16.to_be_bytes());
    for (tag, value) in [(256u16, 40u16), (257, 20)] {
        b.extend(tag.to_be_bytes());
        b.extend(3u16.to_be_bytes());
        b.extend(1u32.to_be_bytes());
        b.extend(value.to_be_bytes());
        b.extend([0u8; 2]);
    }
    b.extend(0u32.to_be_bytes());
    b
}

fn webp() -> Vec<u8> {
    // A `VP8X` canvas of 40 by 20.
    let mut payload = vec![0u8; 4];
    payload.extend(&39u32.to_le_bytes()[..3]);
    payload.extend(&19u32.to_le_bytes()[..3]);
    let mut b = b"RIFF".to_vec();
    b.extend(22u32.to_le_bytes());
    b.extend(b"WEBPVP8X");
    b.extend(10u32.to_le_bytes());
    b.extend(payload);
    b
}

#[test]
fn an_emf_picture_keeps_its_frames_proportions() {
    assert_eq!(size_of_picture("media/chart.emf", emf()), HALF);
}

#[test]
fn a_wmf_picture_keeps_its_boxs_proportions() {
    assert_eq!(size_of_picture("media/chart.wmf", wmf()), HALF);
}

#[test]
fn a_tiff_picture_keeps_its_files_proportions() {
    assert_eq!(size_of_picture("media/scan.tif", tiff()), HALF);
}

#[test]
fn a_webp_picture_keeps_its_files_proportions() {
    assert_eq!(size_of_picture("media/photo.webp", webp()), HALF);
}

/// Files read again from a copy of them.
struct Copy(BTreeMap<String, Vec<u8>>);

impl AssetSource for Copy {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        self.0
            .get(path)
            .cloned()
            .ok_or_else(|| format!("no {path}"))
    }
}

#[test]
fn a_released_picture_is_read_again_to_size_it() {
    let files = BTreeMap::from([("media/p.tiff".to_string(), tiff())]);
    let mut sources = Sources::with_source(Arc::new(Copy(files.clone())), 0);
    for (path, bytes) in files {
        sources.insert(&path, bytes).unwrap();
    }
    sources.release();
    assert_eq!(sources.files().store_held().1, 0, "the picture is released");
    let picture = Node::new("Picture")
        .keyed("pic")
        .prop("src", "media/p.tiff".into())
        .prop("width", "4cm".into());
    let root = deck(picture);
    // `build_deck` reads every file to find the modules; the doc build reads only modules.
    let built = build_deck_with(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &root,
        &sources,
        &Profiles::default(),
    )
    .unwrap_or_else(|f| panic!("{f:?}"));
    let built = lay_out(built, &sources, None).unwrap_or_else(|e| panic!("{e}"));
    let deck_model = DeckModel::of(&built);
    let tree = deck_model.deck.slides[0]
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
        .expect("the slide has a shape tree");
    let [p::GroupShapeChoiceChoice::Pic(pic)] = tree.choice.as_slice() else {
        panic!("{:?} is not one picture", tree.choice);
    };
    let cy = pic
        .sp_pr
        .as_deref()
        .and_then(|s| s.xfrm.as_deref())
        .and_then(|x| x.ext.as_deref())
        .and_then(|e| e.cy)
        .expect("the picture has a height");
    assert_eq!(cy.0, HALF.1);
}
