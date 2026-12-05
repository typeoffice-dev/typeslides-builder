//! The mistake corpus (`docs/design/agent-authoring.md`, 「기계 검사」): for every diagnostic
//! code, a broken form that reports it and a fixed form that does not, each stated as edits
//! to one of the evaluation's starting decks.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::Deserialize;
use typecore_doc::Files;
use typeslides_doc::{
    Code, DECK_TYPES, ENTRY, VariantSelection, deck_types, export_pptx, import_pptx, read_folder,
};
use typeslides_registry::contract::{Changes, DesignForm, Library, ValueMap};
use typeslides_registry::{Registry, hex_sha256};

use crate::EvalError;
use crate::tasks::read_tasks;
use typeslides_registry::PRESENTATION_COMPONENTS;

/// The library with a second version of `KpiTile` published over `@typeslides/library`: the
/// contract states a change in the values of `trend` (`up` reads `rising`), and the design
/// `headline` draws as `basic` does and needs contract 2. The library holds one version of
/// every component, so the entries for the codes that report a newer version run against
/// this one.
pub fn versioned_library() -> Library {
    let basic_settings = Registry::new(&PRESENTATION_COMPONENTS)
        .design("KpiTile", "basic")
        .map(|d| d.settings)
        .unwrap_or_default();
    Library::built_in()
        .with_next_contract("KpiTile", |c| {
            c.changes = Some(Changes {
                summary: "The trend values read rising and falling.",
                renames: &[],
                removed: &[],
                values: &[ValueMap {
                    prop: "trend",
                    from: "\"up\"",
                    to: "\"rising\"",
                }],
            });
        })
        .and_then(|library| {
            library.with_next_design("KpiTile", "headline", |d| {
                d.requires_contract = 2;
                d.form = DesignForm::Native {
                    expansion: "kpi_tile",
                };
                d.renders = &["delta", "trend"];
                d.settings = basic_settings;
                d.changes = Some(Changes {
                    summary: "The headline design draws the change as the basic tile does.",
                    renames: &[],
                    removed: &[],
                    values: &[],
                });
            })
        })
        .unwrap_or_else(Library::built_in)
}

/// The folder the corpus lies in.
pub fn corpus_dir() -> PathBuf {
    crate::root().join("mistakes")
}

/// One corpus entry, read from `<code>.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mistake {
    /// The code the broken form reports and the fixed form does not.
    pub code: String,
    /// The starting deck ([`starting_deck`]).
    pub deck: String,
    /// Files added to the starting deck before either form's edits, by deck path.
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    /// Files added as `files` are, given as base64: bytes a JSON string cannot hold (a CSV in
    /// another encoding, a workbook).
    #[serde(default)]
    pub files_base64: BTreeMap<String, String>,
    /// Which surface reports the code.
    #[serde(default)]
    pub through: Through,
    /// The document variant both forms are checked in (`size=a4,language=en`), for a code
    /// only a variant build reports; every axis's default when absent.
    #[serde(default)]
    pub variant: Option<String>,
    pub broken: Form,
    pub fixed: Form,
}

/// The surface that reports a code: most come from `typeslides check`; `deck-types-stale` only
/// from the language server, `chart-range-outside` only from a package as read, and the
/// `batch-` codes only from `typeslides batch`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Through {
    #[default]
    Check,
    LanguageServer,
    /// The deck is exported and the form's `part` edits are made to the package, which is
    /// then checked as read (`typeslides check <in.pptx>`).
    Package,
    /// The deck's files are checked as `typeslides batch --check` checks them: the settings problems
    /// and every row's diagnostics.
    Batch,
    /// The deck is built by a registry whose library holds a second version of `KpiTile`
    /// ([`versioned_library`]); the library holds one version of every component, so the codes
    /// that report a newer version are reported only here.
    Library,
    /// The entry's starting deck is a library package (`library-package`) and `typeslides
    /// check-designs` reads it.
    Designs,
}

/// One form of an entry: its edits, and whether the app font set measures it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Form {
    pub edits: Vec<Edit>,
    /// Whether text is measured in the app font set; `false` measures by estimate.
    #[serde(default = "yes")]
    pub fonts: bool,
}

fn yes() -> bool {
    true
}

/// One edit of a form.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Edit {
    /// The first occurrence of `from` in `file` becomes `to`; `from` must occur.
    Replace {
        file: String,
        from: String,
        to: String,
    },
    /// `file` becomes `to`, whether or not the deck has it.
    Write { file: String, to: String },
    /// `file` becomes a preserved-file manifest listing `manifest` with their hashes.
    Manifest { file: String, manifest: Vec<String> },
    /// `file` becomes the declarations the deck's build gives (`typeslides types`).
    Types { file: String, types: bool },
    /// In the exported package's part `part`, the first `from` becomes `to`.
    Part {
        part: String,
        from: String,
        to: String,
    },
}

