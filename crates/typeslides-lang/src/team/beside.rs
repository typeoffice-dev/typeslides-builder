//! What a team library offers a deck (`docs/design/component-model.md`, 「공용 컴포넌트와 문서
//! 컴포넌트」): its items at their newest versions, read as a deck that took every one of them
//! would hold them, and the copy of one beside the files of a deck that holds none, which a
//! preview draws and the edit that uses it writes.
//!
//! The library's files are written by others. An item whose records break a rule is offered
//! nowhere, and whether its designs draw is told by the checks of a deck's own designs
//! ([`team_item_checks`]) on a deck of the caller's.

use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_author::edit::exports;
use typecore_doc::Files;
use typecore_lang::QueryError;
use typecore_lang::ast::ops::failed;
use typecore_model::assets::DocumentFiles;
use typeslides_doc::{CONFIG, Diagnostic};
use typeslides_registry::Registry;
use typeslides_registry::contract::{DeckComponents, FOLDER, INDEX};
use typeslides_registry::pins;

use super::{TeamComponent, TeamFile, constant, copied, published, team_copy_edits, team_file};
use crate::beside::Beside;
use crate::deck_designs::deck_design_diagnostics;
use crate::designs::{name_taken, needs_component_update, takes_name};
use crate::previews::SampleDeck;

/// The items a team library offers.
#[derive(Debug, Clone)]
pub struct TeamOffers {
    library: String,
    files: Files,
    components: Arc<DeckComponents>,
    items: BTreeMap<String, u32>,
}

/// The newest version of each item of a library whose published versions are `published`, by the
/// name its pin has: a component, or a design made for a component of `registry`.
fn newest(registry: &Registry, published: &[TeamComponent]) -> BTreeMap<String, u32> {
    let mut items = BTreeMap::new();
    for of in published {
        if let Some(version) = of.versions.last() {
            items.insert(pins::contract_key(&of.component), *version);
        } else if registry.contract(&of.component).is_some() {
            for (design, versions) in &of.designs {
                if let Some(version) = versions.last() {
                    items.insert(pins::design_key(&of.component, design), *version);
                }
            }
        }
    }
    items
}

/// The files of the newest version of an item, among the paths gone through so far.
#[derive(Default)]
struct NewestFiles<'a> {
    version: u32,
    files: Vec<&'a str>,
}

/// Which of `paths`, the files a library's folder holds, [`TeamOffers::read`] needs, in their
/// order: those of the newest version of each item, and the texts of its components. A library
/// keeps every version it published, and the ones before are read by the decks that hold them.
pub fn offered_files<'a>(paths: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let mut newest: BTreeMap<(&str, Option<String>), NewestFiles<'a>> = BTreeMap::new();
    let mut texts: Vec<(&str, &'a str)> = Vec::new();
    for path in paths {
        let (component, design, version) = match team_file(path) {
            Some((component, TeamFile::Contract(Some(version)))) => (component, None, version),
            Some((component, TeamFile::Design(id, Some(version), _))) => {
                (component, Some(id), version)
            }
            Some((component, TeamFile::Strings(_))) => {
                texts.push((component, path));
                continue;
            }
            Some((_, TeamFile::Contract(None) | TeamFile::Design(_, None, _))) | None => continue,
        };
        let held = newest.entry((component, design)).or_default();
        if version > held.version {
            *held = NewestFiles {
                version,
                files: Vec::new(),
            };
        }
        if version == held.version {
            held.files.push(path);
        }
    }
    texts.retain(|(component, _)| newest.contains_key(&(*component, None)));
    let versions = newest.into_values().flat_map(|held| held.files);
    let mut out: Vec<&str> = versions
        .chain(texts.into_iter().map(|(_, path)| path))
        .collect();
    out.sort_unstable();
    out
}

