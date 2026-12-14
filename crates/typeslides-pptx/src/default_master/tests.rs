use std::io::{Cursor, Read};

use super::*;
use typecore_model::language::Language;

/// The parts of the package `bytes`, by name.
fn parts(bytes: &[u8]) -> Vec<(String, String)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut file = zip.by_index(i).unwrap();
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            // A deck's pictures are no text: only its XML parts are read as text.
            (
                file.name().unwrap().to_string(),
                String::from_utf8_lossy(&bytes).into_owned(),
            )
        })
        .collect()
}

fn part<'a>(parts: &'a [(String, String)], name: &str) -> &'a str {
    &parts.iter().find(|(n, _)| n == name).unwrap().1
}

/// The value of attribute `name` in `element`.
fn attribute(element: &str, name: &str) -> Option<i64> {
    element
        .split(&format!(" {name}=\""))
        .nth(1)?
        .split('"')
        .next()?
        .parse()
        .ok()
}

/// Each shape of `xml`: its `p:ph` attributes and its rectangle, when it states one.
fn rects(xml: &str) -> Vec<(String, Option<[i64; 4]>)> {
    xml.split("<p:sp>")
        .skip(1)
        .map(|shape| {
            let ph = shape
                .split("<p:ph ")
                .nth(1)
                .and_then(|r| r.split("/>").next())
                .unwrap_or_default()
                .to_string();
            let rect = shape.split("<a:off ").nth(1).and_then(|off| {
                let ext = shape.split("<a:ext ").nth(1)?;
                Some([
                    attribute(&format!(" {off}"), "x")?,
                    attribute(&format!(" {off}"), "y")?,
                    attribute(&format!(" {ext}"), "cx")?,
                    attribute(&format!(" {ext}"), "cy")?,
                ])
            });
            (ph, rect)
        })
        .collect()
}

fn package(size: (i64, i64)) -> Vec<(String, String)> {
    parts(&default_master_package(Language::Korean, None, size, "디자인 사용자 지정").unwrap())
}

/// The rectangles 「슬라이드 마스터 삽입」 writes on a 16:9 slide (PowerPoint 16.114, measured):
/// each layout's placeholders that state one, in order.
const MEASURED_16_9: [&[[i64; 4]]; 11] = [
    &[
        [1_524_000, 1_122_363, 9_144_000, 2_387_600],
        [1_524_000, 3_602_038, 9_144_000, 1_655_762],
    ],
    &[],
    &[
        [831_850, 1_709_738, 10_515_600, 2_852_737],
        [831_850, 4_589_463, 10_515_600, 1_500_187],
    ],
    &[
        [838_200, 1_825_625, 5_181_600, 4_351_338],
        [6_172_200, 1_825_625, 5_181_600, 4_351_338],
    ],
    &[
        [839_788, 365_125, 10_515_600, 1_325_563],
        [839_788, 1_681_163, 5_157_787, 823_912],
        [839_788, 2_505_075, 5_157_787, 3_684_588],
        [6_172_200, 1_681_163, 5_183_188, 823_912],
        [6_172_200, 2_505_075, 5_183_188, 3_684_588],
    ],
    &[],
    &[],
    &[
        [839_788, 457_200, 3_932_237, 1_600_200],
        [5_183_188, 987_425, 6_172_200, 4_873_625],
        [839_788, 2_057_400, 3_932_237, 3_811_588],
    ],
    &[
        [839_788, 457_200, 3_932_237, 1_600_200],
        [5_183_188, 987_425, 6_172_200, 4_873_625],
        [839_788, 2_057_400, 3_932_237, 3_811_588],
    ],
    &[],
    &[
        [8_724_900, 365_125, 2_628_900, 5_811_838],
        [838_200, 365_125, 7_734_300, 5_811_838],
    ],
];

/// The master's five placeholders, as the measured master of every size states them on 16:9.
const MASTER_16_9: [[i64; 4]; 5] = [
    [838_200, 365_125, 10_515_600, 1_325_563],
    [838_200, 1_825_625, 10_515_600, 4_351_338],
    [838_200, 6_356_350, 2_743_200, 365_125],
    [4_038_600, 6_356_350, 4_114_800, 365_125],
    [8_610_600, 6_356_350, 2_743_200, 365_125],
];

