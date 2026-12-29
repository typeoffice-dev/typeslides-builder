//! The slot a theme color is named by is the one that gives it where it stands: a layout, a
//! slide, a notes page and a chart may each take colors of their own, and a color map may give a
//! name another slot.

use crate::common::plan_deck;

use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::ops::Range;
use std::path::Path;

use typecore_doc::Files;
use typecore_registry::{IMPORT_MARKER, PathStep, StepName};
use typeslides_doc::{
    Code, ENTRY, ImportOptions, Normalisations, build, import_pptx_with_options, read_folder,
    review, write_pptx,
};
use zip::ZipArchive;

/// The color every part of [`deck`] states: `accent2` of the deck's theme.
const COLOR: &str = "ED7D31";

/// What names [`COLOR`] at each shape of [`deck`] that states it, by its key.
const NAMED: [(&str, &[&str]); 7] = [
    ("of-the-theme", &["accent2"]),
    ("of-the-layout", &["accent4"]),
    ("of-the-slide", &["accent5"]),
    ("of-the-layouts-slide", &["accent6"]),
    ("of-the-map", &["accent1", "accent2"]),
    ("of-the-notes", &["accent2"]),
    ("of-the-notes-override", &["accent3"]),
];

/// The first of the slots that name [`COLOR`] in each part of [`deck`] once its file is imported
/// with its theme colors named; none in the shapes over a chart whose slide gives the color by
/// other names than the chart.
const IMPORTED: [(&str, &[&str]); 11] = [
    ("ppt/slides/slide1.xml", &["accent2"]),
    ("ppt/slideLayouts/slideLayout2.xml", &["accent4"]),
    ("ppt/slides/slide2.xml", &["accent5"]),
    ("ppt/slides/slide3.xml", &["accent6"]),
    ("ppt/slides/slide4.xml", &["accent1"]),
    ("ppt/notesSlides/notesSlide1.xml", &["accent2"]),
    ("ppt/notesSlides/notesSlide2.xml", &["accent3"]),
    ("ppt/charts/chart1.xml", &["accent6"]),
    ("ppt/drawings/drawing1.xml", &[]),
    ("ppt/charts/chart2.xml", &["accent6"]),
    ("ppt/drawings/drawing2.xml", &["hlink"]),
];

/// A `ThemeOverride` whose slots `named` hold [`COLOR`], every other one a gray of its own.
fn theme_override(named: &[&str]) -> String {
    let slots = [
        "dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5",
        "accent6", "hlink", "folHlink",
    ];
    let slots = slots.iter().enumerate().map(|(n, slot)| {
        let gray = format!("{n:02X}").repeat(3);
        let color = if named.contains(slot) { COLOR } else { &gray };
        format!("{slot}: {{ srgbClr: {{ val: \"{color}\" }} }}")
    });
    format!(
        "<ThemeOverride clrScheme={{{{ name: \"Own\", {} }}}} />",
        slots.collect::<Vec<_>>().join(", ")
    )
}

/// A shape filled with [`COLOR`].
fn shape(key: &str) -> String {
    format!(
        "<Shape key=\"{key}\" geometry=\"rect\" fill=\"#{COLOR}\" frame={{{{ x: \"2cm\", y: \"5cm\", width: \"4cm\", height: \"2cm\" }}}} />"
    )
}

