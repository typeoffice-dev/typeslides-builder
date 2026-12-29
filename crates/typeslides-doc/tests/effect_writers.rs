//! Which child of a slide's `Animate` writes each effect of the slide's timing
//! (`AnimateSource::writers`), read from slides as they build: effects that play by paragraph,
//! sequences a click on a shape starts written among the slide's own effects, and the effects a
//! narration, its strokes and a picture with a sound add to them.

use std::io::{Cursor, Read};

use crate::common;

use common::plan_deck::{PLAN, quarterly};
use typecore_doc::Files;
use typeslides_author::edit::{AnimateSource, animate_source, sequence};
use typeslides_doc::{Code, DeckModel, ENTRY, build, export_pptx};
use typeslides_model::effects::{EffectRow, Trigger, slide_rows};
use zip::ZipArchive;

/// Shapes with text of their own, one with a fill, and a picture that plays a sound.
const SHAPES: &str = r#"
      <TextBox key="list" frame={{ x: "1cm", y: "5cm", width: "9cm", height: "4cm" }} fill={{ scheme: "accent1" }}>
        <P>First</P>
        <P>Second</P>
        <P>Third</P>
      </TextBox>
      <TextBox key="note" frame={{ x: "11cm", y: "5cm", width: "9cm", height: "2cm" }}>Note</TextBox>
      <TextBox key="button" frame={{ x: "11cm", y: "9cm", width: "9cm", height: "2cm" }}>Button</TextBox>
      <Picture key="tone" src="img/logo.png" audio={{ src: "media/tone.mp3", duration: 1.044 }} descr="Tone" frame={{ x: "18cm", y: "12cm", width: "1.5cm", height: "1.5cm" }} />"#;

/// A sound with two bookmarks.
const RAIN: &str = r#"      <Sound key="rain" src="media/tone.mp3" bookmarks={[{ name: "Here", at: 0.2 }, { name: "There", at: 0.4 }]} />"#;

/// The strokes of a recording, one drawn 1.2 seconds in.
const STROKES: &[u8] = br##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<iact:actions xmlns:iact="http://schemas.microsoft.com/office/powerpoint/2014/inkAction" lengthUnit="cm" timeUnit="ms"><inkml:definitions xmlns:inkml="http://www.w3.org/2003/InkML"><inkml:context xml:id="ctx0"><inkml:inkSource xml:id="inkSrc0"><inkml:traceFormat><inkml:channel name="X" type="integer" units="cm"/><inkml:channel name="Y" type="integer" units="cm"/></inkml:traceFormat></inkml:inkSource></inkml:context><inkml:brush xml:id="br0"><inkml:brushProperty name="width" value="0.05292" units="cm"/><inkml:brushProperty name="height" value="0.05292" units="cm"/><inkml:brushProperty name="color" value="#FF0000"/></inkml:brush></inkml:definitions><iact:action type="add" startTime="1200"><iact:property name="dataType"/><iact:actionData xml:id="d0"><inkml:trace xmlns:inkml="http://www.w3.org/2003/InkML" xml:id="stk0" contextRef="#ctx0" brushRef="#br0">1000 1000, 3000 2000</inkml:trace></iact:actionData></iact:action></iact:actions>"##;

/// A narration with the strokes drawn while it was recorded.
const NARRATION: &str = r#"<Narration src="media/tone.mp3" recorded={4} ink={{ src: "media/strokes.xml", frame: { x: "1cm", y: "1cm", width: "2cm", height: "1cm" } }} />"#;

/// The quarterly deck whose plan slide holds [`SHAPES`] and `body`.
fn deck(body: &str) -> Files {
    let mut files = quarterly();
    let slide = format!(
        "// typecore: imported\n\
         import {{ Animate, Appear, Fade, FadeOut, Narration, P, Picture, Slide, Sound, Spin, TextBox, Wipe, Zoom }} from \"@typeslides/components\";\n\
         import {{ Kept }} from \"@typeslides/components/preserved\";\n\n\
         export default function Plan() {{\n  return (\n    <Slide layout=\"title-content\" key=\"plan\">{SHAPES}\n{body}\n    </Slide>\n  );\n}}\n"
    );
    files.insert(PLAN.into(), slide.into_bytes());
    files.insert("media/strokes.xml".into(), STROKES.to_vec());
    for icon in ["media/narration/icon.png", "media/sound/icon.png"] {
        files.insert(
            icon.into(),
            include_bytes!("../../../testing/decks/quarterly/img/logo.png").to_vec(),
        );
    }
    files
}

/// The effects the plan slide writes and the ones its timing holds, once built.
fn effects(files: &Files) -> (AnimateSource, Vec<EffectRow>) {
    let built = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let slides = &DeckModel::of(&built).deck.slides;
    let index = slides
        .iter()
        .position(|s| s.key.contains("plan"))
        .expect("the plan slide");
    let source = built.sites.units[index]
        .source
        .clone()
        .expect("the slide is written in a module");
    let text = String::from_utf8(files[PLAN].clone()).unwrap();
    let animate = animate_source(PLAN, &text, &source)
        .unwrap()
        .expect("the slide writes its effects");
    let timing = slides[index].slide.timing.as_deref();
    (animate, timing.map(slide_rows).unwrap_or_default())
}

