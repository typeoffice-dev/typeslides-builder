//! An imported deck to record narrations on and the tools to read what was written: the
//! generated latin deck with its first slide's two shapes faded in on two clicks, a recording, a
//! narration edit applied to files, and a package's parts read.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use typecore_doc::Files;
use typeslides_doc::{
    ENTRY, Narration, NarrationAudio, NarrationEdit, build, export_pptx, narration_edit,
};
use zip::write::SimpleFileOptions;

/// A recording of five seconds with two clicks.
pub fn narration() -> Narration {
    Narration {
        audio: b"narration audio".to_vec(),
        format: NarrationAudio::M4a,
        duration_ms: 5000,
        clicks_ms: vec![1500, 3100],
        ink: Vec::new(),
    }
}

/// Every part of the package `bytes`, by name.
pub fn parts(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = BTreeMap::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        out.insert(name, data);
    }
    out
}

/// `files` with `narration` recorded on the first slide, or its narration cleared.
pub fn recorded(files: &Files, narration: Option<&Narration>) -> Files {
    let built = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    narrated(files, &narration_edit(&built, files, 0, narration).unwrap())
}

/// The package `files` build.
pub fn export(files: &Files) -> Vec<u8> {
    export_pptx(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"))
}

/// The module a `Narration` is written in.
pub fn slide_module(files: &Files) -> String {
    files
        .iter()
        .filter(|(p, _)| p.ends_with(".tsx"))
        .find(|(_, b)| String::from_utf8_lossy(b).contains("<Narration"))
        .map(|(p, b)| String::from_utf8_lossy(b).into_owned() + "\n// " + p)
        .unwrap_or_default()
}

pub fn entry(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    let mut f = z.by_name(name).ok()?;
    let mut v = Vec::new();
    f.read_to_end(&mut v).ok()?;
    Some(v)
}

/// `files` with a narration edit applied.
pub fn narrated(files: &Files, edit: &NarrationEdit) -> Files {
    let mut out = files.clone();
    for p in &edit.patches {
        let mut text = String::from_utf8(out[&p.file].clone()).unwrap();
        text.replace_range(p.range.clone(), &p.text);
        out.insert(p.file.clone(), text.into_bytes());
    }
    for (path, bytes) in &edit.files {
        out.insert(path.clone(), bytes.clone());
    }
    out
}

/// A 0.5 s fade entrance of `spid` on a click, its time nodes numbered from `id`.
pub fn click_fade(id: u32, spid: u32) -> String {
    format!(
        r#"<p:par><p:cTn id="{id}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{}" presetID="10" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="{}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set><p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="{}" dur="500"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:animEffect></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"#,
        id + 1,
        id + 2,
        id + 3,
        id + 4
    )
}

/// `latin-bullets.pptx` with its first slide's two shapes faded in on two clicks.
pub fn two_click_deck() -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/generated/latin-bullets.pptx");
    let bytes = std::fs::read(path).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let timing = format!(
        r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>{}{}</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#,
        click_fade(3, 2),
        click_fade(8, 3)
    );
    for i in 0..archive.len() {
        let mut f = archive.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if name == "ppt/slides/slide1.xml" {
            data = String::from_utf8(data)
                .unwrap()
                .replace("</p:sld>", &format!("{timing}</p:sld>"))
                .into_bytes();
        }
        out.start_file(name, SimpleFileOptions::default()).unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}