impl TeamOffers {
    /// What the team library `library`, whose files are `files`, offers. Only its published
    /// versions are read; an item whose newest one a deck cannot copy, or whose records break a
    /// rule of a deck's own, is left out.
    #[must_use]
    pub fn read(registry: &Registry, library: String, files: Files) -> TeamOffers {
        let mut items = newest(registry, &published(&files));
        let mut held: BTreeMap<String, Files> = BTreeMap::new();
        items.retain(|item, version| {
            let Ok(copy) = copied(&library, &files, item, *version) else {
                return false;
            };
            let of = copy.files.into_iter();
            held.insert(
                item.clone(),
                of.map(|(path, text)| (path, text.into_bytes())).collect(),
            );
            true
        });
        let of_files = |held: &BTreeMap<String, Files>| {
            let all = held.values().flatten();
            let all: Files = all.map(|(p, b)| (p.clone(), b.clone())).collect();
            DeckComponents::of_files(registry, &all)
        };
        let mut components = of_files(&held);
        let broken: Vec<&str> = components
            .findings()
            .iter()
            .filter(|found| found.is_error())
            .filter_map(|found| Some(found.source.as_ref()?.file.as_str()))
            .collect();
        let before = items.len();
        items.retain(|item, _| {
            let folder = item.split('/').next().unwrap_or_default();
            let folder = format!("{FOLDER}/{folder}");
            !broken.iter().any(|file| {
                *file == folder || held.get(item).is_some_and(|of| of.contains_key(*file))
            })
        });
        if items.len() < before {
            held.retain(|item, _| items.contains_key(item));
            components = of_files(&held);
        }
        TeamOffers {
            library,
            files,
            components,
            items,
        }
    }

    /// The library's name, as a deck pins it.
    #[must_use]
    pub fn library(&self) -> &str {
        &self.library
    }

    /// The files it was read from.
    #[must_use]
    pub fn files(&self) -> &Files {
        &self.files
    }

    /// The components a deck that took every item would declare.
    #[must_use]
    pub fn components(&self) -> &Arc<DeckComponents> {
        &self.components
    }

    /// The version of each item, by the name its pin has: `<component>`, or
    /// `<component>/<design>` for a design made for a library component.
    #[must_use]
    pub fn items(&self) -> &BTreeMap<String, u32> {
        &self.items
    }
}

/// The deck's files with the copies laid beside them so far.
struct Laid<'f> {
    files: &'f dyn DocumentFiles,
    /// The deck's index of its components and its config as the copies leave them: what a copy
    /// reads of the deck.
    held: Files,
    /// What the copies write.
    own: Files,
}

impl<'f> Laid<'f> {
    fn over(files: &'f dyn DocumentFiles) -> Result<Self, QueryError> {
        let mut held = Files::new();
        for path in [INDEX, CONFIG] {
            if files.contains(path) {
                let bytes = files.read(path);
                let bytes = bytes.map_err(|e| QueryError::edit(e.to_string()))?;
                held.insert(path.to_owned(), bytes.to_vec());
            }
        }
        Ok(Laid {
            files,
            held,
            own: Files::new(),
        })
    }

    /// Refuses `item` where the deck has a component or a design of its name, whatever the case
    /// of its letters: its files would stand in one folder on a disk that tells them not apart.
    fn is_free(&self, item: &str) -> Result<(), QueryError> {
        let taken = match item.split_once('/') {
            Some((component, design)) => {
                let path = format!("{FOLDER}/{component}/designs/{design}.").to_lowercase();
                let of_it = |held: &str| {
                    let ending = held.strip_prefix(&path);
                    ending.is_some_and(|ending| matches!(ending, "json" | "tsx"))
                };
                self.any_path(of_it)
            }
            None => {
                let folder = format!("{FOLDER}/{item}/").to_lowercase();
                self.any_path(|held| held.starts_with(&folder)) || self.exports_other(item)?
            }
        };
        match taken {
            true => Err(name_taken(item)),
            false => Ok(()),
        }
    }

    /// Whether `is` holds of the path of a file in the deck's components, in lower case.
    fn any_path(&self, is: impl Fn(&str) -> bool) -> bool {
        let folder = format!("{FOLDER}/");
        let mut paths = self.files.paths_under(&folder);
        paths.any(|path| is(&path.to_lowercase()))
    }

