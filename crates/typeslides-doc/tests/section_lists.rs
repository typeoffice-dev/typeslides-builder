//! The slides of a package whose section list leaves slides out, names them twice or in another
//! order, or names slides there are none of: every slide comes in and goes out again, and what is
//! changed on a slide of the deck is changed on that slide of the package.

use crate::common::{rewrite_parts, slide_at};

use std::collections::BTreeSet;
use std::io::{Cursor, Read};
use std::path::Path;

use typecore_package::ReadLimits;
use typeslides_doc::{
    ENTRY, Imported, WriteBack, build, export_pptx, import_pptx, slides_hidden_patches,
};
use typeslides_pptx::{
    Disassembled, InkFrame, InkPartEdit, Root, disassemble, read, set_slide_ink, set_slides_hidden,
};
use zip::ZipArchive;

/// The slides of the fixture, each of which states its number.
const SLIDES: u64 = 7;
/// The identifier of the fixture's first slide.
const FIRST_ID: u64 = 256;
const PRESENTATION: &str = "ppt/presentation.xml";

/// The numbers of slides, in some order.
type Numbers = Vec<u64>;

/// The fixture with its slide list in `order` and `sections`, each of the slides it names by
/// their numbers; a number no slide has makes an entry that names none.
fn sectioned(order: &[u64], sections: &[Numbers]) -> Vec<u8> {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/fixtures/notes/notes.pptx");
    let slides: String = order
        .iter()
        .map(|n| {
            let id = FIRST_ID - 1 + n;
            format!("<p:sldId id=\"{id}\" r:id=\"rId{}\"/>", n + 1)
        })
        .collect();
    let listed: String = sections
        .iter()
        .enumerate()
        .map(|(at, numbers)| {
            let entries: String = numbers
                .iter()
                .map(|n| format!("<p14:sldId id=\"{}\"/>", FIRST_ID - 1 + n))
                .collect();
            format!(
                "<p14:section name=\"{}\" id=\"{{00000000-0000-4000-8000-{at:012}}}\"><p14:sldIdLst>{entries}</p14:sldIdLst></p14:section>",
                name(at)
            )
        })
        .collect();
    let extension = format!(
        "<p:extLst><p:ext uri=\"{{521415D9-36F7-43E2-AB2F-B90AF26B5E84}}\"><p14:sectionLst xmlns:p14=\"http://schemas.microsoft.com/office/powerpoint/2010/main\">{listed}</p14:sectionLst></p:ext></p:extLst></p:presentation>"
    );
    rewrite_parts(
        &std::fs::read(fixture).unwrap(),
        |part| part == PRESENTATION,
        |xml| {
            let (before, rest) = xml.split_once("<p:sldIdLst>").unwrap();
            let (_, after) = rest.split_once("</p:sldIdLst>").unwrap();
            format!("{before}<p:sldIdLst>{slides}</p:sldIdLst>{after}")
                .replace("</p:presentation>", &extension)
        },
    )
}

/// The name of the section at `at`.
fn name(at: usize) -> String {
    format!("Part {}", at + 1)
}

fn deck_of(package: &[u8]) -> Disassembled {
    disassemble(&read(package).unwrap()).unwrap()
}

/// The numbers the deck's slides state, in its order.
fn numbers(back: &Disassembled) -> Numbers {
    let number = |slide: &typeslides_model::deck::Slide| {
        let xml = Root::Slide(Box::new(slide.slide.clone())).write();
        let (_, rest) = xml.split_once("<a:t>Slide ").unwrap();
        rest.split_once(' ').unwrap().0.parse().unwrap()
    };
    back.deck.slides.iter().map(|s| number(s)).collect()
}

/// The numbers of the slides in each of the deck's sections, which follow each other in the
/// deck's order.
fn cut(back: &Disassembled) -> Vec<(String, Numbers)> {
    let mut slides = back.deck.slides.iter().zip(numbers(back));
    let cut = back
        .deck
        .sections
        .iter()
        .map(|section| {
            let own = section.slides.iter().map(|key| {
                let (slide, number) = slides.next().unwrap();
                assert_eq!(&slide.key, key, "sections follow the deck's order");
                number
            });
            (section.name.clone(), own.collect())
        })
        .collect::<Vec<_>>();
    assert!(back.deck.sections.is_empty() || slides.next().is_none());
    cut
}

/// `package` imported, and the package the imported deck writes.
fn through(package: &[u8]) -> (Imported, Vec<u8>) {
    let imported = import_pptx(package).unwrap();
    let written = export_pptx(&imported.files, ENTRY, None).unwrap();
    (imported, written)
}

/// Numbers put together by chance, the same in every run.
struct Chance(u64);

impl Chance {
    /// A number below `end`.
    fn below(&mut self, end: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % end
    }

    fn shuffled(&mut self, mut numbers: Numbers) -> Numbers {
        for at in (1..numbers.len()).rev() {
            let other = self.below(at as u64 + 1) as usize;
            numbers.swap(at, other);
        }
        numbers
    }

