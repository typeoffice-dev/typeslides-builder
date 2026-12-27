use std::fs;
use std::io::{Cursor, Read};

use super::*;

const DECKS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testing/corpus/decks/first-product"
);

fn deck(name: &str) -> Vec<u8> {
    fs::read(format!("{DECKS}/{name}")).unwrap()
}

fn entries(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = BTreeMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut v = Vec::new();
        f.read_to_end(&mut v).unwrap();
        out.insert(f.name().unwrap().into_owned(), v);
    }
    out
}

/// The entries whose bytes differ between `a` and `b`, or that one of them lacks.
fn differing(a: &[u8], b: &[u8]) -> BTreeSet<String> {
    let (a, b) = (entries(a), entries(b));
    a.keys()
        .chain(b.keys())
        .filter(|k| a.get(*k) != b.get(*k))
        .cloned()
        .collect()
}

/// The identifier of the slide a deck read from `package` holds at `at`.
fn slide_at(package: &[u8], at: usize) -> SlideId {
    let back = crate::disassemble(&crate::read(package).expect("reads")).expect("a deck");
    SlideId(back.slide_ids[&back.deck.slides[at].key])
}

const FRAME: InkFrame = InkFrame {
    x: 2_540_160,
    y: 2_540_160,
    cx: 7_620_120,
    cy: 1_185_480,
};

#[test]
fn an_added_part_writes_the_slide_its_rels_the_content_types_and_the_part() {
    let original = deck("ink-bare.pptx");
    let written = set_slide_ink(
        &original,
        slide_at(&original, 0),
        &[InkPartEdit::Add {
            part: "ppt/ink/ink7.xml".to_string(),
            inkml: b"<inkml:ink xmlns:inkml=\"http://www.w3.org/2003/InkML\"/>".to_vec(),
            frame: FRAME,
            shape: 2,
        }],
        &ReadLimits::default(),
        None,
    )
    .unwrap()
    .bytes;
    let part = "ppt/ink/ink7.xml".to_string();
    let changed = differing(&original, &written);
    let slide = "ppt/slides/slide1.xml".to_string();
    let expected: BTreeSet<String> = [
        slide.clone(),
        "ppt/slides/_rels/slide1.xml.rels".to_string(),
        CONTENT_TYPES.to_string(),
        part.clone(),
    ]
    .into();
    assert_eq!(changed, expected);
    let after = entries(&written);
    let xml = String::from_utf8(after[&slide].clone()).unwrap();
    assert!(xml.contains("Requires=\"p14\""), "{xml}");
    // Shape 2 is taken, so the part takes the first past every shape's.
    let before = String::from_utf8(entries(&original)[&slide].clone()).unwrap();
    let last = shape_ids(before.as_bytes())
        .unwrap()
        .last()
        .copied()
        .unwrap();
    assert!(
        xml.contains(&format!("<p14:cNvPr id=\"{}\"", last + 1)),
        "{xml}"
    );
    assert!(xml.contains("<a:off xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" x=\"2540160\" y=\"2540160\"/>"));
    let types = String::from_utf8(after[CONTENT_TYPES].clone()).unwrap();
    assert!(types.contains(&format!(
        "<Override PartName=\"/{part}\" ContentType=\"application/inkml+xml\"/>"
    )));
    // The written slide reads as XML and relates the part.
    let rels = parse_rels(&slide, &after["ppt/slides/_rels/slide1.xml.rels"]).unwrap();
    let rel = rels.iter().find(|r| r.target == part).unwrap();
    assert_eq!(rel.kind, INK_RELATIONSHIP);
    assert!(
        find_content_part(xml.as_bytes(), &rel.id)
            .unwrap()
            .is_some()
    );
}

#[test]
fn a_part_added_then_removed_writes_the_package_back_as_it_was_but_the_bytes_of_its_parts() {
    let original = deck("ink-bare.pptx");
    let limits = ReadLimits::default();
    let added = set_slide_ink(
        &original,
        slide_at(&original, 0),
        &[InkPartEdit::Add {
            part: "ppt/ink/ink9.xml".to_string(),
            inkml: b"<x/>".to_vec(),
            frame: FRAME,
            shape: 99,
        }],
        &limits,
        None,
    )
    .unwrap()
    .bytes;
    let removed = set_slide_ink(
        &added,
        slide_at(&added, 0),
        &[InkPartEdit::Remove {
            part: "ppt/ink/ink9.xml".to_string(),
        }],
        &limits,
        None,
    )
    .unwrap()
    .bytes;
    assert!(differing(&original, &removed).is_empty());
}

