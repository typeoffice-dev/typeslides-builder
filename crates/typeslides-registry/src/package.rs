//! A library package read and checked (`docs/design/component-model.md`, the library
//! package): [`generate`] reads the package's contract, design and strings files, checks
//! them, and gives the registry's `const` tables, `src/library/generated.rs`, and the JSON
//! schemas of the package's own files. The registry never reads these files while it runs;
//! the module is built with the `package` feature, which the generate step, the tests and
//! `typeslides check-designs` turn on, so the JSON and Fluent parsers stay out of every other build.
//!
//! A check that fails is a [`Finding`] named for the check the design gives it
//! (`contract-invalid`, `design-invalid`, `library-text-missing`); [`Finding::diagnostic`]
//! gives its record, `library-text-missing` a warning and any other `library-invalid`. The
//! generate step writes nothing when one fails.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};
use std::fs;
use std::path::{Path, PathBuf};

use fluent_syntax::ast;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use typeslides_model::schema::p::{PlaceholderType, SlideLayoutType};

use crate::contract::{Level, RoleKind, STANDARD_ROLES, accepts_cycle, role_file_accepts};
use crate::kits::Kit;
use crate::library::files::{
    ChangesFile, ContractFile, DeckName, DesignFile, DesignRecords, FormFile, GroupName,
    InsertFile, PropFile, RangeFile, RoleFile, TypeFile, UnitName, design_schema,
};
use typecore_registry::{Code, Diagnostic, Source};

mod smartart;

/// Where the generated tables are written, from the registry crate.
pub const GENERATED: &str = "src/library/generated.rs";

/// One check that failed, by the design's name for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub check: &'static str,
    pub file: String,
    pub message: String,
    /// The language and the message key a `library-text-missing` finding is about.
    pub expected: Vec<String>,
}

impl Finding {
    /// This finding as a diagnostic: `library-text-missing` for a screen text that does not
    /// match its records (its `expected` the language and the key), `library-invalid` with the
    /// check's name as `actual` for any other. Its source is the file.
    pub fn diagnostic(&self) -> Diagnostic {
        let at = Some(Source {
            file: self.file.clone(),
            line: 1,
            column: 1,
            end_line: 1,
            end_column: 1,
        });
        if self.check == "library-text-missing" {
            Diagnostic::new(Code::LibraryTextMissing, self.message.clone())
                .expected(self.expected.clone())
                .at(at)
        } else {
            Diagnostic::new(Code::LibraryInvalid, self.message.clone())
                .actual(self.check)
                .at(at)
        }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "library-invalid ({}): {}: {}",
            self.check, self.file, self.message
        )
    }
}

/// What the generate step writes: the registry tables and the package's file schemas, by
/// path from the package or the registry crate.
pub struct Output {
    pub generated_rs: String,
    pub component_schema: String,
    pub design_schema: String,
}

/// `package.json`'s `typeslides` field.
/// The package's `package.json`: its settings under `typeslides`, or under `slideglance`, the
/// field earlier versions read, for one release.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PackageFile {
    typeslides: Option<PackageSettings>,
    slideglance: Option<PackageSettings>,
}

