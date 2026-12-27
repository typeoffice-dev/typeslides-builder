//! A damaged package is refused as needing repair, and repaired on request as PowerPoint 16.114
//! repairs it (measured on copies of `poi/bug60993.pptx` damaged each way below, every one of
//! which PowerPoint asked to repair and repaired with its slide, text and layouts kept): a ZIP
//! whose end record or part of its central directory is lost, a slide without the content type
//! its relationship requires, and a slide layout the master names but the package lacks; and, on
//! copies of a deck of two masters (`testing/powerpoint-probes/missing-parts`), a slide or a slide
//! master the presentation lists but the package lacks, and a slide that follows no slide layout.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use typecore_package::ReadLimits;
use typecore_package::deferred::PackageOrigin;
use typecore_package::{RepairDate, Unlocking};
use typeslides_pptx::{
    Content, Package, PptxError, RepairLanguage, Root, ShownError, SlideId, assemble, disassemble,
    read, read_deferred_unlocked, read_unlocked, repair_zip, set_slides_hidden, write,
};

fn original() -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/decks/poi/bug60993.pptx"),
    )
    .unwrap()
}

/// The end of central directory record's offset and the directory's offset and size.
fn directory(bytes: &[u8]) -> (usize, usize, usize) {
    let eocd = bytes
        .windows(4)
        .rposition(|w| w == [b'P', b'K', 5, 6])
        .unwrap();
    let u32_at = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
    (eocd, u32_at(eocd + 16), u32_at(eocd + 12))
}

/// The package rewritten with each part passed through `edit`, a part left out when it gives
/// `None`.
fn rewritten(bytes: &[u8], edit: impl Fn(&str, Vec<u8>) -> Option<Vec<u8>>) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().to_string();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if let Some(data) = edit(&name, data) {
            out.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
                .unwrap();
            out.write_all(&data).unwrap();
        }
    }
    out.finish().unwrap().into_inner()
}

/// The package `bytes` with a title, a subtitle and a slide number in its first slide layout, which
/// is a blank one in the corpus deck.
fn titled(bytes: &[u8]) -> Vec<u8> {
    let shapes: String = [
        "type=\"ctrTitle\"",
        "type=\"subTitle\" idx=\"1\"",
        "type=\"sldNum\" idx=\"12\"",
    ]
    .iter()
    .enumerate()
    .map(|(n, kind)| {
        format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"Holder {n}\"/><p:cNvSpPr/><p:nvPr><p:ph {kind}/></p:nvPr></p:nvSpPr><p:spPr/></p:sp>",
            n + 700
        )
    })
    .collect();
    rewritten(bytes, |name, data| {
        Some(if name == "ppt/slideLayouts/slideLayout1.xml" {
            String::from_utf8(data)
                .unwrap()
                .replacen("</p:spTree>", &format!("{shapes}</p:spTree>"), 1)
                .into_bytes()
        } else {
            data
        })
    })
}

fn damaged() -> Vec<(&'static str, Vec<u8>)> {
    let bytes = original();
    let (eocd, cd, cd_len) = directory(&bytes);
    vec![
        ("no end record", bytes[..eocd].to_vec()),
        ("directory cut", bytes[..cd + cd_len / 2].to_vec()),
        ("no directory", bytes[..cd].to_vec()),
        (
            "slide without its content type",
            rewritten(&bytes, |name, data| {
                Some(if name == "[Content_Types].xml" {
                    String::from_utf8(data)
                        .unwrap()
                        .replace("<Override PartName=\"/ppt/slides/slide1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>", "")
                        .into_bytes()
                } else {
                    data
                })
            }),
        ),
        (
            "missing slide layout",
            rewritten(&bytes, |name, data| {
                (name != "ppt/slideLayouts/slideLayout10.xml").then_some(data)
            }),
        ),
    ]
}

fn text_of(package: &typeslides_pptx::Package) -> String {
    let deck = disassemble(package).unwrap().deck;
    format!(
        "{} slides, {} layouts",
        deck.slides.len(),
        deck.masters.iter().map(|m| m.layouts.len()).sum::<usize>()
    )
}

#[test]
fn a_damaged_package_needs_repair_and_reads_repaired_with_its_content() {
    let expected = text_of(&read(&original()).unwrap());
    let repair = Unlocking {
        repair: true,
        ..Unlocking::default()
    };
    for (what, bytes) in damaged() {
        assert!(
            matches!(read(&bytes), Err(PptxError::NeedsRepair(_))),
            "{what}: {:?}",
            read(&bytes).err()
        );
        let package = read_unlocked(&bytes, &ReadLimits::default(), &repair)
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(
            package
                .findings
                .iter()
                .any(|f| f.message.starts_with("repaired as PowerPoint repairs it")),
            "{what}: {:?}",
            package.findings
        );
        assert_eq!(text_of(&package), expected, "{what}");
        let deferred = read_deferred_unlocked(
            PackageOrigin::Memory(bytes.clone().into()),
            &ReadLimits::default(),
            &repair,
        )
        .unwrap_or_else(|e| panic!("{what} deferred: {e}"));
        assert!(
            matches!(
                read_deferred_unlocked(
                    PackageOrigin::Memory(bytes.clone().into()),
                    &ReadLimits::default(),
                    &Unlocking::default()
                ),
                Err(PptxError::NeedsRepair(_))
            ),
            "{what} deferred unasked"
        );
        assert_eq!(text_of(&deferred.package), expected, "{what} deferred");
    }
}

#[test]
fn a_missing_slide_layout_is_made_again_as_a_title_and_text_layout() {
    let (_, bytes) = damaged().pop().unwrap();
    let package = read_unlocked(
        &bytes,
        &ReadLimits::default(),
        &Unlocking {
            repair: true,
            ..Unlocking::default()
        },
    )
    .unwrap();
    let layout = package
        .parts
        .iter()
        .find(|p| p.name == "ppt/slideLayouts/slideLayout10.xml")
        .expect("the layout is made again");
    let xml = match &layout.content {
        Content::Typed { root, .. } => root.write(),
        Content::Xml(b) => String::from_utf8(b.clone()).unwrap(),
        Content::Binary(_) => panic!("XML"),
    };
    assert!(xml.contains("type=\"tx\""), "{xml}");
    assert!(
        xml.contains("type=\"title\"") && xml.contains("type=\"body\""),
        "{xml}"
    );
}