#[test]
fn a_replaced_part_keeps_its_name_and_element_and_takes_the_new_frame() {
    let original = deck("ink.pptx");
    let before = entries(&original);
    let slide = "ppt/slides/slide1.xml";
    let rels = parse_rels(slide, &before["ppt/slides/_rels/slide1.xml.rels"]).unwrap();
    let ink = rels
        .iter()
        .find(|r| r.target.starts_with("ppt/ink/"))
        .unwrap()
        .target
        .clone();
    let written = set_slide_ink(
        &original,
        slide_at(&original, 0),
        &[InkPartEdit::Replace {
            part: ink.clone(),
            inkml: b"<y/>".to_vec(),
            frame: FRAME,
        }],
        &ReadLimits::default(),
        None,
    )
    .unwrap()
    .bytes;
    let changed = differing(&original, &written);
    // The relationships and content types are written again with the same content.
    let after = entries(&written);
    assert_eq!(after[&ink], b"<y/>");
    assert!(changed.contains(slide) && changed.contains(&ink));
    assert!(changed.iter().all(|p| {
        [
            slide,
            ink.as_str(),
            CONTENT_TYPES,
            "ppt/slides/_rels/slide1.xml.rels",
        ]
        .contains(&p.as_str())
    }));
    let xml = String::from_utf8(after[slide].clone()).unwrap();
    assert!(xml.contains("cx=\"7620120\" cy=\"1185480\""), "{xml}");
}

#[test]
fn a_removed_part_takes_its_alternate_content_relationship_type_and_entry() {
    let original = deck("ink.pptx");
    let before = entries(&original);
    let slide = "ppt/slides/slide1.xml";
    let rels = parse_rels(slide, &before["ppt/slides/_rels/slide1.xml.rels"]).unwrap();
    let ink = rels
        .iter()
        .find(|r| r.target.starts_with("ppt/ink/"))
        .unwrap()
        .clone();
    let written = set_slide_ink(
        &original,
        slide_at(&original, 0),
        &[InkPartEdit::Remove {
            part: ink.target.clone(),
        }],
        &ReadLimits::default(),
        None,
    )
    .unwrap()
    .bytes;
    let after = entries(&written);
    assert!(!after.contains_key(&ink.target));
    let xml = String::from_utf8(after[slide].clone()).unwrap();
    assert!(!xml.contains(&format!("r:id=\"{}\"", ink.id)));
    assert_eq!(
        xml.matches("<mc:AlternateContent").count() + 1,
        String::from_utf8_lossy(&before[slide])
            .matches("<mc:AlternateContent")
            .count(),
    );
    let types = String::from_utf8(after[CONTENT_TYPES].clone()).unwrap();
    assert!(!types.contains(&format!("/{}\"", ink.target)));
    assert!(
        parse_rels(slide, &after["ppt/slides/_rels/slide1.xml.rels"])
            .unwrap()
            .iter()
            .all(|r| r.id != ink.id)
    );
}

#[test]
fn a_content_part_is_found_bare_or_in_its_alternate_content() {
    let bare = br#"<p:spTree><p:contentPart r:id="rId2"><p14:xfrm><a:off x="1" y="2"/></p14:xfrm></p:contentPart></p:spTree>"#;
    let found = find_content_part(bare, "rId2").unwrap().unwrap();
    assert_eq!(&bare[found.outer.clone()], &bare[10..bare.len() - 11]);
    assert_eq!(found.xfrm.unwrap().1, "p14:");
    let wrapped = br#"<p:spTree><mc:AlternateContent><mc:Choice Requires="p14"><p:contentPart r:id="rId3"/></mc:Choice><mc:Fallback/></mc:AlternateContent></p:spTree>"#;
    let found = find_content_part(wrapped, "rId3").unwrap().unwrap();
    assert!(wrapped[found.outer.clone()].starts_with(b"<mc:AlternateContent>"));
    assert!(wrapped[found.outer].ends_with(b"</mc:AlternateContent>"));
    assert!(find_content_part(wrapped, "rId9").unwrap().is_none());
}

const CORPUS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testing/corpus/decks");

