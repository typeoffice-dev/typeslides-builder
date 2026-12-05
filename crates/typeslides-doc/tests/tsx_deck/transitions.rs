//! Slide transitions: every transition the fallback probe measured
//! (testing/powerpoint-probes/transitions, "Fallbacks") is written as PowerPoint saved it, an
//! extension transition (`p14`, `p15:prstTrans`, `p159:morph`) in `mc:AlternateContent` with the
//! fallback PowerPoint writes, and reads back as the transition prop it was written from.

use serde_json::Value;
use typecore_ooxml::Bound;
use typeslides_model::schema::p;

use super::*;
use typecore_doc::Files;

/// One case of the fallback probe, without namespace declarations: the transition PowerPoint
/// was given, the transition the case authors, and the whole of what PowerPoint saved. A case
/// authors the transition it gave PowerPoint, so its speed and duration are written as
/// PowerPoint sets them, unless PowerPoint saved its child element otherwise (an attribute at
/// its schema default left out, an unknown preset saved as a fade): then it authors the
/// transition PowerPoint saved.
struct Case {
    name: String,
    given: String,
    authored: String,
    saved: String,
}

/// Every case of the fallback probe PowerPoint saved.
fn cases() -> Vec<Case> {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/powerpoint-probes/transitions/fallbacks.json"),
    )
    .unwrap();
    let readings: serde_json::Map<String, Value> = serde_json::from_str(&text).unwrap();
    readings
        .into_iter()
        .filter_map(|(name, r)| {
            let given = r.get("given")?.as_str()?.to_owned();
            let (authored, saved) = match (r.get("requires"), r.get("bare")) {
                (Some(requires), _) => (
                    r["choice"].as_str()?.to_owned(),
                    format!(
                        r#"<mc:AlternateContent><mc:Choice Requires="{}">{}</mc:Choice><mc:Fallback>{}</mc:Fallback></mc:AlternateContent>"#,
                        requires.as_str()?,
                        r["choice"].as_str()?,
                        r["fallback"].as_str()?
                    ),
                ),
                (None, Some(bare)) => (bare.as_str()?.to_owned(), bare.as_str()?.to_owned()),
                _ => return None,
            };
            let body = |t: &str| {
                let start = t.find('>').map_or(t.len(), |i| i + 1);
                t[start..].trim_end_matches("</p:transition>").to_owned()
            };
            let authored = if body(&given) == body(&authored) {
                given.clone()
            } else {
                authored
            };
            Some(Case {
                name,
                given,
                authored,
                saved,
            })
        })
        .collect()
}

/// The attributes of the start tag `tag` (`<name a="v" ...`), in order.
fn attributes(tag: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = tag;
    while let Some(eq) = rest.find("=\"") {
        let name = rest[..eq].rsplit(' ').next().unwrap().to_owned();
        let value_end = eq + 2 + rest[eq + 2..].find('"').unwrap();
        out.push((name, rest[eq + 2..value_end].to_owned()));
        rest = &rest[value_end + 1..];
    }
    out
}

/// An attribute value as the TSX literal that writes it.
fn literal(name: &str, value: &str) -> String {
    const FLAGS: &[&str] = &[
        "advClick",
        "hasBounce",
        "invX",
        "invY",
        "isContent",
        "isInverted",
        "thruBlk",
    ];
    if FLAGS.contains(&name) {
        return (value == "1" || value == "true").to_string();
    }
    if name == "spokes" {
        return value.to_owned();
    }
    format!("{value:?}")
}

/// The element `<name attrs/>` as its TSX prop: `name: true`, or its attributes.
fn element_prop(element: &str) -> String {
    let inner = element.trim_start_matches('<').trim_end_matches("/>");
    let qname = inner.split(' ').next().unwrap();
    let local = qname.split(':').nth(1).unwrap();
    let attrs = attributes(inner);
    if attrs.is_empty() {
        return format!("{local}: true");
    }
    let body: Vec<String> = attrs
        .iter()
        .map(|(k, v)| format!("{k}: {}", literal(k, v)))
        .collect();
    format!("{local}: {{ {} }}", body.join(", "))
}