/// PowerPoint 16.114 makes the layout again at its place, and the slides that followed it follow a
/// new layout with no shape, which their master lists last
/// (`testing/powerpoint-probes/missing-parts`, `layout-gone`).
#[test]
fn the_slides_of_a_missing_slide_layout_follow_a_new_empty_layout() {
    let whole = read(&original()).unwrap();
    let gone = layout_of_slide_1(&whole);
    let bytes = rewritten(&original(), |name, data| (name != gone).then_some(data));
    let (why, package) = asked_and_repaired(&bytes);
    assert_eq!(why, [format!("the slide layout {gone} is missing")]);
    let made = part_text(&package, &gone);
    assert!(
        made.contains("type=\"tx\"") && made.contains("type=\"title\""),
        "{made}"
    );
    let new = layout_of_slide_1(&package);
    assert_ne!(new, gone);
    assert!(!part_text(&package, &new).contains("<p:sp>"));
    let layouts = |package: &Package| {
        let deck = disassemble(package).unwrap().deck;
        deck.masters.iter().map(|m| m.layouts.len()).sum::<usize>()
    };
    assert_eq!(layouts(&package), layouts(&whole) + 1);
    assert_eq!(
        part_text(&package, "ppt/slides/slide1.xml"),
        part_text(&whole, "ppt/slides/slide1.xml")
    );
}

/// The package without the parts `gone` and their relationships parts.
fn without(gone: &[&str]) -> Vec<u8> {
    let rels: Vec<String> = gone
        .iter()
        .map(|part| {
            let (folder, file) = part.rsplit_once('/').unwrap();
            format!("{folder}/_rels/{file}.rels")
        })
        .collect();
    rewritten(&original(), |name, data| {
        (!gone.contains(&name) && !rels.iter().any(|r| r == name)).then_some(data)
    })
}

/// What reading `bytes` asks to repair, and the package repaired.
fn asked_and_repaired(bytes: &[u8]) -> (Vec<String>, Package) {
    let Err(PptxError::NeedsRepair(why)) = read(bytes) else {
        panic!("not offered repair");
    };
    let repair = Unlocking {
        repair: true,
        ..Unlocking::default()
    };
    let package = read_unlocked(bytes, &ReadLimits::default(), &repair).unwrap();
    (why, package)
}

/// The part the slide 1 of `package` follows.
fn layout_of_slide_1(package: &Package) -> String {
    let layout = relationship_targets(package, "ppt/slides/_rels/slide1.xml.rels")
        .into_iter()
        .find(|t| t.contains("slideLayout"))
        .expect("the slide's layout");
    format!("ppt/slideLayouts/{}", layout.rsplit('/').next().unwrap())
}

/// PowerPoint 16.114 keeps the slide in its place with the placeholders of the first slide layout
/// (`testing/powerpoint-probes/missing-parts`, `slide-gone`, `slides-gone`).
#[test]
fn a_missing_slide_stays_as_an_empty_slide_on_the_first_slide_layout() {
    let whole = read(&original()).unwrap();
    let slide = "ppt/slides/slide1.xml";
    let (why, package) = asked_and_repaired(&titled(&without(&[slide])));
    assert_eq!(why, [format!("the slide {slide} is missing")]);
    let deck = |package: &Package| disassemble(package).unwrap().deck;
    assert_eq!(deck(&package).slides.len(), deck(&whole).slides.len());
    assert_eq!(
        layout_of_slide_1(&package),
        "ppt/slideLayouts/slideLayout1.xml"
    );
    let made = part_text(&package, slide);
    assert!(
        made.contains("type=\"ctrTitle\"") && made.contains("type=\"subTitle\""),
        "{made}"
    );
    assert!(
        !made.contains("<a:t>") && !made.contains("type=\"sldNum\""),
        "{made}"
    );
}

/// A slide whose part ends halfway is lost as one without a part is (`cut-in-slide4`).
#[test]
fn a_slide_cut_off_halfway_is_a_missing_slide() {
    let slide = "ppt/slides/slide1.xml";
    let cut = rewritten(&original(), |name, mut data| {
        if name == slide {
            data.truncate(data.len() / 2);
        }
        Some(data)
    });
    let (why, package) = asked_and_repaired(&titled(&cut));
    assert_eq!(why, [format!("the slide {slide} is missing")]);
    assert!(part_text(&package, slide).contains("type=\"ctrTitle\""));
    // One that ends with a comment behind its root is whole.
    let whole = rewritten(&original(), |name, mut data| {
        if name == slide {
            data.extend(b"<!-- the end -->\n");
        }
        Some(data)
    });
    read(&whole).expect("a whole slide opens");
}

/// The package without the relationship of the presentation whose target ends in `target`.
fn unrelated(target: &str) -> Vec<u8> {
    rewritten(&original(), |name, data| {
        if name != "ppt/_rels/presentation.xml.rels" {
            return Some(data);
        }
        let xml = String::from_utf8(data).unwrap();
        let end = format!("{target}\"");
        let kept: String = xml
            .split_inclusive('>')
            .filter(|tag| !(tag.starts_with("<Relationship ") && tag.contains(&end)))
            .collect();
        assert!(kept.len() < xml.len(), "no relationship to {target}");
        Some(kept.into_bytes())
    })
}

/// PowerPoint 16.114 keeps the place of a slide and of a master the presentation lists by a
/// relationship it does not have (`slide-no-rel`, `master-no-rel`).
#[test]
fn a_slide_or_a_master_listed_without_a_relationship_is_made_again() {
    let deck = |package: &Package| disassemble(package).unwrap().deck;
    let whole = deck(&read(&original()).unwrap());
    let (why, package) = asked_and_repaired(&unrelated("slides/slide1.xml"));
    assert!(
        why[0].starts_with("the slide rId") && why.len() == 1,
        "{why:?}"
    );
    assert_eq!(deck(&package).slides.len(), whole.slides.len());

    let (why, package) = asked_and_repaired(&unrelated("slideMasters/slideMaster1.xml"));
    assert!(
        why.iter().any(|w| w.starts_with("the slide master rId")),
        "{why:?}"
    );
    let deck = deck(&package);
    assert_eq!(deck.masters.len(), 1);
    assert_eq!(deck.slides.len(), whole.slides.len());
    let slide = part_text(&package, "ppt/slides/slide1.xml");
    let before = part_text(&read(&original()).unwrap(), "ppt/slides/slide1.xml");
    assert_eq!(slide, before);
}

/// The package whose slide list goes on with the entries `more` and whose presentation has the
/// relationships `rels` too.
fn listing(more: &str, rels: &str) -> Vec<u8> {
    rewritten(&original(), |name, data| {
        let after = |data: Vec<u8>, end: &str, more: &str| {
            let text = String::from_utf8(data).unwrap();
            assert_eq!(text.matches(end).count(), 1);
            text.replace(end, &format!("{more}{end}")).into_bytes()
        };
        Some(match name {
            "ppt/presentation.xml" => after(data, "</p:sldIdLst>", more),
            "ppt/_rels/presentation.xml.rels" => after(data, "</Relationships>", rels),
            _ => data,
        })
    })
}

/// A relationship named `other` to the slide 1.
const OTHER: &str = "<Relationship Id=\"other\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide1.xml\"/>";