#[test]
fn a_slide_part_opening_with_a_byte_order_mark_takes_ink_where_its_tree_ends() {
    let original = fs::read(format!(
        "{CORPUS}/open-xml-sdk/uDbl_rprU_UnderlineDouble.pptx"
    ))
    .unwrap();
    let slide = "ppt/slides/slide1.xml";
    assert!(entries(&original)[slide].starts_with(b"\xEF\xBB\xBF"));
    let edit = InkPartEdit::Add {
        part: "ppt/ink/ink1.xml".to_string(),
        inkml: b"<x/>".to_vec(),
        frame: FRAME,
        shape: 2,
    };
    let added = set_slide_ink(
        &original,
        slide_at(&original, 0),
        &[edit],
        &ReadLimits::default(),
        None,
    )
    .unwrap()
    .bytes;
    let xml = String::from_utf8(entries(&added)[slide].clone()).unwrap();
    assert!(xml.contains("</mc:AlternateContent></p:spTree>"), "{xml}");
    let removed = set_slide_ink(
        &added,
        slide_at(&added, 0),
        &[InkPartEdit::Remove {
            part: "ppt/ink/ink1.xml".to_string(),
        }],
        &ReadLimits::default(),
        None,
    )
    .unwrap()
    .bytes;
    assert!(differing(&original, &removed).is_empty());
}

#[test]
fn the_slide_list_is_the_presentation_s_own_and_not_a_section_s() {
    // The deck's sections list `p14:sldId` elements too, which name no relationship.
    let original = fs::read(format!("{CORPUS}/shapecrawler/018.pptx")).unwrap();
    let presentation =
        String::from_utf8(entries(&original)["ppt/presentation.xml"].clone()).unwrap();
    assert!(presentation.contains("<p14:sldId "));
    set_slide_ink(
        &original,
        slide_at(&original, 0),
        &[InkPartEdit::Add {
            part: "ppt/ink/ink1.xml".to_string(),
            inkml: b"<x/>".to_vec(),
            frame: FRAME,
            shape: 2,
        }],
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    crate::set_slides_hidden(
        &original,
        &BTreeSet::from([slide_at(&original, 0)]),
        true,
        &ReadLimits::default(),
        None,
    )
    .unwrap();
}

#[test]
fn a_part_whose_name_an_entry_takes_is_refused() {
    let original = deck("ink.pptx");
    let err = set_slide_ink(
        &original,
        slide_at(&original, 0),
        &[InkPartEdit::Add {
            part: "ppt/ink/ink1.xml".to_string(),
            inkml: b"<x/>".to_vec(),
            frame: FRAME,
            shape: 2,
        }],
        &ReadLimits::default(),
        None,
    )
    .unwrap_err();
    assert!(matches!(err, InkError::Taken(_)), "{err}");
}

#[test]
fn a_part_drawn_with_an_ink_effect_requires_the_ink_effects() {
    // PowerPoint 16.114 writes its pencil's part with `Requires="p14 aink"`.
    let original = deck("ink-bare.pptx");
    let written = set_slide_ink(
        &original,
        slide_at(&original, 0),
        &[InkPartEdit::Add {
            part: "ppt/ink/ink7.xml".to_string(),
            inkml: b"<inkml:ink xmlns:inkml=\"http://www.w3.org/2003/InkML\"><inkml:definitions><inkml:brush xml:id=\"br0\"><inkml:brushProperty name=\"inkEffects\" value=\"pencil\"/></inkml:brush></inkml:definitions></inkml:ink>".to_vec(),
            frame: FRAME,
            shape: 2,
        }],
        &ReadLimits::default(), None,
)
    .unwrap();
    let xml = String::from_utf8(entries(&written.bytes)["ppt/slides/slide1.xml"].clone()).unwrap();
    assert!(
        xml.contains("xmlns:aink=\"http://schemas.microsoft.com/office/drawing/2016/ink\" Requires=\"p14 aink\""),
        "{xml}"
    );
}

#[test]
fn inking_a_signed_slide_drops_the_signature_with_a_warning() {
    let original = fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/package-files/signed/hello-world-signed.pptx"
    ))
    .unwrap();
    let written = set_slide_ink(
        &original,
        slide_at(&original, 0),
        &[InkPartEdit::Add {
            part: "ppt/ink/ink1.xml".to_string(),
            inkml: b"<x/>".to_vec(),
            frame: FRAME,
            shape: 2,
        }],
        &ReadLimits::default(),
        None,
    )
    .unwrap();
    assert_eq!(written.warnings.len(), 1, "{:?}", written.warnings);
    assert!(
        entries(&written.bytes)
            .keys()
            .all(|n| !n.starts_with("_xmlsignatures")),
        "{:?}",
        entries(&written.bytes).keys().collect::<Vec<_>>()
    );
}

/// The deck with the first shape number of its slide written as `id`.
fn with_first_shape_number(original: &[u8], id: &str) -> Vec<u8> {
    with_slide(original, |xml| {
        let at = xml.find("<p:cNvPr id=\"").unwrap() + "<p:cNvPr id=\"".len();
        let end = at + xml[at..].find('"').unwrap();
        format!("{}{id}{}", &xml[..at], &xml[end..])
    })
}

