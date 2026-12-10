//! The author's request that a deck open read-only (「항상 읽기 전용으로 열기」), which PowerPoint
//! 16.114 writes as `p1710:readonlyRecommended` in the presentation properties' extension
//! `{1BD7E111-0CB8-44D6-8891-C1BB2F81B7CC}`, imported as TSX and exported again comes back as
//! it was, typed, and the deck reports it.

use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;

use typeslides_doc::{export_pptx, import_pptx};
use typeslides_model::deck::{Deck, READONLY_RECOMMENDED_URI};
use typeslides_model::schema::{p, p1710};

/// The presentation properties with the read-only request in their extension list.
fn properties() -> p::PresentationProperties {
    p::PresentationProperties {
        ext_lst: Some(Box::new(p::PresentationPropertiesExtensionList {
            ext: vec![p::PresentationPropertiesExtension {
                uri: Some(READONLY_RECOMMENDED_URI.into()),
                readonly_recommended: Some(Box::new(p1710::ReadonlyRecommended {
                    val: Some(true),
                    ..Default::default()
                })),
                ..Default::default()
            }],
            ..Default::default()
        })),
        ..Default::default()
    }
}

/// A fixture's deck with `properties` as its presentation properties, written as a package.
fn package_with(properties: Option<p::PresentationProperties>) -> Vec<u8> {
    let bytes = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/fixtures/embedded-objects.pptx"),
    )
    .unwrap();
    let mut deck = typeslides_pptx::disassemble(&typeslides_pptx::read(&bytes).unwrap())
        .unwrap()
        .deck;
    deck.presentation_properties = properties;
    typeslides_pptx::write(&typeslides_pptx::assemble(&deck).unwrap()).unwrap()
}

/// The deck of `bytes` imported as TSX and exported again, with the exported package.
fn through_tsx(bytes: &[u8]) -> (Deck, Vec<u8>) {
    let imported = import_pptx(bytes).unwrap();
    let exported = export_pptx(&imported.files, "deck.tsx", None).unwrap();
    let deck = typeslides_pptx::disassemble(&typeslides_pptx::read(&exported).unwrap())
        .unwrap()
        .deck;
    (deck, exported)
}

/// The bytes of the `ppt/presProps.xml` part of the package `bytes`.
fn properties_part(bytes: &[u8]) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut part = zip.by_name("ppt/presProps.xml").unwrap();
    let mut out = Vec::new();
    part.read_to_end(&mut out).unwrap();
    out
}

#[test]
fn the_read_only_request_comes_back_through_tsx() {
    let source = package_with(Some(properties()));
    let (deck, exported) = through_tsx(&source);
    assert!(deck.readonly_recommended());
    assert_eq!(deck.presentation_properties, Some(properties()));
    assert_eq!(properties_part(&source), properties_part(&exported));
}

#[test]
fn a_deck_without_the_request_opens_for_editing() {
    let (deck, _) = through_tsx(&package_with(Some(p::PresentationProperties::default())));
    assert!(!deck.readonly_recommended());
}