/// PowerPoint 16.114 keeps the later entry in its place, with its identifier, as an empty slide
/// (`testing/powerpoint-probes/sections`, `part-twice`).
#[test]
fn a_slide_listed_again_is_an_empty_slide_the_second_time() {
    let whole = disassemble(&read(&original()).unwrap()).unwrap();
    let entries =
        "<p:sldId id=\"5001\" r:id=\"other\"/><p:sldId  r:id = 'other' id=\"5002\"></p:sldId>";
    let bytes = titled(&listing(entries, OTHER));
    let (why, package) = asked_and_repaired(&bytes);
    assert_eq!(
        why,
        ["the slide ppt/slides/slide1.xml is listed again, 2 times"]
    );
    let back = disassemble(&package).unwrap();
    let before = whole.deck.slides.len();
    assert_eq!(back.deck.slides.len(), before + 2);
    assert_eq!(
        part_text(&package, "ppt/slides/slide1.xml"),
        part_text(
            &read(&titled(&original())).unwrap(),
            "ppt/slides/slide1.xml"
        )
    );
    for (slide, id) in back.deck.slides[before..].iter().zip([5001, 5002]) {
        assert_eq!(back.slide_ids[&slide.key], id);
        let xml = Root::Slide(Box::new(slide.slide.clone())).write();
        assert!(
            xml.contains("type=\"ctrTitle\"") && !xml.contains("<a:t>"),
            "{xml}"
        );
    }
    let told = package
        .findings
        .iter()
        .filter(|f| f.message.contains("listed again"));
    assert_eq!(told.count(), 1);
}

/// What is written into the package as it stands goes to the slide of the first entry alone.
#[test]
fn the_later_entry_of_a_slide_listed_again_names_no_slide_to_write() {
    let bytes = listing("<p:sldId id=\"5001\" r:id=\"other\"/>", OTHER);
    let hidden = |id| {
        let slides = BTreeSet::from([SlideId(id)]);
        set_slides_hidden(&bytes, &slides, true, &ReadLimits::default(), None)
    };
    assert!(matches!(
        hidden(5001),
        Err(ShownError::NoSlide(SlideId(5001)))
    ));
    let first = disassemble(&read(&original()).unwrap()).unwrap();
    let id = first.slide_ids[&first.deck.slides[0].key];
    assert!(hidden(id).unwrap().bytes != bytes);
}

/// A master that names no theme is made again as the default one (`cut-in-layouts`, where the
/// package ends before the relationships of its masters).
#[test]
fn a_slide_master_without_a_theme_is_made_again_as_the_default_one() {
    let master = "ppt/slideMasters/slideMaster1.xml";
    let bare = rewritten(&original(), |name, data| {
        (name != "ppt/slideMasters/_rels/slideMaster1.xml.rels").then_some(data)
    });
    let (why, package) = asked_and_repaired(&bare);
    assert!(
        why.contains(&format!("the slide master {master} names no theme")),
        "{why:?}"
    );
    let deck = disassemble(&package).unwrap().deck;
    assert_eq!(deck.masters[0].layouts.len(), 1);
    assert!(part_text(&package, master).contains("type=\"title\""));
}

/// PowerPoint 16.114 makes the notes master again as the default one and keeps the notes
/// (`testing/powerpoint-probes/missing-parts`, `notes-master-gone`).
#[test]
fn a_missing_notes_master_is_made_again_as_the_default_one() {
    let bytes = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/decks/poi/prProps.pptx"),
    )
    .unwrap();
    let whole = read(&bytes).unwrap();
    let master = "ppt/notesMasters/notesMaster1.xml";
    assert!(
        whole.parts.iter().any(|p| p.name == master),
        "no notes master"
    );
    let gone = rewritten(&bytes, |name, data| {
        (name != master && !name.starts_with("ppt/notesMasters/_rels/")).then_some(data)
    });
    let (why, package) = asked_and_repaired(&gone);
    assert_eq!(why, [format!("the notes master {master} is missing")]);
    let made = part_text(&package, master);
    for kind in ["hdr", "dt", "sldImg", "body", "ftr", "sldNum"] {
        assert!(made.contains(&format!("type=\"{kind}\"")), "{kind}: {made}");
    }
    let notes = |package: &Package| -> Vec<bool> {
        let deck = disassemble(package).unwrap().deck;
        deck.slides.iter().map(|s| s.notes.is_some()).collect()
    };
    assert_eq!(notes(&package), notes(&whole));
}

/// PowerPoint 16.114 asks to repair a slide whose notes have no part, and keeps the slide without
/// them (`testing/powerpoint-probes/missing-parts`, `notes-gone`).
#[test]
fn a_slide_whose_notes_are_missing_is_kept_without_notes() {
    let bytes = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/decks/poi/prProps.pptx"),
    )
    .unwrap();
    let whole = read(&bytes).unwrap();
    let lost = "ppt/notesSlides/notesSlide1.xml";
    assert!(whole.parts.iter().any(|p| p.name == lost), "no notes");
    let gone = rewritten(&bytes, |name, data| {
        (name != lost && name != "ppt/notesSlides/_rels/notesSlide1.xml.rels").then_some(data)
    });
    let (why, package) = asked_and_repaired(&gone);
    let [why] = why.as_slice() else {
        panic!("{why:?}");
    };
    let slide = why
        .strip_prefix(&format!("the notes {lost} of the slide "))
        .and_then(|rest| rest.strip_suffix(" are missing"))
        .unwrap_or_else(|| panic!("{why}"));
    assert_eq!(slide_xml(&package, slide), slide_xml(&whole, slide));
    let targets = relationship_targets(&package, slide);
    assert!(!targets.iter().any(|t| t == lost), "{targets:?}");
    let deck = |package: &Package| disassemble(package).unwrap().deck;
    let noted = |package: &Package| {
        let slides = deck(package).slides;
        slides.iter().filter(|s| s.notes.is_some()).count()
    };
    assert_eq!(noted(&package) + 1, noted(&whole));
    assert_eq!(deck(&package).slides.len(), deck(&whole).slides.len());
}

/// PowerPoint 16.114 makes the master again as its default one, and the slides that were on it
/// follow a new layout with no shape (`testing/powerpoint-probes/missing-parts`, `master-gone`).
#[test]
fn a_missing_slide_master_is_made_again_as_the_default_one() {
    let whole = read(&original()).unwrap();
    let master = "ppt/slideMasters/slideMaster1.xml";
    let (why, package) = asked_and_repaired(&without(&[master]));
    assert!(
        why.contains(&format!("the slide master {master} is missing")),
        "{why:?}"
    );
    let made = part_text(&package, master);
    assert!(
        made.contains("type=\"title\"") && made.contains("<p:titleStyle>"),
        "{made}"
    );
    let deck = disassemble(&package).unwrap().deck;
    assert_eq!(deck.masters[0].layouts.len(), 1);
    assert!(!part_text(&package, &layout_of_slide_1(&package)).contains("<p:sp>"));
    assert_eq!(
        part_text(&package, "ppt/slides/slide1.xml"),
        part_text(&whole, "ppt/slides/slide1.xml")
    );
}

