//! The import marker of the modules an import writes (`docs/design/import-restructuring.md`,
//! 「가져온 모듈의 표시」).

use std::collections::{BTreeMap, BTreeSet};

use typecore_doc::{Built, DocError, Files};
use typecore_registry::Node;
use typecore_registry::profile::is_marked;
use typeslides_model::deck::Deck;
use typeslides_model::placeholders::slide_placeholders;
use typeslides_registry::Registry;

use super::verdict::{self, Shared};
use super::{ImportForm, ImportOptions};
use crate::DeckModel;

/// The restructured tree's sources, the import marker left out of every module without residue.
/// The printed deck is built with the marks, and a module keeps its marker where the authored
/// profile refuses it (a lint rule the residue check does not see) or gives a placeholder of its
/// slide another index than the deck `read` from the package has there. The strict form keeps
/// every marker: the build gives the elements of an unmarked module identifiers, which the
/// package read does not hold.
pub(super) fn print(
    registry: &Registry,
    root: &Node,
    shared: &Shared,
    files: &Files,
    read: &Deck,
    options: &ImportOptions,
) -> BTreeMap<String, String> {
    let all_marked = || {
        typeslides_author::print_deck_composed(
            root,
            &|_| true,
            &shared.styles,
            true,
            &shared.components,
        )
    };
    if options.form == ImportForm::Package {
        return all_marked();
    }
    let mut forced: BTreeSet<String> = BTreeSet::new();
    loop {
        let marked = |module: &Node| {
            registry.keeps_residue(module)
                || typeslides_author::module_file(module).is_none_or(|f| forced.contains(&f))
        };
        let shared_marked = forced.contains(typeslides_author::STYLES)
            || forced.contains(typeslides_author::AUTHORED);
        let printed = typeslides_author::print_deck_composed(
            root,
            &marked,
            &shared.styles,
            shared_marked,
            &shared.components,
        );
        let unmarked: BTreeSet<String> = printed
            .iter()
            .filter(|(_, s)| !is_marked(s))
            .map(|(p, _)| p.clone())
            .collect();
        if unmarked.is_empty() {
            return printed;
        }
        let mut all = files.clone();
        for (path, source) in &printed {
            all.insert(path.clone(), source.clone().into_bytes());
        }
        let mut refused: BTreeSet<String> = match verdict::build_files(&all, options) {
            Ok(built) => {
                let moved = moved_placeholders(&built, read);
                if moved.is_disjoint(&unmarked) {
                    return printed;
                }
                moved
            }
            Err(DocError::Model(found)) => found
                .iter()
                .filter(|d| d.is_error())
                .filter_map(|d| Some(d.source.as_ref()?.file.clone()))
                .collect(),
            Err(_) => BTreeSet::new(),
        };
        refused.retain(|f| unmarked.contains(f));
        if refused.is_empty() || refused.is_subset(&forced) {
            // An error no unmarked module holds: every module keeps its marker.
            return all_marked();
        }
        forced.extend(refused);
    }
}

/// The modules of the slides of `built` whose placeholders are other than those of the deck `read`:
/// an authored slide's go with the layout's by what they hold too
/// (`docs/design/component-model.md`, 「슬라이드 레이아웃」).
fn moved_placeholders(built: &Built, read: &Deck) -> BTreeSet<String> {
    let made = &DeckModel::of(built).deck.slides;
    made.iter()
        .zip(&read.slides)
        .zip(built.sites.units.iter())
        .filter(|((made, read), _)| {
            slide_placeholders(&made.slide) != slide_placeholders(&read.slide)
        })
        .filter_map(|(_, site)| Some(site.source.as_ref()?.file.clone()))
        .collect()
}
