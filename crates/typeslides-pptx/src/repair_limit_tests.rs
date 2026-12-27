//! Damaged packages built to cost more to repair than their bytes warrant. A test holds the repair
//! by what it keeps in memory, by the bytes it asks for or by what it refuses, never by the clock.

use std::fmt::Write as _;

use typecore_alloc_count::{bytes_asked, measuring, peak_bytes, reset_peak};
use typecore_package::limits::{Limit, LimitExceeded, ReadLimits, unzip};
use typecore_package::{ELEMENT_BYTES, Unlocking, xml_weight};

use crate::repair::repair;
use crate::repair_held::Added;
use crate::repair_text::RepairLanguage;
use crate::{PptxError, disassemble, read_unlocked, repair_zip, zip_parts};

const MIB: usize = 1 << 20;
const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NAMESPACES: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
/// What PowerPoint reads neither on a slide nor on a layout or a master.
const CONNECTOR: &str = "<p:cxnSp><p:spPr><a:custGeom/></p:spPr></p:cxnSp>";

/// What `work` returns, the most bytes it held at once and the bytes it asked for in all.
fn spent<T>(work: impl FnOnce() -> T) -> (T, usize, usize) {
    let _alone = measuring();
    reset_peak();
    let (held, asked) = (peak_bytes(), bytes_asked());
    let out = work();
    (out, peak_bytes() - held, bytes_asked() - asked)
}

/// A package as it is put together: its parts, the types that are not of every XML part, and what
/// the presentation lists.
#[derive(Default)]
struct Deck {
    parts: Vec<(String, Vec<u8>)>,
    types: String,
    masters: String,
    slides: String,
    rels: String,
    /// What the presentation part holds beside its lists.
    more: String,
}

fn relationships(entries: &str) -> Vec<u8> {
    format!("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{entries}</Relationships>").into_bytes()
}

fn relationship(id: &str, kind: &str, target: &str) -> String {
    format!("<Relationship Id=\"{id}\" Type=\"{OFFICE}/{kind}\" Target=\"{target}\"/>")
}

/// The part `element` whose shapes are `shapes`, with `more` after them.
fn page(element: &str, shapes: &str, more: &str) -> Vec<u8> {
    format!("<p:{element} {NAMESPACES}><p:cSld><p:spTree>{shapes}</p:spTree></p:cSld>{more}</p:{element}>").into_bytes()
}

impl Deck {
    fn part(&mut self, name: &str, ty: &str, bytes: Vec<u8>, rels: &str) {
        let (folder, file) = name.rsplit_once('/').unwrap();
        let _ = write!(
            self.types,
            "<Override PartName=\"/{name}\" ContentType=\"application/vnd.openxmlformats-officedocument.{ty}+xml\"/>"
        );
        self.parts.push((name.to_string(), bytes));
        self.parts
            .push((format!("{folder}/_rels/{file}.rels"), relationships(rels)));
    }

    /// The slide `n` of the shapes `shapes`, with the relationships `rels`.
    fn slide(&mut self, n: usize, shapes: &str, rels: &str) {
        let name = format!("ppt/slides/slide{n}.xml");
        let bytes = page("sld", shapes, "");
        self.part(&name, "presentationml.slide", bytes, rels);
        let _ = write!(self.slides, "<p:sldId id=\"{}\" r:id=\"s{n}\"/>", 255 + n);
        self.rels += &relationship(&format!("s{n}"), "slide", &format!("slides/slide{n}.xml"));
    }

    /// The master `n` of the shapes `shapes`, with the layouts `layouts`, each a number and the
    /// shapes it holds.
    fn master(&mut self, n: usize, shapes: &str, layouts: &[(usize, String)]) {
        let mut rels = relationship("t", "theme", &format!("../theme/theme{n}.xml"));
        let mut listed = String::new();
        for (l, held) in layouts {
            let name = format!("slideLayouts/slideLayout{l}.xml");
            let _ = write!(
                listed,
                "<p:sldLayoutId id=\"{}\" r:id=\"l{l}\"/>",
                2_147_500_000u64 + *l as u64
            );
            rels += &relationship(&format!("l{l}"), "slideLayout", &format!("../{name}"));
            self.part(
                &format!("ppt/{name}"),
                "presentationml.slideLayout",
                page("sldLayout", held, ""),
                &relationship(
                    "m",
                    "slideMaster",
                    &format!("../slideMasters/slideMaster{n}.xml"),
                ),
            );
        }
        let ids = format!("<p:sldLayoutIdLst>{listed}</p:sldLayoutIdLst>");
        self.part(
            &format!("ppt/slideMasters/slideMaster{n}.xml"),
            "presentationml.slideMaster",
            page("sldMaster", shapes, &ids),
            &rels,
        );
        let theme = format!("<a:theme {NAMESPACES} name=\"One\"/>");
        self.part(
            &format!("ppt/theme/theme{n}.xml"),
            "theme",
            theme.into_bytes(),
            "",
        );
        self.list_master(n, &format!("slideMasters/slideMaster{n}.xml"));
    }