/// On slides of 4 by 3 its placeholders stand at three quarters of the default master's widths
/// (`testing/powerpoint-probes/missing-parts`, `master-gone-43`).
#[test]
fn a_slide_master_made_again_fits_the_slides() {
    let master = "ppt/slideMasters/slideMaster1.xml";
    let narrow = rewritten(&without(&[master]), |name, data| {
        if name != "ppt/presentation.xml" {
            return Some(data);
        }
        let xml = String::from_utf8(data).unwrap();
        let (before, rest) = xml.split_once("<p:sldSz ").unwrap();
        let (_, after) = rest.split_once('>').unwrap();
        Some(format!("{before}<p:sldSz cx=\"9144000\" cy=\"6858000\"/>{after}").into_bytes())
    });
    let (_, package) = asked_and_repaired(&narrow);
    let made = part_text(&package, master);
    assert!(
        made.contains("<a:off x=\"628650\" y=\"365125\"/><a:ext cx=\"7886700\" cy=\"1325563\"/>"),
        "{made}"
    );
}

/// A slide whose slide layout is lost past naming keeps its content on a new layout with no shape
/// (`testing/powerpoint-probes/missing-parts`, `layout-no-rel`, `layout-unnamed`).
#[test]
fn a_slide_without_a_slide_layout_follows_a_new_empty_one() {
    let rels = "ppt/slides/_rels/slide1.xml.rels";
    let whole = read(&original()).unwrap();
    let layouts = |package: &Package| disassemble(package).unwrap().deck.masters[0].layouts.len();
    let without_relationship = |text: &str| -> String {
        text.split_inclusive('>')
            .filter(|tag| !tag.contains("relationships/slideLayout\""))
            .collect()
    };
    let elsewhere = |text: &str| {
        let own = layout_of_slide_1(&whole);
        text.replace(own.rsplit('/').next().unwrap(), "slideLayout70.xml")
    };
    let edits: [&dyn Fn(&str) -> String; 2] = [&without_relationship, &elsewhere];
    for edit in edits {
        let bytes = rewritten(&original(), |name, data| {
            Some(if name == rels {
                edit(std::str::from_utf8(&data).unwrap()).into_bytes()
            } else {
                data
            })
        });
        let (why, package) = asked_and_repaired(&bytes);
        assert_eq!(
            why,
            ["the slide ppt/slides/slide1.xml follows no slide layout of a master"]
        );
        assert!(!part_text(&package, &layout_of_slide_1(&package)).contains("<p:sp>"));
        assert_eq!(layouts(&package), layouts(&whole) + 1);
        assert_eq!(
            part_text(&package, "ppt/slides/slide1.xml"),
            part_text(&whole, "ppt/slides/slide1.xml")
        );
    }
}

/// A presentation may list any number of slides the package lacks: what the repair adds for them is
/// held to what a package may hold.
#[test]
fn the_slides_a_repair_adds_are_bounded_by_what_a_package_may_hold() {
    let many = 400;
    let bytes = rewritten(&original(), |name, data| {
        let text = |data: Vec<u8>| String::from_utf8(data).unwrap();
        Some(match name {
            "ppt/presentation.xml" => {
                let ids: String = (0..many)
                    .map(|i| format!("<p:sldId id=\"{}\" r:id=\"lost{i}\"/>", 1000 + i))
                    .collect();
                text(data)
                    .replace("</p:sldIdLst>", &format!("{ids}</p:sldIdLst>"))
                    .into_bytes()
            }
            "ppt/_rels/presentation.xml.rels" => {
                let rels: String = (0..many)
                    .map(|i| format!("<Relationship Id=\"lost{i}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/lost{i}.xml\"/>"))
                    .collect();
                text(data)
                    .replace("</Relationships>", &format!("{rels}</Relationships>"))
                    .into_bytes()
            }
            _ => data,
        })
    });
    let repaired =
        |limits: &ReadLimits| repair_zip(&bytes, limits, RepairLanguage::default(), None);
    assert!(repaired(&ReadLimits::default()).is_ok());
    let tight = ReadLimits {
        entries: 200,
        ..ReadLimits::default()
    };
    assert!(matches!(repaired(&tight), Err(PptxError::Limit(_))));
}

#[test]
fn a_file_that_is_no_zip_at_all_is_not_offered_repair() {
    let error = read(b"not a package at all").expect_err("refused");
    assert!(!matches!(error, PptxError::NeedsRepair(_)), "{error:?}");
}

/// The deck with a graphic frame whose graphic data holds `uri` in its first slide.
fn with_frame(uri: &str) -> Vec<u8> {
    with_graphic(uri, &format!("<x:root xmlns:x=\"{uri}\">kept</x:root>"))
}

/// The deck with a graphic frame of the kind `uri` holding `content` in its first slide.
fn with_graphic(uri: &str, content: &str) -> Vec<u8> {
    let frame = format!(
        "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"900\" name=\"Unknown 1\"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x=\"914400\" y=\"914400\"/><a:ext cx=\"3657600\" cy=\"1828800\"/></p:xfrm><a:graphic><a:graphicData uri=\"{uri}\">{content}</a:graphicData></a:graphic></p:graphicFrame>"
    );
    rewritten(&original(), |name, data| {
        Some(if name == "ppt/slides/slide1.xml" {
            String::from_utf8(data)
                .unwrap()
                .replacen("</p:spTree>", &format!("{frame}</p:spTree>"), 1)
                .into_bytes()
        } else {
            data
        })
    })
}

fn slide_xml(package: &typeslides_pptx::Package, name: &str) -> String {
    match &package
        .parts
        .iter()
        .find(|p| p.name == name)
        .unwrap()
        .content
    {
        Content::Typed { root, .. } => root.write(),
        Content::Xml(b) => String::from_utf8(b.clone()).unwrap(),
        Content::Binary(_) => panic!("XML"),
    }
}

#[test]
fn a_slide_with_a_graphic_frame_of_an_unknown_kind_needs_repair_and_is_made_empty() {
    let uri = "urn:typeslides:unknown-frame";
    let bytes = titled(&with_frame(uri));
    let Err(PptxError::NeedsRepair(why)) = read(&bytes) else {
        panic!("not offered repair");
    };
    assert!(
        why.iter()
            .any(|w| w.contains(uri) && w.contains("slide1.xml")),
        "{why:?}"
    );
    let repair = Unlocking {
        repair: true,
        ..Unlocking::default()
    };
    let package = read_unlocked(&bytes, &ReadLimits::default(), &repair).unwrap();
    let slide = slide_xml(&package, "ppt/slides/slide1.xml");
    assert!(
        !slide.contains("graphicFrame") && !slide.contains(uri),
        "{slide}"
    );
    assert_eq!(slide.matches("<p:sp>").count(), 2, "{slide}");
    assert!(
        slide.contains("type=\"ctrTitle\"") && slide.contains("type=\"subTitle\""),
        "{slide}"
    );
    let expected = text_of(&read(&original()).unwrap());
    let kept = disassemble(&package).unwrap().deck.slides.len();
    assert_eq!(
        kept,
        expected
            .split(' ')
            .next()
            .unwrap()
            .parse::<usize>()
            .unwrap()
    );
    let deferred = read_deferred_unlocked(
        PackageOrigin::Memory(bytes.clone().into()),
        &ReadLimits::default(),
        &repair,
    )
    .unwrap();
    assert!(!slide_xml(&deferred.package, "ppt/slides/slide1.xml").contains("graphicFrame"));
}

