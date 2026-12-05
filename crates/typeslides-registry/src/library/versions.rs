//! What a deck's pins say about the library (`docs/design/deck-inputs.md`, the versions of
//! library components): the pins the library does not hold (`library-version-unknown`) and
//! the components whose contract or designs have a version newer than the deck's
//! (`library-update-available`).

use std::collections::BTreeSet;

use super::pins::{self, CONFIG, Pin, Pins};
use crate::Registry;
use typecore_registry::diagnostic::Site;
use typecore_registry::node::{Child, Node, Prop};
use typecore_registry::{Code, Diagnostic, Source};

/// The place in `config` (the text of the deck config) where `key` is written: its first
/// occurrence as a quoted key after `"library"`, or the top of the file.
fn source_of(config: Option<&str>, key: &str) -> Source {
    let mut source = Source {
        file: CONFIG.to_string(),
        line: 1,
        column: 1,
        end_line: 1,
        end_column: 1,
    };
    let Some(text) = config else {
        return source;
    };
    let after = text.find("\"library\"").unwrap_or(0);
    let quoted = format!("\"{key}\"");
    let Some(at) = text[after..].find(&quoted).map(|i| after + i) else {
        return source;
    };
    let position = |offset: usize| {
        let before = &text[..offset];
        let line = before.matches('\n').count() + 1;
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        let column = text[start..offset].encode_utf16().count() + 1;
        (line as u32, column as u32)
    };
    (source.line, source.column) = position(at);
    (source.end_line, source.end_column) = position(at + quoted.len());
    source
}

impl Registry {
    /// The pins of a deck written against the newest library: every contract and design that
    /// has a version after the first, at its newest. A new deck starts with these, so what it
    /// builds is what the library draws now.
    pub fn newest_pins(&self) -> &Pins {
        self.newest.get_or_init(|| self.make_newest_pins())
    }

    fn make_newest_pins(&self) -> Pins {
        let mut out = Pins::default();
        for contract in self.contracts() {
            if contract.version > pins::UNPINNED {
                out = out.with(
                    &pins::contract_key(contract.id),
                    Pin::Version(contract.version),
                );
            }
            for design in self.designs(contract.id) {
                if design.version > pins::UNPINNED {
                    out = out.with(
                        &pins::design_key(contract.id, design.id),
                        Pin::Version(design.version),
                    );
                }
            }
        }
        out
    }