/// A chart that states [`COLOR`], under a shape of it, and takes the colors of `own`.
fn chart(own: &str) -> String {
    let series = r#"[{ idx: { val: 0 }, order: { val: 0 }, val: { numRef: { f: "Sheet1!$B$2", numCache: { pt: [{ idx: 0, v: "4" }], ptCount: { val: 1 } } } } }]"#;
    let axes = r#"[{ catAx: { axId: { val: 1 }, axPos: { val: "b" }, crossAx: { val: 2 }, scaling: true } }, { valAx: { axId: { val: 2 }, axPos: { val: "l" }, crossAx: { val: 1 }, scaling: true } }]"#;
    let over = format!(
        "<CdrDrawing choice={{[{{ relSizeAnchor: {{ from: {{ x: \"0.1\", y: \"0.1\" }}, to: {{ x: \"0.4\", y: \"0.4\" }}, sp: {{ macro: \"\", textlink: \"\", nvSpPr: {{ cNvPr: {{ id: 2, name: \"Badge\" }}, cNvSpPr: true }}, spPr: {{ prstGeom: {{ avLst: true, prst: \"rect\" }}, solidFill: {{ srgbClr: {{ val: \"{COLOR}\" }} }}, xfrm: {{ off: {{ x: 0, y: 0 }}, ext: {{ cx: 900000, cy: 900000 }} }} }} }} }} }}]}} />"
    );
    format!(
        "<Chart key=\"chart\" workbook={{false}} frame={{{{ x: \"8cm\", y: \"5cm\", width: \"10cm\", height: \"8cm\" }}}} spPr={{{{ solidFill: {{ srgbClr: {{ val: \"{COLOR}\" }} }} }}}} chart={{{{ plotArea: {{ barChart: [{{ barDir: {{ val: \"col\" }}, ser: {series}, axId: [{{ val: 1 }}, {{ val: 2 }}] }}], choice2: {axes} }} }}}}>{own}{over}</Chart>"
    )
}

/// The quarterly deck's master with a layout of colors of its own, and a deck of two sections
/// whose slides state [`COLOR`] in the parts [`IMPORTED`] lists.
fn deck() -> Files {
    let quarterly = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly");
    let mut files: Files = read_folder(&quarterly)
        .expect("the quarterly deck reads")
        .into_iter()
        .filter(|(path, _)| !path.starts_with("slides/") && path != ENTRY)
        .collect();
    edit(
        &mut files,
        MASTER,
        "import { Layout, Master, Shape, Theme }",
        "import { Layout, Master, Shape, Theme, ThemeOverride }",
    );
    let layout = format!(
        "      <Layout id=\"own\" name=\"Own\" type=\"titleOnly\">{}{}<Shape key=\"title\" placeholder={{{{ type: \"title\" }}}} /></Layout>\n    </Master>",
        theme_override(&["accent4"]),
        shape("of-the-layout"),
    );
    edit(&mut files, MASTER, "    </Master>", &layout);
    let names = [
        "bg1", "tx1", "bg2", "tx2", "accent1", "accent2", "accent3", "accent4", "accent5",
        "accent6", "hlink", "folHlink",
    ];
    // Both names give the theme's accent2.
    let map = names.map(|name| {
        let slot = match name {
            "bg1" => "lt1",
            "tx1" => "dk1",
            "bg2" => "lt2",
            "tx2" => "dk2",
            "accent1" => "accent2",
            other => other,
        };
        format!("{name}: \"{slot}\"")
    });
    let mapped = format!(
        "layout=\"title-content\" clrMapOvr={{{{ overrideClrMapping: {{ {} }} }}}}",
        map.join(", ")
    );
    const CONTENT: &str = "layout=\"title-content\"";
    let notes = |held: String| format!("<Notes>{held}</Notes>");
    let slides = [
        (CONTENT, shape("of-the-theme")),
        (
            CONTENT,
            theme_override(&["accent5"]) + &shape("of-the-slide"),
        ),
        (
            "layout=\"own\"",
            theme_override(&["accent6"]) + &shape("of-the-layouts-slide"),
        ),
        (&mapped, shape("of-the-map")),
        (
            CONTENT,
            theme_override(&["accent1"]) + &notes(shape("of-the-notes")),
        ),
        (
            CONTENT,
            notes(theme_override(&["accent3"]) + &shape("of-the-notes-override")),
        ),
        (
            CONTENT,
            theme_override(&["accent1", "hlink"]) + &chart(&theme_override(&["accent6"])),
        ),
        (
            CONTENT,
            theme_override(&["accent1", "hlink"]) + &chart(&theme_override(&["accent6", "hlink"])),
        ),
    ];
    let mut calls = Vec::new();
    for (n, (props, held)) in slides.iter().enumerate() {
        // The components of a chart part are for imported modules.
        let (marker, primitives) = match held.contains("<Chart") {
            true => (
                format!("{IMPORT_MARKER}\n"),
                "import { CdrDrawing, Chart } from \"@typeslides/components/primitives/chart\";\n",
            ),
            false => (String::new(), ""),
        };
        let module = format!(
            "{marker}import {{ Notes, Shape, Slide, ThemeOverride }} from \"@typeslides/components\";\n{primitives}\n\
             export default <Slide key=\"slide{n}\" {props}>{held}</Slide>;\n"
        );
        files.insert(format!("slides/slide{n}.tsx"), module.into_bytes());
        calls.push(format!("import slide{n} from \"./slides/slide{n}\";\n"));
    }
    let section = |slides: Range<usize>| {
        let held = slides.map(|n| format!("{{slide{n}}}")).collect::<String>();
        format!("    <Section name=\"From {held:.8}\">{held}</Section>\n")
    };
    files.insert(
        ENTRY.into(),
        format!(
            "import {{ Presentation, Section }} from \"@typeslides/components\";\n\
             import {{ CorporateMaster }} from \"./masters/corporate\";\n{}\n\
             export default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n{}{}  </Presentation>\n);\n",
            calls.concat(),
            section(0..3),
            section(3..slides.len()),
        )
        .into_bytes(),
    );
    files
}