/// The component that writes each effect of the timing, and its place among the children.
fn written(animate: &AnimateSource, rows: &[EffectRow]) -> Option<Vec<Option<(String, usize)>>> {
    let writers = animate.writers(rows)?;
    Some(
        writers
            .into_iter()
            .map(|w| w.map(|place| (animate.effects[place].component.clone(), place)))
            .collect(),
    )
}

#[test]
fn every_effect_of_the_timing_names_the_child_that_writes_it() {
    let files = deck(&format!(
        r#"      {NARRATION}
      <Animate>
        <Appear target="note" start="withPrevious" />
        <Spin target="note" trigger="button" />
        <Fade target="list" build="paragraph" />
        <Wipe target="button" trigger="note" />
        <Kept effect={{{{ cTn: {{ presetClass: "entr", presetId: 3, presetSubtype: 10, fill: "hold", stCondLst: {{ cond: {{ delay: 0 }} }}, childTnLst: {{ set: {{ cBhvr: {{ cTn: {{ dur: 1, fill: "hold" }}, tgtEl: {{ spTgt: {{ spid: "note" }} }}, attrNameLst: {{ attrName: ["style.visibility"] }} }}, to: {{ strVal: {{ val: "visible" }} }} }} }} }} }}}} />
        <Zoom target="list" trigger="button" />
        <FadeOut target="list" build="paragraph" start="afterPrevious" />
      </Animate>"#
    ));
    let (animate, rows) = effects(&files);
    let child = |component: &str, place: usize| Some((component.to_string(), place));
    let mut expected = vec![None, child("Appear", 0), None];
    // The box's fill, then its three paragraphs.
    expected.extend(vec![child("Fade", 2); 4]);
    expected.push(child("Kept", 4));
    expected.extend(vec![child("FadeOut", 6); 4]);
    // The sequences stand in the order their shapes come first among the children.
    expected.extend([child("Spin", 1), child("Zoom", 5), child("Wipe", 3)]);
    // The picture plays its sound on a click.
    expected.push(None);
    assert_eq!(written(&animate, &rows), Some(expected), "{rows:#?}");

    assert_eq!(sequence(&animate.effects, 2), [0, 2, 4, 6]);
    assert_eq!(sequence(&animate.effects, 5), [1, 5]);
    assert_eq!(sequence(&animate.effects, 3), [3]);
    assert!(sequence(&animate.effects, 7).is_empty());
}

#[test]
fn effects_of_a_bookmark_are_written_by_the_children_that_name_it() {
    let (animate, rows) = effects(&deck(&format!(
        r#"{RAIN}
      <Animate>
        <Fade target="note" trigger={{{{ media: "rain", bookmark: "Here" }}}} />
        <Zoom target="list" trigger="rain" />
        <Spin target="note" />
        <Wipe target="button" trigger={{{{ media: "rain", bookmark: "Here" }}}} start="withPrevious" />
        <Appear target="button" trigger={{{{ media: "rain", bookmark: "There" }}}} />
      </Animate>"#,
    )));
    let child = |component: &str, place: usize| Some((component.to_string(), place));
    // The sound plays with the slide, before them, and the click on the picture that plays one
    // after them.
    let expected = [
        None,
        child("Spin", 2),
        child("Fade", 0),
        child("Wipe", 3),
        child("Zoom", 1),
        child("Appear", 4),
    ];
    let writers = written(&animate, &rows).expect("the timing holds what the children write");
    assert_eq!(writers[..6], expected, "{rows:#?}");
    assert_eq!(sequence(&animate.effects, 3), [0, 3]);
    let mark = |name: &str| {
        let media = rows[4].trigger.as_ref().map(Trigger::spid);
        media.map(|spid| Trigger::Bookmark {
            spid: spid.into(),
            name: name.into(),
        })
    };
    assert_eq!(rows[2].trigger, mark("Here"));
    assert_eq!(rows[5].trigger, mark("There"));
}

