//! A plan following the edits to its deck.

use std::collections::BTreeMap;
use std::mem;

use typeslides_model::deck::Deck;

use super::{ShowPlan, SlideSummary};

/// What an edit changed of a [`ShowPlan`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Followed {
    /// The slides at these places in the deck; every slide stands where it stood.
    Slides(Vec<usize>),
    /// The show itself: slides came, went or moved, or its settings, its custom shows or the slides
    /// it passes over changed.
    Show,
}

impl ShowPlan {
    /// Follows an edit to its deck, now `deck`: the slides `changed` names by their keys are read
    /// again, and every other keeps its summary wherever it stands now. The show settings and the
    /// custom shows are read again when they changed.
    pub fn follow(&mut self, deck: &Deck, changed: impl Fn(&str) -> bool) -> Followed {
        let standing = self.slides.len() == deck.slides.len()
            && (self.slides.iter().zip(&deck.slides)).all(|(kept, slide)| kept.key == slide.key);
        if !standing {
            self.rearrange(deck, changed);
            return Followed::Show;
        }
        let mut read = Vec::new();
        let mut passed_over = false;
        for (index, slide) in deck.slides.iter().enumerate() {
            if changed(&slide.key) {
                let hidden = self.slides[index].hidden;
                self.update(deck, index);
                passed_over |= self.slides[index].hidden != hidden;
                read.push(index);
            }
        }
        let settings = self.settings_differ(deck);
        if settings {
            self.update_settings(deck);
        }
        match settings || (passed_over && !self.hidden_shown) {
            true => Followed::Show,
            false => Followed::Slides(read),
        }
    }

    /// Takes the slides of `deck` in their new places, reading the ones `changed` names and the
    /// ones the plan had no summary of.
    fn rearrange(&mut self, deck: &Deck, changed: impl Fn(&str) -> bool) {
        let seen: Vec<String> = self
            .seen
            .iter()
            .filter_map(|index| Some(self.slides.get(*index)?.key.clone()))
            .collect();
        let mut kept: BTreeMap<String, SlideSummary> = mem::take(&mut self.slides)
            .into_iter()
            .map(|summary| (summary.key.clone(), summary))
            .collect();
        self.slides = (deck.slides.iter().enumerate())
            .filter_map(|(index, slide)| {
                kept.remove(&slide.key)
                    .filter(|_| !changed(&slide.key))
                    .or_else(|| SlideSummary::of(deck, index))
            })
            .collect();
        self.seen = seen
            .iter()
            .filter_map(|key| self.slides.iter().position(|slide| slide.key == *key))
            .collect();
        self.update_settings(deck);
    }
}
