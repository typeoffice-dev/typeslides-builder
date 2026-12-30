//! The parts of a deck whose links are read by what the deck has: a slide jump whose slide no
//! relationship names becomes one by the numbers it names it by, and one that finds no slide, or a
//! link to a custom show the deck does not have, becomes a link that does nothing
//! ([`super::numbered_jumps`]).
//!
//! Those are the parts PowerPoint asks to repair such a link in ([`needs_linked_jumps`]). On a notes
//! page it asks for the link to a custom show alone, which the reader of the page changes
//! ([`super::numbered_jumps::without_lost_shows`]); the links of the other parts stay as they are.
//! Only a part whose XML holds one of the two actions is read again, so a deck without them costs a
//! search of the text of each of these parts.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::sync::Arc;

use typecore_model::relationship::Relationship;
use typecore_ooxml::{Element, ReadError, write_fragment};
use typecore_package::DrawingRoot;
use typeslides_model::deck::{Deck, Slide};

use super::numbered_jumps::Known;
use crate::Root;

/// Whether PowerPoint 16.114 asks to repair a deck for a slide jump of the part `root` whose slide
/// no relationship names. It asks for one on a slide, a slide layout or a master and in a SmartArt's
/// data or drawing; it opens a deck with one in a comment, on a notes page, in the text of a chart
/// or on a shape over a chart (`testing/powerpoint-probes/numbered-jumps`).
pub(crate) fn needs_linked_jumps(root: &Root) -> bool {
    matches!(
        root,
        Root::Slide(_)
            | Root::SlideLayout(_)
            | Root::SlideMaster(_)
            | Root::NotesMaster(_)
            | Root::HandoutMaster(_)
            | Root::Drawing(DrawingRoot::DiagramData(_) | DrawingRoot::DiagramPersistLayout(_))
    )
}

/// What a package names the targets of links by that its deck does not hold.
pub(super) struct Named<'a> {
    /// The key of the slide of each `p:sldId@id`.
    pub slides: &'a BTreeMap<i64, String>,
    /// The ids of the custom shows.
    pub shows: &'a BTreeSet<i64>,
    /// The place among the deck's diagrams of each data part.
    pub diagrams: &'a BTreeMap<String, usize>,
}

/// A part whose links go by while those of a deck are resolved.
pub(super) struct Linking<'a> {
    pub part: Linked<'a>,
    /// The part as it was read.
    pub xml: &'a str,
    pub rels: &'a [Relationship],
}

/// The parts whose links go by, as a warning names them.
#[derive(Clone, Copy)]
pub(super) enum Linked<'a> {
    /// The slide of a key.
    Slide(&'a str),
    SlideLayout(&'a str),
    SlideMaster(&'a str),
    NotesMaster,
    HandoutMaster,
    /// The SmartArt whose data part has this name.
    SmartArt(&'a str),
}

impl fmt::Display for Linked<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Linked::Slide(name) | Linked::SmartArt(name) => f.write_str(name),
            Linked::SlideLayout(key) => write!(f, "the slide layout {key}"),
            Linked::SlideMaster(key) => write!(f, "the slide master {key}"),
            Linked::NotesMaster => f.write_str("the notes master"),
            Linked::HandoutMaster => f.write_str("the handout master"),
        }
    }
}

