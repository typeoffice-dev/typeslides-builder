//! The links of a deck's parts to custom shows, checked to name one the deck has.
//!
//! PowerPoint 16.114 asks to repair a deck that links to a custom show it does not have from a
//! slide, a slide layout, a master, a notes page or a SmartArt, and opens one that does from a
//! comment, a chart's text or a shape over a chart (`testing/powerpoint-probes/numbered-jumps`):
//! there the link leads nowhere. Each is a mistake of who wrote it, so all are refused alike. The
//! links are read from each part as it is written, since one is written through a prop
//! (`hyperlink`, `href`) or as the schema's action, and checked once the deck's custom shows are
//! known.

use std::collections::BTreeSet;

use typeslides_model::references::{custom_show_ids, show_ids_in};

use super::resite::Moves;
use super::*;
use crate::convenience::LINK_PROPS;

/// The first link of a part to one custom show.
#[derive(Debug, Clone)]
pub(super) struct ShowLink {
    /// The part, as findings name it: `slide:intro`.
    part: String,
    /// The id of the custom show.
    show: i64,
    /// The element that states it, or its part's where none does.
    site: Site,
}

impl ShowLink {
    /// The links of the part `key`, which `node` was written as `xml` from.
    pub(super) fn all<'a>(
        xml: &'a str,
        node: &'a Node,
        key: &'a str,
    ) -> impl Iterator<Item = ShowLink> + 'a {
        show_ids_in(xml).into_iter().map(move |show| ShowLink {
            part: key.to_string(),
            show,
            site: Site::from(stating(node, show).unwrap_or(node)),
        })
    }

    /// The link where `moves` puts its element.
    pub(super) fn moved(&self, moves: &Moves) -> Option<ShowLink> {
        Some(ShowLink {
            site: moves.site(&self.site)?,
            ..self.clone()
        })
    }
}

/// The node among the descendants of `node` that links to the custom show `id`.
fn stating(node: &Node, id: i64) -> Option<&Node> {
    node.children.iter().find_map(|child| match child {
        Child::Node(n) => {
            let links = LINK_PROPS.iter().any(|prop| {
                matches!(n.props.get(*prop), Some(Prop::Object(link))
                    if matches!(link.get("show"), Some(Prop::Number(show)) if *show == id as f64))
            });
            if links { Some(&**n) } else { stating(n, id) }
        }
        Child::Text(_) => None,
    })
}

/// The custom shows of a deck, which the links of its parts are checked against.
pub(super) struct Shows<'d> {
    ids: BTreeSet<i64>,
    profiles: &'d Profiles,
}

impl<'d> Shows<'d> {
    pub(super) fn of(presentation: &p::Presentation, profiles: &'d Profiles) -> Self {
        Shows {
            ids: custom_show_ids(presentation),
            profiles,
        }
    }

    /// A finding for each of `links` whose custom show the deck does not have. A module marked as
    /// imported keeps what it states.
    pub(super) fn lost(&self, links: &[ShowLink]) -> Vec<Diagnostic> {
        links
            .iter()
            .filter(|link| {
                !self.ids.contains(&link.show)
                    && self.profiles.at(link.site.source.as_ref()) != Some(Profile::Imported)
            })
            .map(|ShowLink { part, show, site }| {
                Diagnostic::new(
                    Code::ReferenceDangling,
                    format!(
                        "{part}: a link names the custom show {show}, which the deck does not have"
                    ),
                )
                .prop("hyperlink")
                .actual(show.to_string())
                .expected(self.ids.iter().map(i64::to_string))
                .at(site.clone())
            })
            .collect()
    }
}
