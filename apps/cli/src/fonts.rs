//! The app font set every command that lays out or draws text measures in, with the faces
//! installed on the machine read before it when `--system-fonts` is given.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use typecore_font::{AppFonts, DirectorySource, InstalledFonts};
use typeslides_doc::InstalledUse;

/// The switch that reads the faces installed on the machine; off unless given, so the
/// command's results are the same on every machine.
pub const SYSTEM_FONTS: &str = "--system-fonts";

static READ_INSTALLED: OnceLock<bool> = OnceLock::new();

/// Takes [`SYSTEM_FONTS`] out of `args`, wherever it stands, and has every set this process
/// makes read the installed faces when it was there. Called once, before a command parses
/// its arguments.
pub fn take_system_fonts(args: &mut Vec<String>) {
    let _ = READ_INSTALLED.set(without_switch(args));
}

/// Takes every [`SYSTEM_FONTS`] out of `args`, answering whether one was there.
fn without_switch(args: &mut Vec<String>) -> bool {
    let before = args.len();
    args.retain(|arg| arg != SYSTEM_FONTS);
    args.len() != before
}

static FONTS_DIR: OnceLock<Option<PathBuf>> = OnceLock::new();

/// The folder `$TYPECORE_FONTS` names, its path resolved the first time it is asked, so a
/// process that later stands in another folder (a served watch) still reads it.
pub fn fonts_dir() -> Option<PathBuf> {
    FONTS_DIR
        .get_or_init(|| {
            typecore_font::env::FONTS.get().map(|dir| {
                let dir = PathBuf::from(dir);
                dir.canonicalize().unwrap_or(dir)
            })
        })
        .clone()
}

pub fn reads_installed() -> bool {
    READ_INSTALLED.get().copied().unwrap_or(false)
}

/// The app font set in `$TYPECORE_FONTS` (TypeCORE's `scripts/fetch-fonts.py` fetches it); `None`
/// where the variable is not set, so text is measured by estimate. A set that does not
/// read is an error, reported as `command`'s: the folder missing or empty stops the command
/// here, naming the first file that did not read, and not later at layout.
pub fn app_fonts(command: &str) -> Result<Option<Arc<AppFonts>>, String> {
    app_fonts_detail().map_err(|e| format!("typeslides {command}: $TYPECORE_FONTS: {e}"))
}

/// [`app_fonts`] with the reason a set did not read alone, for a command that words its
/// own error.
pub fn app_fonts_detail() -> Result<Option<Arc<AppFonts>>, String> {
    match fonts_dir() {
        Some(dir) => AppFonts::checked(DirectorySource::new(dir))
            .map(|set| {
                if reads_installed() {
                    set.with_installed(InstalledFonts::system())
                } else {
                    set
                }
            })
            .map(|f| Some(Arc::new(f)))
            .map_err(|e| e.to_string()),
        None => Ok(None),
    }
}

/// One warning per family `uses` lists: the slides `done` (laid out, drawn) in a face
/// installed on this machine, which another machine may lack.
pub fn installed_warnings(uses: &[InstalledUse], done: &str) -> Vec<String> {
    uses.iter()
        .map(|u| {
            let slides: Vec<String> = u.slides.iter().map(|s| (s + 1).to_string()).collect();
            let mut file = String::new();
            for byte in &u.file[..6] {
                let _ = write!(file, "{byte:02x}");
            }
            format!(
                "{}: slide{} {} {done} in the face installed on this machine ({}, sha256 {file}); \
                 a machine without it may lay them out otherwise",
                u.family,
                if slides.len() == 1 { "" } else { "s" },
                slides.join(", "),
                u.face,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_is_taken_out_wherever_it_stands() {
        let mut args: Vec<String> = ["export", "deck", "--system-fonts", "out.pptx"]
            .iter()
            .map(ToString::to_string)
            .collect();
        assert!(without_switch(&mut args));
        assert_eq!(args, ["export", "deck", "out.pptx"]);
        assert!(!without_switch(&mut args));
    }

    #[test]
    fn a_warning_names_the_family_its_slides_and_its_file() {
        let uses = [InstalledUse {
            family: "Calibri".to_string(),
            face: "Calibri".to_string(),
            file: [0xab; 32],
            slides: vec![0, 2],
        }];
        assert_eq!(
            installed_warnings(&uses, "laid out"),
            [
                "Calibri: slides 1, 3 laid out in the face installed on this machine (Calibri, \
              sha256 abababababab); a machine without it may lay them out otherwise"
            ]
        );
    }
}
