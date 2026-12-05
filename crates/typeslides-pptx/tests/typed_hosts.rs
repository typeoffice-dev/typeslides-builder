//! Extension content the corpus places where the Open XML SDK declares nothing, read into
//! the typed hosts the model gives it: each deck's slides keep no opaque fragment of it,
//! and the package read back from its written copy equals the one read.

use std::fs;
use std::path::Path;

use typeslides_model::schema::p;
use typeslides_pptx::{Content, Package, Root};

fn corpus(deck: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing")
            .join(deck),
    )
    .unwrap()
}

/// The `prefix:local` names of the opaque fragments `package`'s slides keep.
fn opaque_in_slides(package: &Package) -> Vec<String> {
    let mut out = Vec::new();
    for part in &package.parts {
        let Content::Typed { root, .. } = &part.content else {
            continue;
        };
        if !part.name.starts_with("ppt/slides/slide") {
            continue;
        }
        for (owner, fragment) in root.opaque_fragments() {
            let (uri, local) = fragment.root_name().unwrap_or_default();
            let prefix = typecore_ooxml::NAMESPACES
                .iter()
                .find(|(_, u)| *u == uri)
                .map_or(uri.clone(), |(p, _)| p.to_string());
            out.push(format!("{prefix}:{local} in {owner}"));
        }
    }
    out
}

fn read_back(package: &Package) -> Package {
    let written = typeslides_pptx::write(package).unwrap();
    typeslides_pptx::read(&written).unwrap()
}

#[test]
fn math_settings_read_into_the_equation_that_states_them() {
    let package =
        typeslides_pptx::read(&corpus("corpus/decks/first-product/math-settings.pptx")).unwrap();
    assert_eq!(opaque_in_slides(&package), Vec::<String>::new());
    assert_eq!(read_back(&package), package);
}

#[test]
fn a_creation_id_on_the_slides_own_list_reads_typed() {
    let package =
        typeslides_pptx::read(&corpus("corpus/decks/first-product/chartex-box.pptx")).unwrap();
    assert_eq!(opaque_in_slides(&package), Vec::<String>::new());
    let ids: Vec<i64> = package
        .parts
        .iter()
        .filter_map(|part| match &part.content {
            Content::Typed {
                root: Root::Slide(slide),
                ..
            } => Some(slide.as_ref()),
            _ => None,
        })
        .flat_map(|slide: &p::Slide| slide.ext_lst.iter().flat_map(|l| l.ext.iter()))
        .filter_map(|ext| ext.creation_id.as_ref().and_then(|id| id.val))
        .collect();
    assert_eq!(ids.len(), 3, "{ids:?}");
    assert_eq!(read_back(&package), package);
}

/// No document places `a:xfrm` in `a:blip`, and PowerPoint 16.114 drops it on save and draws
/// the picture as without it (testing/powerpoint-probes/frames-and-pictures), so it stays
/// opaque.
#[test]
fn a_transform_inside_a_blip_stays_opaque() {
    let package =
        typeslides_pptx::read(&corpus("consistency/decks/transform-effect.pptx")).unwrap();
    let opaque = opaque_in_slides(&package);
    assert_eq!(opaque, vec!["a:xfrm in a:CT_Blip"; 4]);
}
