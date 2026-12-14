//! Usage: narrate <in.pptx> <out.pptx> <slide> (<audio.m4a|audio.wav> <duration-ms> [<click-ms>,...] | --remove)
//!
//! Imports `in.pptx` in the literal form, gives slide `slide` (from 0) the narration in
//! `audio.m4a` or `audio.wav` (the kind read from the name's extension), recorded over `duration-ms` with the main-sequence clicks at the given times
//! from the slide's start, or takes its narration away, and writes the deck back into the
//! package (`WriteBack`). Prints the parts written, added and taken out. The probe in
//! `testing/powerpoint-probes/narration-write` opens what it writes in PowerPoint.

use std::process::ExitCode;

use typecore_package::ReadLimits;
use typeslides_doc::{
    ENTRY, Narration, NarrationAudio, WriteBack, build, import_pptx, narration_edit,
};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!(
            "usage: narrate <in.pptx> <out.pptx> <slide> (<audio.m4a|audio.wav> <duration-ms> [<click-ms>,...] | --remove)"
        );
        return ExitCode::from(2);
    }
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let original = std::fs::read(&args[1]).map_err(|e| format!("{}: {e}", args[1]))?;
    let slide: usize = args[3].parse().map_err(|e| format!("slide: {e}"))?;
    let narration = if args[4] == "--remove" {
        None
    } else {
        let audio = std::fs::read(&args[4]).map_err(|e| format!("{}: {e}", args[4]))?;
        let format = match args[4].rsplit('.').next() {
            Some("m4a") => NarrationAudio::M4a,
            Some("wav") => NarrationAudio::Wav,
            _ => return Err(format!("{}: not an .m4a or .wav file", args[4])),
        };
        let duration_ms = args
            .get(5)
            .ok_or("duration-ms missing")?
            .parse()
            .map_err(|e| format!("duration-ms: {e}"))?;
        let clicks_ms = match args.get(6) {
            Some(list) if !list.is_empty() => list
                .split(',')
                .map(|c| c.parse().map_err(|e| format!("click {c}: {e}")))
                .collect::<Result<Vec<u32>, String>>()?,
            _ => Vec::new(),
        };
        Some(Narration {
            audio,
            format,
            duration_ms,
            clicks_ms,
            ink: Vec::new(),
        })
    };
    let imported = import_pptx(&original).map_err(|e| e.to_string())?;
    let mut files = imported.files;
    let back = WriteBack::new(original, &files, ENTRY, None, ReadLimits::default())
        .map_err(|e| e.to_string())?;
    let built = build(&files, ENTRY, None).map_err(|e| e.to_string())?;
    let edit =
        narration_edit(&built, &files, slide, narration.as_ref()).map_err(|e| e.to_string())?;
    for p in &edit.patches {
        let source = files
            .get(&p.file)
            .ok_or(format!("{}: no such file", p.file))?;
        let mut text = String::from_utf8(source.clone()).map_err(|e| e.to_string())?;
        text.replace_range(p.range.clone(), &p.text);
        files.insert(p.file.clone(), text.into_bytes());
    }
    for (path, bytes) in edit.files {
        files.insert(path, bytes);
    }
    let merge = back.write(&files, ENTRY, None).map_err(|e| e.to_string())?;
    std::fs::write(&args[2], &merge.bytes).map_err(|e| format!("{}: {e}", args[2]))?;
    println!("written {:?}", merge.written);
    println!("added {:?}", merge.added);
    println!("removed {:?}", merge.removed);
    Ok(())
}