impl Mistake {
    /// The entry's code as the record holds it.
    pub fn code(&self) -> Result<Code, EvalError> {
        self.code
            .parse()
            .map_err(|_| EvalError::new(format!("{} is not a diagnostic code", self.code)))
    }

    /// The variant selection the entry is checked in.
    pub fn selection(&self) -> Result<VariantSelection, EvalError> {
        match &self.variant {
            Some(text) => VariantSelection::parse(text)
                .map_err(|e| EvalError::new(format!("{}: {e}", self.code))),
            None => Ok(VariantSelection::default()),
        }
    }

    /// The starting deck with the entry's own files.
    pub fn base(&self) -> Result<Files, EvalError> {
        let mut files = starting_deck(&self.deck)?;
        for (path, text) in &self.files {
            files.insert(path.clone(), text.clone().into_bytes());
        }
        for (path, encoded) in &self.files_base64 {
            let bytes = BASE64
                .decode(encoded.as_bytes())
                .map_err(|e| EvalError::new(format!("{path}: {e}")))?;
            files.insert(path.clone(), bytes);
        }
        Ok(files)
    }

    /// The deck's files with `form`'s file edits made, in order.
    pub fn files(&self, form: &Form) -> Result<Files, EvalError> {
        let mut files = self.base()?;
        for edit in &form.edits {
            apply(&mut files, edit)?;
        }
        Ok(files)
    }
}

/// Reads every entry of the corpus, by code, sorted.
pub fn corpus() -> Result<Vec<Mistake>, EvalError> {
    let dir = corpus_dir();
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| EvalError::new(format!("{}: {e}", dir.display())))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    paths.sort();
    paths.iter().map(|p| read_mistake(p)).collect()
}

fn read_mistake(path: &Path) -> Result<Mistake, EvalError> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| EvalError::new(format!("{}: {e}", path.display())))?;
    let mistake: Mistake = serde_json::from_str(&text)
        .map_err(|e| EvalError::new(format!("{}: {e}", path.display())))?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    if stem != mistake.code {
        return Err(EvalError::new(format!(
            "{}: the entry of {} is named {stem}",
            path.display(),
            mistake.code
        )));
    }
    Ok(mistake)
}

/// A starting deck by name: `new` (16:9 on the default master), `standard` (4:3 on it),
/// `quarterly` (`testing/decks/quarterly`) and `imported` (the quarterly deck exported and
/// imported again, as `typeslides export` and `typeslides import` would, with the pictures the tasks name: no
/// slide of the quarterly deck uses them, so the export leaves them out).
pub fn starting_deck(name: &str) -> Result<Files, EvalError> {
    let dir = match name {
        "new" | "standard" => crate::root().join("decks").join(name),
        "quarterly" => crate::root().join("../decks/quarterly"),
        "library-package" => {
            let dir = crate::root().join("../../packages/library");
            return read_package(&dir);
        }
        "imported" => {
            let quarterly = starting_deck("quarterly")?;
            let bytes = export_pptx(&quarterly, ENTRY, None)
                .map_err(|e| EvalError::new(format!("quarterly: {e}")))?;
            let imported =
                import_pptx(&bytes).map_err(|e| EvalError::new(format!("quarterly: {e}")))?;
            let mut files = imported.files;
            for path in read_tasks()?.pictures() {
                if let Some(bytes) = quarterly.get(&path) {
                    files.entry(path).or_insert_with(|| bytes.clone());
                }
            }
            return Ok(files);
        }
        other => return Err(EvalError::new(format!("no starting deck {other:?}"))),
    };
    read_folder(&dir).map_err(|e| EvalError::new(format!("{}: {e}", dir.display())))
}

/// The files of the library package at `dir`, by path from it, without `node_modules`.
fn read_package(dir: &Path) -> Result<Files, EvalError> {
    fn walk(root: &Path, at: &Path, out: &mut Files) -> Result<(), EvalError> {
        let entries =
            std::fs::read_dir(at).map_err(|e| EvalError::new(format!("{}: {e}", at.display())))?;
        for entry in entries {
            let path = entry
                .map_err(|e| EvalError::new(format!("{}: {e}", at.display())))?
                .path();
            if path.file_name().is_some_and(|n| n == "node_modules") {
                continue;
            }
            if path.is_dir() {
                walk(root, &path, out)?;
            } else {
                let bytes = std::fs::read(&path)
                    .map_err(|e| EvalError::new(format!("{}: {e}", path.display())))?;
                let relative = path
                    .strip_prefix(root)
                    .map_err(|e| EvalError::new(e.to_string()))?
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(relative, bytes);
            }
        }
        Ok(())
    }
    let mut out = Files::new();
    walk(dir, dir, &mut out)?;
    Ok(out)
}

