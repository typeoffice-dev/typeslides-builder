//! Installing a kit: its records, its modules' imports, its master and every design's
//! conformance on a scratch deck that holds the kit's copy and its master alone.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_registry::{Node, Severity};
use typeslides_author::{LIBRARY_SOURCE, RUNTIME_SOURCE, index, package_specifier};
use typeslides_doc::{CONFIG, Diagnostic, ENTRY, build, evaluate};
use typeslides_registry::Registry;
use typeslides_registry::kits::{
    self, KITS, Kit, KitFinding, KitReason, MASTER, design_id, master_export,
};

use super::{kit_master, presentation_children};

use crate::deck_designs::deck_design_diagnostics;

/// The slide size of the scratch deck a kit is checked on.
const SCRATCH_SIZE: &str = "{ width: \"33.867cm\", height: \"19.05cm\" }";

/// What the conformance checks found of one design of a kit.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct KitDesignCheck {
    pub component: String,
    /// The design's id in the kit; a call names it `"<kit>/<design>"`.
    pub design: String,
    /// What the design fails, at files from the kit folder.
    pub diagnostics: Vec<Diagnostic>,
    /// Whether the design passes every check, so the gallery and a plan offer it.
    pub passes: bool,
}

/// What installing a kit found.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct KitCheck {
    pub name: Option<String>,
    pub version: Option<u32>,
    /// What the kit's records break: any one refuses the kit.
    pub findings: Vec<KitFinding>,
    /// Each design and its checks.
    pub designs: Vec<KitDesignCheck>,
}

impl KitCheck {
    /// Whether the kit installs: its records break no rule.
    pub fn installs(&self) -> bool {
        self.findings.is_empty()
    }

    /// The findings as `kit-invalid` errors, then each design's diagnostics.
    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        self.findings
            .iter()
            .map(KitFinding::diagnostic)
            .chain(
                self.designs
                    .iter()
                    .flat_map(|d| d.diagnostics.iter().cloned()),
            )
            .collect()
    }
}

/// A kit as an app installs it: its files and what the checks found.
#[derive(Debug, Clone, PartialEq)]
pub struct InstalledKit {
    pub kit: Kit,
    pub check: KitCheck,
    /// How many slide layouts its master draws; none for a kit whose master does not draw.
    pub layouts: usize,
}

impl InstalledKit {
    /// The kit's name, where its record reads.
    pub fn name(&self) -> Option<&str> {
        self.kit.name()
    }

    /// Whether the design `design` of `component` passed its checks.
    pub fn passes(&self, component: &str, design: &str) -> bool {
        self.check
            .designs
            .iter()
            .any(|d| d.component == component && d.design == design && d.passes)
    }

    /// The kit design a call of `component` drawn by the library design `library` takes,
    /// among the designs that passed their checks: the one that replaces `library`, else the
    /// kit's default design of `component`.
    pub fn design_for(&self, component: &str, library: &str) -> Option<&str> {
        let passing = |d: &&kits::KitDesign| self.passes(&d.component, &d.id);
        let replacing = self.kit.designs.values().filter(passing).find(|d| {
            d.component == component
                && d.record
                    .as_ref()
                    .is_some_and(|r| r.replaces.iter().any(|x| x == library))
        });
        let chosen = replacing.or_else(|| {
            let id = self.kit.record.as_ref()?.defaults.get(component)?;
            self.kit.design(component, id).filter(passing)
        });
        chosen.map(|d| d.id.as_str())
    }

    /// The files a deck copies of the kit, by deck path: the version its record states, the
    /// designs that failed their checks left out.
    pub fn copy(&self) -> BTreeMap<String, Vec<u8>> {
        let Some(name) = self.name() else {
            return BTreeMap::new();
        };
        self.kit
            .copy()
            .into_iter()
            .filter(|(path, _)| match kits::kit_entry(path) {
                Some(kits::KitEntry::Design {
                    component, design, ..
                }) => self.passes(component, design),
                _ => true,
            })
            .map(|(path, bytes)| (format!("{KITS}/{name}/{path}"), bytes))
            .collect()
    }
}

