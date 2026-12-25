//! Kits in a deck (`docs/design/component-model.md`, 「키트」): installing a kit, the plan of
//! applying one or none, and the one patch that applies it.
//!
//! Installing a kit ([`install_kit`]) reads its folder, checks its records (`kit-invalid`)
//! and runs the conformance checks on every design, each on a scratch deck that holds the
//! kit's copy and its master alone, as `typeslides kit check` does. A design that fails stays out of
//! the plan and out of a deck's copy.
//!
//! Applying a kit ([`kit_apply_plan`], [`kit_apply_edits`]) combines the swaps of every level
//! and adds no mechanism: the deck copies the kit's version into `kits/<kit>/`, its entry
//! module imports the kit's master and places it after everything the presentation holds, its
//! config records the version in `kits`, each slide in scope takes the kit master's slide
//! layout with the slide's placeholder set (`layout_change_plan`), and each call takes the kit
//! design that replaces its design, else the kit's default design of its component
//! (`swap_design_edits`). The plan is made on a scratch build of the deck with the kit placed,
//! outside the deck's evaluation. Applying no kit returns each slide to the deck's own master
//! and each call to the library design its kit design replaces first. A kit copy that no slide
//! and no call uses afterwards is taken out by the same patch, its master's call and import
//! with it.

mod cover;
mod edits;
mod install;
mod left;
mod plan;
mod recolor;

use crate::ast::SLIDES_LANG;
use typecore_author::edit::{import_name, relative_specifier};
use typecore_doc::Files;
use typecore_model::assets::DocumentFiles;
use typecore_registry::{Child, Node};
use typeslides_author::index;
use typeslides_doc::{CONFIG, SourceEdit};
use typeslides_registry::kits::{KITS, KitFinding, MASTER, master_export};

use crate::ast::config_json::kits_in;
use crate::beside::Beside;
use crate::migrate::{names, specifier_range};
use typecore_lang::QueryError;
use typecore_lang::ast::{AstEdit, Target, lower, source_edit, text};
use typecore_lang::edited;

pub use cover::kit_cover;
pub use edits::{KitAnswers, apply_kit, deck_kits, kit_apply_edits, kit_design_edits};
pub use install::{InstalledKit, KitCheck, KitDesignCheck, install_kit};
pub use left::{CallLeft, ColorLeft, KitLeft, KitsLeft};
pub use plan::{
    KitApplyPlan, KitCall, KitCallChange, KitScope, KitSlide, KitTarget, LiteralColor,
    kit_apply_plan, kit_masters, kits_in_use,
};
pub use recolor::theme_color_edits;

/// The master component a deck's `tree` places from the copy of `kit`: the `Master` child of
/// its presentation whose module is the copy's.
fn kit_master<'t>(tree: &'t Node, kit: &str) -> Option<&'t Node> {
    let module = format!("{KITS}/{kit}/{MASTER}");
    presentation_children(tree)
        .find(|n| n.component == "Master" && n.source.as_ref().is_some_and(|s| s.file == module))
}

fn presentation_children(tree: &Node) -> impl Iterator<Item = &Node> {
    tree.children.iter().filter_map(|c| match c {
        Child::Node(n) => Some(&**n),
        Child::Text(_) => None,
    })
}

/// The kit a `Master` of a deck's tree is the copy of, by its module's folder.
fn kit_of(master: &Node) -> Option<&str> {
    let file = &master.source.as_ref()?.file;
    let rest = file.strip_prefix(KITS)?.strip_prefix('/')?;
    let (kit, module) = rest.split_once('/')?;
    (module == MASTER).then_some(kit)
}

/// The deck's files with `target`'s kit placed: its copy (replacing an older one), its
/// master imported by the presentation's module and placed after everything it holds, and its
/// version in the config. For no kit, the files as they are.
fn placed(files: &Files, tree: &Node, target: KitTarget<'_>) -> Result<Files, QueryError> {
    copied(files, tree, target, true)
}

/// [`placed`], with the kit's master placed only when `master` says so.
fn copied(
    files: &Files,
    tree: &Node,
    target: KitTarget<'_>,
    master: bool,
) -> Result<Files, QueryError> {
    let KitTarget::Kit(kit) = target else {
        return Ok(files.clone());
    };
    let (name, _) = named(kit)?;
    let mut edits = Vec::new();
    if master && kit_master(tree, name).is_none() {
        edits.extend(master_edits(files, tree, name)?);
    }
    let (mut out, _) = edited(files, &edits)?;
    copy_into(&mut out, kit)?;
    Ok(out)
}

/// Puts the copy of `kit` into the deck's files `files`, in place of an older one, and records
/// its version in their config.
fn copy_into(files: &mut Files, kit: &InstalledKit) -> Result<(), QueryError> {
    let (name, version) = named(kit)?;
    let prefix = format!("{KITS}/{name}/");
    files.retain(|p, _| !p.starts_with(&prefix));
    files.extend(kit.copy());
    let config = config_with(files.get(CONFIG).map(Vec::as_slice), name, version)?;
    files.insert(CONFIG.into(), config);
    Ok(())
}

