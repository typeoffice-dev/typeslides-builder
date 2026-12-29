//! The lints of a build that follows an edit: the modules written since the last build and the
//! children of the root its tree has otherwise read again, every other finding standing
//! ([`ModuleLints::anew`], [`LintMemo::anew`]).

use typecore_model::assets::DocumentFiles;
use typeslides_registry::anew::{ChildAnew, Swap};

use super::*;

/// What the tree lints found of the children of the root an edit wrote otherwise.
#[derive(Debug, Default)]
pub(crate) struct Relinted {
    children: Vec<ChildLints>,
    /// The runs of the last build's findings these replace: `library-first`'s and `hex-theme`'s.
    pub(crate) findings: Vec<Swap<Diagnostic>>,
}

/// What the tree lints found of one child of the root.
#[derive(Debug)]
struct ChildLints {
    /// Its place among the root's children.
    at: usize,
    /// What `library-first` found of the child itself and under each of its children, in order,
    /// where it is a slide.
    slide: Option<LintedChild>,
    /// What it found under each changed slide of a section, by place.
    slides: Vec<(usize, (ElementPath, Vec<Diagnostic>))>,
    /// What `hex-theme` found of each slide it reads again, by place.
    hex: Vec<(usize, HexRead)>,
    /// How many of the root's grandchildren `library-first` read.
    linted: u64,
}

impl ModuleLints {
    /// What the syntax lint of the modules `paths` names, written since the last build, finds
    /// now beside what it found then. `None` where every module's lint is to be gathered: a
    /// module was added or does not read, or one holds an `import-renamed` warning, which stands
    /// once for all of them.
    pub(crate) fn anew(
        &mut self,
        files: &dyn DocumentFiles,
        profiles: &Profiles,
        paths: &BTreeSet<String>,
    ) -> Option<Vec<Swap<Diagnostic>>> {
        let mut findings = Vec::new();
        for path in paths {
            if profiles.of(path) != Profile::Authored {
                continue;
            }
            let was = self.by_path.get(path)?.found.clone();
            let bytes = files.read(path).ok()?;
            let is = self.lint(path, std::str::from_utf8(&bytes).ok()?);
            if was.iter().chain(&is).any(|d| d.code == Code::ImportRenamed) {
                return None;
            }
            findings.push(Swap { was, is });
        }
        Some(findings)
    }
}

impl LintMemo {
    /// What the tree lints find of `children`, the children of a root of `count` that stand
    /// otherwise than the last build met them, beside what they found then; it changes nothing
    /// here. `build` is the number of the registry's last build of a whole tree
    /// ([`SlideMemo::builds`]). `None` where what is kept is not of that build.
    pub(crate) fn anew<'c>(
        &self,
        count: usize,
        children: impl Iterator<Item = &'c ChildAnew>,
        profiles: &Profiles,
        config: &DeckConfig,
        build: u64,
    ) -> Option<Relinted> {
        let ratio = library_first_residue(config);
        if self.build != build
            || self.profiles.as_ref() != Some(profiles)
            || self.ratio.to_bits() != ratio.to_bits()
            || self.kept.len() != count
            || self.hex.children.len() != count
        {
            return None;
        }
        // A build that follows an edit keeps every theme and every color map of the deck.
        let colors = self.hex.colors.as_ref()?;
        let registry = Registry::shared();
        let mut out = Relinted::default();
        for child in children {
            if child.same() {
                continue;
            }
            let kept = self.kept.get(child.at)?.as_ref()?;
            let mut own = Vec::new();
            library_first_own(registry, &child.now, profiles, ratio, &mut own);
            let mut slides = Vec::with_capacity(child.changed.len());
            for &(place, _) in &child.changed {
                let grandchild = child.child(place)?;
                let mut found = Vec::new();
                library_first(registry, grandchild, profiles, ratio, &mut found);
                slides.push((place, (grandchild.path.clone(), found)));
            }
            let linted = slides.len() as u64;
            // The slides whose theme is read: the changed ones of a section, or the child.
            let read: Vec<(usize, &Node)> = if child.section() {
                let slides = child.changed.iter();
                slides
                    .map(|&(place, _)| Some((place, &**child.child(place)?)))
                    .collect::<Option<_>>()?
            } else {
                vec![(0, &*child.now)]
            };
            let held = &self.hex.children.get(child.at)?.as_ref()?.reads;
            let places = if child.section() {
                child.now.children.len()
            } else {
                1
            };
            if held.len() != places {
                return None;
            }
            let hex: Vec<(usize, HexRead)> = read
                .into_iter()
                .map(|(place, part)| {
                    let followed = match child.master() {
                        true => held[place].followed,
                        false => colors.followed(part),
                    };
                    (place, HexRead::of(part, followed, colors, profiles))
                })
                .collect();
            for (place, now) in &hex {
                out.findings.push(Swap {
                    was: held[*place].found.clone(),
                    is: now.found.clone(),
                });
            }
            let slide = if child.section() {
                // The section's own element stands, and what the rule finds of it with it.
                if own != kept.own {
                    return None;
                }
                for (place, (_, now)) in &slides {
                    out.findings.push(Swap {
                        was: kept.found.get(*place)?.1.clone(),
                        is: now.clone(),
                    });
                }
                None
            } else {
                let found = child.records(&kept.found, &slides).cloned().collect();
                let now = LintedChild { own, found };
                out.findings.push(Swap {
                    was: kept.findings().cloned().collect(),
                    is: now.findings().cloned().collect(),
                });
                slides.clear();
                Some(now)
            };
            out.children.push(ChildLints {
                at: child.at,
                slide,
                slides,
                hex,
                linted,
            });
        }
        Some(out)
    }

    /// Makes what [`LintMemo::anew`] found part of this, as the lints of a build of the whole
    /// tree would leave it.
    pub(crate) fn keep(&mut self, relinted: Relinted) {
        for child in relinted.children {
            self.linted += child.linted;
            if let Some(kept) = self.kept.get_mut(child.at).and_then(Option::as_mut) {
                if let Some(slide) = child.slide {
                    *kept = slide;
                }
                for (place, found) in child.slides {
                    kept.found[place] = found;
                }
            }
            if let Some(held) = self.hex.children.get_mut(child.at).and_then(Option::as_mut) {
                for (place, read) in child.hex {
                    held.reads[place] = read;
                }
            }
        }
    }
}

impl LintedChild {
    /// The findings, in tree order.
    fn findings(&self) -> impl Iterator<Item = &Diagnostic> {
        self.own
            .iter()
            .chain(self.found.iter().flat_map(|(_, found)| found))
    }
}
