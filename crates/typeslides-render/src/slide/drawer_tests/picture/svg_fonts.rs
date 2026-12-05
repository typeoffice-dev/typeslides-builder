//! The text of an SVG picture on a slide, set in the faces its families resolve to.

use std::path::PathBuf;
use std::sync::Arc;

use typecore_font::{
    AppFonts, ArrivingSource, CjkPlatform, DirectorySource, FontReport, FontStep, FontSubstitution,
    InstalledFonts, app_font_files, deck_resolver, default_font_mapping,
};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};

use crate::slide::drawer_tests::text::Fonts;
use crate::test_support::{Fixture, four_colour_png};
use crate::{RenderOptions, SlideDrawing, draw_slide, render_slide};
use typecore_render::text::TextFonts;

/// A slide showing an SVG picture whose text asks for `family`, and the SVG it draws.
fn slide_svg(family: &str) -> (Vec<String>, String) {
    let fonts = Fonts::new();
    slide_svg_in(family, &fonts.options())
}

/// A slide holding one SVG picture whose `<text>` states `family` (an attribute, or nothing).
fn svg_fixture(family: &str) -> Fixture {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><text x="10" y="60" {family} font-size="40">Hg</text></svg>"#
    );
    let pic = concat!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="2" name="svg"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill>"#,
        r#"<a:blip r:embed="rIdP"><a:extLst><a:ext uri="{96DAC541-7B7A-43D3-8B79-37D633B846F1}">"#,
        r#"<asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:embed="rIdS"/>"#,
        r#"</a:ext></a:extLst></a:blip><a:stretch><a:fillRect/></a:stretch></p:blipFill>"#,
        r#"<p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></a:xfrm>"#,
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#
    );
    let image = |id: &str, path: &str| Relationship {
        id: id.to_owned(),
        kind: RelKind::Image,
        target: RelTarget::Asset(path.into()),
    };
    Fixture {
        slide: pic.to_owned(),
        assets: vec![
            ("media/p.png".into(), four_colour_png()),
            ("media/s.svg".into(), svg.into_bytes()),
        ],
        slide_rels: vec![image("rIdP", "media/p.png"), image("rIdS", "media/s.svg")],
        ..Fixture::default()
    }
}

/// [`slide_svg`] drawn with `options`.
fn slide_svg_in(family: &str, options: &RenderOptions<'_>) -> (Vec<String>, String) {
    let drawn = render_slide(&svg_fixture(family).deck(), 0, options).expect("a slide");
    let faces = drawn
        .list
        .faces()
        .iter()
        .map(|f| f.family.clone())
        .collect();
    let svg = drawn
        .list
        .images()
        .iter()
        .find(|i| i.format.is_svg())
        .map(|i| String::from_utf8(i.bytes.to_vec()).expect("UTF-8"))
        .expect("the SVG");
    (faces, svg)
}

