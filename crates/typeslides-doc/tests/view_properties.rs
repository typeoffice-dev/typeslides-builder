//! A deck's grid settings (`p:viewPr`: `p:cSldViewPr@snapToGrid`, `@snapToObjects` and
//! `p:gridSpacing`) imported as TSX and exported again come back as they were, snapping off
//! as a new presentation writes it and snapping on as PowerPoint writes it once turned on. So do
//! the slides the outline view lists (`p:outlineViewPr/p:sldLst`) and the page the presentation
//! was published as (`p:presentationPr/p:htmlPubPr`), which their parts name by a relationship.

use std::fs;
use std::path::Path;

use typecore_doc::{DocError, Files};
use typecore_model::relationship::{ProductTarget, RelTarget, Relationship};
use typecore_model::schema::a;
use typecore_ooxml::value::Emu;
use typeslides_doc::{ENTRY, export_pptx, import_pptx};
use typeslides_model::deck::{Deck, PUBLISHED_PAGE_RELATIONSHIP, SLIDE_RELATIONSHIP};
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

/// The deck of the package `bytes`.
fn deck(bytes: &[u8]) -> Deck {
    typeslides_pptx::disassemble(&typeslides_pptx::read(bytes).unwrap())
        .unwrap()
        .deck
}

/// The deck of a fixture with what `edit` makes of it, written as a package.
fn package_of(edit: impl FnOnce(&mut Deck)) -> Vec<u8> {
    let bytes = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/fixtures/embedded-objects.pptx"),
    )
    .unwrap();
    let mut deck = deck(&bytes);
    edit(&mut deck);
    typeslides_pptx::write(&typeslides_pptx::assemble(&deck).unwrap()).unwrap()
}

/// The deck of a fixture with `view` as its view properties, written as a package.
fn package_with(view: p::ViewProperties) -> Vec<u8> {
    package_of(|deck| deck.view_properties = Some(view))
}

/// The view properties of `bytes` imported as TSX and exported again.
fn through_tsx(bytes: &[u8]) -> Option<p::ViewProperties> {
    let imported = import_pptx(bytes).unwrap();
    deck(&export_pptx(&imported.files, ENTRY, None).unwrap()).view_properties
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

/// A fixture whose outline view lists its first two slides, the second collapsed, the second
/// first.
fn with_an_outline() -> Vec<u8> {
    package_of(|deck| {
        let entry = |n: usize, collapse| p::OutlineViewSlideEntry {
            r_id: Some(format!("rId{n}")),
            collapse,
            ..Default::default()
        };
        let mut view = view(None);
        view.outline_view_pr = Some(Box::new(p::OutlineViewProperties {
            c_view_pr: view.slide_view_pr.as_ref().and_then(|slide| {
                let common = slide.c_sld_view_pr.as_ref()?;
                common.c_view_pr.clone()
            }),
            sld_lst: Some(Box::new(p::OutlineViewSlideList {
                sld: vec![entry(1, Some(true)), entry(2, None)],
                ..Default::default()
            })),
            ..Default::default()
        }));
        deck.view_properties = Some(view);
        deck.view_properties_rels = [(1, 1), (2, 0)]
            .map(|(n, slide): (usize, usize)| Relationship {
                id: format!("rId{n}"),
                kind: SLIDE_RELATIONSHIP,
                target: RelTarget::Product(ProductTarget::Unit(deck.slides[slide].key.clone())),
            })
            .into();
    })
}

/// The places of the slides the outline view of `deck` lists, each with whether it is collapsed.
fn outline(deck: &Deck) -> Vec<(usize, Option<bool>)> {
    let view = deck.view_properties.as_ref().expect("the view properties");
    let list = view.outline_view_pr.iter().flat_map(|o| &o.sld_lst);
    list.flat_map(|l| &l.sld)
        .map(|entry| {
            let rel = deck
                .view_properties_rels
                .iter()
                .find(|r| Some(&r.id) == entry.r_id.as_ref())
                .expect("a relationship");
            let RelTarget::Product(ProductTarget::Unit(key)) = &rel.target else {
                panic!("{rel:?}")
            };
            let slide = deck.slides.iter().position(|s| &s.key == key);
            (slide.expect("a slide of the deck"), entry.collapse)
        })
        .collect()
}

#[test]
fn the_slides_the_outline_view_lists_come_back_through_tsx() {
    let source = with_an_outline();
    let listed = [(1, Some(true)), (0, None)];
    assert_eq!(outline(&deck(&source)), listed);
    let imported = import_pptx(&source).unwrap();
    let exported = export_pptx(&imported.files, ENTRY, None).unwrap();
    assert_eq!(outline(&deck(&exported)), listed);
}

/// `files` with the text `from` of the deck module put in place by `to`.
fn written(files: &Files, from: &str, to: &str) -> Files {
    let mut files = files.clone();
    let text = String::from_utf8(files[ENTRY].clone()).unwrap();
    assert_eq!(text.matches(from).count(), 1, "{from}: {text}");
    files.insert(ENTRY.into(), text.replacen(from, to, 1).into_bytes());
    files
}

#[test]
fn an_outline_that_lists_a_slide_the_deck_lacks_is_told_by_its_key() {
    let imported = import_pptx(&with_an_outline()).unwrap();
    let files = written(
        &imported.files,
        "{ collapse: true, rId: \"slide:slide2\" }",
        "{ collapse: true, rId: \"slide:none\" }",
    );
    let Err(DocError::Model(findings)) = export_pptx(&files, ENTRY, None) else {
        panic!("the deck builds")
    };
    let messages: Vec<&str> = findings.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(messages, ["viewProperties: no slide has the key \"none\""]);
}

#[test]
fn the_page_a_presentation_was_published_as_comes_back_through_tsx() {
    let published = |deck: &Deck| {
        let page = deck.presentation_properties.as_ref()?.html_pub_pr.clone()?;
        let rel = deck
            .presentation_properties_rels
            .iter()
            .find(|r| Some(&r.id) == page.r_id.as_ref())?;
        Some((page.title, page.choice, rel.kind, rel.target.clone()))
    };
    for address in ["file:///C:/out/page.htm", "C:\\out\\page.htm", "page.htm"] {
        let source = package_of(|deck| {
            let properties = deck.presentation_properties.get_or_insert_default();
            properties.html_pub_pr = Some(Box::new(p::HtmlPublishProperties {
                r_id: Some("rId1".into()),
                title: Some("제목".into()),
                choice: Some(p::HtmlPublishPropertiesChoiceChoice::SldAll(Box::default())),
                ..Default::default()
            }));
            deck.presentation_properties_rels.push(Relationship {
                id: "rId1".into(),
                kind: PUBLISHED_PAGE_RELATIONSHIP,
                target: RelTarget::External(address.into()),
            });
        });
        let before = published(&deck(&source)).expect("a published page");
        assert_eq!(before.3, RelTarget::External(address.into()));
        let imported = import_pptx(&source).unwrap();
        let exported = export_pptx(&imported.files, ENTRY, None).unwrap();
        assert_eq!(published(&deck(&exported)), Some(before), "{address}");
    }
}