/// PowerPoint 16.114 saves such a timing beside one without what the bookmark starts.
#[test]
fn a_file_holds_the_rest_of_the_effects_for_readers_without_bookmarks() {
    let files = deck(&format!(
        r#"{RAIN}
      <Animate>
        <Spin target="note" />
        <Fade target="button" trigger={{{{ media: "rain", bookmark: "Here" }}}} />
      </Animate>"#,
    ));
    let bytes = export_pptx(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut found = 0;
    for i in 0..zip.len() {
        let mut part = zip.by_index(i).unwrap();
        let mut xml = String::new();
        let name = part.name().expect("a UTF-8 name").into_owned();
        let slide = name.starts_with("ppt/slides/slide");
        if !slide || part.read_to_string(&mut xml).is_err() || !xml.contains("bmkTgt") {
            continue;
        }
        found += 1;
        let (choice, fallback) = xml.split_once("<mc:Fallback>").expect("a fallback");
        assert!(choice.contains(r#"Requires="p14""#), "{choice}");
        assert_eq!(choice.matches("<p14:bmkTgt ").count(), 2, "{choice}");
        assert!(!fallback.contains("bmkTgt"), "{fallback}");
        for played in ["<p:animRot", "<p:audio"] {
            assert!(
                choice.contains(played) && fallback.contains(played),
                "{xml}"
            );
        }
    }
    assert_eq!(found, 1);
}

#[test]
fn an_effect_that_names_a_bookmark_by_its_old_name_is_told() {
    let files = deck(&format!(
        r#"{RAIN}
      <Animate>
        <Fade target="note" trigger={{{{ media: "rain", bookmark: "Here" }}}} />
      </Animate>"#,
    ));
    build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let renamed = |from: &str, to: &str| {
        let text = String::from_utf8(files[PLAN].clone()).unwrap();
        assert!(text.contains(from), "{text}");
        let mut files = files.clone();
        files.insert(PLAN.into(), text.replace(from, to).into_bytes());
        build(&files, ENTRY, None)
    };
    let told = renamed(r#"name: "Here""#, r#"name: "Now""#).expect_err("no bookmark is named so");
    let told = told.diagnostics();
    let [told] = &told[..] else {
        panic!("{told:?}");
    };
    assert_eq!(told.code, Code::ReferenceDangling, "{told:?}");
    assert_eq!(told.actual.as_deref(), Some("Here"));
    assert_eq!(told.expected, ["Now", "There"]);
    let at = told.source.as_ref().expect("the call is named");
    let text = String::from_utf8(files[PLAN].clone()).unwrap();
    let line = usize::try_from(at.line).unwrap();
    assert!(
        text.lines().nth(line - 1).unwrap().contains("<Animate>"),
        "{at:?}"
    );
    // Renamed in both places it starts the effect again.
    renamed(r#""Here""#, r#""Now""#).unwrap_or_else(|e| panic!("{e}"));
}

/// The effect of a sound joins the group the step begins with, before the paragraphs that start on
/// their own.
#[test]
fn a_text_goes_on_behind_the_sounds_that_start_with_its_first_part() {
    let sound = |key: &str, start: &str| {
        format!("      <Sound key=\"{key}\" src=\"media/tone.mp3\"{start} />\n")
    };
    let sounds = sound("first", " start={{ step: 1 }}") + &sound("again", " start={{ step: 1 }}");
    let (animate, rows) = effects(&deck(&format!(
        r#"{sounds}      <Animate>
        <Fade target="list" build="paragraph" />
        <Fade target="note" />
      </Animate>"#
    )));
    let child = |component: &str, place: usize| Some((component.to_string(), place));
    // The box's fill and the sounds on the first click, then its three paragraphs.
    let mut expected = vec![child("Fade", 0), None, None];
    expected.extend(vec![child("Fade", 0); 3]);
    expected.push(child("Fade", 1));
    expected.push(None);
    assert_eq!(written(&animate, &rows), Some(expected), "{rows:#?}");

    // In the step that starts with the slide, where the paragraphs follow each other.
    let (animate, rows) = effects(&deck(&format!(
        r#"{}      <Animate>
        <Fade target="list" build="paragraph" start="afterPrevious" />
        <Fade target="note" start="afterPrevious" />
      </Animate>"#,
        sound("first", "")
    )));
    let mut expected = vec![child("Fade", 0), None];
    expected.extend(vec![child("Fade", 0); 3]);
    expected.push(child("Fade", 1));
    expected.push(None);
    assert_eq!(written(&animate, &rows), Some(expected), "{rows:#?}");
}

#[test]
fn a_timing_that_does_not_hold_what_the_children_write_names_none() {
    let (_, rows) = effects(&deck(
        r#"      <Animate>
        <Fade target="note" />
        <Zoom target="note" />
      </Animate>"#,
    ));
    let read = |body: &str| effects(&deck(body)).0;
    let turned = read(
        r#"      <Animate>
        <Zoom target="note" />
        <Fade target="note" />
      </Animate>"#,
    );
    assert_eq!(turned.writers(&rows), None);
    let longer = read(
        r#"      <Animate>
        <Fade target="note" />
        <Zoom target="note" />
        <Zoom target="list" />
      </Animate>"#,
    );
    assert_eq!(longer.writers(&rows), None);
    // A trigger that is computed names no sequence.
    let computed = read(
        r#"      <Animate>
        <Fade target="note" trigger={["but", "ton"].join("")} />
      </Animate>"#,
    );
    assert_eq!(computed.writers(&rows[..1]), None);
}