#[test]
fn an_svg_pictures_text_is_set_in_the_face_its_family_resolves_to() {
    // The test fonts carry Calibri and Arial, both DejaVu Sans; a missing family draws Arial.
    let (faces, svg) = slide_svg(r#"font-family="NoSuchFace""#);
    assert_eq!(faces, ["DejaVu Sans"], "a slide with no text of its own");
    assert!(svg.contains(r#"font-family="DejaVu Sans""#), "{svg}");
    // With no family the root gains the default the text inherits.
    let (faces, svg) = slide_svg("");
    assert_eq!(faces, ["DejaVu Sans"]);
    assert!(
        svg.starts_with(r#"<svg font-family="DejaVu Sans""#),
        "{svg}"
    );
}

/// The directory the app font set is cached in (TypeCORE's `scripts/fetch-fonts.py`).
fn app_font_dir() -> PathBuf {
    typecore_font::env::FONTS.get().map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
        PathBuf::from,
    )
}

/// `family` drawn through the real chain with the installed faces on: the machine holds one
/// face, named Arial, that is not the app set's Arial, so the family a face is drawn in
/// tells where it was taken from. Returns the face families of the picture and its SVG.
fn drawn_with_an_installed_arial(family: &str) -> (Vec<String>, String) {
    let folder = std::env::temp_dir().join(format!("typeslides-svg-fonts-{}", std::process::id()));
    // A folder an earlier run left holds nothing this one reads.
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the folder is made");
    let arial = crate::typecore_dir::fixture_face("TypecoreTest-Shape-Arial-Regular.ttf");
    std::fs::write(folder.join("Arial.ttf"), arial).expect("the face is installed");
    let app = AppFonts::checked(DirectorySource::new(app_font_dir()))
        .expect("the app font set reads a face; run TypeCORE's scripts/fetch-fonts.py")
        .with_installed(Arc::new(InstalledFonts::in_directories(vec![
            folder.clone(),
        ])));
    let report = Arc::new(FontReport::new());
    let resolver = deck_resolver(&[], &Arc::new(app), &report).expect("no deck faces to parse");
    let mapping = default_font_mapping();
    let options = RenderOptions {
        text: Some(TextFonts {
            resolver: &resolver,
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        ..RenderOptions::default()
    };
    let drawn = slide_svg_in(family, &options);
    let _ = std::fs::remove_dir_all(&folder);
    drawn
}

#[test]
fn the_default_and_generic_faces_of_an_svg_picture_are_not_taken_from_the_machine() {
    // No family, a family nothing has, and the generic sans-serif all draw the default Arial,
    // the renderer's own choice: the app set's, never the machine's installed Arial.
    for family in [
        "",
        r#"font-family="NoSuchFace""#,
        r#"font-family="sans-serif""#,
    ] {
        let (faces, svg) = drawn_with_an_installed_arial(family);
        assert!(!faces.is_empty(), "{family}: no face in the table");
        assert!(
            faces.iter().all(|f| f != "Arial"),
            "{family}: the installed Arial was used: {faces:?}"
        );
        assert!(!svg.contains(r#"font-family="Arial""#), "{family}: {svg}");
    }
}

#[test]
fn a_family_an_svg_picture_names_is_asked_of_the_installed_faces() {
    let (faces, svg) = drawn_with_an_installed_arial(r#"font-family="Arial""#);
    assert!(faces.iter().any(|f| f == "Arial"), "{faces:?}");
    assert!(svg.contains(r#"font-family="Arial""#), "{svg}");
}

/// The app set with its essential groups arrived and every other file not yet.
fn shipped_fonts() -> Arc<AppFonts> {
    let source = ArrivingSource::new();
    for file in app_font_files().expect("the lock reads") {
        if file.essential {
            let bytes = std::fs::read(app_font_dir().join(&file.file))
                .expect("run TypeCORE's scripts/fetch-fonts.py");
            source.insert(file.file, Arc::new(bytes));
        }
    }
    Arc::new(AppFonts::new(source).expect("the lock reads"))
}

/// An SVG picture whose words name a family of a group not fetched is a font the slide waits
/// for, as a run's would be: the picture is not drawn in another face.
#[test]
fn an_svg_picture_naming_a_family_not_fetched_makes_the_slide_wait() {
    let app = shipped_fonts();
    let report = Arc::new(FontReport::new());
    let resolver = deck_resolver(&[], &app, &report).expect("no deck faces to parse");
    let mapping = default_font_mapping();
    let options = RenderOptions {
        text: Some(TextFonts {
            resolver: &resolver,
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        ..RenderOptions::default()
    };
    let deck = |family: &str| svg_fixture(&format!(r#"font-family="{family}""#)).deck();
    match draw_slide(&deck("Noto Sans JP, Arial"), 0, &options).expect("a slide") {
        SlideDrawing::Waiting(fonts) => assert_eq!(fonts.groups(), ["sans-jp"]),
        SlideDrawing::Drawn { .. } => panic!("the picture was drawn in another face"),
    }
    assert!(matches!(
        draw_slide(&deck("Arial"), 0, &options).expect("a slide"),
        SlideDrawing::Drawn { .. }
    ));
}

/// What drawing a slide with an SVG picture whose `<text>` states `family` reports, through
/// the app set's chain with every font present.
fn reported(family: &str) -> Vec<FontSubstitution> {
    let app = Arc::new(
        AppFonts::checked(DirectorySource::new(app_font_dir()))
            .expect("the app font set reads a face; run TypeCORE's scripts/fetch-fonts.py"),
    );
    let report = Arc::new(FontReport::new());
    let resolver = deck_resolver(&[], &app, &report).expect("no deck faces to parse");
    let mapping = default_font_mapping();
    let options = RenderOptions {
        text: Some(TextFonts {
            resolver: &resolver,
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        ..RenderOptions::default()
    };
    let deck = svg_fixture(&format!(r#"font-family="{family}""#)).deck();
    match draw_slide(&deck, 0, &options).expect("a slide") {
        SlideDrawing::Drawn { fonts, .. } => fonts.substituted,
        SlideDrawing::Waiting(fonts) => panic!("waits with every font present: {fonts:?}"),
    }
}

fn row(requested: &str, step: FontStep, used: &str) -> FontSubstitution {
    FontSubstitution {
        requested: requested.to_owned(),
        step,
        used: Some(used.to_owned()),
        file: None,
    }
}

/// A family an SVG picture names that another face draws is reported as a run's is, so the
/// slide's 「글꼴 대체」 lists it; a family drawn in its own face, or a generic one, is not. (The
/// root's default family, which the picture's `<text>` does not override at the root, is the
/// renderer's own Arial and reports as it does for a chart.)
#[test]
fn an_svg_pictures_family_drawn_in_another_face_is_reported() {
    let named = |family: &str, first: &str| -> Vec<FontSubstitution> {
        reported(family)
            .into_iter()
            .filter(|row| row.requested == first)
            .collect()
    };
    assert_eq!(
        named("Nonesuch Picture, Carlito", "Nonesuch Picture"),
        [row("Nonesuch Picture", FontStep::Listed, "Carlito")]
    );
    assert_eq!(
        named("Nonesuch Picture", "Nonesuch Picture"),
        [row("Nonesuch Picture", FontStep::Mapped, "Liberation Sans")]
    );
    assert_eq!(
        named("Calibri", "Calibri"),
        [row("Calibri", FontStep::Mapped, "Carlito")]
    );
    assert_eq!(named("Carlito", "Carlito"), []);
    assert_eq!(named("sans-serif", "sans-serif"), []);
}