#[test]
fn a_graphic_frame_of_a_kind_powerpoint_reads_is_no_damage() {
    for uri in [
        "http://schemas.openxmlformats.org/drawingml/2006/chart",
        "http://schemas.openxmlformats.org/drawingml/2006/diagram",
        "http://schemas.openxmlformats.org/drawingml/2006/table",
        "http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas",
        "http://schemas.openxmlformats.org/drawingml/2006/picture",
        // The corpus holds no frame of these four kinds, so a synthetic frame of each stands
        // in.
        "http://schemas.openxmlformats.org/drawingml/2006/chartDrawing",
        "http://schemas.openxmlformats.org/drawingml/2006/3/chartdr",
        "http://schemas.openxmlformats.org/drawingml/2006/compatibility",
        "http://schemas.openxmlformats.org/drawingml/2006/presentationDrawing",
        "http://schemas.openxmlformats.org/presentationml/2006/ole",
        "http://purl.oclc.org/ooxml/drawingml/table",
        "http://schemas.microsoft.com/office/drawing/2017/model3d",
        "http://schemas.microsoft.com/office/drawing/2014/chartex",
        "http://schemas.microsoft.com/office/drawing/2016/5/12/chartex",
    ] {
        let bytes = with_frame(uri);
        let result = read(&bytes);
        assert!(
            !matches!(result, Err(PptxError::NeedsRepair(_))),
            "{uri}: {:?}",
            result.err()
        );
    }
}

/// PowerPoint 16.114 asks to repair a deck whose OLE object has no preview picture (`p:pic`). It
/// opens here without the question, so that the rest of its slides is shown (coverage.md 「복구를
/// 묻지 않고 여는 덱」): the slide keeps its shapes, and the object is written back as it was read.
#[test]
fn an_ole_object_with_no_preview_picture_is_opened_without_a_question() {
    let object = "<p:oleObj spid=\"_x0000_s1026\" name=\"Worksheet\" showAsIcon=\"1\" imgW=\"914400\" imgH=\"457200\" progId=\"Excel.Sheet.12\"><p:embed/></p:oleObj>";
    let bytes = with_graphic(
        "http://schemas.openxmlformats.org/presentationml/2006/ole",
        object,
    );
    let package = read(&bytes).unwrap();
    let shapes = |package: &Package| {
        slide_xml(package, "ppt/slides/slide1.xml")
            .matches("<p:sp>")
            .count()
    };
    assert_eq!(shapes(&package), shapes(&read(&original()).unwrap()));
    let taken = disassemble(&package).unwrap();
    let written = read(&write(&assemble(&taken.deck).unwrap()).unwrap()).unwrap();
    let slide = slide_xml(&written, "ppt/slides/slide1.xml");
    assert!(
        slide.contains("progId=\"Excel.Sheet.12\"") && slide.contains("<p:embed"),
        "{slide}"
    );
    assert_eq!(shapes(&written), shapes(&package));
}

/// The deck with a connector stating `geometry` in its first slide.
fn with_connector(geometry: &str) -> Vec<u8> {
    let connector = format!(
        "<p:cxnSp><p:nvCxnSpPr><p:cNvPr id=\"901\" name=\"Link 1\"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x=\"914400\" y=\"914400\"/><a:ext cx=\"3657600\" cy=\"1828800\"/></a:xfrm>{geometry}<a:ln w=\"12700\"><a:solidFill><a:srgbClr val=\"000000\"/></a:solidFill></a:ln></p:spPr></p:cxnSp>"
    );
    rewritten(&original(), |name, data| {
        Some(if name == "ppt/slides/slide1.xml" {
            String::from_utf8(data)
                .unwrap()
                .replacen("</p:spTree>", &format!("{connector}</p:spTree>"), 1)
                .into_bytes()
        } else {
            data
        })
    })
}

/// PowerPoint 16.114 asked to repair a deck whose connector stated a custom geometry, a valid
/// path or not, and its repair left the slide empty on the first layout, as it leaves a slide
/// with a graphic frame it does not read (`testing/powerpoint-probes/path-validity`,
/// `kind-cxn-valid`); a connector of a preset geometry opened as it was.
#[test]
fn a_connector_with_a_custom_geometry_needs_repair_and_the_slide_is_made_empty() {
    let custom = "<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l=\"0\" t=\"0\" r=\"r\" b=\"b\"/><a:pathLst><a:path w=\"10\" h=\"10\"><a:moveTo><a:pt x=\"0\" y=\"0\"/></a:moveTo><a:lnTo><a:pt x=\"10\" y=\"10\"/></a:lnTo></a:path></a:pathLst></a:custGeom>";
    let bytes = titled(&with_connector(custom));
    let Err(PptxError::NeedsRepair(why)) = read(&bytes) else {
        panic!("not offered repair");
    };
    assert!(
        why.iter()
            .any(|w| w.contains("custom geometry") && w.contains("slide1.xml")),
        "{why:?}"
    );
    let repair = Unlocking {
        repair: true,
        ..Unlocking::default()
    };
    let package = read_unlocked(&bytes, &ReadLimits::default(), &repair).unwrap();
    let slide = slide_xml(&package, "ppt/slides/slide1.xml");
    assert!(
        !slide.contains("cxnSp") && !slide.contains("custGeom"),
        "{slide}"
    );
    assert_eq!(slide.matches("<p:sp>").count(), 2, "{slide}");

    let preset = with_connector("<a:prstGeom prst=\"line\"><a:avLst/></a:prstGeom>");
    assert!(read(&preset).is_ok());
}

/// The corpus deck with a connector stating a custom geometry added to the part `part`.
fn with_connector_in(part: &str) -> Vec<u8> {
    let connector = "<p:cxnSp><p:nvCxnSpPr><p:cNvPr id=\"902\" name=\"Link 2\"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x=\"914400\" y=\"914400\"/><a:ext cx=\"3657600\" cy=\"1828800\"/></a:xfrm><a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l=\"0\" t=\"0\" r=\"r\" b=\"b\"/><a:pathLst><a:path w=\"10\" h=\"10\"><a:moveTo><a:pt x=\"0\" y=\"0\"/></a:moveTo><a:lnTo><a:pt x=\"10\" y=\"10\"/></a:lnTo></a:path></a:pathLst></a:custGeom></p:spPr></p:cxnSp>";
    rewritten(&original(), |name, data| {
        Some(if name == part {
            String::from_utf8(data)
                .unwrap()
                .replacen("</p:spTree>", &format!("{connector}</p:spTree>"), 1)
                .into_bytes()
        } else {
            data
        })
    })
}

