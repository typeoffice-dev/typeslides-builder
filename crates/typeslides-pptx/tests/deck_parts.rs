//! The parts SlideGlance 1's probe decks hold beside their slides come back as typed deck
//! parts, never as preserved ones, and are written back as read.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::thm15;
use typecore_package::DrawingRoot;
use typeslides_model::deck::SMART_TAGS_RELATIONSHIP;
use typeslides_pptx::{Content, Disassembled, Package, Root, assemble, disassemble, read, write};

/// The probe decks whose file names start with `prefix`.
fn decks(prefix: &str) -> Vec<PathBuf> {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/decks/first-product");
    let mut out: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(prefix) && n.ends_with(".pptx"))
        })
        .collect();
    out.sort();
    assert!(!out.is_empty(), "no deck starts with {prefix}");
    out
}

fn package(path: &Path) -> Package {
    read(&fs::read(path).unwrap()).unwrap()
}

/// The deck written and read back.
fn again(back: &Disassembled) -> Disassembled {
    let written = write(&assemble(&back.deck).unwrap()).unwrap();
    disassemble(&read(&written).unwrap()).unwrap()
}

/// How many typed parts of the package `is` accepts.
fn typed(package: &Package, is: impl Fn(&Root) -> bool) -> usize {
    package
        .parts
        .iter()
        .filter(|p| matches!(&p.content, Content::Typed { root, .. } if is(root)))
        .count()
}

/// How many relationships of `kind` the deck's slides keep.
fn slide_rels(back: &Disassembled, kind: RelKind) -> usize {
    back.deck
        .slides
        .iter()
        .flat_map(|s| &s.rels)
        .filter(|r| r.kind == kind)
        .count()
}

#[test]
fn extended_charts_are_deck_parts_with_their_style_and_colors() {
    for path in decks("chartex-") {
        let package = package(&path);
        let charts = typed(&package, |r| {
            matches!(r, Root::Drawing(DrawingRoot::ExtendedChart(_)))
        });
        let styles = typed(&package, |r| {
            matches!(r, Root::Drawing(DrawingRoot::ChartStyle(_)))
        });
        let colors = typed(&package, |r| {
            matches!(r, Root::Drawing(DrawingRoot::ChartColorStyle(_)))
        });
        assert!(charts > 0, "{}", path.display());
        let back = disassemble(&package).unwrap();
        let deck = &back.deck;
        assert_eq!(deck.extended_charts.len(), charts, "{}", path.display());
        let with_style = deck.extended_charts.iter().filter(|c| c.style.is_some());
        assert_eq!(with_style.count(), styles, "{}", path.display());
        let with_colors = deck.extended_charts.iter().filter(|c| c.colors.is_some());
        assert_eq!(with_colors.count(), colors, "{}", path.display());
        assert_eq!(
            slide_rels(&back, RelKind::ExtendedChart),
            charts,
            "{}",
            path.display()
        );
        assert!(
            deck.preserved_parts.is_empty(),
            "{}: {:?}",
            path.display(),
            deck.preserved_parts
        );
        assert!(
            back.dropped.iter().all(|d| !d.contains("charts/")),
            "{}: {:?}",
            path.display(),
            back.dropped
        );

        let again = again(&back);
        assert_eq!(again.deck.extended_charts, deck.extended_charts);
        for (a, b) in again.deck.slides.iter().zip(&deck.slides) {
            assert_eq!(a.rels, b.rels, "{}", path.display());
        }
    }
}

#[test]
fn an_extended_chart_is_written_with_its_style_and_colors_parts() {
    let back = disassemble(&package(&decks("chartex-box")[0])).unwrap();
    let written = assemble(&back.deck).unwrap();
    let names: Vec<&str> = written.parts.iter().map(|p| p.name.as_str()).collect();
    // Each chart's style and colors parts take the chart's own number.
    assert!(!back.deck.extended_charts.is_empty());
    for n in 1..=back.deck.extended_charts.len() {
        for name in [
            format!("ppt/charts/chartEx{n}.xml"),
            format!("ppt/charts/style{n}.xml"),
            format!("ppt/charts/colors{n}.xml"),
            format!("ppt/charts/_rels/chartEx{n}.xml.rels"),
        ] {
            assert!(names.contains(&name.as_str()), "{name} in {names:?}");
        }
    }
    let target = back.deck.slides[0]
        .rels
        .iter()
        .find(|r| r.kind == RelKind::ExtendedChart)
        .map(|r| r.target.clone());
    assert_eq!(target, Some(RelTarget::ExtendedChart(0)));
}

