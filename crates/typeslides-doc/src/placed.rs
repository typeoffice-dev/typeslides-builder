//! Where a diagnostic stands as a person reading the deck finds it ([`place_diagnostics`]):
//! the slide by its number and the element by its component and its words, with no file name
//! or source position. The viewer places the errors of a deck that did not build with it, so it
//! lives below the language tools.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use typecore_doc::{DiagnosticPlace, ElementDescription, PlacedDiagnostic};
use typecore_registry::steps::{block_on, yield_now};
use typecore_registry::{Child, Diagnostic, Node, PathStep, Prop, Shared};

/// How many characters of an element's words a placed diagnostic holds
/// ([`ElementDescription::words`]).
pub const DESCRIBED_WORDS: usize = 40;

/// Each of `diagnostics` with where it stands in the deck `root` is the evaluated tree of (a
/// build that failed keeps it: `typeslides_doc::Memo::evaluated`), in the order given.
///
/// A diagnostic is placed by the element it names, on the slide whose element path its own
/// path starts with; one that names none, by its source position, on the slide whose element
/// was written around it, else on the one slide written in its file. What none of these
/// places stands on no slide. The element is the one at the diagnostic's path in `root`; a
/// component the JSX runtime refused, which no evaluation placed, is described by the
/// diagnostic's own record of it.
#[must_use]
pub fn place_diagnostics(root: &Node, diagnostics: &[Arc<Diagnostic>]) -> Vec<PlacedDiagnostic> {
    let slides = Slides::of(root);
    diagnostics
        .iter()
        .map(|d| PlacedDiagnostic {
            diagnostic: Arc::clone(d),
            place: place_of(d, &slides).0,
        })
        .collect()
}

/// The places of a deck's diagnostics kept from one placing to the next, so that placing the
/// findings of a check after a one-slide edit places only the diagnostics that check made anew.
///
/// A check hands on the diagnostics of the slides an edit left alone as the very pointers of
/// the check before it; a diagnostic handed on keeps what was made of its place (`T`) while
/// the slide it stands on is the very slide at the same number. Every other diagnostic is
/// placed as [`place_diagnostics`] places it. A diagnostic on no slide, or on the one slide
/// written in its file, is placed again each time, since a change elsewhere can move it.
///
/// Bound: one entry for each diagnostic that stands on a slide of the last placing that ended
/// and of the placings let go since ([`KeptPlaces::place_stepping`]).
pub struct KeptPlaces<T> {
    /// What was made of each diagnostic's place, by the diagnostic's pointer.
    kept: HashMap<usize, KeptPlace<T>>,
    /// The number of the placing running or last run: what a place it handed on or made is
    /// marked with.
    placing: u64,
    /// How many diagnostics were placed rather than handed on, over every placing.
    placed: u64,
}

/// How much a placing run in steps does between two yields, a diagnostic handed on counted as
/// one (a lookup by its pointer).
const A_STEP: usize = 1024;

/// What a diagnostic placed anew counts in a step: a lookup of its path among the deck's slides
/// and one value made of its place.
const ANEW: usize = 16;

/// One diagnostic's place as the last placing made it.
struct KeptPlace<T> {
    /// The diagnostic, held so that its pointer names no other while it is kept.
    diagnostic: Arc<Diagnostic>,
    /// The slide it stands on, and that slide's number in the deck from 0.
    slide: Shared,
    at: usize,
    value: Arc<T>,
    /// The placing that last handed it on or made it.
    seen: u64,
}

impl<T> Default for KeptPlaces<T> {
    fn default() -> Self {
        KeptPlaces {
            kept: HashMap::new(),
            placing: 0,
            placed: 0,
        }
    }
}

impl<T> fmt::Debug for KeptPlaces<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeptPlaces")
            .field("held", &self.kept.len())
            .field("placed", &self.placed)
            .finish()
    }
}

impl<T> KeptPlaces<T> {
    /// What `make` makes of each of `diagnostics` placed in the deck `root` (as
    /// [`place_diagnostics`] places it), in the order given: what the last placing made where a
    /// diagnostic and its slide are the last placing's, else made anew.
    pub fn place(
        &mut self,
        root: &Node,
        diagnostics: &[Arc<Diagnostic>],
        make: impl FnMut(&PlacedDiagnostic) -> T,
    ) -> Vec<Arc<T>> {
        block_on(self.place_stepping(root, diagnostics, make))
    }