/// The config `held` with the version `version` of the kit `name` recorded; a new one where the
/// deck has none.
fn config_with(held: Option<&[u8]>, name: &str, version: u32) -> Result<Vec<u8>, QueryError> {
    let config = held.map_or_else(
        || "{}\n".into(),
        |bytes| String::from_utf8_lossy(bytes).into_owned(),
    );
    Ok(kits_in(&config, &[(name.to_owned(), Some(version))])?.into_bytes())
}

/// The deck's files with the copy of `kit` and its version in the config laid over them, its
/// master placed nowhere: what a design of a kit the deck holds no copy of is previewed,
/// inserted and swapped in with. An edit that uses the design writes [`Beside::own`] too.
///
/// # Errors
///
/// A kit that does not install, and a config of the deck that does not read.
pub fn beside_kit<'f>(
    files: &'f dyn DocumentFiles,
    kit: &InstalledKit,
) -> Result<Beside<'f>, QueryError> {
    let (name, version) = named(kit)?;
    let held = files.contains(CONFIG).then(|| files.read(CONFIG));
    let held = held
        .transpose()
        .map_err(|e| QueryError::edit(e.to_string()))?;
    let mut own: Files = kit.copy();
    let config = config_with(held.as_deref(), name, version)?;
    own.insert(CONFIG.into(), config);
    Ok(Beside::new(files, own))
}

/// The name and version of an installed kit that installs.
fn named(kit: &InstalledKit) -> Result<(&str, u32), QueryError> {
    if !kit.check.installs() {
        return Err(QueryError::edit(format!(
            "kit-invalid: {}",
            kit.check
                .findings
                .iter()
                .map(KitFinding::message)
                .collect::<Vec<_>>()
                .join("; ")
        )));
    }
    let record = kit
        .kit
        .record
        .as_ref()
        .ok_or_else(|| QueryError::edit("kit-invalid: the kit has no kit.json".into()))?;
    Ok((&record.name, record.version))
}

/// The edits that import the master of kit `name` into the module of `tree`'s presentation and
/// place its call last among the presentation's children, so no element before it moves.
fn master_edits(files: &Files, tree: &Node, name: &str) -> Result<Vec<SourceEdit>, QueryError> {
    let module = tree
        .source
        .as_ref()
        .map(|s| s.file.clone())
        .ok_or_else(|| QueryError::edit("the presentation has no source".into()))?;
    let export = master_export(name);
    let specifier = relative_specifier(&module, &format!("{KITS}/{name}/{MASTER}"));
    let source = text(&SLIDES_LANG, files, &module)?;
    let mut out = lower(
        &SLIDES_LANG,
        files,
        Some(tree),
        &[AstEdit::Append {
            target: Target::Path {
                element: tree.path.to_string(),
            },
            tsx: format!("<{export} />"),
        }],
    )?;
    if let Some(p) = import_name(&module, source, &export, &specifier, &|s| s == specifier)
        .map_err(|e| QueryError::edit(e.to_string()))?
    {
        out.push(source_edit(&p.file, source, p.range, p.text));
    }
    Ok(out)
}

/// Takes the import of `name` out of `module` in `files` when the module no longer names it.
fn remove_import(files: &mut Files, module: &str, name: &str) -> Result<(), QueryError> {
    let source = text(&SLIDES_LANG, files, module)?.to_string();
    let own = index(module, &source)
        .map_err(|ds| QueryError::edit(ds.first().map(ToString::to_string).unwrap_or_default()))?;
    let Some(import) = own.imports.iter().find(|i| i.local == name) else {
        return Ok(());
    };
    let rest = format!(
        "{}{}",
        &source[..import.range.start],
        &source[import.range.end..]
    );
    if names(&rest, name) {
        return Ok(());
    }
    let range = match specifier_range(&source, &import.range, name) {
        Some(r) => r,
        // Its only specifier: the whole declaration and the line it stands on.
        None => {
            let end = source[import.range.end..]
                .find('\n')
                .map_or(source.len(), |i| import.range.end + i + 1);
            import.range.start..end
        }
    };
    let mut out = source;
    out.replace_range(range, "");
    files.insert(module.to_string(), out.into_bytes());
    Ok(())
}

/// The source edits that make `before` `after`: a changed file written whole, a new one
/// created, a removed one deleted.
fn diff(before: &Files, after: &Files) -> Vec<SourceEdit> {
    let mut out = Vec::new();
    for (path, bytes) in after {
        let text = String::from_utf8_lossy(bytes).into_owned();
        match before.get(path) {
            Some(old) if old == bytes => {}
            Some(old) => {
                let old = String::from_utf8_lossy(old);
                out.push(source_edit(path, &old, 0..old.len(), text));
            }
            None => out.push(SourceEdit {
                file: path.clone(),
                line: 1,
                column: 1,
                end_line: 1,
                end_column: 1,
                text,
                create: true,
                delete: false,
            }),
        }
    }
    for path in before.keys().filter(|p| !after.contains_key(*p)) {
        out.push(SourceEdit {
            file: path.clone(),
            line: 1,
            column: 1,
            end_line: 1,
            end_column: 1,
            text: String::new(),
            create: false,
            delete: true,
        });
    }
    out
}