/// The deck with its first slide written as `change` makes it.
fn with_slide(original: &[u8], change: impl Fn(&str) -> String) -> Vec<u8> {
    use std::io::Write;
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries(original) {
        let data = if name == "ppt/slides/slide1.xml" {
            change(str::from_utf8(&data).unwrap()).into_bytes()
        } else {
            data
        };
        out.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// A shape number at the edge of what the type holds, or past it, in the slide leaves the part a
/// number the slide does not hold, not the largest plus one.
#[test]
fn a_shape_number_at_the_edge_leaves_the_part_a_free_number() {
    for id in ["4294967295", "18446744073709551615"] {
        let original = with_first_shape_number(&deck("ink-bare.pptx"), id);
        let written = set_slide_ink(
            &original,
            slide_at(&original, 0),
            &[InkPartEdit::Add {
                part: "ppt/ink/ink7.xml".to_string(),
                inkml: b"<inkml:ink xmlns:inkml=\"http://www.w3.org/2003/InkML\"/>".to_vec(),
                frame: FRAME,
                shape: id.parse().unwrap(),
            }],
            &ReadLimits::default(),
            None,
        )
        .unwrap()
        .bytes;
        let slide = "ppt/slides/slide1.xml";
        let after = String::from_utf8(entries(&written)[slide].clone()).unwrap();
        let before = String::from_utf8(entries(&original)[slide].clone()).unwrap();
        let used = shape_ids(before.as_bytes()).unwrap();
        let new = shape_ids(after.as_bytes())
            .unwrap()
            .difference(&used)
            .copied()
            .collect::<Vec<_>>();
        assert_eq!(new.len(), 1, "{id}: {new:?}");
        assert!((1..=u64::from(u32::MAX)).contains(&new[0]), "{id}: {new:?}");
    }
}

/// The timing appears two shapes, and the slide states it for a reader of PowerPoint 2010's
/// extensions and for another: the ink's effect leaves both, the other shape's stays.
#[test]
fn an_effect_on_a_removed_part_leaves_the_slide_s_timing() {
    let appear = |shape: u64| {
        format!(
            "<p:set><p:cBhvr><p:cTn dur=\"1\"/><p:tgtEl><p:spTgt spid=\"{shape}\"/></p:tgtEl>\
             </p:cBhvr><p:to><p:strVal val=\"visible\"/></p:to></p:set>"
        )
    };
    let timing = |shapes: &[u64]| {
        let effects: String = shapes.iter().map(|s| appear(*s)).collect();
        format!(
            "<p:timing><p:tnLst><p:par><p:cTn id=\"1\" nodeType=\"tmRoot\"><p:childTnLst>{effects}\
             </p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"
        )
    };
    let stated = |shapes: &[u64]| {
        let timing = timing(shapes);
        format!(
            "<mc:AlternateContent xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\">\
             <mc:Choice xmlns:p14=\"http://schemas.microsoft.com/office/powerpoint/2010/main\" Requires=\"p14\">\
             {timing}</mc:Choice><mc:Fallback>{timing}</mc:Fallback></mc:AlternateContent>"
        )
    };
    let part = "ppt/ink/ink9.xml".to_string();
    let limits = ReadLimits::default();
    let add = InkPartEdit::Add {
        part: part.clone(),
        inkml: b"<x/>".to_vec(),
        frame: FRAME,
        shape: 99,
    };
    let bare = deck("ink-bare.pptx");
    let slide = slide_at(&bare, 0);
    let inked = set_slide_ink(&bare, slide, &[add], &limits, None)
        .unwrap()
        .bytes;
    let slide_of = |package: &[u8]| {
        String::from_utf8(entries(package)["ppt/slides/slide1.xml"].clone()).unwrap()
    };
    let removed = |shapes: &[u64]| {
        let timed = with_slide(&inked, |xml| {
            let end = xml.rfind("</p:sld>").unwrap();
            format!("{}{}{}", &xml[..end], stated(shapes), &xml[end..])
        });
        let remove = InkPartEdit::Remove { part: part.clone() };
        slide_of(
            &set_slide_ink(&timed, slide, &[remove], &limits, None)
                .unwrap()
                .bytes,
        )
    };
    let xml = removed(&[2, 99]);
    assert!(!xml.contains("spid=\"99\""), "{xml}");
    assert_eq!(xml.matches("spid=\"2\"").count(), 2, "{xml}");
    // A timing that names no shape removed keeps its bytes.
    assert!(removed(&[2]).contains(&stated(&[2])));
    assert!(!removed(&[99]).contains("p:timing"));
}