    /// [`place`](Self::place) run in steps: yields after each run of diagnostics, one placed
    /// anew counted as several handed on.
    ///
    /// A caller may let the placing go at any yield: the places made until then are kept, and
    /// the places of the last placing that ended stay until a placing ends.
    pub async fn place_stepping(
        &mut self,
        root: &Node,
        diagnostics: &[Arc<Diagnostic>],
        mut make: impl FnMut(&PlacedDiagnostic) -> T,
    ) -> Vec<Arc<T>> {
        let slides = Slides::of(root);
        self.placing += 1;
        let placing = self.placing;
        let mut made = Vec::with_capacity(diagnostics.len());
        let mut done = 0;
        for d in diagnostics {
            if done >= A_STEP {
                done = 0;
                yield_now().await;
            }
            let id = pointer(d);
            // A place this placing marked already belongs to an earlier diagnostic of the
            // list: a diagnostic listed twice is placed again, as each is placed once.
            if let Some(kept) = self.kept.get_mut(&id).filter(|k| {
                k.seen != placing
                    && Arc::ptr_eq(&k.diagnostic, d)
                    && slides
                        .list
                        .get(k.at)
                        .is_some_and(|(slide, _)| Shared::ptr_eq(slide, &k.slide))
            }) {
                kept.seen = placing;
                made.push(Arc::clone(&kept.value));
                done += 1;
                continue;
            }
            self.placed += 1;
            let (place, on) = place_of(d, &slides);
            let value = Arc::new(make(&PlacedDiagnostic {
                diagnostic: Arc::clone(d),
                place,
            }));
            match on {
                Some(at) => {
                    self.kept.insert(
                        id,
                        KeptPlace {
                            diagnostic: Arc::clone(d),
                            slide: slides.list[at].0.clone(),
                            at,
                            value: Arc::clone(&value),
                            seen: placing,
                        },
                    );
                }
                None => {
                    self.kept.remove(&id);
                }
            }
            made.push(value);
            done += ANEW;
        }
        self.kept.retain(|_, k| k.seen == placing);
        made
    }

    /// How many diagnostics the placings so far placed rather than handed on.
    #[must_use]
    pub fn placed(&self) -> u64 {
        self.placed
    }

    /// How many places are kept for the next placing.
    #[must_use]
    pub fn held(&self) -> usize {
        self.kept.len()
    }
}

/// Where `diagnostic` is held, as the key of its kept place.
fn pointer(diagnostic: &Arc<Diagnostic>) -> usize {
    Arc::as_ptr(diagnostic) as usize
}

/// The deck's slides, found once for a list of diagnostics, with the slide each element path
/// and each file leads to, so placing one diagnostic costs its path's depth, not the deck. The
/// lookups are made at the first diagnostic placed, so a placing that hands every diagnostic on
/// walks the deck's slides alone.
struct Slides<'n> {
    /// Every slide in deck order.
    list: Vec<(&'n Shared, &'n Node)>,
    /// A slide's number in `list` by its element path.
    by_path: OnceCell<HashMap<&'n [PathStep], usize>>,
    /// The numbers of the slides written in a file, in deck order, by the file.
    by_file: OnceCell<HashMap<&'n str, Vec<usize>>>,
}

impl<'n> Slides<'n> {
    fn of(root: &'n Node) -> Self {
        fn walk<'n>(node: &'n Node, out: &mut Vec<(&'n Shared, &'n Node)>) {
            for child in node.children.iter() {
                if let Child::Node(n) = child {
                    if n.component == "Slide" {
                        out.push((n, &**n));
                    } else {
                        walk(n, out);
                    }
                }
            }
        }
        let mut list = Vec::new();
        walk(root, &mut list);
        Slides {
            list,
            by_path: OnceCell::new(),
            by_file: OnceCell::new(),
        }
    }

    /// The key the deck gives the slide numbered `at`: its JSX key, else `slide<n>` by its
    /// place among the deck's slides.
    fn key(&self, at: usize) -> String {
        self.list[at]
            .1
            .key
            .clone()
            .unwrap_or_else(|| format!("slide{}", at + 1))
    }

    /// The first slide in deck order whose element path `path` starts with. Slides do not
    /// hold slides, so at most one of its leading steps is a slide's path.
    fn holding(&self, path: &[PathStep]) -> Option<usize> {
        let by_path = self.by_path.get_or_init(|| {
            let mut by_path = HashMap::with_capacity(self.list.len());
            for (at, (_, slide)) in self.list.iter().enumerate() {
                by_path.entry(slide.path.0.as_slice()).or_insert(at);
            }
            by_path
        });
        (1..=path.len())
            .filter_map(|end| by_path.get(&path[..end]).copied())
            .min()
    }

    /// The numbers of the slides written in `file`, in deck order.
    fn in_file(&self, file: &str) -> &[usize] {
        let by_file = self.by_file.get_or_init(|| {
            let mut by_file: HashMap<&str, Vec<usize>> = HashMap::new();
            for (at, (_, slide)) in self.list.iter().enumerate() {
                if let Some(source) = &slide.source {
                    by_file.entry(source.file.as_str()).or_default().push(at);
                }
            }
            by_file
        });
        by_file.get(file).map_or(&[][..], Vec::as_slice)
    }
}

