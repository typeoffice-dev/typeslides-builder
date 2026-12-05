//! What the query commands share: their arguments, the deck folder they read and the
//! JSON they print.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, ErrorKind, Write as _};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use serde::Serialize;
use typecore_doc::{Files, write_by_rename, write_deck_file};
use typeslides_doc::{DeckOrigin, import_pptx, read_folder};

/// A command's arguments: its positional words and its flags, a flag taking the word
/// after it as its value where it is one of `valued`.
pub struct Args {
    pub words: Vec<String>,
    pub json: bool,
    flags: Vec<(String, Option<String>)>,
}

/// Why a command's arguments did not parse, for a command that words it in the language
/// asked for.
#[derive(Debug, PartialEq, Eq)]
pub enum ArgError {
    /// An option the command does not have.
    Unknown(String),
    /// A valued option at the end of the arguments.
    NeedsValue(String),
}

impl fmt::Display for ArgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(arg) => write!(f, "unknown option `{arg}`"),
            Self::NeedsValue(arg) => write!(f, "{arg} takes a value"),
        }
    }
}

impl Args {
    pub fn parse(args: &[String], valued: &[&str], switches: &[&str]) -> Result<Self, String> {
        Self::parse_typed(args, valued, switches).map_err(|e| e.to_string())
    }

    /// [`Args::parse`] with the mistake as a value, for a command whose messages are
    /// resources.
    pub fn parse_typed(
        args: &[String],
        valued: &[&str],
        switches: &[&str],
    ) -> Result<Self, ArgError> {
        let mut words = Vec::new();
        let mut json = false;
        let mut flags = Vec::new();
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            if arg == "--json" {
                json = true;
            } else if valued.contains(&arg.as_str()) {
                let value = rest
                    .next()
                    .ok_or_else(|| ArgError::NeedsValue(arg.clone()))?;
                flags.push((arg.clone(), Some(value.clone())));
            } else if switches.contains(&arg.as_str()) {
                flags.push((arg.clone(), None));
            } else if arg.starts_with("--") {
                return Err(ArgError::Unknown(arg.clone()));
            } else {
                words.push(arg.clone());
            }
        }
        Ok(Args { words, json, flags })
    }

    /// The value of a valued flag, the last one given.
    pub fn value(&self, flag: &str) -> Option<&str> {
        self.flags
            .iter()
            .rev()
            .find(|(f, _)| f == flag)
            .and_then(|(_, v)| v.as_deref())
    }

    /// Every value of a valued flag, in the order given.
    pub fn values(&self, flag: &str) -> Vec<String> {
        self.flags
            .iter()
            .filter(|(f, _)| f == flag)
            .filter_map(|(_, v)| v.clone())
            .collect()
    }

    pub fn has(&self, flag: &str) -> bool {
        self.flags.iter().any(|(f, _)| f == flag)
    }
}

/// A usage mistake: the message and the exit code 2.
pub fn usage(command: &str, message: &str) -> ExitCode {
    eprintln!("typeslides {command}: {message}\n\n{}", crate::USAGE);
    ExitCode::from(2)
}

/// The files of the deck folder `folder`.
pub fn deck(command: &str, folder: &str) -> Result<Files, String> {
    read_folder(Path::new(folder))
        .map_err(|e| format!("typeslides {command}: cannot read {folder}: {e}"))
}

/// A PPTX file a command read: its file name and each slide's identifier in its slide list,
/// by the slide's key, which a locator names its slides by.
pub struct PackageRead {
    pub file: String,
    pub slide_ids: BTreeMap<String, u32>,
}

impl PackageRead {
    /// Where the deck was read from, as a locator asks it.
    pub fn origin(package: Option<&PackageRead>) -> DeckOrigin<'_> {
        match package {
            Some(p) => DeckOrigin::Package {
                file: &p.file,
                slide_ids: &p.slide_ids,
            },
            None => DeckOrigin::Folder,
        }
    }
}

/// The extensions of the presentation files the commands read as packages: the package kinds
/// (presentation, show, template and their macro-enabled forms) and the binary formats.
const PRESENTATION_EXTENSIONS: [&str; 9] = [
    "pptx", "pptm", "ppsx", "ppsm", "potx", "potm", "ppt", "pps", "pot",
];

/// Whether `path` is a presentation file rather than a deck folder.
pub fn is_presentation_file(path: &Path) -> bool {
    path.is_file()
        && path.extension().is_some_and(|e| {
            PRESENTATION_EXTENSIONS
                .iter()
                .any(|x| e.eq_ignore_ascii_case(x))
        })
}

/// The files of the deck at `path`: a deck folder, or a PPTX file read as the viewer reads one
/// it shows (imported in the literal form), with what names the package's slides.
pub fn deck_or_package(command: &str, path: &str) -> Result<(Files, Option<PackageRead>), String> {
    let p = Path::new(path);
    if !is_presentation_file(p) {
        return deck(command, path).map(|files| (files, None));
    }
    let bytes =
        std::fs::read(p).map_err(|e| format!("typeslides {command}: cannot read {path}: {e}"))?;
    let imported = import_pptx(&bytes)
        .map_err(|e| format!("typeslides {command}: cannot read {path}: {e}"))?;
    let file = p
        .file_name()
        .map_or_else(|| path.to_string(), |f| f.to_string_lossy().into_owned());
    Ok((
        imported.files,
        Some(PackageRead {
            file,
            slide_ids: imported.slide_ids,
        }),
    ))
}

/// `value` as pretty JSON on stdout.
pub fn print_json<T: Serialize>(value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    say(format_args!("{text}"));
    Ok(())
}

/// Writes `line` and a line break to stdout. When the reader has gone (`typeslides layout deck |
/// head`), the process ends with the status a shell gives a process SIGPIPE ended, as a
/// Unix tool's does, rather than panicking as `println!` does.
pub fn say(line: fmt::Arguments<'_>) {
    if let Err(e) = writeln!(std::io::stdout().lock(), "{line}") {
        if e.kind() == ErrorKind::BrokenPipe {
            std::process::exit(141);
        }
        eprintln!("typeslides: cannot write to stdout: {e}");
        std::process::exit(1);
    }
}

/// Writes an output file a command was told to write, such as an export or a rendered picture.
/// The target's folders are resolved one at a time from the top, every link followed and in
/// the case the file system keeps; once a folder on the way resolves inside the deck folder
/// `deck`, the rest is written as a deck path from there, so no link inside the deck carries
/// the write elsewhere and missing folders are made inside. A target no part of which enters
/// the deck folder is written at its resolved place, its missing folders made first.
pub(crate) fn write_output(deck: &Path, target: &Path, bytes: &[u8]) -> io::Result<()> {
    let absolute = std::env::current_dir()?.join(target);
    let root = deck.canonicalize().ok();
    let parts: Vec<Component> = absolute.components().collect();
    let mut real = PathBuf::new();
    for (i, part) in parts.iter().enumerate() {
        if i > 0 && !matches!(part, Component::Normal(_)) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{} has a . or .. part", target.display()),
            ));
        }
        real.push(part);
        if std::fs::symlink_metadata(&real).is_ok() {
            real = real.canonicalize()?;
        }
        if let Some(root) = root.as_ref()
            && let Ok(inside) = real.strip_prefix(root)
        {
            let rest = inside
                .components()
                .chain(parts[i + 1..].iter().copied())
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>();
            return write_deck_file(root, &rest.join("/"), bytes);
        }
    }
    if let Some(dir) = real.parent() {
        std::fs::create_dir_all(dir)?;
    }
    write_by_rename(&real, bytes)
}