const MASTER: &str = "masters/corporate.tsx";
const SECOND: &str = "masters/second.tsx";

fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

/// The slots `hex-theme` names [`COLOR`] by at each element of `files` that states it, by key.
fn named(files: &Files) -> BTreeMap<String, Vec<String>> {
    let built = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let found = built
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::HexTheme);
    found
        .map(|d| {
            assert_eq!(d.actual.as_deref(), Some(&*format!("#{COLOR}")));
            let element = d.element.as_ref().expect("the element");
            let StepName::Key(key) = &element.path.0.last().expect("its step").name else {
                panic!("an element without a key: {}", element.path)
            };
            let slot = |named: &String| named.split('"').nth(1).expect("a slot").to_string();
            (key.to_string(), d.expected.iter().map(slot).collect())
        })
        .collect()
}

#[test]
fn a_theme_color_is_named_by_the_slot_that_gives_it_where_it_stands() {
    let found = named(&deck());
    let named = NAMED.map(|(key, slots)| {
        let slots = slots.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
        (key.to_string(), slots)
    });
    assert_eq!(found, BTreeMap::from(named), "{found:#?}");
}

/// Two shapes of light words on the light ground, by the names of the theme's colors.
fn pale(first: &str) -> String {
    let shape = |key: &str, y: &str| {
        format!(
            "<Shape key=\"{key}\" geometry=\"rect\" fill={{{{ scheme: \"lt1\" }}}} frame={{{{ x: \"2cm\", y: \"{y}\", width: \"10cm\", height: \"3cm\" }}}}><P><R size=\"14pt\" color={{{{ scheme: \"accent3\" }}}}>{key}</R></P></Shape>"
        )
    };
    shape(first, "2cm") + &shape("beside", "6cm")
}

/// What the review tells of low contrast in the quarterly deck's master and `slides`, with a
/// second master of the same theme where asked: each finding's code, the key of the element it
/// stands at (the module of a theme) and what it expects.
fn low(slides: &str, second_master: bool) -> Vec<(Code, String, Vec<String>)> {
    let mut files = plan_deck::written(slides, "{}");
    let imports = "import { P, R, Shape, Slide, ThemeOverride } from \"@typeslides/components\";\n";
    let entry = String::from_utf8(files[ENTRY].clone()).unwrap();
    let (_, rest) = entry.split_once("@typeslides/components\";\n").unwrap();
    let mut entry = imports.replace("{ P,", "{ P, Presentation,") + rest;
    if second_master {
        let second = String::from_utf8(files[MASTER].clone()).unwrap();
        let second = second
            .replace("CorporateMaster", "SecondMaster")
            .replace("id=\"corporate\"", "id=\"second\"")
            .replace("id=\"title-content\"", "id=\"of-the-second\"");
        files.insert(SECOND.into(), second.into_bytes());
        entry = format!("import {{ SecondMaster }} from \"./masters/second\";\n{entry}").replacen(
            "<CorporateMaster />",
            "<CorporateMaster />\n    <SecondMaster />",
            1,
        );
    }
    files.insert(ENTRY.into(), entry.into_bytes());
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let found = review(&built, &files, None);
    let contrast = found
        .into_iter()
        .filter(|d| matches!(d.code, Code::ContrastLow | Code::ContrastThemeSlot));
    contrast
        .map(|d| {
            let step = d.element.as_ref().and_then(|e| e.path.0.last().cloned());
            let at = match step.expect("the element") {
                PathStep {
                    name: StepName::Key(key),
                    ..
                } => key.to_string(),
                _ => d.source.expect("the theme's module").file,
            };
            (d.code, at, d.expected)
        })
        .collect()
}