/// Writes the starting deck `name` into `dir`, new or empty, so an author outside the runner
/// starts from the files a run starts from; [`read_folder`] reads them back as they are.
pub fn write_starting_deck(name: &str, dir: &Path) -> Result<(), EvalError> {
    if std::fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some()) {
        return Err(EvalError::new(format!("{}: not empty", dir.display())));
    }
    for (path, bytes) in starting_deck(name)? {
        let target = dir.join(&path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| EvalError::new(format!("{}: {e}", parent.display())))?;
        }
        std::fs::write(&target, bytes)
            .map_err(|e| EvalError::new(format!("{}: {e}", target.display())))?;
    }
    Ok(())
}

fn text_of<'f>(files: &'f Files, file: &str) -> Result<&'f str, EvalError> {
    let bytes = files
        .get(file)
        .ok_or_else(|| EvalError::new(format!("{file}: not in the deck")))?;
    std::str::from_utf8(bytes).map_err(|_| EvalError::new(format!("{file}: not UTF-8")))
}

/// Makes one file edit; a `Part` edit is made to the package and is skipped here.
pub fn apply(files: &mut Files, edit: &Edit) -> Result<(), EvalError> {
    match edit {
        Edit::Replace { file, from, to } => {
            let text = text_of(files, file)?;
            if !text.contains(from.as_str()) {
                return Err(EvalError::new(format!("{file}: {from:?} does not occur")));
            }
            let text = text.replacen(from.as_str(), to, 1);
            files.insert(file.clone(), text.into_bytes());
        }
        Edit::Write { file, to } => {
            files.insert(file.clone(), to.clone().into_bytes());
        }
        Edit::Manifest { file, manifest } => {
            let entries: Vec<serde_json::Value> = manifest
                .iter()
                .map(|path| {
                    let bytes = files
                        .get(path)
                        .ok_or_else(|| EvalError::new(format!("{path}: not in the deck")))?;
                    Ok(serde_json::json!({ "path": path, "sha256": hex_sha256(bytes) }))
                })
                .collect::<Result<_, EvalError>>()?;
            let text = serde_json::json!({ "files": entries }).to_string();
            files.insert(file.clone(), text.into_bytes());
        }
        Edit::Types { file, types } => {
            if *types {
                if file != DECK_TYPES {
                    return Err(EvalError::new(format!(
                        "{file}: the declarations are written to {DECK_TYPES}"
                    )));
                }
                let text = deck_types(files, ENTRY).map_err(|e| EvalError::new(e.to_string()))?;
                files.insert(file.clone(), text.into_bytes());
            }
        }
        Edit::Part { .. } => {}
    }
    Ok(())
}

/// The package `bytes` with every `Part` edit of `form` made.
pub fn edit_package(bytes: &[u8], form: &Form) -> Result<Vec<u8>, EvalError> {
    let parts: Vec<(&str, &str, &str)> = form
        .edits
        .iter()
        .filter_map(|e| match e {
            Edit::Part { part, from, to } => Some((part.as_str(), from.as_str(), to.as_str())),
            _ => None,
        })
        .collect();
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| EvalError::new(e.to_string()))?;
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut done = vec![false; parts.len()];
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| EvalError::new(e.to_string()))?;
        let name = entry
            .name()
            .map_err(|e| EvalError::new(e.to_string()))?
            .into_owned();
        let mut data = Vec::new();
        entry
            .read_to_end(&mut data)
            .map_err(|e| EvalError::new(e.to_string()))?;
        for (j, (part, from, to)) in parts.iter().enumerate() {
            if *part == name {
                let text = String::from_utf8(data)
                    .map_err(|_| EvalError::new(format!("{name}: not UTF-8")))?;
                if !text.contains(from) {
                    return Err(EvalError::new(format!("{name}: {from:?} does not occur")));
                }
                data = text.replacen(from, to, 1).into_bytes();
                done[j] = true;
            }
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .map_err(|e| EvalError::new(e.to_string()))?;
        out.write_all(&data)
            .map_err(|e| EvalError::new(e.to_string()))?;
    }
    if let Some(j) = done.iter().position(|d| !d) {
        return Err(EvalError::new(format!("{}: no such part", parts[j].0)));
    }
    let cursor = out.finish().map_err(|e| EvalError::new(e.to_string()))?;
    Ok(cursor.into_inner())
}