/// The entry module of a scratch deck that holds the kit `name`'s master alone.
fn scratch_entry(name: &str) -> String {
    let export = master_export(name);
    format!(
        "import {{ Presentation }} from \"@typeslides/components\";\nimport {{ {export} }} from \"./{KITS}/{name}/master\";\n\nexport default (\n  <Presentation slideSize={{{SCRATCH_SIZE}}}>\n    <{export} />\n  </Presentation>\n);\n"
    )
}

/// The files of a scratch deck that holds `kit`, called `name`, and its master alone, at the
/// version `version`, each library component it designs pinned at the version it `requires`.
fn scratch_files(kit: &Kit, name: &str, version: u32, requires: &BTreeMap<String, u32>) -> Files {
    let mut scratch: Files = kit
        .current()
        .into_iter()
        .map(|(p, b)| (format!("{KITS}/{name}/{p}"), b.to_vec()))
        .collect();
    scratch.insert(ENTRY.into(), scratch_entry(name).into_bytes());
    let library: Vec<String> = requires
        .iter()
        .map(|(c, v)| format!("{}: {v}", serde_json::Value::String(c.clone())))
        .collect();
    scratch.insert(
        CONFIG.into(),
        format!(
            "{{ \"kits\": {{ {}: {version} }}, \"library\": {{ {} }} }}\n",
            serde_json::Value::String(name.to_owned()),
            library.join(", ")
        )
        .into_bytes(),
    );
    scratch
}

/// The scratch deck of `kit`, which installs: its files; none for a kit whose record does not
/// read.
pub(super) fn scratch_deck(kit: &InstalledKit) -> Option<Files> {
    let record = kit.kit.record.as_ref()?;
    Some(scratch_files(
        &kit.kit,
        &record.name,
        record.version,
        &record.requires,
    ))
}

/// `diagnostic` with its file written from the kit folder rather than the scratch deck's.
fn from_kit(mut diagnostic: Diagnostic, name: &str) -> Diagnostic {
    let prefix = format!("{KITS}/{name}/");
    if let Some(at) = &mut diagnostic.source
        && let Some(rest) = at.file.strip_prefix(&prefix)
    {
        at.file = rest.to_string();
    }
    diagnostic
}

/// What the kit's modules import beyond `@typeslides/components` and `@typeslides/library`.
fn import_findings(kit: &Kit) -> Vec<KitFinding> {
    let mut out = Vec::new();
    for (path, bytes) in kit.current() {
        if !path.ends_with(".tsx") {
            continue;
        }
        let Ok(source) = std::str::from_utf8(bytes) else {
            continue;
        };
        let Ok(found) = index(path, source) else {
            continue;
        };
        let mut seen = BTreeSet::new();
        for import in &found.imports {
            let package = package_specifier(&import.specifier);
            if package != RUNTIME_SOURCE
                && package != LIBRARY_SOURCE
                && seen.insert(import.specifier.clone())
            {
                out.push(
                    KitFinding::at(KitReason::ImportScope, path)
                        .with("file", path)
                        .with("specifier", import.specifier.clone()),
                );
            }
        }
    }
    out
}