impl PackageFile {
    /// The settings: the `typeslides` field's, else the earlier `slideglance` field's.
    fn settings(self) -> Option<PackageSettings> {
        self.typeslides.or(self.slideglance)
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PackageSettings {
    source_locale: String,
    locales: Vec<String>,
    /// Alias tag -> `<component>/<design>`.
    #[serde(default)]
    aliases: BTreeMap<String, String>,
}

/// One component read from the package: every published version and the current files.
struct Component {
    /// The package folder it is declared in: `components` for a block, `patterns` for a slide
    /// pattern.
    root: &'static str,
    folder: String,
    /// By version, the current file last when it is a version not published yet.
    contracts: Vec<ContractFile>,
    /// By design id, by version.
    designs: BTreeMap<String, Vec<DesignFile>>,
    /// By locale, the Fluent source.
    strings: BTreeMap<String, String>,
    /// The tree designs' TSX modules, by file name in `designs/` (`ring.tsx`, `ring.1.tsx`).
    modules: BTreeMap<String, String>,
    /// The published versions of each design, by design id.
    published: BTreeMap<String, BTreeSet<u32>>,
}

/// Reads and checks the package at `dir` and returns what the generate step writes;
/// `natives` are the expansions the registry has. Every failed check is returned.
pub fn generate(dir: &Path, natives: &[&str]) -> Result<Output, Vec<Finding>> {
    let mut findings = Vec::new();
    let package: PackageSettings = match read_json::<PackageFile>(&dir.join("package.json")) {
        Ok(p) => match p.settings() {
            Some(settings) => settings,
            None => {
                return Err(vec![Finding {
                    check: "contract-invalid",
                    file: "package.json".into(),
                    message: "the package names no typeslides field".into(),
                    expected: Vec::new(),
                }]);
            }
        },
        Err(f) => return Err(vec![f]),
    };
    if !package.locales.contains(&package.source_locale) {
        findings.push(Finding {
            check: "library-text-missing",
            file: "package.json".into(),
            message: format!(
                "the source locale {} is not among the locales",
                package.source_locale
            ),
            expected: Vec::new(),
        });
    }
    let components = match read_components(dir, &package.locales) {
        Ok(c) => c,
        Err(mut f) => {
            findings.append(&mut f);
            return Err(findings);
        }
    };
    for c in &components {
        check_component(c, &components, natives, &mut findings);
        check_strings(c, &package.locales, &mut findings);
    }
    check_accepts_cycles(&components, &mut findings);
    check_aliases(&package.aliases, &components, &mut findings);
    let designs: Vec<(String, String)> = components
        .iter()
        .flat_map(|c| {
            let id = c.contract().id.clone();
            c.designs.keys().map(move |d| (id.clone(), d.clone()))
        })
        .collect();
    let smartart = match smartart::table(dir, &designs) {
        Ok(table) => table,
        Err(mut f) => {
            findings.append(&mut f);
            String::new()
        }
    };
    if !findings.is_empty() {
        return Err(findings);
    }
    Ok(Output {
        generated_rs: format!("{}\n{smartart}", emit(&package, &components)),
        component_schema: schema_of::<ContractFile>(),
        design_schema: design_schema(DesignRecords::Package),
    })
}

fn schema_of<T: JsonSchema>() -> String {
    format!("{:#}\n", schemars::schema_for!(T).as_value())
}

fn rel(path: &Path) -> String {
    let parts: Vec<String> = path
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    let at = parts
        .iter()
        .rposition(|p| ROOTS.iter().any(|(r, _)| p == r))
        .unwrap_or(0);
    parts[at..].join("/")
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, Finding> {
    let text = fs::read_to_string(path).map_err(|e| Finding {
        check: "contract-invalid",
        file: rel(path),
        message: e.to_string(),
        expected: Vec::new(),
    })?;
    serde_json::from_str(&text).map_err(|e| Finding {
        check: if rel(path).contains("/designs/") {
            "design-invalid"
        } else {
            "contract-invalid"
        },
        file: rel(path),
        message: e.to_string(),
        expected: Vec::new(),
    })
}

fn sorted_entries(dir: &Path) -> Result<Vec<PathBuf>, Finding> {
    let read = fs::read_dir(dir).map_err(|e| Finding {
        check: "contract-invalid",
        file: rel(dir),
        message: e.to_string(),
        expected: Vec::new(),
    })?;
    let mut out: Vec<PathBuf> = read.filter_map(|e| e.ok().map(|e| e.path())).collect();
    out.sort();
    Ok(out)
}

/// `<stem>.<version>.json`'s version, `None` for `<stem>.json`.
fn version_of(file: &str, stem: &str) -> Option<Option<u32>> {
    let rest = file.strip_prefix(stem)?.strip_prefix('.')?;
    if rest == "json" {
        return Some(None);
    }
    let v = rest.strip_suffix(".json")?;
    v.parse().ok().map(Some)
}

/// The package folders that declare components, and the level each one declares.
const ROOTS: &[(&str, Level)] = &[("components", Level::Block), ("patterns", Level::Slide)];

fn read_components(dir: &Path, locales: &[String]) -> Result<Vec<Component>, Vec<Finding>> {
    let mut findings = Vec::new();
    let mut out = Vec::new();
    for (root, _) in ROOTS {
        let at = dir.join(root);
        if !at.is_dir() {
            continue;
        }
        let entries = sorted_entries(&at).map_err(|f| vec![f])?;
        for folder in entries.iter().filter(|p| p.is_dir()) {
            let name = folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            match read_component(root, folder, &name, locales) {
                Ok(c) => out.push(c),
                Err(mut f) => findings.append(&mut f),
            }
        }
    }
    if findings.is_empty() {
        Ok(out)
    } else {
        Err(findings)
    }
}

/// The published versions and the current file of one record: published versions run from 1
/// without a gap, and the current file is the last published one or the version after it.
fn versions<T: Clone + PartialEq>(
    file: &str,
    current: Option<T>,
    published: BTreeMap<u32, T>,
    version: impl Fn(&T) -> u32,
    check: &'static str,
    findings: &mut Vec<Finding>,
) -> Vec<T> {
    let mut out = Vec::new();
    for (i, (v, record)) in published.iter().enumerate() {
        if *v as usize != i + 1 || version(record) != *v {
            findings.push(Finding {
                check,
                file: file.into(),
                message: format!(
                    "published version {v} is out of sequence or names another version"
                ),
                expected: Vec::new(),
            });
        }
        out.push(record.clone());
    }
    let Some(current) = current else {
        findings.push(Finding {
            check,
            file: file.into(),
            message: "the current file is missing".into(),
            expected: Vec::new(),
        });
        return out;
    };
    let last = published.keys().next_back().copied().unwrap_or(0);
    let v = version(&current);
    if v == last {
        if published.get(&last) != Some(&current) {
            findings.push(Finding {
                check,
                file: file.into(),
                message: format!(
                    "version {v} is published and differs from its published file, which never changes"
                ),
                expected: Vec::new(),
            });
        }
    } else if v == last + 1 {
        out.push(current);
    } else {
        findings.push(Finding {
            check,
            file: file.into(),
            message: format!(
                "version {v} follows neither the last published version {last} nor the one after it"
            ),
            expected: Vec::new(),
        });
    }
    out
}

fn read_component(
    root: &'static str,
    folder: &Path,
    name: &str,
    locales: &[String],
) -> Result<Component, Vec<Finding>> {
    let mut findings = Vec::new();
    let mut current = None;
    let mut published = BTreeMap::new();
    for path in sorted_entries(folder).map_err(|f| vec![f])? {
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match version_of(&file, "component") {
            Some(v) => match read_json::<ContractFile>(&path) {
                Ok(c) => match v {
                    None => current = Some(c),
                    Some(v) => {
                        published.insert(v, c);
                    }
                },
                Err(f) => findings.push(f),
            },
            None if path.is_dir() && (file == "designs" || file == "strings") => {}
            None => findings.push(Finding {
                check: "contract-invalid",
                file: rel(&path),
                message: "is not a file the package declares".into(),
                expected: Vec::new(),
            }),
        }
    }
    let file = format!("{root}/{name}/component.json");
    // An insert is no part of a version: the current file states it for every version, each of
    // which takes the settings it has.
    let mut insert_wrong = Vec::new();
    for (v, _) in published.iter().filter(|(_, c)| c.insert.is_some()) {
        insert_wrong.push(format!(
            "published version {v} states an insert, which only the current file does"
        ));
    }
    let insert = match &mut current {
        Some(current) => {
            let insert = current.insert.take().unwrap_or_default();
            insert_wrong.extend(current.insert_faults(&insert));
            insert_wrong.extend(
                current
                    .settings
                    .iter()
                    .filter(|s| s.group == Some(GroupName::Required))
                    .filter(|s| !insert.settings.contains_key(&s.name))
                    .map(|s| format!("requires {}, which its insert writes no value for", s.name)),
            );
            insert
        }
        None => InsertFile::default(),
    };
    findings.extend(insert_wrong.into_iter().map(|message| Finding {
        check: "contract-invalid",
        file: file.clone(),
        message,
        expected: Vec::new(),
    }));
    let mut contracts = versions(
        &file,
        current,
        published,
        |c: &ContractFile| c.version,
        "contract-invalid",
        &mut findings,
    );
    for contract in &mut contracts {
        let mut stated = insert.clone();
        stated
            .settings
            .retain(|name, _| contract.settings.iter().any(|s| s.name == *name));
        contract.insert = Some(stated);
    }
    let mut designs = BTreeMap::new();
    let designs_dir = folder.join("designs");
    let mut current_designs: BTreeMap<String, DesignFile> = BTreeMap::new();
    let mut published_designs: BTreeMap<String, BTreeMap<u32, DesignFile>> = BTreeMap::new();
    let mut modules = BTreeMap::new();
    if designs_dir.is_dir() {
        for path in sorted_entries(&designs_dir).map_err(|f| vec![f])? {
            let file = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if file.ends_with(".tsx") {
                match fs::read_to_string(&path) {
                    Ok(text) => {
                        modules.insert(file, text);
                    }
                    Err(e) => findings.push(Finding {
                        check: "design-invalid",
                        file: rel(&path),
                        message: e.to_string(),
                        expected: Vec::new(),
                    }),
                }
                continue;
            }
            let Some(stem) = file.split('.').next() else {
                continue;
            };
            match (version_of(&file, stem), read_json::<DesignFile>(&path)) {
                (Some(None), Ok(d)) => {
                    current_designs.insert(stem.to_string(), d);
                }
                (Some(Some(v)), Ok(d)) => {
                    published_designs
                        .entry(stem.to_string())
                        .or_default()
                        .insert(v, d);
                }
                (None, _) => findings.push(Finding {
                    check: "design-invalid",
                    file: rel(&path),
                    message: "is not a design file: `<design>.json` or `<design>.<version>.json`"
                        .into(),
                    expected: Vec::new(),
                }),
                (_, Err(f)) => findings.push(f),
            }
        }
    }
    let ids: BTreeSet<String> = current_designs
        .keys()
        .chain(published_designs.keys())
        .cloned()
        .collect();
    let published: BTreeMap<String, BTreeSet<u32>> = published_designs
        .iter()
        .map(|(id, v)| (id.clone(), v.keys().copied().collect()))
        .collect();
    for id in ids {
        let file = format!("{root}/{name}/designs/{id}.json");
        let list = versions(
            &file,
            current_designs.remove(&id),
            published_designs.remove(&id).unwrap_or_default(),
            |d: &DesignFile| d.version,
            "design-invalid",
            &mut findings,
        );
        designs.insert(id, list);
    }
    let mut strings = BTreeMap::new();
    for locale in locales {
        let path = folder.join("strings").join(format!("{locale}.ftl"));
        match fs::read_to_string(&path) {
            Ok(text) => {
                strings.insert(locale.clone(), text);
            }
            Err(_) => findings.push(Finding {
                check: "library-text-missing",
                file: rel(&path),
                message: format!("the package covers {locale} and the file is missing"),
                expected: Vec::new(),
            }),
        }
    }
    if findings.is_empty() {
        Ok(Component {
            root,
            folder: name.to_string(),
            contracts,
            designs,
            strings,
            modules,
            published,
        })
    } else {
        Err(findings)
    }
}

impl Component {
    fn contract(&self) -> &ContractFile {
        self.contracts
            .last()
            .expect("a component read has a contract")
    }

    fn design(&self, id: &str) -> Option<&DesignFile> {
        self.designs.get(id).and_then(|v| v.last())
    }

    /// The file in `designs/` a tree design's version is drawn by: `<id>.tsx` for the
    /// design's latest version, `<id>.<version>.tsx` for an earlier published one; `None` for
    /// a design that is no tree design.
    fn module_file(&self, design: &DesignFile) -> Option<String> {
        if !matches!(design.form, FormFile::Tree(_)) {
            return None;
        }
        let latest = self.design(&design.id).map(|d| d.version);
        Some(if latest == Some(design.version) {
            format!("{}.tsx", design.id)
        } else {
            format!("{}.{}.tsx", design.id, design.version)
        })
    }

    /// The module specifier a tree design's version is loaded by.
    fn specifier(&self, design: &DesignFile) -> Option<String> {
        self.module_file(design).map(|file| {
            format!(
                "@typeslides/library/{}/{}/designs/{file}",
                self.root, self.folder
            )
        })
    }

    /// The design settings `design` takes: a values design takes its base's.
    fn setting_names<'d>(&'d self, design: &'d DesignFile) -> BTreeSet<&'d str> {
        self.tree_of(design)
            .unwrap_or(design)
            .settings
            .iter()
            .map(|s| s.name.as_str())
            .collect()
    }

    /// The design a values design rests on, through its bases.
    fn tree_of<'d>(&'d self, design: &'d DesignFile) -> Option<&'d DesignFile> {
        let mut at = design;
        for _ in 0..=self.designs.len() {
            match &at.form {
                FormFile::Values { base, .. } => at = self.design(base)?,
                _ => return Some(at),
            }
        }
        None
    }
}

/// Whether `ty` holds `want` at its top or among a union's members.
fn holds(ty: &TypeFile, want: &dyn Fn(&TypeFile) -> bool) -> bool {
    match ty {
        TypeFile::Union { union } => union.iter().any(|t| holds(t, want)),
        t => want(t),
    }
}

fn is_name(ty: &TypeFile, names: &[&str]) -> bool {
    matches!(ty, TypeFile::Name(n) if names.contains(&n.as_str()))
}

/// Whether a role's prop type can carry a value of its kind.
fn kind_fits(kind: RoleKind, ty: &TypeFile) -> bool {
    match kind {
        RoleKind::Text => holds(ty, &|t| is_name(t, &["string"])),
        RoleKind::Number => holds(ty, &|t| is_name(t, &["number"])),
        RoleKind::Date | RoleKind::Picture | RoleKind::Icon => {
            holds(ty, &|t| is_name(t, &["string"]))
        }
        RoleKind::Color => holds(ty, &|t| is_name(t, &["Color", "string"])),
        RoleKind::State => holds(ty, &|t| matches!(t, TypeFile::Literals { .. })),
        RoleKind::List | RoleKind::Chart | RoleKind::Table => {
            holds(ty, &|t| matches!(t, TypeFile::Array { .. }))
        }
        RoleKind::Component => true,
    }
}

fn check_role(
    role: &RoleFile,
    item: bool,
    file: &str,
    components: &[Component],
    findings: &mut Vec<Finding>,
) {
    let mut fail = |message: String| {
        findings.push(Finding {
            check: "contract-invalid",
            file: file.into(),
            message,
            expected: Vec::new(),
        })
    };
    if !item {
        if role.name.is_empty() {
            fail("a role of the contract has no name".into());
        }
        if !role.children {
            match &role.ty {
                Some(ty) if !kind_fits(role.kind, ty) => fail(format!(
                    "role {} of kind {} has a type that holds no {} value",
                    role.name,
                    role.kind.as_str(),
                    role.kind.as_str()
                )),
                Some(_) => {}
                None => fail(format!("role {} has no type", role.name)),
            }
        } else if !matches!(role.kind, RoleKind::Text | RoleKind::Component) {
            fail(format!(
                "role {} is written as children and is neither text nor a component",
                role.name
            ));
        }
        if role.description.is_empty() {
            fail(format!("role {} has no description", role.name));
        }
    }
    if let Some((_, kind)) = STANDARD_ROLES.iter().find(|(n, _)| *n == role.name)
        && *kind != role.kind
    {
        fail(format!(
            "role {} is a standard name of kind {}, not {}",
            role.name,
            kind.as_str(),
            role.kind.as_str()
        ));
    }
    let list = role.kind == RoleKind::List;
    if list && role.items.is_empty() {
        fail(format!("list role {} has no item structure", role.name));
    }
    if !list && (!role.items.is_empty() || role.levels.is_some()) {
        fail(format!(
            "role {} is not a list and declares items or levels",
            role.name
        ));
    }
    if let (Some(min), Some(max)) = (role.min, role.max)
        && min > max
    {
        fail(format!(
            "role {} takes at least {min} and at most {max}",
            role.name
        ));
    }
    if role.kind == RoleKind::Component {
        if role.accepts.is_empty() {
            fail(format!("component role {} accepts no component", role.name));
        }
        for c in &role.accepts {
            if !components.iter().any(|k| k.contract().id == *c) {
                fail(format!(
                    "role {} accepts {c}, which is no component",
                    role.name
                ));
            }
        }
    }
    let mut seen = BTreeSet::new();
    for it in &role.items {
        if !seen.insert(it.name.as_str()) {
            fail(format!(
                "list role {} has two items named {:?}",
                role.name, it.name
            ));
        }
        if it.name.is_empty() && role.items.len() > 1 {
            fail(format!(
                "list role {} mixes a plain item with named ones",
                role.name
            ));
        }
    }
    for it in &role.items {
        check_role(it, true, file, components, findings);
    }
}

/// The roles a path names: `items` or `items-lane`.
fn role_at<'r>(roles: &'r [RoleFile], path: &str) -> Option<&'r RoleFile> {
    let mut parts = path.split('-');
    let first = parts.next()?;
    let mut role = roles.iter().find(|r| r.name == first)?;
    for p in parts {
        role = role.items.iter().find(|r| r.name == p)?;
    }
    Some(role)
}

/// The props a contract version takes: its roles written as props and its settings.
fn contract_props(c: &ContractFile) -> BTreeSet<&str> {
    c.roles
        .iter()
        .filter(|r| !r.children)
        .map(|r| r.name.as_str())
        .chain(c.settings.iter().map(|s| s.name.as_str()))
        .collect()
}

/// Checks the `changes` of one version against the version before it (`before` is `None` for
/// version 1, which has none): every later version states them, and what they name exists on
/// the side it belongs to.
fn check_changes(
    version: u32,
    changes: &Option<ChangesFile>,
    before: Option<&BTreeSet<&str>>,
    now: &BTreeSet<&str>,
    file: &str,
    check: &'static str,
    findings: &mut Vec<Finding>,
) {
    let mut fail = |message: String| {
        findings.push(Finding {
            check,
            file: file.into(),
            message,
            expected: Vec::new(),
        })
    };
    let (Some(before), true) = (before, version > 1) else {
        if changes.is_some() {
            fail("version 1 has no earlier version, so it states no changes".into());
        }
        return;
    };
    let Some(changes) = changes else {
        fail(format!(
            "version {version} states no `changes`: a version states what it changed against version {}",
            version - 1
        ));
        return;
    };
    if changes.summary.trim().is_empty() {
        fail("the summary of `changes` is empty".into());
    }
    for r in &changes.renames {
        if !before.contains(r.from.as_str()) || before.contains(r.to.as_str()) && r.from != r.to {
            fail(format!(
                "renames {} to {}, and version {} has no prop {} or already has {}",
                r.from,
                r.to,
                version - 1,
                r.from,
                r.to
            ));
        }
        if !now.contains(r.to.as_str()) || now.contains(r.from.as_str()) {
            fail(format!(
                "renames {} to {}, and version {version} has no prop {} or still has {}",
                r.from, r.to, r.to, r.from
            ));
        }
    }
    for name in &changes.removed {
        if !before.contains(name.as_str()) || now.contains(name.as_str()) {
            fail(format!(
                "removes {name}, and version {} has no such prop or version {version} still has it",
                version - 1
            ));
        }
    }
    for v in &changes.values {
        if !now.contains(v.prop.as_str()) {
            fail(format!(
                "maps values of {}, which version {version} lacks",
                v.prop
            ));
        }
        if v.from == v.to {
            fail(format!("maps a value of {} to itself", v.prop));
        }
    }
}

/// The `changes` of every version of the component's contract and designs.
fn check_version_changes(c: &Component, findings: &mut Vec<Finding>) {
    for (i, contract) in c.contracts.iter().enumerate() {
        let now = contract_props(contract);
        let before = i.checked_sub(1).map(|j| contract_props(&c.contracts[j]));
        let file = format!(
            "{}/{}/component.{}.json",
            c.root, c.folder, contract.version
        );
        check_changes(
            contract.version,
            &contract.changes,
            before.as_ref(),
            &now,
            &file,
            "contract-invalid",
            findings,
        );
    }
    for (id, list) in &c.designs {
        for (i, design) in list.iter().enumerate() {
            let now = c.setting_names(design);
            let before = i.checked_sub(1).map(|j| c.setting_names(&list[j]));
            let file = format!(
                "{}/{}/designs/{id}.{}.json",
                c.root, c.folder, design.version
            );
            check_changes(
                design.version,
                &design.changes,
                before.as_ref(),
                &now,
                &file,
                "design-invalid",
                findings,
            );
            // A call is drawn by the JSX runtime or expanded by the registry before the deck's
            // pins are read, so every version of a design is of one form.
            if let Some(earlier) = i.checked_sub(1).map(|j| &list[j])
                && form_kind(&earlier.form) != form_kind(&design.form)
            {
                findings.push(Finding {
                    check: "design-invalid",
                    file: file.clone(),
                    message: format!(
                        "is a {} design and version {} a {} design: every version of a design is of one form",
                        form_kind(&design.form),
                        earlier.version,
                        form_kind(&earlier.form)
                    ),
                    expected: Vec::new(),
                });
            }
        }
    }
}

/// The name of a design's form: `tree`, `native` or `values`.
fn form_kind(form: &FormFile) -> &'static str {
    match form {
        FormFile::Tree(_) => "tree",
        FormFile::Native(_) => "native",
        FormFile::Values { .. } => "values",
    }
}