/// A bare `p:transition` element as the TSX object of the `transition` prop.
fn transition_prop(xml: &str) -> String {
    let start_end = xml.find('>').unwrap();
    let start = xml[..start_end].trim_end_matches('/');
    let mut props: Vec<String> = attributes(start)
        .iter()
        .map(|(k, v)| {
            let k = k.trim_start_matches("p14:");
            format!("{k}: {}", literal(k, v))
        })
        .collect();
    let body = xml[start_end + 1..].trim_end_matches("</p:transition>");
    if let Some(sound) = body.find("<p:sndAc>") {
        let kind = &body[sound..];
        let inner = kind
            .trim_start_matches("<p:sndAc>")
            .trim_end_matches("</p:sndAc>");
        props.push(format!("sndAc: {{ {} }}", element_prop(inner)));
        if sound > 0 {
            props.insert(props.len() - 1, element_prop(&body[..sound]));
        }
    } else if !body.is_empty() {
        props.push(element_prop(body));
    }
    format!("{{ {} }}", props.join(", "))
}

/// The transitions the master and its layout are given, and how they are written.
const PART_TRANSITIONS: [(&str, &str, &str); 2] = [
    (
        r#"<Master id="corporate""#,
        r#"{ spd: "fast", vortex: { dir: "u" } }"#,
        // `spd="fast"` is the default, which PowerPoint leaves out.
        r#"<mc:AlternateContent><mc:Choice Requires="p14"><p:transition><p14:vortex dir="u"/></p:transition></mc:Choice><mc:Fallback><p:transition><p:fade/></p:transition></mc:Fallback></mc:AlternateContent>"#,
    ),
    (
        r#"<Layout id="title-content""#,
        r#"{ spd: "med", prstTrans: { prst: "curtains" } }"#,
        r#"<mc:AlternateContent><mc:Choice Requires="p15"><p:transition spd="med"><p15:prstTrans prst="curtains"/></p:transition></mc:Choice><mc:Fallback><p:transition spd="med"><p:fade/></p:transition></mc:Fallback></mc:AlternateContent>"#,
    ),
];

/// The quarterly deck with one slide more per case, keyed `case-<i>`, holding its title and
/// the case's transition, and the master and its layout given [`PART_TRANSITIONS`].
fn deck(cases: &[Case]) -> Files {
    let mut sources = read_folder(&deck_folder()).unwrap();
    let master = sources.get_mut("masters/corporate.tsx").unwrap();
    let mut text = String::from_utf8(master.clone()).unwrap();
    for (tag, transition, _) in PART_TRANSITIONS {
        assert!(text.contains(tag), "{tag}");
        text = text.replace(tag, &format!("{tag} transition={{{transition}}}"));
    }
    *master = text.into_bytes();
    let deck = sources.get_mut("deck.tsx").unwrap();
    let text = String::from_utf8(deck.clone()).unwrap();
    let slides: String = cases
        .iter()
        .enumerate()
        .map(|(i, c)| {
            format!(
                "      <Slide layout=\"title-content\" key=\"case-{i}\" transition={{{}}}><Title key=\"title\">{}</Title></Slide>\n",
                transition_prop(&c.authored),
                c.name
            )
        })
        .collect();
    let old_import =
        r#"import { CustomShow, Presentation, Section } from "@typeslides/components";"#;
    assert!(text.contains(old_import) && text.contains("      <Summary />\n"));
    *deck = text
        .replace(
            old_import,
            r#"import { CustomShow, Presentation, Section, Slide, Title } from "@typeslides/components";"#,
        )
        .replace("      <Summary />\n", &format!("      <Summary />\n{slides}"))
        .into_bytes();
    sources
}