fn part_text(package: &typeslides_pptx::Package, name: &str) -> String {
    slide_xml(package, name)
}

fn relationship_targets(package: &typeslides_pptx::Package, name: &str) -> Vec<String> {
    part_text(package, name)
        .split("Target=\"")
        .skip(1)
        .filter_map(|s| s.split('"').next().map(str::to_owned))
        .collect()
}

/// PowerPoint 16.114 asked to repair a deck whose layout held a connector stating a custom
/// geometry, made the layout again as a title and text layout, and gave the slide that followed
/// it a new layout of the master with no shape (`testing/powerpoint-probes/path-validity`,
/// `kind-layout-cxn-custom`).
#[test]
fn a_layout_with_a_connector_stating_a_custom_geometry_is_made_again() {
    let original_package = read(&original()).unwrap();
    let slide_layout = relationship_targets(&original_package, "ppt/slides/_rels/slide1.xml.rels")
        .into_iter()
        .find(|t| t.contains("slideLayout"))
        .map(|t| format!("ppt/slideLayouts/{}", t.rsplit('/').next().unwrap()))
        .expect("the slide's layout");
    let bytes = with_connector_in(&slide_layout);
    let Err(PptxError::NeedsRepair(why)) = read(&bytes) else {
        panic!("not offered repair");
    };
    assert!(
        why.iter()
            .any(|w| w.contains("slide layout") && w.contains("custom geometry")),
        "{why:?}"
    );
    let repair = Unlocking {
        repair: true,
        ..Unlocking::default()
    };
    let package = read_unlocked(&bytes, &ReadLimits::default(), &repair).unwrap();
    let layout = part_text(&package, &slide_layout);
    assert!(
        !layout.contains("cxnSp") && layout.contains("type=\"tx\""),
        "{layout}"
    );
    assert!(
        layout.contains("type=\"title\"") && layout.contains("type=\"body\""),
        "{layout}"
    );
    // The slide follows a new layout with no shape, which the master lists.
    let follows = relationship_targets(&package, "ppt/slides/_rels/slide1.xml.rels");
    let new = follows
        .iter()
        .find(|t| {
            t.contains("slideLayout") && !original_package_targets(&original_package).contains(*t)
        })
        .unwrap_or_else(|| panic!("a new layout: {follows:?}"));
    let new_layout = part_text(
        &package,
        &format!("ppt/slideLayouts/{}", new.rsplit('/').next().unwrap()),
    );
    assert!(!new_layout.contains("<p:sp>"), "{new_layout}");
    assert!(disassemble(&package).is_ok());
    let kept = disassemble(&package).unwrap().deck.slides.len();
    let expected = text_of(&original_package)
        .split(' ')
        .next()
        .unwrap()
        .parse::<usize>()
        .unwrap();
    assert_eq!(kept, expected);
}

fn original_package_targets(package: &typeslides_pptx::Package) -> Vec<String> {
    relationship_targets(package, "ppt/slides/_rels/slide1.xml.rels")
}

/// The same for a master: PowerPoint 16.114 made it again with default placeholders, its layouts
/// again as title and text layouts, and the slide follows a new empty layout
/// (`kind-master-cxn-custom`).
#[test]
fn a_master_with_a_connector_stating_a_custom_geometry_is_made_again() {
    let master = "ppt/slideMasters/slideMaster1.xml";
    let bytes = with_connector_in(master);
    let Err(PptxError::NeedsRepair(why)) = read(&bytes) else {
        panic!("not offered repair");
    };
    assert!(
        why.iter()
            .any(|w| w.contains("slide master") && w.contains("custom geometry")),
        "{why:?}"
    );
    let repair = Unlocking {
        repair: true,
        ..Unlocking::default()
    };
    let package = read_unlocked(&bytes, &ReadLimits::default(), &repair).unwrap();
    let made = part_text(&package, master);
    assert!(!made.contains("cxnSp"), "{made}");
    assert!(
        made.contains("type=\"title\"") && made.contains("<p:txStyles>"),
        "{made}"
    );
    assert!(made.contains("<p:sldLayoutIdLst>"), "{made}");
    for name in relationship_targets(&package, "ppt/slideMasters/_rels/slideMaster1.xml.rels")
        .iter()
        .filter(|t| t.contains("slideLayout"))
    {
        let layout = part_text(
            &package,
            &format!("ppt/slideLayouts/{}", name.rsplit('/').next().unwrap()),
        );
        assert!(layout.contains("type=\"tx\""), "{name}: {layout}");
    }
    assert!(disassemble(&package).is_ok());
}

fn repair_in(language: RepairLanguage) -> Unlocking {
    Unlocking {
        repair: true,
        language,
        ..Unlocking::default()
    }
}

/// PowerPoint 16.114 replaced the theme of a master it made again with its default theme and
/// added a second master with no shape, listed after the first, with a copy of that theme
/// (`testing/powerpoint-probes/path-validity`, `kind-master-cxn-custom`).
#[test]
fn a_master_made_again_takes_the_default_theme_and_an_empty_second_master() {
    let master = "ppt/slideMasters/slideMaster1.xml";
    let bytes = with_connector_in(master);
    let package = read_unlocked(
        &bytes,
        &ReadLimits::default(),
        &repair_in(RepairLanguage::English),
    )
    .unwrap();
    let theme_targets =
        relationship_targets(&package, "ppt/slideMasters/_rels/slideMaster1.xml.rels");
    let theme = theme_targets
        .iter()
        .find(|t| t.contains("theme"))
        .map(|t| format!("ppt/theme/{}", t.rsplit('/').next().unwrap()))
        .expect("the master's theme");
    let text = part_text(&package, &theme);
    assert!(
        text.contains("name=\"Office Theme\"") && text.contains("Aptos Display"),
        "{text}"
    );
    let second = part_text(&package, "ppt/slideMasters/slideMaster2.xml");
    assert!(
        !second.contains("<p:sp>") && second.contains("<p:txStyles>"),
        "{second}"
    );
    let second_rels =
        relationship_targets(&package, "ppt/slideMasters/_rels/slideMaster2.xml.rels");
    assert_eq!(second_rels.len(), 1, "{second_rels:?}");
    let second_theme = part_text(
        &package,
        &format!("ppt/theme/{}", second_rels[0].rsplit('/').next().unwrap()),
    );
    assert_eq!(second_theme, text);
    let presentation = part_text(&package, "ppt/presentation.xml");
    assert_eq!(
        presentation.matches("<p:sldMasterId ").count(),
        2,
        "{presentation}"
    );
    assert!(disassemble(&package).is_ok());
}