    /// A slide list and the slides each section names: some left out, some named twice, some
    /// there are none of, in an order of their own.
    fn sections(&mut self) -> (Numbers, Vec<Numbers>) {
        let in_order: Numbers = (1..=SLIDES).collect();
        let order = match self.below(2) {
            0 => in_order,
            _ => self.shuffled(in_order),
        };
        let listed = match self.below(3) {
            0 => order.clone(),
            _ => self.shuffled(order.clone()),
        };
        let count = 1 + self.below(4);
        // A slide named twice takes all sections away, so most lists name none twice.
        let doubles = self.below(4) == 0;
        let mut sections = vec![Numbers::new(); count as usize];
        for number in listed {
            let section = self.below(count) as usize;
            match self.below(5) {
                0 => {}
                1 if doubles => {
                    sections[section].push(number);
                    sections[self.below(count) as usize].push(number);
                }
                2 => sections[section].extend([number, 90 + number]),
                _ => sections[section].push(number),
            }
        }
        (order, sections)
    }
}

#[test]
fn every_slide_goes_in_and_out_whatever_the_section_list_names() {
    let mut chance = Chance(0x9E37_79B9_7F4A_7C15);
    for _ in 0..40 {
        let (order, sections) = chance.sections();
        let package = sectioned(&order, &sections);
        let read = deck_of(&package);
        let (_, written) = through(&package);
        let back = deck_of(&written);
        let told = format!("slides {order:?}, sections {sections:?}");
        assert_eq!(numbers(&read), order, "{told}");
        assert_eq!(numbers(&back), order, "{told}");
        assert_eq!(cut(&read), cut(&back), "{told}");
        assert!(back.findings.is_empty(), "{told}: {:?}", back.findings);
    }
}

#[test]
fn a_slide_of_the_deck_is_hidden_and_drawn_on_as_that_slide_of_the_package() {
    let mut chance = Chance(0xD1B5_4A32_D192_ED03);
    let limits = ReadLimits::default();
    for round in 0..12 {
        let (order, sections) = chance.sections();
        let package = sectioned(&order, &sections);
        let shown = numbers(&deck_of(&package));
        let at = round % shown.len();
        let told = format!(
            "slide {} of slides {order:?}, sections {sections:?}",
            shown[at]
        );
        let slide = slide_at(&package, at);
        let hidden =
            set_slides_hidden(&package, &BTreeSet::from([slide]), true, &limits, None).unwrap();
        let back = deck_of(&hidden.bytes);
        assert_eq!(numbers(&back), shown, "{told}");
        for (place, slide) in back.deck.slides.iter().enumerate() {
            assert_eq!(slide.slide.show == Some(false), place == at, "{told}");
        }
        let drawn = set_slide_ink(
            &package,
            slide,
            &[InkPartEdit::Add {
                part: "ppt/ink/ink1.xml".to_string(),
                inkml: b"<inkml:ink xmlns:inkml=\"http://www.w3.org/2003/InkML\"/>".to_vec(),
                frame: InkFrame {
                    x: 0,
                    y: 0,
                    cx: 12_700,
                    cy: 12_700,
                },
                shape: 90,
            }],
            &limits,
            None,
        )
        .unwrap();
        for (place, slide) in deck_of(&drawn.bytes).deck.slides.iter().enumerate() {
            let xml = Root::Slide(Box::new(slide.slide.clone())).write();
            assert_eq!(xml.contains("contentPart"), place == at, "{told}");
        }
    }
}

/// The part of the slide that states the number `n`.
fn part_of(package: &[u8], n: u64) -> String {
    let number = format!("<a:t>Slide {n} ");
    let mut zip = ZipArchive::new(Cursor::new(package)).unwrap();
    let slides: Vec<String> = zip
        .file_names()
        .map(|name| name.unwrap().to_string())
        .filter(|name| name.starts_with("ppt/slides/slide"))
        .collect();
    let mut found = slides.into_iter().filter(|name| {
        let mut xml = String::new();
        zip.by_name(name).unwrap().read_to_string(&mut xml).unwrap();
        xml.contains(&number)
    });
    let part = found.next().unwrap();
    assert!(found.next().is_none());
    part
}

#[test]
fn an_edit_of_the_imported_deck_is_written_back_into_the_part_of_its_slide() {
    let mut chance = Chance(0xA076_1D64_78BD_642F);
    for round in 0..12 {
        let (order, sections) = chance.sections();
        let package = sectioned(&order, &sections);
        let mut files = import_pptx(&package).unwrap().files;
        let back =
            WriteBack::new(package.clone(), &files, ENTRY, None, ReadLimits::default()).unwrap();
        let at = round % order.len();
        let built = build(&files, ENTRY, None).unwrap();
        for patch in slides_hidden_patches(&built, &files, &BTreeSet::from([at]), true).unwrap() {
            let mut text = String::from_utf8(files[&patch.file].clone()).unwrap();
            text.replace_range(patch.range, &patch.text);
            files.insert(patch.file, text.into_bytes());
        }
        let merged = back.write(&files, ENTRY, None).unwrap();
        assert_eq!(
            merged.touched(),
            BTreeSet::from([part_of(&package, order[at])]),
            "slide {} of slides {order:?}, sections {sections:?}",
            order[at]
        );
    }
}