/// Each slide's XML by the title it holds.
fn slides_by_title(bytes: &[u8]) -> BTreeMap<String, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
    let mut out = BTreeMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut xml = String::new();
        if !f.name_raw().starts_with(b"ppt/slides/slide") || f.read_to_string(&mut xml).is_err() {
            continue;
        }
        let Some(t) = xml.find("<a:t>") else { continue };
        let title = xml[t + 5..t + 5 + xml[t + 5..].find("</a:t>").unwrap()].to_owned();
        out.insert(title, xml);
    }
    out
}

/// The slide's transition as written, alternate content and all, without namespace
/// declarations.
fn written_transition(slide: &str) -> String {
    let (start, end) = match slide.find("<mc:AlternateContent") {
        Some(start) if slide[start..].contains("<p:transition") => (
            start,
            "</mc:AlternateContent>".len()
                + start
                + slide[start..].find("</mc:AlternateContent>").unwrap(),
        ),
        _ => {
            let start = slide.find("<p:transition").expect("a transition");
            let end = match slide[start..].find("</p:transition>") {
                Some(e) => start + e + "</p:transition>".len(),
                None => start + slide[start..].find("/>").unwrap() + 2,
            };
            (start, end)
        }
    };
    let mut out = String::new();
    let mut rest = &slide[start..end];
    while let Some(at) = rest.find(" xmlns") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let close = after.find('"').unwrap();
        let close = close + 1 + after[close + 1..].find('"').unwrap() + 1;
        rest = &after[close..];
    }
    out.push_str(rest);
    out
}

#[test]
fn every_extension_transition_has_a_powerpoint_reading() {
    let cases = cases();
    let binding = <p::SlideTransition as Bound>::binding();
    let choice = binding
        .fields
        .iter()
        .find_map(|f| f.choice)
        .expect("a transition's choice")();
    let extensions: Vec<_> = choice
        .variants
        .iter()
        .filter(|v| {
            ["p14:", "p15:", "p159:"]
                .iter()
                .any(|p| v.xml.starts_with(p))
        })
        .collect();
    assert!(extensions.len() >= 20, "{}", extensions.len());
    for v in extensions {
        assert!(
            cases
                .iter()
                .any(|c| c.given.contains(&format!("<{}", v.xml))
                    && c.saved.contains(&format!("<{}", v.xml))),
            "{} has no reading in the fallback probe",
            v.xml
        );
    }
}