    /// `library-version-unknown` for each pin of `pins` that names a component, design or
    /// version the library does not hold: a deck written with a newer builder pins versions
    /// this one lacks. A team component's pin is the editor's to read, not the library's.
    /// `config` is the text of the deck config, where each finding stands.
    pub fn pin_findings(&self, pins: &Pins, config: Option<&str>) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        for (key, pin) in pins.iter() {
            let Pin::Version(version) = pin else {
                continue;
            };
            let (component, design) = match key.split_once('/') {
                Some((c, d)) => (c, Some(d)),
                None => (key, None),
            };
            let finding = |message: String| {
                Diagnostic::new(Code::LibraryVersionUnknown, message)
                    .actual(version.to_string())
                    .at(Some(source_of(config, key)))
            };
            let Some(contract) = self.contract(component) else {
                out.push(finding(format!(
                    "library pins `{key}`, and the library has no component {component}"
                )));
                continue;
            };
            let newest = match design {
                None => contract.version,
                Some(d) => match self.design(component, d) {
                    Some(design) => design.version,
                    None => {
                        out.push(finding(format!(
                            "library pins `{key}`, and {component} has no design {d}"
                        )));
                        continue;
                    }
                },
            };
            if *version > newest {
                out.push(
                    finding(format!(
                        "library pins `{key}` at version {version}, and the library holds versions 1 to {newest}"
                    ))
                    .expected([newest.to_string()]),
                );
            }
        }
        out
    }

    /// `library-update-available` for each library component the deck calls whose contract,
    /// or a design it calls, has a version newer than the deck's: one at the first call of the
    /// component, its `expected` each newer version with the summary of what it changed
    /// (`<key>@<version>: <summary>`). A contract or design the deck does not pin is at
    /// version 1. `root` is the tree as written.
    pub fn update_notices(&self, root: &Node, pins: &Pins) -> Vec<Diagnostic> {
        let behind = self.contracts().any(|c| {
            c.version > pins.contract(c.id)
                || self
                    .designs(c.id)
                    .iter()
                    .any(|d| d.version > pins.design(c.id, d.id))
        });
        if !behind {
            return Vec::new();
        }
        let mut calls = Vec::new();
        self.collect_uses(root, &mut calls);
        self.update_notices_of(&calls, pins)
    }

    /// [`Registry::update_notices`] for the library calls of a tree, in tree order: where
    /// each stands, its contract and the design it names (the default design for a call
    /// that names none).
    pub(crate) fn update_notices_of<'c>(
        &self,
        calls: impl IntoIterator<Item = &'c (Site, &'static str, String)>,
        pins: &Pins,
    ) -> Vec<Diagnostic> {
        let behind = self.contracts().any(|c| {
            c.version > pins.contract(c.id)
                || self
                    .designs(c.id)
                    .iter()
                    .any(|d| d.version > pins.design(c.id, d.id))
        });
        if !behind {
            return Vec::new();
        }
        let mut used: Vec<(&Site, &'static str, BTreeSet<String>)> = Vec::new();
        for (site, contract, design) in calls {
            match used.iter_mut().find(|(_, c, _)| c == contract) {
                Some((_, _, designs)) => {
                    designs.insert(design.clone());
                }
                None => used.push((site, contract, BTreeSet::from([design.clone()]))),
            }
        }
        let mut out = Vec::new();
        for (node, component, designs) in used {
            let mut steps = Vec::new();
            let mut parts = Vec::new();
            let pinned = pins.contract(component);
            if let Some(latest) = self.contract(component).map(|c| c.version)
                && latest > pinned
            {
                parts.push(format!("contract {pinned} to {latest}"));
                for v in pinned + 1..=latest {
                    if let Some(c) = self.contract_version(component, v) {
                        steps.push(format!(
                            "{component}@{v}: {}",
                            c.changes.map_or("", |c| c.summary)
                        ));
                    }
                }
            }
            for id in &designs {
                let pinned = pins.design(component, id);
                let Some(latest) = self.design(component, id).map(|d| d.version) else {
                    continue;
                };
                if latest <= pinned {
                    continue;
                }
                parts.push(format!("design {id} {pinned} to {latest}"));
                for v in pinned + 1..=latest {
                    if let Some(d) = self.design_version(component, id, v) {
                        steps.push(format!(
                            "{component}/{id}@{v}: {}",
                            d.changes.map_or("", |c| c.summary)
                        ));
                    }
                }
            }
            if steps.is_empty() {
                continue;
            }
            out.push(
                Diagnostic::new(
                    Code::LibraryUpdateAvailable,
                    format!(
                        "{component} has newer versions than the deck pins: {}",
                        parts.join(", ")
                    ),
                )
                .expected(steps)
                .at(node.clone()),
            );
        }
        out
    }

    /// Each library call of `node`'s tree, in tree order ([`Registry::update_notices_of`]).
    fn collect_uses(&self, node: &Node, out: &mut Vec<(Site, &'static str, String)>) {
        out.extend(self.library_use(node));
        for child in &node.children {
            if let Child::Node(n) = child {
                self.collect_uses(n, out);
            }
        }
    }

    /// `node` as a library call: where it stands, its contract and the design it names.
    pub(crate) fn library_use(&self, node: &Node) -> Option<(Site, &'static str, String)> {
        let contract = self.contract_of_tag(&node.component)?;
        let design = match self.alias(&node.component) {
            Some(alias) => alias.design.to_string(),
            None => match node.props.get(crate::contract::DESIGN_PROP) {
                Some(Prop::String(s)) => s.clone(),
                _ => contract.default_design.to_string(),
            },
        };
        Some((Site::from(node), contract.id, design))
    }
}