/// `contract-invalid` at each contract whose component roles lead back to it through the
/// components they accept: a call of it would hold a call of itself without end.
fn check_accepts_cycles(components: &[Component], findings: &mut Vec<Finding>) {
    let accepts = |tag: &str| {
        components
            .iter()
            .find(|k| k.contract().id == tag)
            .map(|k| role_file_accepts(&k.contract().roles))
            .unwrap_or_default()
    };
    for c in components {
        if let Some(cycle) = accepts_cycle(&c.contract().id, &accepts) {
            findings.push(Finding {
                check: "contract-invalid",
                file: format!("{}/{}/component.json", c.root, c.folder),
                message: format!(
                    "its component roles accept a call of itself: {}",
                    cycle.join(" → ")
                ),
                expected: Vec::new(),
            });
        }
    }
}

fn check_component(
    c: &Component,
    components: &[Component],
    natives: &[&str],
    findings: &mut Vec<Finding>,
) {
    for contract in &c.contracts {
        let file = format!(
            "{}/{}/component.{}.json",
            c.root, c.folder, contract.version
        );
        check_contract(c, contract, &file, components, findings);
    }
    check_version_changes(c, findings);
    let contract = c.contract();
    let file = format!("{}/{}/component.json", c.root, c.folder);
    if c.design(&contract.default_design).is_none() {
        findings.push(Finding {
            check: "contract-invalid",
            file: file.clone(),
            message: format!(
                "the default design {} is no design",
                contract.default_design
            ),
            expected: Vec::new(),
        });
    }
    let mut claimed = BTreeSet::new();
    for (id, list) in &c.designs {
        for d in list.iter().filter(|d| matches!(d.form, FormFile::Tree(_))) {
            claimed.extend(c.module_file(d));
            if c.published.get(id).is_some_and(|v| v.contains(&d.version)) {
                claimed.insert(format!("{id}.{}.tsx", d.version));
            }
        }
    }
    for file in c.modules.keys().filter(|f| !claimed.contains(*f)) {
        findings.push(Finding {
            check: "design-invalid",
            file: format!("{}/{}/designs/{file}", c.root, c.folder),
            message: "is the module of no tree design".into(),
            expected: Vec::new(),
        });
    }
    let roles: BTreeSet<&str> = contract.roles.iter().map(|r| r.name.as_str()).collect();
    let settings: BTreeSet<&str> = contract.settings.iter().map(|s| s.name.as_str()).collect();
    let mut design_settings: BTreeMap<&str, &PropFile> = BTreeMap::new();
    for (id, list) in &c.designs {
        for design in list {
            let file = format!(
                "{}/{}/designs/{id}.{}.json",
                c.root, c.folder, design.version
            );
            let mut fail = |message: String| {
                findings.push(Finding {
                    check: "design-invalid",
                    file: file.clone(),
                    message,
                    expected: Vec::new(),
                })
            };
            if design.component != contract.id {
                fail(format!(
                    "names component {}, not {}",
                    design.component, contract.id
                ));
            }
            if design.id != *id {
                fail(format!("names design {}, not {id}", design.id));
            }
            if design.requires_contract > contract.version {
                fail(format!(
                    "requires contract version {} and the contract is at {}",
                    design.requires_contract, contract.version
                ));
            }
            if !design.replaces.is_empty() {
                fail("names designs it replaces, which only a kit's design does".to_string());
            }
            match &design.form {
                FormFile::Tree(module) => {
                    if *module != format!("{id}.tsx") {
                        fail(format!("names module {module}, not its own {id}.tsx"));
                    }
                    match c.module_file(design) {
                        Some(file) if !c.modules.contains_key(&file) => {
                            fail(format!("its module designs/{file} is missing"))
                        }
                        _ => {}
                    }
                    let latest = list.last().map(|d| d.version);
                    let published = format!("{id}.{}.tsx", design.version);
                    if c.published
                        .get(id)
                        .is_some_and(|v| v.contains(&design.version))
                    {
                        match c.modules.get(&published) {
                            None => fail(format!(
                                "version {} is published and designs/{published} is missing",
                                design.version
                            )),
                            Some(text)
                                if latest == Some(design.version)
                                    && c.modules.get(&format!("{id}.tsx")) != Some(text) =>
                            {
                                fail(format!(
                                    "version {} is published and designs/{id}.tsx differs from designs/{published}, which never changes",
                                    design.version
                                ))
                            }
                            Some(_) => {}
                        }
                    }
                }
                FormFile::Native(n) if !natives.contains(&n.as_str()) => {
                    fail(format!("native expansion {n} is not a registry expansion"))
                }
                FormFile::Native(_) => {}
                FormFile::Values { base, values } => {
                    match c.design(base) {
                        None => fail(format!("its base {base} is no design of {}", contract.id)),
                        Some(b) if matches!(b.form, FormFile::Values { .. }) => fail(format!(
                            "its base {base} is a values design, not a tree design"
                        )),
                        Some(_) => {}
                    }
                    if !design.renders.is_empty()
                        || !design.limits.is_empty()
                        || !design.settings.is_empty()
                    {
                        fail(
                            "a values design takes its base's renders, limits and settings".into(),
                        );
                    }
                    let base_settings: BTreeSet<&str> = c
                        .tree_of(design)
                        .map(|b| b.settings.iter().map(|s| s.name.as_str()).collect())
                        .unwrap_or_default();
                    for k in values.keys() {
                        if roles.contains(k.as_str()) {
                            fail(format!("values {k}, a role: a setting never hides content"));
                        } else if !settings.contains(k.as_str())
                            && !base_settings.contains(k.as_str())
                        {
                            fail(format!(
                                "values {k}, which is neither a setting nor a design setting of its base"
                            ));
                        }
                    }
                }
            }
            match (&design.layout_type, contract.level) {
                (Some(t), Level::Slide) if SlideLayoutType::from_token(t).is_none() => fail(
                    format!("its layout type {t} is no ST_SlideLayoutType token"),
                ),
                (Some(_), Level::Block) => {
                    fail("a block's design names a slide layout type".into())
                }
                _ => {}
            }
            for r in &design.renders {
                match contract.roles.iter().find(|x| x.name == *r) {
                    None => fail(format!("renders {r}, which is no role")),
                    Some(x) if x.required => {
                        fail(format!("renders {r}, a required role every design draws"))
                    }
                    Some(_) => {}
                }
            }
            // A chart role counts its series.
            for (path, count) in &design.limits {
                match role_at(&contract.roles, path) {
                    Some(r) if matches!(r.kind, RoleKind::List | RoleKind::Chart) => {
                        if r.max.is_some_and(|m| *count > m) {
                            fail(format!("raises {path}'s most count above the contract's"));
                        }
                        if r.min.is_some_and(|m| *count < m) {
                            fail(format!("lowers {path}'s most count under its least"));
                        }
                    }
                    _ => fail(format!("limits {path}, which is no list or chart role")),
                }
            }
            for s in &design.settings {
                if roles.contains(s.name.as_str())
                    || settings.contains(s.name.as_str())
                    || s.name == "design"
                {
                    fail(format!(
                        "design setting {} takes the name of a role or a setting",
                        s.name
                    ));
                }
                if let Some(other) = design_settings.insert(s.name.as_str(), s)
                    && other != s
                {
                    fail(format!(
                        "design setting {} differs from another design's of the same name",
                        s.name
                    ));
                }
            }
        }
    }
}