#[test]
fn a_16_9_insert_writes_the_measured_master_and_layouts() {
    let parts = package((12_192_000, 6_858_000));
    let master: Vec<[i64; 4]> = rects(part(&parts, "ppt/slideMasters/slideMaster1.xml"))
        .into_iter()
        .filter_map(|(_, r)| r)
        .collect();
    assert_eq!(master, MASTER_16_9);
    for (i, expected) in MEASURED_16_9.iter().enumerate() {
        let xml = part(
            &parts,
            &format!("ppt/slideLayouts/slideLayout{}.xml", i + 1),
        );
        let stated: Vec<[i64; 4]> = rects(xml).into_iter().filter_map(|(_, r)| r).collect();
        assert_eq!(stated, *expected, "layout {}", i + 1);
    }
}

#[test]
fn a_4_3_insert_fits_the_master_to_the_width() {
    // PowerPoint 16.114 on a 4:3 slide of 9144000 by 6858000 EMU, measured: x and width are
    // three quarters of the 16:9 values, y and height unchanged.
    let parts = package((9_144_000, 6_858_000));
    let master: Vec<[i64; 4]> = rects(part(&parts, "ppt/slideMasters/slideMaster1.xml"))
        .into_iter()
        .filter_map(|(_, r)| r)
        .collect();
    assert_eq!(
        master,
        [
            [628_650, 365_125, 7_886_700, 1_325_563],
            [628_650, 1_825_625, 7_886_700, 4_351_338],
            [628_650, 6_356_350, 2_057_400, 365_125],
            [3_028_950, 6_356_350, 3_086_100, 365_125],
            [6_457_950, 6_356_350, 2_057_400, 365_125],
        ]
    );
    // The layouts follow the same rule (not measured one by one at 4:3); a half EMU rounds up.
    let section = part(&parts, "ppt/slideLayouts/slideLayout3.xml");
    assert_eq!(
        rects(section)[0].1,
        Some([623_888, 1_709_738, 7_886_700, 2_852_737])
    );
}

#[test]
fn a_taller_slide_fits_the_master_to_the_height() {
    // PowerPoint 16.114 on a slide of 12192000 by 9144000 EMU, read in eighths of a point:
    // title y 38.375 h 139.125, text y 191.625 h 456.875, the three footers y 667.375 h 38.25.
    // The readings round each edge to an eighth of a point and give the height between them.
    let parts = package((12_192_000, 9_144_000));
    let master: Vec<[i64; 4]> = rects(part(&parts, "ppt/slideMasters/slideMaster1.xml"))
        .into_iter()
        .filter_map(|(_, r)| r)
        .collect();
    let read = [
        (38.375, 139.125),
        (191.625, 456.875),
        (667.375, 38.25),
        (667.375, 38.25),
        (667.375, 38.25),
    ];
    for (i, ([x, y, w, h], (top, height))) in master.iter().zip(read).enumerate() {
        let eighth = 12_700.0 / 16.0;
        assert!((*y as f64 - top * 12_700.0).abs() <= eighth, "{i}: y {y}");
        let bottom = (y + h) as f64;
        assert!(
            (bottom - (top + height) * 12_700.0).abs() <= eighth,
            "{i}: bottom {bottom}"
        );
        assert_eq!([*x, *w], [MASTER_16_9[i][0], MASTER_16_9[i][2]], "{i}");
    }
}

