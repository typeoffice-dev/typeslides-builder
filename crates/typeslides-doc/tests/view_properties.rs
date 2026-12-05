//! A deck's grid settings (`p:viewPr`: `p:cSldViewPr@snapToGrid`, `@snapToObjects` and
//! `p:gridSpacing`) imported as TSX and exported again come back as they were, snapping off
//! as a new presentation writes it and snapping on as PowerPoint writes it once turned on.

use std::fs;
use std::path::Path;

use typecore_model::schema::a;
use typecore_ooxml::value::Emu;
use typeslides_doc::{export_pptx, import_pptx};
use typeslides_model::grid::SnapGrid;
use typeslides_model::schema::p;

/// The view properties PowerPoint 16.114 writes for the grid, with snapping as `snap`
/// states it (`None`: the attribute left out).
fn view(snap: Option<bool>) -> p::ViewProperties {
    p::ViewProperties {
        slide_view_pr: Some(Box::new(p::SlideViewProperties {
            c_sld_view_pr: Some(Box::new(p::CommonSlideViewProperties {
                snap_to_grid: snap,
                c_view_pr: Some(Box::new(p::CommonViewProperties {
                    var_scale: Some(true),
                    scale: Some(Box::new(a::Scale2D {
                        sx: Some(Box::new(a::Ratio {
                            n: Some(119),
                            d: Some(100),
                            ..Default::default()
                        })),
                        sy: Some(Box::new(a::Ratio {
                            n: Some(119),
                            d: Some(100),
                            ..Default::default()
                        })),
                        ..Default::default()
                    })),
                    origin: Some(Box::new(a::Point2D {
                        x: Some(Emu(856)),
                        y: Some(Emu(184)),
                        ..Default::default()
                    })),
                    ..Default::default()
                })),
                guide_lst: Some(Box::default()),
                ..Default::default()
            })),
            ..Default::default()
        })),
        grid_spacing: Some(Box::new(a::PositiveSize2D {
            cx: Some(Emu(72_008)),
            cy: Some(Emu(72_008)),
            ..Default::default()
        })),
        ..Default::default()
    }
}

/// The deck of a fixture with `view` as its view properties, written as a package.
fn package_with(view: p::ViewProperties) -> Vec<u8> {
    let bytes = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/fixtures/embedded-objects.pptx"),
    )
    .unwrap();
    let mut deck = typeslides_pptx::disassemble(&typeslides_pptx::read(&bytes).unwrap())
        .unwrap()
        .deck;
    deck.view_properties = Some(view);
    typeslides_pptx::write(&typeslides_pptx::assemble(&deck).unwrap()).unwrap()
}

/// The view properties of `bytes` imported as TSX and exported again.
fn through_tsx(bytes: &[u8]) -> Option<p::ViewProperties> {
    let imported = import_pptx(bytes).unwrap();
    let exported = export_pptx(&imported.files, "deck.tsx", None).unwrap();
    typeslides_pptx::disassemble(&typeslides_pptx::read(&exported).unwrap())
        .unwrap()
        .deck
        .view_properties
}

/// The bytes of the `ppt/viewProps.xml` part of the package `bytes`.
fn view_part(bytes: &[u8]) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut part = zip.by_name("ppt/viewProps.xml").unwrap();
    let mut out = Vec::new();
    std::io::Read::read_to_end(&mut part, &mut out).unwrap();
    out
}

#[test]
fn snapping_off_and_its_spacing_come_back_through_tsx() {
    let source = package_with(view(Some(false)));
    let back = through_tsx(&source).expect("the view properties");
    assert_eq!(back, view(Some(false)));
    assert_eq!(
        SnapGrid::of(Some(&back)),
        SnapGrid {
            snap: false,
            spacing: (72_008, 72_008)
        }
    );
}

#[test]
fn snapping_on_comes_back_without_the_attribute() {
    let source = package_with(view(None));
    let back = through_tsx(&source).expect("the view properties");
    assert_eq!(back, view(None));
    assert!(SnapGrid::of(Some(&back)).snap);
}

#[test]
fn the_view_properties_part_is_written_byte_for_byte_after_the_round_trip() {
    for snap in [Some(false), None] {
        let source = package_with(view(snap));
        let imported = import_pptx(&source).unwrap();
        let exported = export_pptx(&imported.files, "deck.tsx", None).unwrap();
        assert_eq!(view_part(&source), view_part(&exported), "snap {snap:?}");
    }
}