fn check_contract(
    c: &Component,
    contract: &ContractFile,
    file: &str,
    components: &[Component],
    findings: &mut Vec<Finding>,
) {
    let mut local = Vec::new();
    let mut fail = |message: String| {
        local.push(Finding {
            check: "contract-invalid",
            file: file.into(),
            message,
            expected: Vec::new(),
        })
    };
    if contract.id != c.folder {
        fail(format!("names {}, its folder {}", contract.id, c.folder));
    }
    if contract.summary.is_empty() || contract.keywords.is_empty() {
        fail("has no summary or no keywords".into());
    }
    if contract.also == Some(contract.gallery) {
        fail("its second gallery category is its first".into());
    }
    if ROOTS
        .iter()
        .any(|(r, level)| *r == c.root && *level != contract.level)
    {
        fail(format!(
            "is a {} contract in {}/",
            contract.level.as_str(),
            c.root
        ));
    }
    if contract.level == Level::Slide && contract.placeholders.is_none() {
        fail("a slide pattern names no placeholders".into());
    }
    if let Some(p) = &contract.placeholders {
        for t in p.fills.iter().chain(p.area.as_ref().map(|(t, _)| t)) {
            if PlaceholderType::from_token(t).is_none() {
                fail(format!(
                    "placeholder type {t} is no ST_PlaceholderType token"
                ));
            }
        }
    }
    if contract.level == Level::Slide && contract.intents.is_empty() {
        fail("a slide pattern has no pattern intent".into());
    }
    if contract.level == Level::Block
        && (!contract.intents.is_empty() || contract.placeholders.is_some())
    {
        fail("a block declares pattern intents or placeholders".into());
    }
    let mut names = BTreeSet::new();
    for name in contract
        .roles
        .iter()
        .map(|r| r.name.as_str())
        .chain(contract.settings.iter().map(|s| s.name.as_str()))
    {
        if !names.insert(name) || name == "design" {
            fail(format!(
                "two roles or settings are named {name}, or one is `design`"
            ));
        }
    }
    if contract.roles.iter().filter(|r| r.children).count() > 1 {
        fail("more than one role is written as children".into());
    }
    for m in &contract.mappings {
        let Some(target) = components.iter().find(|k| k.contract().id == m.target) else {
            fail(format!("maps to {}, which is no component", m.target));
            continue;
        };
        for (from, to) in &m.pairs {
            if role_at(&contract.roles, from).is_none() {
                fail(format!("maps {from}, which is no role"));
            }
            if role_at(&target.contract().roles, to).is_none() {
                fail(format!("maps to {}'s {to}, which is no role", m.target));
            }
        }
        for (name, _) in &m.settings {
            if !target.contract().settings.iter().any(|s| s.name == *name) {
                fail(format!("writes {}'s {name}, which is no setting", m.target));
            }
        }
        for required in target
            .contract()
            .settings
            .iter()
            .filter(|s| s.group == Some(GroupName::Required))
        {
            let carried = contract
                .settings
                .iter()
                .any(|s| s.name == required.name && s.group == Some(GroupName::Required));
            if !carried && !m.settings.iter().any(|(name, _)| *name == required.name) {
                fail(format!(
                    "maps to {}, which requires {} that no setting of this contract carries and the mapping writes no value for",
                    m.target, required.name
                ));
            }
        }
    }
    findings.append(&mut local);
    for role in &contract.roles {
        check_role(role, false, file, components, findings);
    }
}

