//! The tags programs put on a presentation, a page or a shape: a name with a text
//! ([MS-PPT] 2.11.30).

use std::cell::RefCell;
use std::rc::Rc;

use typecore_package::limits::LimitExceeded;

use super::held::Held;
use super::record::{Record, kind};
use super::xml::{Rels, esc};
use super::{DECL, NS};
use crate::assemble::rel;

/// Tags by their names, in the order they stand.
pub(crate) type Named = Vec<(String, String)>;

/// The tags of `holder`, a presentation's list of settings, a page or the data of a shape.
pub(crate) fn read(holder: &Record<'_>) -> Named {
    holder
        .children()
        .filter(|r| r.kind == kind::PROG_TAGS)
        .flat_map(|r| r.children())
        .filter(|r| r.kind == kind::PROG_STRING_TAG)
        .filter_map(|tag| {
            let text = |instance: u16| {
                tag.children()
                    .find(|r| r.kind == kind::CSTRING && r.instance == instance)
                    .map(|r| r.string())
            };
            let name = text(0).filter(|name| !name.is_empty())?;
            Some((name, text(1).unwrap_or_default()))
        })
        .collect()
}

/// The parts that hold tags, one for each that has some.
#[derive(Debug, Default)]
pub(crate) struct Tags {
    held: Rc<Held>,
    parts: RefCell<Vec<(String, Vec<u8>)>>,
    /// The limit the tags passed, after which none is written.
    exceeded: RefCell<Option<LimitExceeded>>,
}

impl Tags {
    /// No tags yet; those written draw on `held`.
    pub fn new(held: Rc<Held>) -> Tags {
        Tags {
            held,
            ..Tags::default()
        }
    }

    /// The `p:custDataLst` of what has the tags `named`, whose part the relationships `rels` name:
    /// those of a part in a folder of the presentation when `in_folder`, else its own. Empty
    /// without tags, and past what the conversion may hold, which [`Tags::take`] states.
    pub fn list(&self, named: &Named, in_folder: bool, rels: &mut Rels) -> String {
        if named.is_empty() || self.exceeded.borrow().is_some() {
            return String::new();
        }
        let mut parts = self.parts.borrow_mut();
        let own = format!("tags/tag{}.xml", parts.len() + 1);
        let part = format!("ppt/{own}");
        match self.part(&part, named) {
            Ok(xml) => parts.push((part, xml.into_bytes())),
            Err(limit) => {
                self.exceeded.replace(Some(limit));
                return String::new();
            }
        }
        let up = if in_folder { "../" } else { "" };
        let id = rels.add(rel::TAGS, &format!("{up}{own}"), false);
        format!("<p:custDataLst><p:tags r:id=\"{id}\"/></p:custDataLst>")
    }

    /// The part `part` of the tags `named`, each counted before it is added: pages that share their
    /// notes state the tags of those again.
    fn part(&self, part: &str, named: &Named) -> Result<String, LimitExceeded> {
        let mut xml = format!("{DECL}<p:tagLst {NS}>");
        self.held.take(part, xml.len() as u64)?;
        for (name, value) in named {
            let tag = format!("<p:tag name=\"{}\" val=\"{}\"/>", esc(name), esc(value));
            self.held.take(part, tag.len() as u64)?;
            xml.push_str(&tag);
        }
        xml.push_str("</p:tagLst>");
        Ok(xml)
    }

    /// The parts written, their bytes counted; the limit they passed where they did.
    pub fn take(self) -> Result<Vec<(String, Vec<u8>)>, LimitExceeded> {
        match self.exceeded.into_inner() {
            Some(limit) => Err(limit),
            None => Ok(self.parts.into_inner()),
        }
    }
}

#[cfg(test)]
mod tests;