/// Every slide element of the evaluated tree in deck order, with the key the deck gives the
/// slide: its JSX key, else `slide<n>` by its place among the deck's slides.
pub fn slide_nodes(root: &Node) -> Vec<(&Node, String)> {
    let slides = Slides::of(root);
    (0..slides.list.len())
        .map(|at| (slides.list[at].1, slides.key(at)))
        .collect()
}

/// Where `d` stands among `slides`, and the slide it stands on where that slide alone places
/// it: by the element it names, or by a source position written inside the slide's element.
fn place_of(d: &Diagnostic, slides: &Slides<'_>) -> (DiagnosticPlace, Option<usize>) {
    let unplaced = DiagnosticPlace {
        page: None,
        page_key: None,
        element: None,
    };
    if let Some(element) = d.element.as_ref().filter(|e| !e.path.is_empty()) {
        let Some(at) = slides.holding(&element.path.0) else {
            return (unplaced, None);
        };
        let slide = slides.list[at].1;
        let described = if element.path == slide.path {
            None
        } else {
            Some(node_at(slide, &element.path.0).map_or_else(
                || ElementDescription {
                    component: element.component.clone(),
                    key: element.key.clone(),
                    words: None,
                },
                describe_element,
            ))
        };
        let place = DiagnosticPlace {
            page: Some(at + 1),
            page_key: Some(slides.key(at)),
            element: described,
        };
        return (place, Some(at));
    }
    let Some(source) = &d.source else {
        return (unplaced, None);
    };
    let in_file = slides.in_file(source.file.as_str());
    let written_around = in_file.iter().copied().find(|&at| {
        slides.list[at].1.source.as_ref().is_some_and(|s| {
            (s.line, s.column) <= (source.line, source.column)
                && (source.end_line, source.end_column) <= (s.end_line, s.end_column)
        })
    });
    let only = match in_file {
        [only] => Some(*only),
        _ => None,
    };
    match written_around.or(only) {
        Some(at) => {
            let place = DiagnosticPlace {
                page: Some(at + 1),
                page_key: Some(slides.key(at)),
                element: None,
            };
            (place, written_around)
        }
        None => (unplaced, None),
    }
}

/// The node at `path` under `node`, which holds it: one child looked for at each level.
fn node_at<'n>(node: &'n Node, path: &[PathStep]) -> Option<&'n Node> {
    if node.path.0 == path {
        return Some(node);
    }
    node.children.iter().find_map(|child| match child {
        Child::Node(n) if path.starts_with(&n.path.0) => node_at(n, path),
        _ => None,
    })
}

/// `node` as [`ElementDescription`] describes it.
fn describe_element(node: &Node) -> ElementDescription {
    fn words_of(node: &Node, out: &mut Vec<String>) {
        for prop in node.props.values() {
            run_text(prop, out);
        }
        for child in node.children.iter() {
            match child {
                Child::Text(text) => out.push(text.clone()),
                Child::Node(n) => words_of(n, out),
            }
        }
    }
    // The runs a text body prop writes (`{ r: [{ t: "..." }] }`).
    fn run_text(prop: &Prop, out: &mut Vec<String>) {
        match prop {
            Prop::Object(fields) => {
                for (name, value) in fields {
                    match value {
                        Prop::String(text) if name == "t" => out.push(text.clone()),
                        other => run_text(other, out),
                    }
                }
            }
            Prop::List(items) => items.iter().for_each(|p| run_text(p, out)),
            Prop::Null | Prop::Bool(_) | Prop::Number(_) | Prop::String(_) => {}
        }
    }
    let mut parts = Vec::new();
    words_of(node, &mut parts);
    let joined = parts.join(" ");
    let words: String = joined
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(DESCRIBED_WORDS)
        .collect();
    ElementDescription {
        component: node.component.clone(),
        key: node.key.clone(),
        words: (!words.is_empty()).then_some(words),
    }
}
