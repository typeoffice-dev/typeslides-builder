//! The hash of a design: what a slide master and its theme write in tier B's canonical form
//! ([`canonical`]), with the files and parts they relate by content.

use std::fmt::Write as _;

use sha2::{Digest, Sha256};
use typecore_model::relationship::{RelTarget, Relationship};
use typecore_ooxml::write_fragment;
use typecore_registry::part::PartHash;
use typeslides_model::deck::{Deck, Master};

use super::canonical;
use super::diff::{Hashing, target};

/// The hash of the design of `master`, a master of `deck`. Two masters of one hash are one
/// design, in one deck or in two, however their modules write it: the order of attributes,
/// whitespace, quotes, a value named by a constant and the path of a picture are no part of it.
///
/// Left out besides: the master's key, the name of its theme and its layouts, which a deck
/// gives and takes without making another design.
///
/// One master is written and read: work of the master, not of the deck.
pub fn design_hash(deck: &Deck, master: &Master) -> PartHash {
    let mut h = Hashing(Sha256::new());
    let mut part = master.master.clone();
    part.sld_layout_id_lst = None;
    canonical_part(&mut h, &write_fragment(&part, "p:sldMaster"));
    related(&mut h, deck, &master.rels);
    let mut theme = master.theme.clone();
    theme.name = None;
    canonical_part(&mut h, &write_fragment(&theme, "a:theme"));
    related(&mut h, deck, &master.theme_rels);
    let from = format!("master:{}", master.key);
    for kept in deck.preserved_parts.iter().filter(|p| p.from == from) {
        // Writing into the hasher cannot fail.
        let _ = write!(
            h,
            "\u{4}{}\u{1}{}\u{1}{:?}",
            kept.rel_type,
            kept.content_type,
            deck.assets.id(&kept.name)
        );
        for rel in &kept.rels {
            let _ = write!(h, "\u{3}{}\u{1}{}\u{1}", rel.id, rel.rel_type);
            by_content(&mut h, deck, &rel.target);
        }
    }
    PartHash(h.0.finalize().into())
}

/// Feeds the canonical form of the part `xml` to `h`.
fn canonical_part(h: &mut Hashing, xml: &str) {
    // What the model writes parses; a text that did not would be hashed as it is.
    let _ = match roxmltree::Document::parse(xml) {
        Ok(parsed) => {
            let mut root = canonical::read_element(parsed.root_element());
            canonical::canonicalise(&mut root);
            write!(h, "\u{2}{root:?}")
        }
        Err(_) => write!(h, "\u{2}{xml}"),
    };
}

/// Feeds each relationship's ID, kind and target to `h`.
fn related(h: &mut Hashing, deck: &Deck, rels: &[Relationship]) {
    for rel in rels {
        let _ = write!(h, "\u{3}{}\u{1}{:?}\u{1}", rel.id, rel.kind);
        by_content(h, deck, &rel.target);
    }
}

/// Feeds what a relationship targets to `h`: a file by its bytes alone, whatever its path, and
/// any other as a slide's is ([`target`]).
fn by_content(h: &mut Hashing, deck: &Deck, to: &RelTarget) {
    match to {
        RelTarget::Asset(path) => {
            let _ = match deck.assets.id(path) {
                Some(id) => write!(h, "asset {id:?}"),
                None => write!(h, "asset {path}"),
            };
        }
        to => target(h, deck, to),
    }
}