/// The literal tokens a type lists.
fn literals(ty: &TypeFile) -> Vec<&str> {
    match ty {
        TypeFile::Literals { literals } => literals.iter().map(String::as_str).collect(),
        TypeFile::Union { union } => union.iter().flat_map(literals).collect(),
        _ => Vec::new(),
    }
}

/// A token as a part of a Fluent identifier: a letter, digit, `-` or `_` as it is, any other
/// character as `_<hex>_`.
fn ident(token: &str) -> String {
    token
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_string()
            } else {
                format!("_{:x}_", u32::from(c))
            }
        })
        .collect()
}

/// The messages a component's strings hold, by id, with the attributes each one has.
fn expected_messages(c: &Component) -> BTreeMap<String, BTreeSet<&'static str>> {
    let contract = c.contract();
    let mut out: BTreeMap<String, BTreeSet<&'static str>> = BTreeMap::new();
    out.insert("component".into(), ["description", "keywords"].into());
    for v in &c.contracts {
        out.insert(format!("version-{}", v.version), BTreeSet::new());
    }
    fn roles(prefix: &str, list: &[RoleFile], out: &mut BTreeMap<String, BTreeSet<&'static str>>) {
        for r in list.iter().filter(|r| !r.name.is_empty()) {
            let path = format!("{prefix}{}", r.name);
            out.insert(format!("role-{path}"), ["description", "sample"].into());
            roles(&format!("{path}-"), &r.items, out);
        }
    }
    roles("", &contract.roles, &mut out);
    for s in &contract.settings {
        out.insert(format!("setting-{}", s.name), BTreeSet::new());
    }
    let mut tokens: Vec<(&str, &TypeFile)> = contract
        .roles
        .iter()
        .filter_map(|r| r.ty.as_ref().map(|t| (r.name.as_str(), t)))
        .chain(contract.settings.iter().map(|s| (s.name.as_str(), &s.ty)))
        .collect();
    for (id, list) in &c.designs {
        out.insert(format!("design-{id}"), ["description"].into());
        for d in list {
            out.insert(
                format!("design-{id}-version-{}", d.version),
                BTreeSet::new(),
            );
        }
        if let Some(d) = list.last() {
            for s in &d.settings {
                out.insert(format!("design-{id}-setting-{}", s.name), BTreeSet::new());
                tokens.push((s.name.as_str(), &s.ty));
            }
        }
    }
    for (prop, ty) in tokens {
        for t in literals(ty) {
            out.insert(format!("value-{prop}-{}", ident(t)), BTreeSet::new());
        }
    }
    for m in contract.mappings.iter().filter(|m| m.warns) {
        out.insert(format!("mapping-{}", m.target), BTreeSet::new());
    }
    out
}