    fn list_master(&mut self, n: usize, target: &str) {
        let _ = write!(
            self.masters,
            "<p:sldMasterId id=\"{}\" r:id=\"m{n}\"/>",
            2_147_483_648u64 + n as u64
        );
        self.rels += &relationship(&format!("m{n}"), "slideMaster", target);
    }

    /// The parts of the package.
    fn parts(mut self) -> Vec<(String, Vec<u8>)> {
        let presentation = format!(
            "<p:presentation {NAMESPACES}><p:sldMasterIdLst>{}</p:sldMasterIdLst><p:sldIdLst>{}</p:sldIdLst>{}</p:presentation>",
            self.masters, self.slides, self.more
        );
        let rels = self.rels.clone();
        self.part(
            "ppt/presentation.xml",
            "presentationml.presentation.main",
            presentation.into_bytes(),
            &rels,
        );
        let types = format!(
            "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>{}</Types>",
            self.types
        );
        self.parts
            .insert(0, ("[Content_Types].xml".into(), types.into_bytes()));
        let main = relationship("rId1", "officeDocument", "ppt/presentation.xml");
        self.parts
            .push(("_rels/.rels".into(), relationships(&main)));
        self.parts
    }
}

/// What the parts count toward the XML limits.
fn weight(parts: &[(String, Vec<u8>)]) -> u64 {
    parts.iter().map(|(_, bytes)| xml_weight(bytes)).sum()
}

/// What repairing the parts `raw` tells it did.
fn repaired(
    mut raw: Vec<(String, Vec<u8>)>,
    limits: &ReadLimits,
) -> Result<Vec<String>, LimitExceeded> {
    repair(&mut raw, limits, RepairLanguage::English, None)
}

/// The limit that refused `outcome`.
#[track_caller]
fn refused(outcome: Result<Vec<String>, LimitExceeded>) -> Limit {
    outcome.expect_err("past a limit").limit
}

/// The relationship of a slide with the layout `n`.
fn follows(n: usize) -> String {
    relationship(
        "rId1",
        "slideLayout",
        &format!("../slideLayouts/slideLayout{n}.xml"),
    )
}

#[test]
fn the_name_of_a_master_is_not_held_for_every_slide_without_a_layout() {
    let mut deck = Deck::default();
    deck.list_master(1, &"a".repeat(MIB / 2));
    for n in 1..=400 {
        deck.slide(n, "", "");
    }
    let zip = zip_parts(&deck.parts()).unwrap();
    let limits = ReadLimits::default();
    let (outcome, peak, _) = spent(|| read_unlocked(&zip, &limits, &Unlocking::default()));
    assert!(!matches!(outcome, Err(PptxError::Limit(_))));
    assert!(peak < 32 * MIB, "{peak} bytes");
}

#[test]
fn an_empty_slide_is_made_when_a_slide_takes_it() {
    let mut deck = Deck::default();
    // Every slide on a layout of a master of its own, each of ten thousand placeholders.
    for n in 1..=30 {
        deck.master(n, "", &[(n, "<p:ph/>".repeat(10_000))]);
        deck.slide(n, CONNECTOR, &follows(n));
    }
    let limits = ReadLimits {
        total_xml_bytes: 8 * MIB as u64,
        ..ReadLimits::default()
    };
    let parts = deck.parts();
    let (outcome, peak, _) = spent(|| repaired(parts, &limits));
    assert_eq!(refused(outcome), Limit::TotalXmlBytes);
    assert!(peak < 40 * MIB, "{peak} bytes");
}