/// The text of what PowerPoint makes again is in the language of its interface: the prompts and
/// names of the placeholders, and the theme's name and Latin faces.
#[test]
fn what_the_repair_makes_again_is_written_in_the_interface_language() {
    let master = "ppt/slideMasters/slideMaster1.xml";
    let bytes = with_connector_in(master);
    let korean = read_unlocked(
        &bytes,
        &ReadLimits::default(),
        &repair_in(RepairLanguage::Korean),
    )
    .unwrap();
    let made = part_text(&korean, master);
    assert!(
        made.contains("마스터 제목 스타일 편집") && made.contains("제목 개체 틀 1"),
        "{made}"
    );
    assert!(made.contains("lang=\"ko-KR\" altLang=\"en-US\""), "{made}");
    let layouts = relationship_targets(&korean, "ppt/slideMasters/_rels/slideMaster1.xml.rels");
    let layout = layouts.iter().find(|t| t.contains("slideLayout")).unwrap();
    let layout = part_text(
        &korean,
        &format!("ppt/slideLayouts/{}", layout.rsplit('/').next().unwrap()),
    );
    assert!(
        layout.contains("마스터 텍스트 스타일을 편집하려면 클릭"),
        "{layout}"
    );
    let theme = layouts.iter().find(|t| t.contains("theme")).unwrap();
    let theme = part_text(
        &korean,
        &format!("ppt/theme/{}", theme.rsplit('/').next().unwrap()),
    );
    assert!(
        theme.contains("name=\"Office 테마\"") && theme.contains("맑은 고딕"),
        "{theme}"
    );
    assert!(!theme.contains("Aptos"), "{theme}");
    let english = read_unlocked(
        &bytes,
        &ReadLimits::default(),
        &repair_in(RepairLanguage::English),
    )
    .unwrap();
    let made = part_text(&english, master);
    assert!(
        made.contains("Click to edit Master title style") && made.contains("Title Placeholder 1"),
        "{made}"
    );
    assert!(!made.contains("마스터"), "{made}");
}

/// PowerPoint 16.114 opened a deck whose layout no slide follows, though it held such a connector,
/// with no question (`kind-layout-unused-cxn-custom`).
#[test]
fn a_layout_no_slide_follows_is_no_damage() {
    let original = read(&original()).unwrap();
    let followed: Vec<String> = original
        .parts
        .iter()
        .filter(|p| p.name.starts_with("ppt/slides/_rels/"))
        .flat_map(|p| relationship_targets(&original, &p.name))
        .collect();
    let unused = (1..=20)
        .map(|n| format!("ppt/slideLayouts/slideLayout{n}.xml"))
        .find(|name| {
            original.parts.iter().any(|p| p.name == *name)
                && !followed
                    .iter()
                    .any(|t| t.ends_with(name.rsplit('/').next().unwrap()))
        })
        .expect("a layout no slide follows");
    let bytes = with_connector_in(&unused);
    assert!(read(&bytes).is_ok());
}

/// The package with the entries `edit` leaves in the map, written back.
fn edited_package(
    bytes: &[u8],
    edit: impl FnOnce(&mut std::collections::BTreeMap<String, Vec<u8>>),
) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut entries = std::collections::BTreeMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        entries.insert(f.name().unwrap().into_owned(), data);
    }
    edit(&mut entries);
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        out.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// The corpus deck with a second master no slide follows, holding one layout, a copy of the first
/// master's theme and, when `connector` is set, a connector stating a custom geometry.
fn with_unused_master(connector: bool) -> Vec<u8> {
    edited_package(&original(), |e| {
        let text = |e: &std::collections::BTreeMap<String, Vec<u8>>, name: &str| {
            String::from_utf8(e[name].clone()).unwrap()
        };
        let mut master = text(e, "ppt/slideMasters/slideMaster1.xml");
        let list = master.find("<p:sldLayoutIdLst>").unwrap();
        let end = master.find("</p:sldLayoutIdLst>").unwrap() + "</p:sldLayoutIdLst>".len();
        master.replace_range(
            list..end,
            "<p:sldLayoutIdLst><p:sldLayoutId id=\"2147483900\" r:id=\"rId1\"/></p:sldLayoutIdLst>",
        );
        if connector {
            let shape = "<p:cxnSp><p:nvCxnSpPr><p:cNvPr id=\"902\" name=\"Link 2\"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x=\"914400\" y=\"914400\"/><a:ext cx=\"3657600\" cy=\"1828800\"/></a:xfrm><a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l=\"0\" t=\"0\" r=\"r\" b=\"b\"/><a:pathLst><a:path w=\"10\" h=\"10\"><a:moveTo><a:pt x=\"0\" y=\"0\"/></a:moveTo><a:lnTo><a:pt x=\"10\" y=\"10\"/></a:lnTo></a:path></a:pathLst></a:custGeom></p:spPr></p:cxnSp>";
            master = master.replacen("</p:spTree>", &format!("{shape}</p:spTree>"), 1);
        }
        e.insert(
            "ppt/slideMasters/slideMaster2.xml".into(),
            master.into_bytes(),
        );
        let relationships = |items: &str| {
            format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{items}</Relationships>").into_bytes()
        };
        let base = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        e.insert(
            "ppt/slideMasters/_rels/slideMaster2.xml.rels".into(),
            relationships(&format!("<Relationship Id=\"rId1\" Type=\"{base}/slideLayout\" Target=\"../slideLayouts/slideLayout90.xml\"/><Relationship Id=\"rId2\" Type=\"{base}/theme\" Target=\"../theme/theme90.xml\"/>")),
        );
        let layout = e["ppt/slideLayouts/slideLayout1.xml"].clone();
        e.insert("ppt/slideLayouts/slideLayout90.xml".into(), layout);
        e.insert(
            "ppt/slideLayouts/_rels/slideLayout90.xml.rels".into(),
            relationships(&format!("<Relationship Id=\"rId1\" Type=\"{base}/slideMaster\" Target=\"../slideMasters/slideMaster2.xml\"/>")),
        );
        let rels = text(e, "ppt/slideMasters/_rels/slideMaster1.xml.rels");
        let theme = rels
            .split("../theme/")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .unwrap()
            .to_string();
        let theme_bytes = e[&format!("ppt/theme/{theme}")].clone();
        e.insert("ppt/theme/theme90.xml".into(), theme_bytes);
        let presentation = text(e, "ppt/presentation.xml").replacen(
            "</p:sldMasterIdLst>",
            "<p:sldMasterId id=\"2147483899\" r:id=\"rId90\"/></p:sldMasterIdLst>",
            1,
        );
        e.insert("ppt/presentation.xml".into(), presentation.into_bytes());
        let presentation_rels = text(e, "ppt/_rels/presentation.xml.rels").replacen(
            "</Relationships>",
            &format!("<Relationship Id=\"rId90\" Type=\"{base}/slideMaster\" Target=\"slideMasters/slideMaster2.xml\"/></Relationships>"),
            1,
        );
        e.insert(
            "ppt/_rels/presentation.xml.rels".into(),
            presentation_rels.into_bytes(),
        );
        let types = text(e, "[Content_Types].xml").replacen(
            "</Types>",
            "<Override PartName=\"/ppt/slideMasters/slideMaster2.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml\"/><Override PartName=\"/ppt/slideLayouts/slideLayout90.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml\"/><Override PartName=\"/ppt/theme/theme90.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/></Types>",
            1,
        );
        e.insert("[Content_Types].xml".into(), types.into_bytes());
    })
}

