//! What the parts of a deck refer to, read as lists of relationships.

use std::sync::Arc;

use typecore_model::parts::ThemeOverride;
use typecore_model::relationship::{RelTarget, Relationship};

use super::{Deck, Layout, Master, Notes, Slide};

impl Deck {
    /// The relationships of the part `target` names, where that is a chart, an extended chart or
    /// a diagram of the deck; none for any other target. What those relationships target in turn
    /// is not followed.
    pub fn target_rels(&self, target: &RelTarget) -> impl Iterator<Item = &Relationship> {
        let (chart, extended, diagram) = match target {
            RelTarget::Chart(i) => (self.charts.get(*i), None, None),
            RelTarget::ExtendedChart(i) => (None, self.extended_charts.get(*i), None),
            RelTarget::Diagram(i) => (None, None, self.diagrams.get(*i)),
            RelTarget::Asset(_)
            | RelTarget::External(_)
            | RelTarget::Internal(_)
            | RelTarget::Workbook
            | RelTarget::Product(_) => (None, None, None),
        };
        let charts = chart.into_iter().flat_map(|c| c.all_rels());
        let extended = extended.into_iter().flat_map(|c| c.all_rels());
        let diagrams = diagram.into_iter().flat_map(|d| d.all_rels());
        charts.chain(extended).chain(diagrams).flatten()
    }

    /// Every relationship list of the deck, in the order its parts are written.
    pub fn all_rels(&self) -> Vec<&[Relationship]> {
        let mut out: Vec<&[Relationship]> = vec![&self.presentation_rels];
        for m in &self.masters {
            out.push(&m.rels);
            out.extend(m.layouts.iter().flat_map(Layout::all_rels));
            out.push(&m.theme_rels);
        }
        if let Some(nm) = &self.notes_master {
            out.push(&nm.rels);
            out.push(&nm.theme_rels);
        }
        if let Some(hm) = &self.handout_master {
            out.push(&hm.rels);
            out.push(&hm.theme_rels);
        }
        for s in &self.slides {
            out.extend(s.all_rels());
        }
        out.extend(self.diagrams.iter().flat_map(|d| d.all_rels()));
        out.extend(
            self.charts
                .iter()
                .filter_map(|c| c.user_shapes.as_ref())
                .map(|u| u.rels.as_slice()),
        );
        let charts = self.charts.iter().map(|c| c.theme_override.as_ref());
        let extended = self.extended_charts.iter();
        let overrides = charts.chain(extended.map(|c| c.theme_override.as_ref()));
        out.extend(overrides.map(ThemeOverride::rels_of));
        out.push(&self.presentation_properties_rels);
        out.push(&self.view_properties_rels);
        out.push(&self.table_styles_rels);
        out.push(&self.theme_variant_rels);
        // The charts' lists come last: a workbook target is resolved by the chart's place
        // among them.
        out.extend(self.extended_charts.iter().map(|c| c.rels.as_slice()));
        out.extend(self.charts.iter().map(|c| c.rels.as_slice()));
        out
    }

    /// The lists of [`Deck::all_rels`] to change, in no order that means anything. A part other
    /// decks share with this one is copied for it.
    pub fn all_rels_mut(&mut self) -> Vec<&mut Vec<Relationship>> {
        let mut out = vec![
            &mut self.presentation_rels,
            &mut self.presentation_properties_rels,
            &mut self.view_properties_rels,
            &mut self.table_styles_rels,
            &mut self.theme_variant_rels,
        ];
        for master in &mut self.masters {
            out.extend([&mut master.rels, &mut master.theme_rels]);
            for layout in &mut master.layouts {
                out.push(&mut layout.rels);
                out.extend(override_rels_mut(&mut layout.theme_override));
            }
        }
        if let Some(master) = &mut self.notes_master {
            out.extend([&mut master.rels, &mut master.theme_rels]);
        }
        if let Some(master) = &mut self.handout_master {
            out.extend([&mut master.rels, &mut master.theme_rels]);
        }
        for slide in self.slides.iter_mut().map(Arc::make_mut) {
            out.extend([&mut slide.rels, &mut slide.comment_rels]);
            out.extend(override_rels_mut(&mut slide.theme_override));
            if let Some(notes) = &mut slide.notes {
                out.push(&mut notes.rels);
                out.extend(override_rels_mut(&mut notes.theme_override));
            }
        }
        for chart in self.charts.iter_mut().map(|held| &mut **held) {
            out.push(&mut chart.rels);
            out.extend(chart.user_shapes.as_mut().map(|shapes| &mut shapes.rels));
            out.extend(override_rels_mut(&mut chart.theme_override));
        }
        for chart in self.extended_charts.iter_mut().map(|held| &mut **held) {
            out.push(&mut chart.rels);
            out.extend(override_rels_mut(&mut chart.theme_override));
        }
        for diagram in self.diagrams.iter_mut().map(|held| &mut **held) {
            out.extend([&mut diagram.data_rels, &mut diagram.drawing_rels]);
        }
        out
    }
}

/// What the theme override of a part refers to, to change.
fn override_rels_mut(theme_override: &mut Option<ThemeOverride>) -> Option<&mut Vec<Relationship>> {
    theme_override.as_mut().map(|over| &mut over.rels)
}

impl Master {
    /// The lists of relationships of the master and its theme. Its layouts have their own
    /// ([`Layout::all_rels`]).
    pub fn own_rels(&self) -> [&[Relationship]; 2] {
        [&self.rels, &self.theme_rels]
    }
}

impl Layout {
    /// The lists of relationships of the layout and its theme override.
    pub fn all_rels(&self) -> [&[Relationship]; 2] {
        [
            &self.rels,
            ThemeOverride::rels_of(self.theme_override.as_ref()),
        ]
    }
}

impl Slide {
    /// The lists of relationships of the slide, its theme override, its comments, its notes page
    /// and that page's theme override.
    pub fn all_rels(&self) -> [&[Relationship]; 5] {
        let [notes, notes_override] = self.notes.as_ref().map_or([&[][..]; 2], Notes::all_rels);
        [
            &self.rels,
            ThemeOverride::rels_of(self.theme_override.as_ref()),
            &self.comment_rels,
            notes,
            notes_override,
        ]
    }
}

impl Notes {
    /// The lists of relationships of the page and its theme override.
    pub fn all_rels(&self) -> [&[Relationship]; 2] {
        [
            &self.rels,
            ThemeOverride::rels_of(self.theme_override.as_ref()),
        ]
    }
}