/// The bytes a repair asks for that makes `masters` masters again and adds an empty one beside each:
/// slides follow them all, the first has `links` relationships beside, and the presentation holds
/// `more` bytes beside its lists.
fn asked_for(masters: usize, links: usize, more: usize) -> usize {
    let mut deck = Deck {
        more: " ".repeat(more),
        ..Deck::default()
    };
    let links: String = (0..links)
        .map(|n| relationship(&format!("h{n}"), "image", "../media/none.png"))
        .collect();
    for n in 1..=masters {
        deck.master(n, CONNECTOR, &[(n, String::new())]);
        deck.slide(n, "", &(follows(n) + if n == 1 { &links } else { "" }));
    }
    let parts = deck.parts();
    let (done, _, asked) = spent(|| repaired(parts, &ReadLimits::default()));
    let added = (done.expect("the masters made again").iter())
        .filter(|what| what.contains("empty slide master"))
        .count();
    assert_eq!(added, masters);
    asked
}

/// What the package holds is gone through a fixed number of times, however many masters are made
/// again: thirty masters more cost what they are written as, whether the presentation is short or
/// long and whether a slide has few relationships or many. Work repeated for each master would
/// add thirty times the long part.
#[test]
fn a_master_made_again_costs_the_same_in_a_large_package() {
    let further = |links: usize, more: usize| {
        asked_for(60, links, more).saturating_sub(asked_for(30, links, more))
    };
    let alone = further(0, 0);
    for (links, more) in [(4000, 0), (0, MIB)] {
        let beside = further(links, more);
        assert!(
            beside < 2 * alone,
            "{beside} bytes beside {links} relationships and {more} bytes, {alone} alone"
        );
    }
}

#[test]
fn the_layouts_made_again_count_with_what_the_package_holds() {
    let mut deck = Deck::default();
    let layouts: Vec<(usize, String)> = (1..=60).map(|n| (n, CONNECTOR.to_string())).collect();
    deck.master(1, "", &layouts);
    for n in 1..=60 {
        deck.slide(n, "", &follows(n));
    }
    let parts = deck.parts();
    let within = |more: u64| ReadLimits {
        total_xml_bytes: weight(&parts) + more,
        ..ReadLimits::default()
    };
    assert_eq!(
        refused(repaired(parts.clone(), &within(20_000))),
        Limit::TotalXmlBytes
    );
    let done = repaired(parts.clone(), &within(MIB as u64)).expect("sixty layouts");
    assert!(done.len() > 60, "{}", done.len());
}

/// A part written counts by its elements as one read does, in place of the one of its name.
#[test]
fn what_a_repair_writes_counts_by_its_elements() {
    let short = |elements: usize| "<a/>".repeat(elements).into_bytes();
    let raw = [("ppt/a.xml".to_string(), short(100))];
    let limits = ReadLimits {
        total_xml_bytes: 300 * ELEMENT_BYTES,
        ..ReadLimits::default()
    };
    let mut added = Added::new(&raw, &limits);
    for elements in [150, 200] {
        let edited = added.edit("ppt/b.xml", short(elements));
        assert_eq!(edited, Ok(()), "{elements}");
    }
    let past = added.edit("ppt/c.xml", short(1)).map_err(|e| e.limit);
    assert_eq!(past, Err(Limit::TotalXmlBytes));
}

#[test]
fn every_step_of_a_repair_draws_on_one_sum() {
    // The first slide holds what is not read, the second one is absent, and so is a layout.
    let mut deck = Deck::default();
    deck.master(1, "", &[(1, String::new()), (2, String::new())]);
    deck.slide(1, CONNECTOR, &follows(1));
    deck.slide(2, "", &follows(1));
    let mut parts = deck.parts();
    parts.retain(|(name, _)| !name.contains("slide2.xml") && !name.contains("slideLayout2.xml"));
    let held = parts.len() as u64;
    let of = |entries: u64| ReadLimits {
        entries,
        ..ReadLimits::default()
    };
    // The slide and the layout, each with its relationships.
    assert!(repaired(parts.clone(), &of(held + 4)).is_ok());
    assert_eq!(refused(repaired(parts, &of(held + 3))), Limit::Entries);
}

#[test]
fn a_relationship_identifier_of_a_master_is_written_as_an_attribute_holds_it() {
    let mut deck = Deck::default();
    deck.master(1, CONNECTOR, &[(1, String::new())]);
    deck.slide(1, "", &follows(1));
    let mut parts = deck.parts();
    for (name, bytes) in &mut parts {
        if name.contains("slideMaster1.xml") {
            let text = String::from_utf8(bytes.clone()).unwrap();
            *bytes = text.replace("\"l1\"", "\"l&quot;&lt;1\"").into_bytes();
        }
    }
    let zip = zip_parts(&parts).unwrap();
    let limits = ReadLimits::default();
    let done = repair_zip(&zip, &limits, RepairLanguage::English, None).unwrap();
    read_unlocked(&done.zip, &limits, &Unlocking::default()).expect("a whole package");
    let parts = unzip(&done.zip, &limits).expect("its parts");
    let (_, master) = (parts.iter())
        .find(|(name, _)| name == "ppt/slideMasters/slideMaster1.xml")
        .expect("the master");
    let master = String::from_utf8_lossy(master);
    assert!(master.contains("r:id=\"l&quot;&lt;1\""), "{master}");
}