/// What the kit's master module breaks: no export of the master component its name gives, or
/// one that does not draw one `Master` the scratch deck builds.
fn master_findings(
    name: &str,
    kit: &Kit,
    scratch: &Files,
    fonts: Option<&Arc<AppFonts>>,
) -> (Vec<KitFinding>, Option<Node>) {
    let export = master_export(name);
    let master = kit.current().get(MASTER).copied();
    let Some(source) = master.and_then(|b| std::str::from_utf8(b).ok()) else {
        return (Vec::new(), None);
    };
    let exports = index(MASTER, source)
        .map(|i| i.components.iter().any(|c| c.exported.contains(&export)))
        .unwrap_or(false);
    if !exports {
        return (
            vec![KitFinding::at(KitReason::MasterExport, MASTER).with("export", export)],
            None,
        );
    }
    let invalid = |reason: String| {
        KitFinding::at(KitReason::MasterInvalid, MASTER)
            .with("export", export.clone())
            .with("reason", reason)
    };
    let tree = match evaluate(scratch, ENTRY) {
        Ok(e) => match e.diagnostics.iter().find(|d| d.is_error()) {
            Some(d) => return (vec![invalid(d.message.clone())], None),
            None => e.root,
        },
        Err(e) => return (vec![invalid(e.to_string())], None),
    };
    if kit_master(&tree, name).is_none() || presentation_children(&tree).count() != 1 {
        return (vec![invalid("it draws no Master element".into())], None);
    }
    // An error of the master's build; the designs' own errors are their checks'.
    let designs: Vec<String> = kits::DESIGN_FOLDERS
        .iter()
        .map(|(folder, _)| format!("{KITS}/{name}/{folder}/"))
        .collect();
    let of_master = |d: &Diagnostic| {
        d.severity == Severity::Error
            && !d
                .source
                .as_ref()
                .is_some_and(|s| designs.iter().any(|f| s.file.starts_with(f)))
    };
    let found = match build(scratch, ENTRY, fonts) {
        Ok(built) => built
            .diagnostics
            .iter()
            .find(|d| of_master(d))
            .map(|d| d.message.clone()),
        Err(e) => Some(
            e.diagnostics()
                .iter()
                .find(|d| of_master(d))
                .map_or_else(|| e.to_string(), |d| d.message.clone()),
        ),
    };
    if let Some(reason) = found {
        return (vec![invalid(reason)], None);
    }
    (Vec::new(), Some(tree))
}

/// Reads the kit whose folder holds `files` (by path from it) and checks it as an app checks a
/// kit it installs: its records and published version, its modules' imports, its master on a
/// scratch deck, and every design's conformance on that deck. `typeslides kit check` reports this.
pub fn install_kit(
    registry: &Registry,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
) -> InstalledKit {
    let kit = Kit::of_paths(files.iter().map(|(p, b)| (p.as_str(), b.as_slice())));
    let mut findings = kit.findings(registry);
    findings.extend(kit.version_findings());
    findings.extend(import_findings(&kit));
    let mut designs = Vec::new();
    let mut layouts = 0;
    let named = kit
        .record
        .as_ref()
        .filter(|r| kits::is_kit_name(&r.name))
        .map(|r| (r.name.clone(), r.version, r.requires.clone()));
    if let Some((name, version, requires)) = &named {
        let scratch = scratch_files(&kit, name, *version, requires);
        let (found, tree) = if kit.current().contains_key(MASTER) {
            master_findings(name, &kit, &scratch, fonts)
        } else {
            (Vec::new(), None)
        };
        findings.extend(found);
        layouts = tree
            .as_ref()
            .and_then(|tree| kit_master(tree, name))
            .map_or(0, |master| {
                let children = presentation_children(master);
                children.filter(|n| n.component == "Layout").count()
            });
        let refused: BTreeSet<(&str, &str)> = findings
            .iter()
            .filter_map(|f| Some((f.value("component")?, f.value("design")?)))
            .collect();
        for design in kit.designs.values() {
            let diagnostics: Vec<Diagnostic> =
                if refused.contains(&(design.component.as_str(), design.id.as_str())) {
                    Vec::new()
                } else {
                    match &tree {
                        Some(tree) => deck_design_diagnostics(
                            registry,
                            &scratch,
                            tree,
                            fonts,
                            &design.component,
                            &design_id(name, &design.id),
                        )
                        .into_iter()
                        .map(|d| from_kit(d, name))
                        .collect(),
                        None => Vec::new(),
                    }
                };
            let passes = tree.is_some()
                && !refused.contains(&(design.component.as_str(), design.id.as_str()))
                && !diagnostics.iter().any(|d| d.severity == Severity::Error);
            designs.push(KitDesignCheck {
                component: design.component.clone(),
                design: design.id.clone(),
                diagnostics,
                passes,
            });
        }
    }
    let check = KitCheck {
        name: kit.record.as_ref().map(|r| r.name.clone()),
        version: kit.record.as_ref().map(|r| r.version),
        findings,
        designs,
    };
    InstalledKit {
        kit,
        check,
        layouts,
    }
}