#[test]
fn low_contrast_is_told_by_the_colors_in_force_on_the_slide() {
    // The pair of the master's theme, told once at that theme.
    let of_theme = format!(
        "<Slide layout=\"title-content\" key=\"a\">{}</Slide>",
        pale("one")
    );
    let told = low(&of_theme, false);
    let pair = vec!["accent3 on lt1".to_string(), "2 elements".to_string()];
    assert_eq!(told, [(Code::ContrastThemeSlot, MASTER.into(), pair)]);

    // Colors of the slide's own are none of that theme's: each text is told by itself, with the
    // names that pass on this slide.
    let colors = ["dk1", "dk2", "accent1", "accent4", "hlink", "folHlink"].map(|s| (s, "303030"));
    let light = ["lt1", "lt2", "accent2", "accent5", "accent6"].map(|s| (s, "FAFAFA"));
    let slots = colors
        .into_iter()
        .chain(light)
        .chain([("accent3", "CCCCCC")]);
    let slots = slots.map(|(slot, hex)| format!("{slot}: {{ srgbClr: {{ val: \"{hex}\" }} }}"));
    let own = format!(
        "<Slide layout=\"title-content\" key=\"a\"><ThemeOverride clrScheme={{{{ name: \"Own\", {} }}}} />{}</Slide>",
        slots.collect::<Vec<_>>().join(", "),
        pale("one")
    );
    let passing = colors_named(&["dk1", "dk2", "accent1", "accent4", "hlink", "folHlink"]);
    let told = low(&own, false);
    let each = ["one", "beside"].map(|key| (Code::ContrastLow, key.to_string(), passing.clone()));
    assert_eq!(told, each);
}

/// `slots` as an author names them.
fn colors_named(slots: &[&str]) -> Vec<String> {
    let named = slots.iter().map(|slot| format!("{{ scheme: \"{slot}\" }}"));
    named.collect()
}

#[test]
fn a_pair_of_theme_colors_is_told_at_the_theme_of_each_master() {
    let slide = |layout: &str, key: &str, held: String| {
        format!("<Slide layout=\"{layout}\" key=\"{key}\">{held}</Slide>")
    };
    let slides =
        slide("title-content", "a", pale("one")) + &slide("of-the-second", "b", pale("two"));
    let told = low(&slides, true);
    let pair = vec!["accent3 on lt1".to_string(), "2 elements".to_string()];
    let each = [MASTER, SECOND].map(|at| (Code::ContrastThemeSlot, at.to_string(), pair.clone()));
    assert_eq!(told, each);
}

/// The names of the theme colors the part `part` of the file `pptx` fills with, in their order.
fn fills(pptx: &[u8], part: &str) -> Vec<String> {
    let mut package = ZipArchive::new(Cursor::new(pptx)).expect("a package");
    let mut xml = String::new();
    package
        .by_name(part)
        .unwrap_or_else(|e| panic!("{part}: {e}"))
        .read_to_string(&mut xml)
        .expect("the part reads");
    let fills = xml.split("<a:solidFill><a:schemeClr val=\"").skip(1);
    fills
        .map(|rest| rest.split('"').next().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn an_import_names_a_theme_color_by_the_slot_that_gives_it_where_it_stands() {
    let write = |files: &Files| {
        let built = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
        write_pptx(&built).expect("the deck exports").bytes
    };
    let options = ImportOptions {
        normalise: Normalisations {
            theme_colours: true,
            ..Normalisations::default()
        },
        ..ImportOptions::default()
    };
    let imported = import_pptx_with_options(&write(&deck()), &options).expect("it imports");
    let pptx = write(&imported.files);
    let named = IMPORTED.map(|(part, slots)| (part, slots.to_vec()));
    let found = IMPORTED.map(|(part, _)| (part, fills(&pptx, part)));
    assert_eq!(
        found
            .each_ref()
            .map(|(part, slots)| (*part, slots.iter().map(String::as_str).collect())),
        named
    );
}