fn check_strings(c: &Component, locales: &[String], findings: &mut Vec<Finding>) {
    let expected = expected_messages(c);
    for locale in locales {
        let Some(text) = c.strings.get(locale) else {
            continue;
        };
        let file = format!("{}/{}/strings/{locale}.ftl", c.root, c.folder);
        check_text(&file, locale, text, &expected, findings);
    }
}

/// What the Fluent text `text` of `locale`, the file `file`, breaks against the messages
/// `expected` names with their attributes: each is a `library-text-missing` finding naming
/// the language and the message.
fn check_text(
    file: &str,
    locale: &str,
    text: &str,
    expected: &BTreeMap<String, BTreeSet<&'static str>>,
    findings: &mut Vec<Finding>,
) {
    // The finding names the language and the message it is about; a syntax error has no
    // message to name.
    let mut fail = |message: String, key: &str| {
        let mut expected = vec![locale.to_string()];
        expected.extend((!key.is_empty()).then(|| key.to_string()));
        findings.push(Finding {
            check: "library-text-missing",
            file: file.to_string(),
            message,
            expected,
        })
    };
    let resource = match fluent_syntax::parser::parse(text) {
        Ok(r) => r,
        Err((_, errors)) => {
            for e in errors {
                fail(
                    format!("Fluent syntax at bytes {:?}: {:?}", e.pos, e.kind),
                    "",
                );
            }
            return;
        }
    };
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for entry in &resource.body {
        match entry {
            ast::Entry::Message(m) => {
                let attrs = m.attributes.iter().map(|a| a.id.name.to_string()).collect();
                if found.insert(m.id.name.to_string(), attrs).is_some() {
                    fail(format!("message {} is written twice", m.id.name), m.id.name);
                }
                if m.value.is_none() {
                    fail(format!("message {} has no value", m.id.name), m.id.name);
                }
            }
            ast::Entry::Term(t) => fail(
                format!("term -{} is not a message the package declares", t.id.name),
                &format!("-{}", t.id.name),
            ),
            _ => {}
        }
    }
    for (id, attrs) in expected {
        match found.get(id) {
            None => fail(format!("message {id} is missing"), id),
            Some(have) => {
                for a in attrs {
                    if !have.contains(*a) {
                        fail(format!("message {id} has no .{a}"), id);
                    }
                }
                for a in have {
                    if !attrs.contains(a.as_str()) {
                        fail(
                            format!("message {id} has .{a}, which its record does not name"),
                            id,
                        );
                    }
                }
            }
        }
    }
    for id in found.keys() {
        if !expected.contains_key(id) {
            fail(format!("message {id} names nothing of the component"), id);
        }
    }
}

/// What a kit's screen text breaks (`docs/design/component-model.md`, 「키트」): every language
/// the kit states holds `kit` and each design's `design-<component>-<design>`, each with its
/// `.description`, and no other message, in Fluent's syntax. Each is a `library-text-missing`
/// finding at the file from the kit folder.
pub fn kit_strings(kit: &Kit) -> Vec<Finding> {
    let mut out = Vec::new();
    let Some(record) = &kit.record else {
        return out;
    };
    let mut expected: BTreeMap<String, BTreeSet<&'static str>> = BTreeMap::new();
    expected.insert("kit".into(), ["description"].into());
    for d in kit.designs.values() {
        expected.insert(
            format!("design-{}-{}", d.component, d.id),
            ["description"].into(),
        );
    }
    let current = kit.current();
    for locale in &record.locales {
        let file = format!("strings/{locale}.ftl");
        match current
            .get(file.as_str())
            .and_then(|b| std::str::from_utf8(b).ok())
        {
            Some(text) => check_text(&file, locale, text, &expected, &mut out),
            None => out.push(Finding {
                check: "library-text-missing",
                file: file.clone(),
                message: format!("{file} is missing"),
                expected: vec![locale.clone()],
            }),
        }
    }
    out
}

fn check_aliases(
    aliases: &BTreeMap<String, String>,
    components: &[Component],
    findings: &mut Vec<Finding>,
) {
    for (tag, target) in aliases {
        let mut fail = |message: String| {
            findings.push(Finding {
                check: "design-invalid",
                file: "package.json".into(),
                message,
                expected: Vec::new(),
            })
        };
        let Some((component, design)) = target.split_once('/') else {
            fail(format!(
                "alias {tag} names {target}, not <component>/<design>"
            ));
            continue;
        };
        match components.iter().find(|c| c.contract().id == component) {
            None => fail(format!(
                "alias {tag} names {component}, which is no component"
            )),
            Some(c) if c.design(design).is_none() => fail(format!(
                "alias {tag} names {design}, which is no design of {component}"
            )),
            Some(_) => {}
        }
        if components.iter().any(|c| c.contract().id == *tag) {
            fail(format!("alias {tag} is a component's own tag"));
        }
    }
}

/// `TextBox` -> `TEXT_BOX`.
pub fn const_name(id: &str) -> String {
    let mut out = String::new();
    let mut previous_lower = false;
    for c in id.chars() {
        if c.is_uppercase() && previous_lower {
            out.push('_');
        }
        previous_lower = c.is_lowercase() || c.is_ascii_digit();
        out.extend(c.to_uppercase());
    }
    out
}

