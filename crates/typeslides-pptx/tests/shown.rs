//! Hiding slides in a package as it is: only the slide part's root `show` attribute changes,
//! every other entry keeps the bytes it was stored with.

use std::collections::BTreeSet;
use std::io::{Cursor, Read};
use std::path::Path;

use typecore_package::ReadLimits;
use typeslides_pptx::{ShownError, SlideId, disassemble, read, set_slides_hidden};
use zip::ZipArchive;

fn fixture() -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/fixtures/embedded-objects.pptx"),
    )
    .unwrap()
}

/// The identifier of the slide a deck read from `package` holds at `at`.
pub(crate) fn slide_at(package: &[u8], at: usize) -> SlideId {
    let back = disassemble(&read(package).expect("reads")).expect("a deck");
    SlideId(back.slide_ids[&back.deck.slides[at].key])
}

/// Every entry's name, compression and stored (compressed) bytes, in ZIP order.
fn stored(package: &[u8]) -> Vec<(String, String, Vec<u8>)> {
    let mut zip = ZipArchive::new(Cursor::new(package)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut f = zip.by_index_raw(i).unwrap();
            let name = f.name().unwrap().into_owned();
            let method = format!("{:?}", f.compression());
            let mut raw = Vec::new();
            f.read_to_end(&mut raw).unwrap();
            (name, method, raw)
        })
        .collect()
}

fn part(package: &[u8], name: &str) -> String {
    let mut zip = ZipArchive::new(Cursor::new(package)).unwrap();
    let mut text = String::new();
    zip.by_name(name)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

fn root_tag(xml: &str) -> &str {
    let start = xml.find("<p:sld ").unwrap();
    &xml[start..start + xml[start..].find('>').unwrap() + 1]
}

/// The slide part the presentation lists second, by its relationships.
fn second_slide(package: &[u8]) -> String {
    let presentation = part(package, "ppt/presentation.xml");
    let ids: Vec<&str> = presentation
        .split("<p:sldId ")
        .skip(1)
        .map(|s| {
            s.split("r:id=\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap()
        })
        .collect();
    let rels = part(package, "ppt/_rels/presentation.xml.rels");
    let rel = rels
        .split("<Relationship ")
        .find(|r| r.contains(&format!("Id=\"{}\"", ids[1])))
        .unwrap();
    let target = rel
        .split("Target=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    format!(
        "ppt/{}",
        target.trim_start_matches('/').trim_start_matches("ppt/")
    )
}

#[test]
fn hiding_writes_show_0_on_that_slide_and_copies_every_other_entry_as_stored() {
    let original = fixture();
    let slide = second_slide(&original);
    let hidden = set_slides_hidden(
        &original,
        &BTreeSet::from([slide_at(&original, 1)]),
        true,
        &ReadLimits::default(),
        None,
    )
    .unwrap()
    .bytes;
    assert!(
        root_tag(&part(&hidden, &slide)).contains(" show=\"0\""),
        "{}",
        root_tag(&part(&hidden, &slide))
    );
    let (before, after) = (stored(&original), stored(&hidden));
    assert_eq!(before.len(), after.len());
    for (b, a) in before.iter().zip(&after) {
        assert_eq!(b.0, a.0, "entries keep their order");
        assert_eq!(b.1, a.1, "{} keeps its compression", b.0);
        if b.0 != slide {
            assert!(b.2 == a.2, "{} is copied as stored", b.0);
        }
    }
    let model = typeslides_pptx::read(&hidden).unwrap();
    assert_eq!(
        model.parts.len(),
        typeslides_pptx::read(&original).unwrap().parts.len()
    );
}

#[test]
fn showing_again_removes_the_attribute_and_gives_the_part_back_as_read() {
    let original = fixture();
    let slide = second_slide(&original);
    let limits = ReadLimits::default();
    let second = BTreeSet::from([slide_at(&original, 1)]);
    let hidden = set_slides_hidden(&original, &second, true, &limits, None)
        .unwrap()
        .bytes;
    let shown = set_slides_hidden(&hidden, &second, false, &limits, None)
        .unwrap()
        .bytes;
    assert!(!root_tag(&part(&shown, &slide)).contains("show="));
    assert_eq!(part(&shown, &slide), part(&original, &slide));
    for ((name, _, b), (_, _, a)) in stored(&original).iter().zip(&stored(&shown)) {
        if *name != slide {
            assert!(b == a, "{name} is copied as stored");
        }
    }
}

#[test]
fn a_slide_already_so_gives_the_package_back_unchanged() {
    let original = fixture();
    let same = set_slides_hidden(
        &original,
        &BTreeSet::from([0, 2].map(|at| slide_at(&original, at))),
        false,
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    assert!(same.bytes == original && same.warnings.is_empty());
}

#[test]
fn a_slide_the_presentation_does_not_list_is_refused() {
    let err = set_slides_hidden(
        &fixture(),
        &BTreeSet::from([SlideId(9)]),
        true,
        &ReadLimits::default(),
        None,
    )
    .unwrap_err();
    assert!(matches!(err, ShownError::NoSlide(SlideId(9))), "{err}");
}

/// POI's signed presentation, whose signature signs every slide.
fn signed() -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/package-files/signed/hello-world-signed.pptx"),
    )
    .unwrap()
}

#[test]
fn hiding_a_signed_slide_drops_the_signature_with_a_warning() {
    let shown = set_slides_hidden(
        &signed(),
        &BTreeSet::from([slide_at(&signed(), 0)]),
        true,
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    assert_eq!(shown.warnings.len(), 1, "{:?}", shown.warnings);
    let names: Vec<String> = typeslides_pptx::read(&shown.bytes)
        .unwrap()
        .parts
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert!(
        names.iter().all(|n| !n.starts_with("_xmlsignatures")),
        "{names:?}"
    );
}