#[test]
fn ink_content_parts_are_ink_files_of_the_deck() {
    for path in decks("ink") {
        let package = package(&path);
        let parts = package
            .parts
            .iter()
            .filter(|p| p.name.starts_with("ppt/ink/"))
            .count();
        assert!(parts > 0, "{}", path.display());
        let back = disassemble(&package).unwrap();
        let mut targets: Vec<&RelTarget> = back
            .deck
            .slides
            .iter()
            .flat_map(|s| &s.rels)
            .filter(|r| matches!(r.kind, RelKind::Ink | RelKind::InkXml))
            .map(|r| &r.target)
            .collect();
        targets.sort();
        targets.dedup();
        assert_eq!(targets.len(), parts, "{}", path.display());
        assert!(
            targets
                .iter()
                .all(|t| matches!(t, RelTarget::Asset(p) if p.starts_with("ink/"))),
            "{}: {targets:?}",
            path.display()
        );
        assert!(
            back.deck.preserved_parts.is_empty(),
            "{}: {:?}",
            path.display(),
            back.deck.preserved_parts
        );

        let written = assemble(&back.deck).unwrap();
        let types = written
            .parts
            .iter()
            .find(|p| p.name == "[Content_Types].xml")
            .and_then(|p| match &p.content {
                Content::Xml(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
                _ => None,
            })
            .unwrap_or_default();
        assert!(
            types.contains(
                r#"<Override PartName="/ppt/ink/ink1.xml" ContentType="application/inkml+xml"/>"#
            ),
            "{}: {types}",
            path.display()
        );
        let again = again(&back);
        for (a, b) in again.deck.slides.iter().zip(&back.deck.slides) {
            assert_eq!(a.rels, b.rels, "{}", path.display());
        }
    }
}

/// PowerPoint draws a content part related by the `inkXml` type as nothing and the same
/// part related as custom XML as ink (`testing/powerpoint-probes/ink-relationship`), so
/// each type is read as its own kind and written back as it was.
#[test]
fn an_ink_xml_relationship_keeps_its_type_and_custom_xml_ink_keeps_its_own() {
    for (deck, kind, written) in [
        (
            "ink-inkxml-rel",
            RelKind::InkXml,
            "http://schemas.microsoft.com/office/2011/relationships/inkXml",
        ),
        (
            "ink-bare",
            RelKind::Ink,
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml",
        ),
    ] {
        let back = disassemble(&package(&decks(deck)[0])).unwrap();
        let ink: Vec<RelKind> = back.deck.slides[0]
            .rels
            .iter()
            .filter(|r| matches!(&r.target, RelTarget::Asset(p) if p.starts_with("ink/")))
            .map(|r| r.kind)
            .collect();
        assert_eq!(ink, [kind], "{deck}");
        let rels = text_of(
            &assemble(&back.deck).unwrap(),
            "ppt/slides/_rels/slide1.xml.rels",
        );
        assert!(
            rels.contains(&format!(r#"Type="{written}" Target="../ink/ink1.xml""#)),
            "{deck}: {rels}"
        );
    }
}

/// The text of part `name` of a package as written.
fn text_of(package: &Package, name: &str) -> String {
    package
        .parts
        .iter()
        .find(|p| p.name == name)
        .and_then(|p| match &p.content {
            Content::Xml(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
            _ => None,
        })
        .unwrap_or_default()
}

#[test]
fn a_caption_track_is_a_webvtt_file_or_an_address_and_reads_back() {
    // No corpus deck holds a caption track (MS-PPTX 2.1.3), so one is added to a deck.
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/generated/latin-bullets.pptx");
    let mut deck = disassemble(&package(&path)).unwrap().deck;
    assert!(
        deck.slides
            .iter()
            .flat_map(|s| &s.rels)
            .all(|r| r.kind != RelKind::Track)
    );
    deck.assets
        .insert("media/captions.vtt".into(), b"WEBVTT\n\n".to_vec());
    Arc::make_mut(&mut deck.slides[0]).rels.push(Relationship {
        id: "rIdT1".into(),
        kind: RelKind::Track,
        target: RelTarget::Asset("media/captions.vtt".into()),
    });
    Arc::make_mut(&mut deck.slides[0]).rels.push(Relationship {
        id: "rIdT2".into(),
        kind: RelKind::Track,
        target: RelTarget::External("https://example.org/captions.vtt".into()),
    });

    let written = assemble(&deck).unwrap();
    let types = text_of(&written, "[Content_Types].xml");
    assert!(
        types.contains(r#"<Default Extension="vtt" ContentType="text/vtt"/>"#),
        "{types}"
    );
    let rels = text_of(&written, "ppt/slides/_rels/slide1.xml.rels");
    assert!(
        rels.contains(r#"<Relationship Id="rIdT1" Type="http://schemas.microsoft.com/office/2017/04/relationships/track" Target="../media/captions.vtt"/>"#),
        "{rels}"
    );
    assert!(
        rels.contains(r#"Target="https://example.org/captions.vtt" TargetMode="External""#),
        "{rels}"
    );

    let back = disassemble(&read(&write(&written).unwrap()).unwrap()).unwrap();
    assert!(
        back.dropped.iter().all(|d| !d.contains("track")),
        "{:?}",
        back.dropped
    );
    assert_eq!(back.deck.slides[0].rels, deck.slides[0].rels);
    assert_eq!(
        back.deck.assets.get("media/captions.vtt").as_deref(),
        Some(&b"WEBVTT\n\n"[..])
    );
}

#[test]
fn smart_tags_are_a_file_of_the_presentation_and_read_back() {
    // No corpus deck holds them; PowerPoint's own type tables give the relationship and
    // content types.
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/generated/latin-bullets.pptx");
    let mut deck = disassemble(&package(&path)).unwrap().deck;
    deck.assets
        .insert("smartTags.bin".into(), vec![0x0f, 0x00, 0x06, 0x14]);
    deck.presentation_rels.push(Relationship {
        id: "rIdS1".into(),
        kind: SMART_TAGS_RELATIONSHIP,
        target: RelTarget::Asset("smartTags.bin".into()),
    });

    let written = assemble(&deck).unwrap();
    let rels = text_of(&written, "ppt/_rels/presentation.xml.rels");
    let types = text_of(&written, "[Content_Types].xml");
    let at = rels
        .find(r#"Id="rIdS1""#)
        .unwrap_or_else(|| panic!("{rels}"));
    let entry = &rels[at..at + rels[at..].find("/>").unwrap()];
    assert!(
        entry
            .contains(r#"Type="http://schemas.microsoft.com/office/2006/relationships/smartTags""#),
        "{entry}"
    );
    let name = entry
        .split(r#"Target=""#)
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    assert!(
        types.contains(&format!(
            r#"<Override PartName="/ppt/{name}" ContentType="application/vnd.ms-powerpoint.smartTags"/>"#
        )),
        "{types}"
    );

    let back = disassemble(&read(&write(&written).unwrap()).unwrap()).unwrap();
    assert!(
        back.deck.preserved_parts.is_empty(),
        "{:?}",
        back.deck.preserved_parts
    );
    let kept: Vec<&Relationship> = back
        .deck
        .presentation_rels
        .iter()
        .filter(|r| r.kind == SMART_TAGS_RELATIONSHIP)
        .collect();
    assert_eq!(kept.len(), 1, "{:?}", back.deck.presentation_rels);
    let RelTarget::Asset(path) = &kept[0].target else {
        panic!("{:?}", kept[0])
    };
    assert_eq!(
        back.deck.assets.get(path).as_deref(),
        Some(&[0x0f, 0x00, 0x06, 0x14][..])
    );
}

const THEME_MANAGER: &[u8] =
    br#"<a:themeManager xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"/>"#;

/// A deck given two theme variants, each naming a theme manager file.
fn deck_with_theme_variants() -> typeslides_model::deck::Deck {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/generated/latin-bullets.pptx");
    let mut deck = disassemble(&package(&path)).unwrap().deck;
    let variant = |vid: &str, id: &str| thm15::ThemeVariant {
        name: Some("Wisp".into()),
        vid: Some(vid.into()),
        cx: Some(12192000),
        cy: Some(6858000),
        r_id: Some(id.into()),
        ..Default::default()
    };
    deck.theme_variants = Some(thm15::ThemeVariantList {
        theme_variant: vec![
            variant("{24B1A44C-C006-48B2-A4D7-E5549B3D8CD4}", "rIdV1"),
            variant("{54F6613E-5ED7-40ED-90A8-F639BE712C0E}", "rIdV2"),
        ],
        ..Default::default()
    });
    for (id, path) in [("rIdV1", "theme/base.xml"), ("rIdV2", "theme/variant1.xml")] {
        deck.assets.insert(path.into(), THEME_MANAGER.to_vec());
        deck.theme_variant_rels.push(Relationship {
            id: id.into(),
            kind: RelKind::ThemeVariant,
            target: RelTarget::Asset(path.into()),
        });
    }
    deck
}

#[test]
fn theme_variants_are_the_package_root_manager_powerpoint_themes_relate() {
    // PowerPoint's own themes (Office Themes/*.thmx) give the relationship type, part name
    // and content types; testing/powerpoint-probes/deck-files records them.
    let deck = deck_with_theme_variants();
    let written = assemble(&deck).unwrap();
    let root = text_of(&written, "_rels/.rels");
    assert!(
        root.contains(r#"Type="http://schemas.microsoft.com/office/2011/relationships/themeVariants" Target="themeVariants/themeVariantManager.xml""#),
        "{root}"
    );
    let types = text_of(&written, "[Content_Types].xml");
    assert!(
        types.contains(r#"<Override PartName="/themeVariants/themeVariantManager.xml" ContentType="application/vnd.ms-office.themeVariantManager+xml"/>"#),
        "{types}"
    );
    let manager = text_of(&written, "themeVariants/themeVariantManager.xml");
    assert!(manager.contains("<thm15:themeVariantManager "), "{manager}");
    assert!(
        manager.contains(r#"<thm15:themeVariant name="Wisp" vid="{54F6613E-5ED7-40ED-90A8-F639BE712C0E}" cx="12192000" cy="6858000" r:id="rIdV2"/>"#),
        "{manager}"
    );
    let rels = text_of(&written, "themeVariants/_rels/themeVariantManager.xml.rels");
    for id in ["rIdV1", "rIdV2"] {
        let at = rels
            .find(&format!(r#"Id="{id}""#))
            .unwrap_or_else(|| panic!("{rels}"));
        let entry = &rels[at..at + rels[at..].find("/>").unwrap()];
        assert!(
            entry.contains(r#"Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument""#),
            "{entry}"
        );
        let name = entry
            .split(r#"Target="../"#)
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap();
        assert!(
            types.contains(&format!(r#"<Override PartName="/{name}" ContentType="application/vnd.openxmlformats-officedocument.themeManager+xml"/>"#)),
            "{types}"
        );
    }
    // No shape, slide or presentation relates a variant.
    assert!(!text_of(&written, "ppt/_rels/presentation.xml.rels").contains("themeManager"));

    let back = disassemble(&read(&write(&written).unwrap()).unwrap()).unwrap();
    assert!(
        back.deck.preserved_parts.is_empty(),
        "{:?}",
        back.deck.preserved_parts
    );
    assert_eq!(back.deck.theme_variants, deck.theme_variants);
    assert_eq!(back.deck.theme_variant_rels.len(), 2);
    for (read_back, given) in back
        .deck
        .theme_variant_rels
        .iter()
        .zip(&deck.theme_variant_rels)
    {
        assert_eq!((&read_back.id, read_back.kind), (&given.id, given.kind));
        let RelTarget::Asset(path) = &read_back.target else {
            panic!("{read_back:?}")
        };
        assert_eq!(back.deck.assets.get(path).as_deref(), Some(THEME_MANAGER));
    }
    let again = again(&back);
    assert_eq!(again.deck.theme_variants, deck.theme_variants);
}

#[test]
fn a_theme_variant_manager_in_powerpoints_own_spelling_reads_as_the_deck_writes_it() {
    // PowerPoint's themes write the root with the prefix `t` and relate it by an absolute
    // target; neither changes what the deck reads.
    let deck = deck_with_theme_variants();
    let mut written = assemble(&deck).unwrap();
    for part in &mut written.parts {
        let Content::Xml(bytes) = &mut part.content else {
            continue;
        };
        let text = String::from_utf8(bytes.clone()).unwrap();
        let text = match part.name.as_str() {
            "_rels/.rels" => text.replace(
                r#"Target="themeVariants/themeVariantManager.xml""#,
                r#"Target="/themeVariants/themeVariantManager.xml""#,
            ),
            "themeVariants/themeVariantManager.xml" => text
                .replace("thm15:", "t:")
                .replace("xmlns:thm15=", "xmlns:t="),
            _ => continue,
        };
        *bytes = text.into_bytes();
    }
    assert!(
        text_of(&written, "themeVariants/themeVariantManager.xml").contains("<t:themeVariant ")
    );
    let back = disassemble(&read(&write(&written).unwrap()).unwrap()).unwrap();
    assert!(
        back.deck.preserved_parts.is_empty(),
        "{:?}",
        back.deck.preserved_parts
    );
    assert_eq!(back.deck.theme_variants, deck.theme_variants);
    assert_eq!(back.deck.theme_variant_rels.len(), 2);
}