fn ts_expr(ty: &TypeFile) -> String {
    match ty {
        TypeFile::Name(n) => format!("TsType::Name({n:?})"),
        TypeFile::Literals { literals } => format!("TsType::Literals(&{literals:?})"),
        TypeFile::Array { array } => format!("TsType::Array(&{})", ts_expr(array)),
        TypeFile::Union { union } => format!(
            "TsType::Union(&[{}])",
            union.iter().map(ts_expr).collect::<Vec<_>>().join(", ")
        ),
        TypeFile::Object { object } => format!(
            "TsType::Object(&[{}])",
            object
                .iter()
                .map(|f| format!(
                    "ObjectField {{ name: {:?}, optional: {}, ty: {} }}",
                    f.name,
                    f.optional,
                    ts_expr(&f.ty)
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        TypeFile::Residue { residue } => format!("TsType::Residue({residue:?})"),
    }
}

fn unit_expr(u: UnitName) -> &'static str {
    match u {
        UnitName::Length => "Unit::Length",
        UnitName::FontSize => "Unit::FontSize",
        UnitName::Percent => "Unit::Percent",
        UnitName::Angle => "Unit::Angle",
        UnitName::Seconds => "Unit::Seconds",
        UnitName::Count => "Unit::Count",
    }
}

fn deck_expr(d: DeckName) -> &'static str {
    match d {
        DeckName::LayoutId => "DeckValues::LayoutId",
        DeckName::PlaceholderType => "DeckValues::PlaceholderType",
        DeckName::PlaceholderIdx => "DeckValues::PlaceholderIdx",
        DeckName::ShapeKey => "DeckValues::ShapeKey",
        DeckName::SlideKey => "DeckValues::SlideKey",
        DeckName::ThemeColor => "DeckValues::ThemeColor",
        DeckName::FontName => "DeckValues::FontName",
    }
}

fn f64_expr(v: Option<f64>) -> String {
    match v {
        Some(v) if v.fract() == 0.0 => format!("Some({v:.1})"),
        Some(v) => format!("Some({v})"),
        None => "None".into(),
    }
}

#[allow(clippy::too_many_arguments)]
fn prop_expr(
    name: &str,
    ty: &TypeFile,
    group: &str,
    unit: Option<UnitName>,
    range: Option<RangeFile>,
    default: Option<&Value>,
    deck: Option<DeckName>,
    description: &str,
) -> String {
    let mut out = format!(
        "PropMeta::new({name:?}, {}, PropGroup::{group}, {description:?})",
        ts_expr(ty)
    );
    if let Some(u) = unit {
        let _ = write!(out, ".unit({})", unit_expr(u));
    }
    if let Some(r) = range {
        let _ = write!(out, ".range({}, {})", f64_expr(r.min), f64_expr(r.max));
    }
    if let Some(d) = default {
        let _ = write!(out, ".default({:?})", d.to_string());
    }
    if let Some(d) = deck {
        let _ = write!(out, ".deck({})", deck_expr(d));
    }
    out
}

fn setting_expr(s: &PropFile) -> String {
    let group = match s.group {
        Some(GroupName::Required) => "Required",
        Some(GroupName::Advanced) => "Advanced",
        Some(GroupName::Common) | None => "Common",
    };
    prop_expr(
        &s.name,
        &s.ty,
        group,
        s.unit,
        s.range,
        s.default.as_ref(),
        s.deck,
        &s.description,
    )
}

/// The prop a role is written in.
fn role_prop_expr(r: &RoleFile) -> String {
    let ty =
        r.ty.clone()
            .unwrap_or_else(|| TypeFile::Name(String::new()));
    let group = if r.required { "Required" } else { "Common" };
    prop_expr(
        &r.name,
        &ty,
        group,
        r.unit,
        r.range,
        r.default.as_ref(),
        r.deck,
        &r.description,
    )
}

fn role_expr(r: &RoleFile) -> String {
    let prop = role_prop_expr(r);
    let opt = |v: Option<u32>| match v {
        Some(v) => format!("Some({v})"),
        None => "None".into(),
    };
    format!(
        "RoleMeta {{ name: {:?}, kind: RoleKind::{:?}, required: {}, children: {}, items: &[{}], min: {}, max: {}, levels: {}, accepts: &{:?}, chars: {}, prop: {prop} }}",
        r.name,
        r.kind,
        r.required,
        r.children,
        r.items.iter().map(role_expr).collect::<Vec<_>>().join(", "),
        opt(r.min),
        opt(r.max),
        opt(r.levels),
        r.accepts,
        opt(r.chars),
    )
}

fn contract_expr(c: &ContractFile) -> String {
    let opt_str = |v: &Option<String>| match v {
        Some(v) => format!("Some({v:?})"),
        None => "None".into(),
    };
    let placeholders = match &c.placeholders {
        Some(p) => format!(
            "Some(Placeholders {{ fills: &{:?}, area: {} }})",
            p.fills,
            match &p.area {
                Some((t, i)) => format!("Some(({t:?}, {i}))"),
                None => "None".into(),
            }
        ),
        None => "None".into(),
    };
    format!(
        "ComponentContract {{\n    id: {:?},\n    level: Level::{:?},\n    version: {},\n    label: {},\n    summary: {:?},\n    gallery: Gallery::{:?},\n    also: {},\n    relations: &[{}],\n    intents: &[{}],\n    keywords: &{:?},\n    roles: &[\n{}    ],\n    settings: &[\n{}    ],\n    insert: {},\n    placeholders: {placeholders},\n    default_design: {:?},\n    mappings: &[{}],\n    changes: {},\n}}",
        c.id,
        c.level,
        c.version,
        opt_str(&c.label),
        c.summary,
        c.gallery,
        match c.also {
            Some(g) => format!("Some(Gallery::{g:?})"),
            None => "None".into(),
        },
        c.relations
            .iter()
            .map(|r| format!("Relation::{r:?}"))
            .collect::<Vec<_>>()
            .join(", "),
        c.intents
            .iter()
            .map(|i| format!("PatternIntent::{i:?}"))
            .collect::<Vec<_>>()
            .join(", "),
        c.keywords,
        c.roles
            .iter()
            .map(|r| format!("        {},\n", role_expr(r)))
            .collect::<String>(),
        c.settings
            .iter()
            .map(|s| format!("        {},\n", setting_expr(s)))
            .collect::<String>(),
        insert_expr(&c.insert.clone().unwrap_or_default()),
        c.default_design,
        c.mappings
            .iter()
            .map(|m| format!(
                "RoleMapping {{ target: {:?}, pairs: &{:?}, warns: {}, settings: &{:?} }}",
                m.target, m.pairs, m.warns, m.settings
            ))
            .collect::<Vec<_>>()
            .join(", "),
        changes_expr(&c.changes),
    )
}

/// What a contract states of an insert as the table writes it.
fn insert_expr(i: &InsertFile) -> String {
    let size = |v: &Option<String>| match v {
        Some(v) => format!("Some({v:?})"),
        None => "None".into(),
    };
    format!(
        "InsertMeta {{ width: {}, height: {}, settings: &[{}] }}",
        size(&i.width),
        size(&i.height),
        i.settings
            .iter()
            .map(|(name, value)| format!("({name:?}, {:?})", value.to_string()))
            .collect::<Vec<_>>()
            .join(", "),
    )
}

/// A record's `changes` as the table writes it.
fn changes_expr(changes: &Option<ChangesFile>) -> String {
    let Some(c) = changes else {
        return "None".into();
    };
    format!(
        "Some(Changes {{ summary: {:?}, renames: &[{}], removed: &{:?}, values: &[{}] }})",
        c.summary,
        c.renames
            .iter()
            .map(|r| format!("({:?}, {:?})", r.from, r.to))
            .collect::<Vec<_>>()
            .join(", "),
        c.removed,
        c.values
            .iter()
            .map(|v| format!(
                "ValueMap {{ prop: {:?}, from: {:?}, to: {:?} }}",
                v.prop,
                v.from.to_string(),
                v.to.to_string()
            ))
            .collect::<Vec<_>>()
            .join(", "),
    )
}

fn design_expr(c: &Component, d: &DesignFile) -> String {
    let form = match &d.form {
        FormFile::Tree(_) => format!(
            "DesignForm::Tree {{ module: {:?} }}",
            c.specifier(d).unwrap_or_default()
        ),
        FormFile::Native(n) => format!("DesignForm::Native {{ expansion: {n:?} }}"),
        FormFile::Values { base, values } => format!(
            "DesignForm::Values {{ base: {base:?}, values: &[{}] }}",
            values
                .iter()
                .map(|(k, v)| format!("({k:?}, {:?})", v.to_string()))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    };
    // A values design takes its base's renders, limits and settings.
    let tree = c.tree_of(d).unwrap_or(d);
    format!(
        "DesignMeta {{\n    component: {:?},\n    id: {:?},\n    version: {},\n    label: {},\n    form: {form},\n    requires_contract: {},\n    renders: &{:?},\n    limits: &[{}],\n    settings: &[\n{}    ],\n    layout_type: {},\n    changes: {},\n}}",
        d.component,
        d.id,
        d.version,
        match &d.label {
            Some(l) => format!("Some({l:?})"),
            None => "None".into(),
        },
        d.requires_contract,
        tree.renders,
        tree.limits
            .iter()
            .map(|(k, v)| format!("({k:?}, {v})"))
            .collect::<Vec<_>>()
            .join(", "),
        tree.settings
            .iter()
            .map(|s| format!("        {},\n", setting_expr(s)))
            .collect::<String>(),
        match &d.layout_type {
            Some(l) => format!("Some({l:?})"),
            None => "None".into(),
        },
        changes_expr(&d.changes),
    )
}

/// The props a tag declares: the roles written as props, the settings, then, for a component
/// tag, `design` and every design's settings, or, for an alias, its design's.
fn tag_props(c: &Component, design: Option<&str>) -> Vec<String> {
    let contract = c.contract();
    let mut out: Vec<String> = contract
        .roles
        .iter()
        .filter(|r| !r.children)
        .map(role_prop_expr)
        .collect();
    out.extend(contract.settings.iter().map(setting_expr));
    let mut seen = BTreeSet::new();
    let designs: Vec<&DesignFile> = match design {
        Some(id) => c.design(id).into_iter().collect(),
        None => {
            let ids: Vec<String> = c.designs.keys().cloned().collect();
            let mut list = vec![c.design(&contract.default_design)];
            list.extend(
                ids.iter()
                    .filter(|i| **i != contract.default_design)
                    .map(|i| c.design(i)),
            );
            out.push(prop_expr(
                "design",
                &TypeFile::Literals {
                    literals: std::iter::once(contract.default_design.clone())
                        .chain(ids.into_iter().filter(|i| *i != contract.default_design))
                        .collect(),
                },
                "Common",
                None,
                None,
                Some(&Value::String(contract.default_design.clone())),
                None,
                "The design that draws the content; the contract's default design when absent.",
            ));
            list.into_iter().flatten().collect()
        }
    };
    for d in designs {
        let tree = c.tree_of(d).unwrap_or(d);
        for s in &tree.settings {
            if seen.insert(s.name.clone()) {
                out.push(setting_expr(s));
            }
        }
    }
    out
}

fn emit(package: &PackageSettings, components: &[Component]) -> String {
    let mut out = String::from(
        "// Generated by typeslides-registry from packages/library (cargo run -p typeslides-registry --example generate). Do not edit.\n\
         //! The library's contracts, designs, aliases and strings, as `packages/library` declares them.\n\n\
         use crate::contract::{Alias, Changes, ComponentContract, DesignForm, DesignMeta, Gallery, InsertMeta, Level, Locales, Placeholders, RoleKind, RoleMapping, RoleMeta, Strings, ValueMap};\n\
         use crate::meta::{DeckValues, ObjectField, PropGroup, PropMeta, TsType, Unit};\n\
         use crate::plan::{PatternIntent, Relation};\n\n",
    );
    let _ = writeln!(
        out,
        "pub(crate) const LOCALES: Locales = Locales {{ source: {:?}, all: &{:?} }};\n",
        package.source_locale, package.locales
    );
    let mut all_contracts = Vec::new();
    for c in components {
        let name = const_name(&c.contract().id);
        for contract in &c.contracts {
            let cname = if contract.version == c.contract().version {
                name.clone()
            } else {
                format!("{name}_V{}", contract.version)
            };
            let _ = writeln!(
                out,
                "pub(crate) const {cname}: ComponentContract = {};\n",
                contract_expr(contract)
            );
            all_contracts.push(cname);
        }
    }
    let _ = writeln!(
        out,
        "/// Every contract, every published version, by component and version.\npub(crate) const CONTRACTS: &[ComponentContract] = &[{}];\n",
        all_contracts.join(", ")
    );
    out.push_str("/// Every design, every published version, by component, design and version.\npub(crate) const DESIGNS: &[DesignMeta] = &[\n");
    for c in components {
        for list in c.designs.values() {
            for d in list {
                let _ = writeln!(out, "{},", design_expr(c, d));
            }
        }
    }
    out.push_str("];\n\n");
    out.push_str("/// The TSX source of every tree design's module, by specifier.\npub(crate) const MODULES: &[(&str, &str)] = &[\n");
    for c in components {
        for list in c.designs.values() {
            for d in list {
                if let (Some(specifier), Some(file)) = (c.specifier(d), c.module_file(d)) {
                    let _ = writeln!(
                        out,
                        "    ({specifier:?}, include_str!(\"../../../../packages/library/{}/{}/designs/{file}\")),",
                        c.root, c.folder
                    );
                }
            }
        }
    }
    out.push_str("];\n\n");
    out.push_str("/// The alias tags: each one component and one design.\npub(crate) const ALIASES: &[Alias] = &[\n");
    for (tag, target) in &package.aliases {
        if let Some((component, design)) = target.split_once('/') {
            let _ = writeln!(
                out,
                "    Alias {{ tag: {tag:?}, component: {component:?}, design: {design:?} }},"
            );
        }
    }
    out.push_str("];\n\n");
    for c in components {
        let id = &c.contract().id;
        let _ = writeln!(
            out,
            "/// The props `<{id}>` declares.\npub(crate) const {}_PROPS: &[PropMeta] = &[\n{}];\n",
            const_name(id),
            tag_props(c, None)
                .iter()
                .map(|p| format!("    {p},\n"))
                .collect::<String>()
        );
    }
    for (tag, target) in &package.aliases {
        if let Some((component, design)) = target.split_once('/')
            && let Some(c) = components.iter().find(|c| c.contract().id == component)
        {
            let _ = writeln!(
                out,
                "/// The props the alias `<{tag}>` declares: {component} drawn as {design}.\npub(crate) const {}_PROPS: &[PropMeta] = &[\n{}];\n",
                const_name(tag),
                tag_props(c, Some(design))
                    .iter()
                    .map(|p| format!("    {p},\n"))
                    .collect::<String>()
            );
        }
    }
    out.push_str("/// Every component's strings, by component and locale.\npub(crate) const STRINGS: &[Strings] = &[\n");
    for c in components {
        for (locale, text) in &c.strings {
            let _ = writeln!(
                out,
                "    Strings {{ component: {:?}, locale: {locale:?}, ftl: {text:?} }},",
                c.contract().id
            );
        }
    }
    out.push_str("];\n");
    out
}
