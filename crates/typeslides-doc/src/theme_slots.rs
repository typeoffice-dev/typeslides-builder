//! The theme colors an author can name in each part of a deck: the slots of the color scheme, each
//! with the color it gives there (`docs/design/agent-authoring.md`, `hex-theme`).
//!
//! A part draws in the color scheme and the color map of what it follows: a slide in those of the
//! slide layout it names, a layout in those of its master, a notes page in those of the notes
//! master and a chart in those of the slide it stands on. Each of them may state a scheme
//! (`ThemeOverride`) or a map (`clrMapOvr`) of its own, which hold in what it holds.

use std::cell::OnceCell;
use std::collections::BTreeMap;

use typecore_color::{ColorRef, ColorTransform, Rgb, SchemeColorKey};
use typecore_registry::{Child, Node, Prop};
use typeslides_model::deck::Deck;
use typeslides_model::resolve::Scope;
use typeslides_registry::palette::{Palette, overridden};

/// A slot's name with the color it gives, in upper-case hex.
pub(crate) type Slot = (&'static str, String);

/// The colors `scope` draws in; `None` where it follows no whole color scheme.
pub(crate) fn palette_of(scope: &Scope<'_>) -> Option<Palette> {
    let stated = scope.palette().ok()?;
    Some(Palette::new(stated.scheme?, stated.map.unwrap_or_default()))
}

/// The slots of the color scheme, in its order, each with the color its name gives in `palette`.
pub(crate) fn slots_of(palette: Palette) -> impl Iterator<Item = (&'static str, Rgb)> {
    SchemeColorKey::ALL.into_iter().map(move |slot| {
        let named = ColorRef::Scheme {
            name: slot.as_str().into(),
            transform: ColorTransform::default(),
        };
        (slot.as_str(), palette.resolve(&named).rgb)
    })
}

/// [`slots_of`] with each color as hex.
fn hex_slots(palette: Palette) -> Vec<Slot> {
    slots_of(palette)
        .map(|(slot, Rgb { r, g, b })| (slot, format!("{r:02X}{g:02X}{b:02X}")))
        .collect()
}

/// The theme colors in force in a part.
#[derive(Debug, Clone, Default)]
pub(crate) struct Colors {
    palette: Option<Palette>,
    /// Those of the slide, in a chart that states its own.
    beside: Option<Palette>,
    slots: OnceCell<Vec<Slot>>,
}

impl Colors {
    pub(crate) fn of(palette: Option<Palette>) -> Self {
        Colors {
            palette,
            ..Colors::default()
        }
    }

    /// The slots that give a color there.
    pub(crate) fn slots(&self) -> &[Slot] {
        let slots = || self.palette.map(hex_slots).unwrap_or_default();
        self.slots.get_or_init(slots)
    }

    /// The colors in force in `node`, an element that stands where these are; `None` where they
    /// are the same.
    fn inside(&self, node: &Node) -> Option<Colors> {
        let component = node.component.as_str();
        match component {
            "Layout" | "Chart" | "ExtendedChart" => {
                let palette = overridden(self.palette?, node);
                (palette != self.palette).then(|| Colors {
                    beside: self.palette.filter(|_| component != "Layout"),
                    ..Colors::of(palette)
                })
            }
            // The shapes over a chart are filled and outlined in the slide's colors and take the
            // chart's in their words: a slot names one color in both where both give it.
            "CdrDrawing" => {
                let slide = hex_slots(self.beside?);
                let both = self.slots().iter().filter(|slot| slide.contains(slot));
                Some(Colors {
                    slots: OnceCell::from(both.cloned().collect::<Vec<_>>()),
                    ..Colors::default()
                })
            }
            _ => None,
        }
    }
}

/// The theme colors the masters and the slides of a deck follow.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct DeckColors {
    /// Each master's, in order.
    masters: Vec<Option<Palette>>,
    /// Each slide layout's, by its key: a slide names the first layout of its key.
    layouts: BTreeMap<String, Option<Palette>>,
    /// The notes master's.
    notes: Option<Palette>,
}

impl DeckColors {
    pub(crate) fn of(deck: &Deck) -> Self {
        let mut layouts = BTreeMap::new();
        for (m, master) in deck.masters.iter().enumerate() {
            for (l, layout) in master.layouts.iter().enumerate() {
                layouts.entry(layout.key.clone()).or_insert_with(|| {
                    let scope = Scope::layout(deck, m, l).ok()?;
                    palette_of(&scope)
                });
            }
        }
        let master = |m| palette_of(&Scope::master(deck, m).ok()?);
        DeckColors {
            masters: (0..deck.masters.len()).map(master).collect(),
            layouts,
            notes: Scope::notes_master(deck)
                .ok()
                .and_then(|scope| palette_of(&scope)),
        }
    }

    /// The palette of the master at `place` among the deck's.
    pub(crate) fn of_master(&self, place: usize) -> Option<Palette> {
        *self.masters.get(place)?
    }

    /// The palettes `slide` follows: its own and its notes page's.
    pub(crate) fn followed(&self, slide: &Node) -> [Option<Palette>; 2] {
        [self.of_layout(slide), self.notes]
    }

    /// The palette of the layout `slide` names.
    fn of_layout(&self, slide: &Node) -> Option<Palette> {
        let Some(Prop::String(layout)) = slide.props.get("layout") else {
            return None;
        };
        *self.layouts.get(layout)?
    }

    /// The colors in force in `node`, which stands where `around` are; `None` where they are the
    /// same.
    pub(crate) fn inside(&self, around: &Colors, node: &Node) -> Option<Colors> {
        let followed = match node.component.as_str() {
            "Slide" => self.of_layout(node),
            "Notes" => self.notes,
            _ => return around.inside(node),
        };
        Some(Colors::of(
            followed.and_then(|palette| overridden(palette, node)),
        ))
    }
}

/// The colors in force on the slide at `slide` of `deck`; `None` where it follows no whole color
/// scheme.
pub(crate) fn slide_palette(deck: &Deck, slide: usize) -> Option<Palette> {
    palette_of(&Scope::slide(deck, slide).ok()?)
}

/// The theme colors in force on one slide and in the charts it holds.
#[derive(Debug, Clone)]
pub struct SlideColors<'t> {
    slide: &'t Node,
    colors: Colors,
}

impl<'t> SlideColors<'t> {
    /// Those of the slide at `index` of `deck`, which `slide` writes.
    #[must_use]
    pub fn of(deck: &Deck, index: usize, slide: &'t Node) -> Self {
        SlideColors {
            slide,
            colors: Colors::of(slide_palette(deck, index)),
        }
    }

    /// The slots that give a color at `node`, an element of the slide's shape tree or one under
    /// it, each with its upper-case hex in the theme's order.
    #[must_use]
    pub fn slots_at(&self, node: &Node) -> Vec<Slot> {
        let mut colors = self.colors.clone();
        let mut at = Some(self.slide);
        while let Some(held) = at {
            colors = colors.inside(held).unwrap_or(colors);
            at = held.children.iter().find_map(|child| match child {
                Child::Node(next) if node.path.0.starts_with(&next.path.0) => Some(&**next),
                _ => None,
            });
        }
        colors.slots().to_vec()
    }
}
