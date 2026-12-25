//! `typeslides kit list` (`docs/design/component-model.md`, 「키트 목록」): writes the `kits.json`
//! an app reads the kits of a folder on a web server by.

use std::path::Path;
use std::process::ExitCode;
use std::{fs, io};

use typeslides_doc::read_folder;
use typeslides_registry::kit_lists::{
    KitListFile, LIST_FILE, LIST_FORM, LIST_KITS, ListedFile, ListedKit, ListedRefusal,
};
use typeslides_registry::kits::{KIT_FILE, PUBLISHER_CHARS};

use crate::kit::{begin, fail};
use crate::strings::Language;

/// How many lines the help text of the command has.
pub const HELP_LINES: usize = 6;

/// The picture of a kit's cover, at the kit folder's root.
const COVER: &str = "cover.png";

/// `typeslides kit list <kits-folder>`: states every kit folder of `<kits-folder>` in its
/// `kits.json`, by name, each with the size and the hash of its files. A kit no app would fetch
/// is refused with why, and nothing is written.
pub fn list(args: &[String]) -> ExitCode {
    let (language, args) = match begin(args, "list", HELP_LINES, &[], &[], 1) {
        Ok(started) => started,
        Err(code) => return code,
    };
    let folder = Path::new(&args.words[0]);
    let list = match listed(folder, language) {
        Ok(list) => list,
        Err(e) => return fail(language, "kit list", &e),
    };
    let written = serde_json::to_string_pretty(&list).map_err(io::Error::from);
    let written = written.and_then(|text| fs::write(folder.join(LIST_FILE), text + "\n"));
    if let Err(e) = written {
        let e = format!("{}: {e}", folder.join(LIST_FILE).display());
        return fail(language, "kit list", &e);
    }
    for kit in &list.kits {
        let version = kit.version.to_string();
        let files = kit.files.len().to_string();
        let bytes = kit.bytes().unwrap_or_default().to_string();
        let values = [
            ("name", kit.name.as_str()),
            ("version", &version),
            ("files", &files),
            ("bytes", &bytes),
        ];
        say!("{}", language.say("kit-list-kit", &values));
    }
    let count = list.kits.len().to_string();
    let file = folder.join(LIST_FILE).display().to_string();
    let values = [("count", count.as_str()), ("file", &file)];
    say!("{}", language.say("kit-list-written", &values));
    ExitCode::SUCCESS
}

/// The list of the kits that stand in `folder`.
fn listed(folder: &Path, language: Language) -> Result<KitListFile, String> {
    let told = |at: &Path, e: io::Error| format!("{}: {e}", at.display());
    let mut folders = Vec::new();
    for entry in fs::read_dir(folder).map_err(|e| told(folder, e))? {
        let path = entry.map_err(|e| told(folder, e))?.path();
        if path.join(KIT_FILE).is_file() {
            folders.push(path);
        }
    }
    folders.sort();
    if folders.len() > LIST_KITS {
        let most = LIST_KITS.to_string();
        return Err(language.say("kit-list-too-many", &[("most", &most)]));
    }
    let mut kits = Vec::with_capacity(folders.len());
    for path in &folders {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let files = read_folder(path).map_err(|e| told(path, e))?;
        let held = files.iter().map(|(p, b)| (p.as_str(), b.as_slice()));
        let mut kit = ListedKit::of(held)
            .ok_or_else(|| language.say("kit-list-no-record", &[("name", &name)]))?;
        // Its files are asked for in the folder of its name.
        if kit.name != name {
            let values = [("name", kit.name.as_str()), ("folder", &name)];
            return Err(language.say("kit-list-folder", &values));
        }
        kit.cover = files.get(COVER).map(|bytes| ListedFile::of(COVER, bytes));
        kits.push(kit);
    }
    let list = KitListFile {
        schema: None,
        schema_version: LIST_FORM,
        kits,
    };
    let refused = (0..list.kits.len()).find_map(|at| Some((at, list.refusal(at)?)));
    match refused {
        Some((at, why)) => Err(refusal(language, &list.kits[at].name, &why)),
        None => Ok(list),
    }
}

/// Why no app fetches the kit `name`.
fn refusal(language: Language, name: &str, why: &ListedRefusal) -> String {
    let say = |key: &str, at: &str| language.say(key, &[("name", name), ("at", at)]);
    match why {
        ListedRefusal::Name | ListedRefusal::Twice => say("kit-list-name", ""),
        ListedRefusal::Publisher => language.say(
            "kit-list-publisher",
            &[("name", name), ("most", &PUBLISHER_CHARS.to_string())],
        ),
        ListedRefusal::NoRecord => say("kit-list-no-record", ""),
        ListedRefusal::Path(path) | ListedRefusal::Hash(path) => say("kit-list-path", path),
        ListedRefusal::PathTwice(path) => say("kit-list-path-twice", path),
        ListedRefusal::TooMany(_) | ListedRefusal::TooLarge => say("kit-list-too-large", ""),
    }
}