    /// Whether the deck's index of its components exports `component` as something else than the
    /// tag a copy names there.
    fn exports_other(&self, component: &str) -> Result<bool, QueryError> {
        let Some(bytes) = self.held.get(INDEX) else {
            return Ok(false);
        };
        let index = String::from_utf8_lossy(bytes);
        let constant = constant(component);
        if index.lines().any(|line| line.trim() == constant.trim()) {
            return Ok(false);
        }
        exports(INDEX, &index, component).map_err(failed)
    }

    /// Lays the copy of version `version` of `item` of `offers` beside the files.
    fn take(&mut self, offers: &TeamOffers, item: &str, version: u32) -> Result<(), QueryError> {
        self.is_free(item)?;
        let copy = team_copy_edits(&self.held, &offers.library, &offers.files, item, version)?;
        for edit in copy.edits {
            let bytes = edit.text.into_bytes();
            if matches!(&*edit.file, INDEX | CONFIG) {
                self.held.insert(edit.file.clone(), bytes.clone());
            }
            self.own.insert(edit.file, bytes);
        }
        Ok(())
    }
}

/// The deck's files with the copy of `item` of `offers`, its newest version, and the pins of it
/// laid over them: what a design of an item the deck did not take is previewed, inserted and
/// swapped in with. An edit that uses the design writes [`Beside::own`] too.
///
/// A library component the team made designs for is no item; named as one, it stands for every
/// design of those the deck can take, which is what a call of it can be drawn through.
///
/// # Errors
///
/// An item the library does not offer; `name-taken` for one of a name the deck has already, its
/// own copy of the item too, which is not written over; `design-needs-contract` for a design that
/// takes a newer version of its component than the deck builds with; an index of the deck's
/// components and a config that do not read.
pub fn beside_team<'f>(
    files: &'f dyn DocumentFiles,
    offers: &TeamOffers,
    item: &str,
) -> Result<Beside<'f>, QueryError> {
    let mut laid = Laid::over(files)?;
    if let Some(version) = offers.items.get(item) {
        laid.take(offers, item, *version)?;
        return Ok(Beside::new(files, laid.own));
    }
    let prefix = pins::design_key(item, "");
    let mut offered = false;
    for (design, version) in &offers.items {
        if !design.starts_with(&prefix) {
            continue;
        }
        offered = true;
        match laid.take(offers, design, *version) {
            Err(e) if !takes_name(&e) && !needs_component_update(&e) => return Err(e),
            Err(_) | Ok(()) => {}
        }
    }
    match offered {
        true => Ok(Beside::new(files, laid.own)),
        false => Err(QueryError::edit(format!(
            "{} offers no {item}",
            offers.library
        ))),
    }
}

/// What the checks of a deck's own design find of each design of `item` of `offers`, by design
/// id, in a deck that is `deck` with the item taken: a gallery offers none with an error. A
/// design that does not end or takes more than an evaluation may is one of these.
///
/// # Errors
///
/// What keeps `deck` from taking the item ([`beside_team`]).
pub fn team_item_checks(
    registry: &Registry,
    deck: &SampleDeck<'_>,
    offers: &TeamOffers,
    item: &str,
) -> Result<Vec<(String, Vec<Diagnostic>)>, QueryError> {
    let beside = beside_team(deck.files, offers, item)?;
    let (component, designs) = match item.split_once('/') {
        Some((component, design)) => (component, vec![design.to_owned()]),
        None => {
            let folder = offers.components.get(item);
            let designs = folder.map(|folder| folder.designs.keys().cloned().collect());
            (item, designs.unwrap_or_default())
        }
    };
    let check = |design: String| {
        let found =
            deck_design_diagnostics(registry, &beside, deck.tree, deck.fonts, component, &design);
        (design, found)
    };
    Ok(designs.into_iter().map(check).collect())
}