/// PowerPoint 16.114 made a master no slide follows again on its own, with its layout, and
/// added no second master and no layout for the slides (`kind-*-unused-master`).
#[test]
fn a_master_no_slide_follows_is_made_again_alone() {
    assert!(read(&with_unused_master(false)).is_ok());
    let bytes = with_unused_master(true);
    let Err(PptxError::NeedsRepair(why)) = read(&bytes) else {
        panic!("not offered repair");
    };
    assert!(
        why.iter()
            .any(|w| w.contains("slideMaster2.xml") && w.contains("custom geometry")),
        "{why:?}"
    );
    let repaired = read_unlocked(
        &bytes,
        &ReadLimits::default(),
        &repair_in(RepairLanguage::English),
    )
    .unwrap();
    let plain = read(&with_unused_master(false)).unwrap();
    let made = part_text(&repaired, "ppt/slideMasters/slideMaster2.xml");
    assert!(
        !made.contains("cxnSp") && made.contains("Click to edit Master title style"),
        "{made}"
    );
    let layout = part_text(&repaired, "ppt/slideLayouts/slideLayout90.xml");
    assert!(
        layout.contains("type=\"tx\"") && layout.contains("Click to edit Master title style"),
        "{layout}"
    );
    // Nothing else changes: the first master, the slide and its layout, the master list.
    for name in [
        "ppt/slideMasters/slideMaster1.xml",
        "ppt/slides/_rels/slide1.xml.rels",
        "ppt/slideLayouts/slideLayout1.xml",
        "ppt/presentation.xml",
    ] {
        assert_eq!(
            part_text(&repaired, name),
            part_text(&plain, name),
            "{name}"
        );
    }
    assert!(
        repaired
            .parts
            .iter()
            .all(|p| p.name != "ppt/slideMasters/slideMaster3.xml")
    );
}

/// The date field of a master made again shows today's date as the interface language writes
/// it, from the date the caller states, and nothing when it states none.
#[test]
fn the_date_field_of_a_master_made_again_shows_the_date_the_caller_states() {
    let master = "ppt/slideMasters/slideMaster1.xml";
    let bytes = with_connector_in(master);
    let today = Some(RepairDate {
        year: 2026,
        month: 11,
        day: 2,
    });
    for (language, shown) in [
        (RepairLanguage::Korean, "<a:t>2026. 11. 2.</a:t>"),
        (RepairLanguage::English, "<a:t>11/2/26</a:t>"),
    ] {
        let unlocking = Unlocking {
            today,
            ..repair_in(language)
        };
        let package = read_unlocked(&bytes, &ReadLimits::default(), &unlocking).unwrap();
        let made = part_text(&package, master);
        let field = made
            .split("type=\"datetimeFigureOut\"")
            .nth(1)
            .expect("a date field");
        assert!(field.contains(shown), "{language:?}: {field}");
        assert!(
            made.contains("<p:ph type=\"dt\" sz=\"half\" idx=\"2\"/>"),
            "{made}"
        );
    }
    let package = read_unlocked(
        &bytes,
        &ReadLimits::default(),
        &repair_in(RepairLanguage::English),
    )
    .unwrap();
    let made = part_text(&package, master);
    let field = made
        .split("type=\"datetimeFigureOut\"")
        .nth(1)
        .expect("a date field");
    assert!(field.contains("<a:t/>"), "{field}");
}

#[test]
fn a_damaged_package_comes_back_as_a_zip_that_reads_without_repair() {
    let expected = text_of(&read(&original()).unwrap());
    for (what, bytes) in damaged() {
        let repaired = repair_zip(
            &bytes,
            &ReadLimits::default(),
            RepairLanguage::default(),
            None,
        )
        .unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(
            repaired
                .findings
                .iter()
                .any(|f| f.message.starts_with("repaired as PowerPoint repairs it")),
            "{what}: {:?}",
            repaired.findings
        );
        assert!(matches!(repaired.zip, Cow::Owned(_)), "{what}");
        let package = read(&repaired.zip).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(
            package.findings.is_empty(),
            "{what}: {:?}",
            package.findings
        );
        assert_eq!(text_of(&package), expected, "{what}");
        // The parts are the ones reading it repaired finds.
        let read_repaired = read_unlocked(
            &bytes,
            &ReadLimits::default(),
            &Unlocking {
                repair: true,
                ..Unlocking::default()
            },
        )
        .unwrap();
        let names = |p: &typeslides_pptx::Package| {
            // A part a repair made again beside the one the package kept is one part.
            p.parts
                .iter()
                .map(|p| p.name.clone())
                .collect::<std::collections::BTreeSet<_>>()
        };
        assert_eq!(names(&package), names(&read_repaired), "{what}");
    }
}

#[test]
fn a_whole_package_comes_back_as_it_is() {
    let bytes = original();
    let repaired = repair_zip(
        &bytes,
        &ReadLimits::default(),
        RepairLanguage::default(),
        None,
    )
    .unwrap();
    assert!(matches!(repaired.zip, Cow::Borrowed(_)));
    assert!(repaired.findings.is_empty());
}

#[test]
fn repairing_is_bounded_by_the_limits_every_reader_reads_within() {
    let tight = ReadLimits {
        total_bytes: 1_000,
        ..ReadLimits::default()
    };
    for (what, bytes) in damaged() {
        assert!(
            matches!(
                repair_zip(&bytes, &tight, RepairLanguage::default(), None),
                Err(PptxError::Limit(_))
            ),
            "{what}"
        );
    }
    let few = ReadLimits {
        input_bytes: 1_000,
        ..ReadLimits::default()
    };
    assert!(matches!(
        repair_zip(&original(), &few, RepairLanguage::default(), None),
        Err(PptxError::Limit(_))
    ));
}

#[test]
fn a_file_that_is_no_zip_is_not_repaired() {
    assert!(matches!(
        repair_zip(
            b"not a package at all",
            &ReadLimits::default(),
            RepairLanguage::default(),
            None
        ),
        Err(e) if !matches!(e, PptxError::NeedsRepair(_))
    ));
}