/// A slide of a mebibyte listed thousands of times is one slide of a mebibyte and as many empty
/// ones, which count with what the package holds.
#[test]
fn a_slide_listed_again_and_again_is_held_once() {
    let package = |times: usize| {
        let mut deck = Deck::default();
        deck.master(1, "", &[(1, String::new())]);
        let text = "x".repeat(MIB);
        let shape =
            format!("<p:sp><p:txBody><a:p><a:r><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>");
        deck.slide(1, &shape, &follows(1));
        for n in 0..times {
            let _ = write!(deck.slides, "<p:sldId id=\"{}\" r:id=\"s1\"/>", 1000 + n);
        }
        deck.parts()
    };
    let parts = package(2_000);
    let zip = zip_parts(&parts).unwrap();
    let repairing = Unlocking {
        repair: true,
        ..Unlocking::default()
    };
    let (deck, peak, _) = spent(|| {
        let package = read_unlocked(&zip, &ReadLimits::default(), &repairing).unwrap();
        disassemble(&package).unwrap().deck
    });
    assert_eq!(deck.slides.len(), 2_001);
    assert!(peak < 200 * MIB, "{} MiB", peak / MIB);
    let tight = ReadLimits {
        entries: 1_000,
        ..ReadLimits::default()
    };
    assert_eq!(refused(repaired(parts, &tight)), Limit::Entries);
}

/// The name of a part may take 4,096 bytes and an entry of the slide list thirty: neither asking
/// nor repairing holds the name for each entry, and more entries than the package has room for as
/// slides are refused before one is made.
#[test]
fn the_name_of_a_slide_listed_again_is_not_held_for_every_entry() {
    let mut deck = Deck::default();
    deck.master(1, "", &[(1, String::new())]);
    deck.slide(1, "", &follows(1));
    let times = 100_000;
    deck.slides += &"<p:sldId r:id=\"s1\"/>".repeat(times);
    let long = "s".repeat(4_000);
    let mut parts = deck.parts();
    for (name, bytes) in &mut parts {
        *name = name.replace("slide1.xml", &format!("{long}.xml"));
        if let Ok(text) = str::from_utf8(bytes) {
            let text = text.replace("slides/slide1.xml", &format!("slides/{long}.xml"));
            *bytes = text.into_bytes();
        }
    }
    let zip = zip_parts(&parts).unwrap();
    drop(parts);
    for repair in [false, true] {
        let unlocking = Unlocking {
            repair,
            ..Unlocking::default()
        };
        let (outcome, peak, asked) =
            spent(|| read_unlocked(&zip, &ReadLimits::default(), &unlocking).map(|_| ()));
        match outcome {
            Err(PptxError::NeedsRepair(why)) if !repair => {
                assert_eq!(why.len(), 1);
                assert!(why[0].ends_with(&format!("is listed again, {times} times")));
            }
            Err(PptxError::Limit(limit)) if repair => assert_eq!(limit.limit, Limit::Entries),
            other => panic!("{repair}: {other:?}"),
        }
        // The names alone would take 400 MB.
        assert!(peak < 100 * MIB, "{repair}: {} MiB at once", peak / MIB);
        assert!(asked < 300 * MIB, "{repair}: {} MiB in all", asked / MIB);
    }
}

/// As many entries as there is room for are repaired, one more is refused.
#[test]
fn as_many_slides_are_made_as_the_package_has_room_for() {
    let package = |times: usize| {
        let mut deck = Deck::default();
        deck.master(1, "", &[(1, String::new())]);
        deck.slide(1, "", &follows(1));
        deck.slides += &"<p:sldId r:id=\"s1\"/>".repeat(times);
        deck.parts()
    };
    let limits = ReadLimits {
        entries: package(0).len() as u64 + 20,
        ..ReadLimits::default()
    };
    let told = repaired(package(10), &limits).expect("room for ten");
    let again = told
        .iter()
        .filter(|what| what.contains("listed again, 10 times"));
    assert_eq!(again.count(), 1);
    assert_eq!(refused(repaired(package(11), &limits)), Limit::Entries);
}