#[test]
fn every_measured_transition_is_written_as_powerpoint_saved_it_and_reads_back_the_same() {
    let cases = cases();
    assert!(cases.len() >= 70, "{}", cases.len());
    let sources = deck(&cases);
    let bytes = export_pptx(&sources, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    // Left for the proof run of the fallback probe (README.md), which has PowerPoint save it.
    std::fs::write(
        Path::new(env!("CARGO_TARGET_TMPDIR")).join("transitions.pptx"),
        &bytes,
    )
    .unwrap();
    for (part, (_, _, written)) in [
        "ppt/slideMasters/slideMaster1.xml",
        "ppt/slideLayouts/slideLayout1.xml",
    ]
    .iter()
    .zip(PART_TRANSITIONS)
    {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes.clone())).unwrap();
        let mut xml = String::new();
        zip.by_name(part).unwrap().read_to_string(&mut xml).unwrap();
        assert_eq!(written_transition(&xml), written, "{part}");
    }
    let slides = slides_by_title(&bytes);
    let mut wrong = Vec::new();
    for c in &cases {
        let written = written_transition(&slides[&c.name]);
        if written != c.saved {
            wrong.push(format!(
                "{}:\n  given    {}\n  authored {}\n  written  {written}\n  saved    {}",
                c.name, c.given, c.authored, c.saved
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));

    // Imported, each transition is the prop it was written from, and the deck writes the same.
    let imported = import_pptx(&bytes).unwrap();
    assert!(imported.problems.is_empty(), "{:?}", imported.problems);
    let alternates: Vec<&String> = imported
        .files
        .iter()
        .filter(|(_, text)| String::from_utf8_lossy(text).contains("<AlternateContent"))
        .map(|(name, _)| name)
        .collect();
    assert!(alternates.is_empty(), "{alternates:?}");
    let rebuilt = export_pptx(&imported.files, ENTRY, None).unwrap();
    let diffs = typecore_ooxml_compare::diff_packages(&bytes, &rebuilt).unwrap();
    assert!(diffs.is_empty(), "{diffs:#?}");
}

#[test]
fn a_transition_as_powerpoint_declares_it_reads_as_the_one_written() {
    // PowerPoint declares the required namespace on `mc:Choice`; the writer declares it on
    // the part's root.
    let cases: Vec<Case> = cases()
        .into_iter()
        .filter(|c| c.name == "vortex-diru" || c.name == "morph-optionbyWord")
        .collect();
    assert_eq!(cases.len(), 2);
    let bytes = export_pptx(&deck(&cases), ENTRY, None).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.clone())).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut moved = 0;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if name.starts_with("ppt/slides/slide") {
            let mut xml = String::from_utf8(data).unwrap();
            for (prefix, uri) in [
                (
                    "p14",
                    "http://schemas.microsoft.com/office/powerpoint/2010/main",
                ),
                (
                    "p159",
                    "http://schemas.microsoft.com/office/powerpoint/2015/09/main",
                ),
            ] {
                let choice = format!(r#"<mc:Choice Requires="{prefix}">"#);
                if xml.contains(&choice) {
                    xml = xml.replace(
                        &choice,
                        &format!(r#"<mc:Choice xmlns:{prefix}="{uri}" Requires="{prefix}">"#),
                    );
                    moved += 1;
                }
            }
            data = xml.into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut out, &data).unwrap();
    }
    assert_eq!(moved, 2);
    let declared = out.finish().unwrap().into_inner();
    assert_eq!(
        import_pptx(&declared).unwrap().files,
        import_pptx(&bytes).unwrap().files
    );
}

#[test]
fn a_morph_transition_without_its_option_is_refused() {
    let mut sources = read_folder(&deck_folder()).unwrap();
    let motion = sources.get_mut("slides/motion.tsx").unwrap();
    let text = String::from_utf8(motion.clone()).unwrap();
    let old = r#"key="motion">"#;
    assert!(text.contains(old));
    *motion = text
        .replace(old, r#"key="motion" transition={{ morph: true }}>"#)
        .into_bytes();
    let e = export_pptx(&sources, ENTRY, None).expect_err("refused");
    assert!(
        e.to_string()
            .contains("required p159:CT_MorphTransition@option is missing"),
        "{e}"
    );
}

#[test]
fn a_preset_transition_powerpoint_would_repair_or_replace_is_refused() {
    for (preset, message) in [
        ("true", "states no prst; PowerPoint asks to repair"),
        (
            r#"{ prst: "unknownPreset" }"#,
            "PowerPoint saves it as a fade",
        ),
    ] {
        let mut sources = read_folder(&deck_folder()).unwrap();
        let motion = sources.get_mut("slides/motion.tsx").unwrap();
        let text = String::from_utf8(motion.clone()).unwrap();
        *motion = text
            .replace(
                r#"key="motion">"#,
                &format!(r#"key="motion" transition={{{{ prstTrans: {preset} }}}}>"#),
            )
            .into_bytes();
        let e = export_pptx(&sources, ENTRY, None).expect_err("refused");
        assert!(e.to_string().contains(message), "{e}");
    }
}

#[test]
fn a_transition_powerpoint_saves_as_none_is_refused() {
    let mut sources = read_folder(&deck_folder()).unwrap();
    let motion = sources.get_mut("slides/motion.tsx").unwrap();
    let text = String::from_utf8(motion.clone()).unwrap();
    *motion = text
        .replace(
            r#"key="motion">"#,
            r#"key="motion" transition={{ spd: "slow", dur: "2000" }}>"#,
        )
        .into_bytes();
    let e = export_pptx(&sources, ENTRY, None).expect_err("refused");
    assert!(e.to_string().contains("saves as no transition"), "{e}");
}