/// Turns every slide jump of `deck` whose slide no relationship names into a relationship, by the
/// numbers it names the slide by, or into a link that does nothing, and so every link to a custom
/// show that is not there; `named` holds what the deck does not. `written` is given each part as it
/// goes by, which is written once for every reader of its links. The drawing of a SmartArt repeats
/// the links of its data and does not go by. Answers a line for each part whose links stay as they
/// are because it did not read back with them changed.
pub(super) fn resolve(
    deck: &mut Deck,
    named: &Named<'_>,
    written: impl FnMut(Linking<'_>),
) -> Vec<String> {
    let mut id_of: HashMap<&str, i64> = HashMap::with_capacity(named.slides.len());
    for (id, key) in named.slides {
        id_of.entry(key).or_insert(*id);
    }
    let slides = deck.slides.iter().map(|s| {
        let id = id_of.get(s.key.as_str()).copied();
        (s.key.clone(), id, creation_id(s))
    });
    let mut linker = Linker {
        known: Known::of(slides, named.shows),
        written,
        unread: Vec::new(),
    };
    for shared in &mut deck.slides {
        // Only a slide with a link to change is copied out of its share.
        let part = Linked::Slide(&shared.key);
        if let Some((slide, added)) = linker.linked(part, "p:sld", &shared.slide, &shared.rels) {
            let shared = Arc::make_mut(shared);
            shared.slide = slide;
            shared.rels.extend(added);
        }
    }
    for master in &mut deck.masters {
        let part = Linked::SlideMaster(&master.key);
        linker.link(part, "p:sldMaster", &mut master.master, &mut master.rels);
        for layout in &mut master.layouts {
            let part = Linked::SlideLayout(&layout.key);
            linker.link(part, "p:sldLayout", &mut layout.layout, &mut layout.rels);
        }
    }
    if let Some(notes) = &mut deck.notes_master {
        let part = Linked::NotesMaster;
        linker.link(part, "p:notesMaster", &mut notes.master, &mut notes.rels);
    }
    if let Some(handout) = &mut deck.handout_master {
        let part = Linked::HandoutMaster;
        linker.link(
            part,
            "p:handoutMaster",
            &mut handout.master,
            &mut handout.rels,
        );
    }
    for (name, at) in named.diagrams {
        let Some(diagram) = deck.diagrams.get_mut(*at) else {
            continue;
        };
        let part = Linked::SmartArt(name);
        let data = linker.linked(part, "dgm:dataModel", &diagram.data, &diagram.data_rels);
        if let Some((data, added)) = data {
            diagram.data = data;
            diagram.data_rels.extend(added);
        }
        let drawing = diagram.drawing.as_ref().and_then(|drawing| {
            let xml = write_fragment(drawing, "dsp:drawing");
            linker.relinked(part, &xml, &diagram.drawing_rels)
        });
        if let Some((drawing, added)) = drawing {
            diagram.drawing = Some(drawing);
            diagram.drawing_rels.extend(added);
        }
    }
    linker.unread
}

/// What is told of the part called `of` whose links stay as they are, because it did not read back
/// with them changed.
pub(super) fn not_read_back(of: impl fmt::Display, error: &ReadError) -> String {
    format!(
        "{of}: links that name what the package does not hold stay as they are, the part does not \
         read back without them: {error}"
    )
}

/// Reads the links of the parts of a deck by what the deck has.
struct Linker<W> {
    known: Known,
    written: W,
    /// What is told of the parts that did not read back.
    unread: Vec<String>,
}

impl<W: FnMut(Linking<'_>)> Linker<W> {
    /// What `part`, written as the element `name` and relating `rels`, is with its links read, and
    /// the relationships they add; `None` when they all stay as they are.
    fn linked<T: Element>(
        &mut self,
        part: Linked<'_>,
        name: &str,
        root: &T,
        rels: &[Relationship],
    ) -> Option<(T, Vec<Relationship>)> {
        let xml = write_fragment(root, name);
        let xml = xml.as_str();
        (self.written)(Linking { part, xml, rels });
        self.relinked(part, xml, rels)
    }

    /// `part`, written as `xml` and relating `rels`, with its links read, and the relationships they
    /// add; `None` when they all stay as they are.
    fn relinked<T: Element>(
        &mut self,
        part: Linked<'_>,
        xml: &str,
        rels: &[Relationship],
    ) -> Option<(T, Vec<Relationship>)> {
        match self.known.relinked(xml, rels) {
            Ok(read) => read,
            Err(error) => {
                self.unread.push(not_read_back(part, &error));
                None
            }
        }
    }

    /// [`Self::linked`], put in place of what was read.
    fn link<T: Element>(
        &mut self,
        part: Linked<'_>,
        name: &str,
        root: &mut T,
        rels: &mut Vec<Relationship>,
    ) {
        if let Some((read, added)) = self.linked(part, name, root, rels) {
            *root = read;
            rels.extend(added);
        }
    }
}

/// The slide's `p14:creationId`, which the reader keeps in its common slide data.
fn creation_id(slide: &Slide) -> Option<i64> {
    slide
        .slide
        .c_sld
        .as_deref()?
        .ext_lst
        .as_deref()?
        .ext
        .iter()
        .find_map(|e| e.creation_id.as_deref()?.val)
}