#[test]
fn the_inserted_master_names_its_layouts_and_theme_in_the_language() {
    let parts = package((12_192_000, 6_858_000));
    let names: Vec<String> = (1..=11)
        .map(|n| {
            let xml = part(&parts, &format!("ppt/slideLayouts/slideLayout{n}.xml"));
            xml.split("<p:cSld name=\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(
        names,
        [
            "제목 슬라이드",
            "제목 및 내용",
            "구역 머리글",
            "콘텐츠 2개",
            "비교",
            "제목만",
            "빈 화면",
            "캡션 있는 콘텐츠",
            "캡션 있는 그림",
            "제목 및 세로 텍스트",
            "세로 제목 및 텍스트",
        ]
    );
    assert!(part(&parts, "ppt/theme/theme1.xml").contains("name=\"디자인 사용자 지정\""));
    let title = part(&parts, "ppt/slideLayouts/slideLayout1.xml");
    assert!(title.contains("name=\"부제목 2\""));
    assert!(title.contains("클릭하여 마스터 부제목 스타일 편집"));
    assert!(title.contains(" preserve=\"1\""));
    assert!(part(&parts, "ppt/slideLayouts/slideLayout9.xml").contains("noChangeAspect=\"1\""));
    assert_eq!(inserted_theme_name(Language::Korean), "디자인 사용자 지정");
}

/// The parts of a deck of the builder's test data, by name.
fn corpus(path: &str) -> Vec<(String, String)> {
    let path = format!("{}/../../testing/{path}", env!("CARGO_MANIFEST_DIR"));
    parts(&std::fs::read(path).unwrap())
}

/// Each layout's name and its placeholders' shape names, in the layouts' order.
fn named_layouts(parts: &[(String, String)]) -> Vec<(String, Vec<String>)> {
    (1..=11)
        .map(|n| {
            let xml = part(parts, &format!("ppt/slideLayouts/slideLayout{n}.xml"));
            let name = xml
                .split("<p:cSld name=\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap();
            let shapes = xml
                .split("<p:cNvPr id=\"")
                .skip(2)
                .map(|s| {
                    s.split("name=\"")
                        .nth(1)
                        .unwrap()
                        .split('"')
                        .next()
                        .unwrap()
                        .to_string()
                })
                .collect();
            (name.to_string(), shapes)
        })
        .collect()
}

#[test]
fn the_english_names_are_the_ones_an_english_powerpoint_writes() {
    // consistency/decks/auto-numbering.pptx was saved by an English PowerPoint for Mac: its
    // eleven layouts are the default ones, named as the English default master names them.
    let english = parts(
        &default_master_package(
            Language::English,
            None,
            (12_192_000, 6_858_000),
            "Custom Design",
        )
        .unwrap(),
    );
    let saved = corpus("consistency/decks/auto-numbering.pptx");
    let ours = named_layouts(&english);
    for (name, shapes) in named_layouts(&saved) {
        let (_, mine) = ours
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap_or_else(|| panic!("no layout {name}"));
        // Every title and body placeholder the saved layout names, the default names alike.
        for shape in shapes
            .iter()
            .filter(|s| !s.contains("Date") && !s.contains("Footer") && !s.contains("Slide Number"))
        {
            assert!(mine.contains(shape), "{name}: {shape} not in {mine:?}");
        }
    }
    let saved_title = part(&saved, "ppt/slideLayouts/slideLayout1.xml");
    assert!(saved_title.contains("Click to edit Master subtitle style"));
    assert!(
        part(&english, "ppt/slideLayouts/slideLayout1.xml")
            .contains("Click to edit Master subtitle style")
    );
    // package-files/binary/powerpoint/slide_master.pptx, saved by an English PowerPoint for Mac,
    // names an inserted design's theme 「Custom Design」.
    let design = corpus("package-files/binary/powerpoint/slide_master.pptx");
    assert!(part(&design, "ppt/theme/theme1.xml").contains("name=\"Custom Design\""));
    assert_eq!(inserted_theme_name(Language::English), "Custom Design");
    // shapecrawler/032.pptx, saved by an English PowerPoint, names its inserted layouts so.
    let custom = corpus("corpus/decks/shapecrawler/032.pptx");
    assert!(
        custom
            .iter()
            .any(|(n, x)| n.starts_with("ppt/slideLayouts/")
                && x.contains("<p:cSld name=\"Custom Layout\""))
    );
    assert_eq!(inserted_layout_name(Language::English), "Custom Layout");
    assert_eq!(
        inserted_layout_name(Language::Korean),
        "사용자 지정 레이아웃"
    );
}
