//! The layout of a deck a build that followed an edit made: the slides built again laid out,
//! every other one as the last layout left it ([`LayoutMemo::lay_out_again`]).

use super::*;
use typecore_registry::layout::LayoutPlan;
use typecore_registry::part::PartOrder;
use typeslides_registry::kinds::SLIDE;

/// What laying out the slides of a deck built again gave: the layout of the deck, and what the
/// memo keeps of it ([`LayoutMemo::keep`]).
pub(crate) struct Relaid {
    pub(crate) info: LayoutInfo,
    /// The slides laid out, by position, which are not the very slides the last layout was given:
    /// the ones whose hash is not the last build's.
    pub(crate) fresh: Vec<usize>,
    slides: Vec<(usize, Kept)>,
    /// The deck's masters, where one of them stands otherwise.
    masters: Option<Vec<Master>>,
    fonts: FontsSeen,
    laid_out: u64,
    drawn: smartart::Drawn,
}

impl LayoutMemo {
    /// Lays out the slides at `slides` of `deck`, the deck the last layout left, `info` being
    /// what it found, with these slides as a build made them again: `plan` places their parts,
    /// in `order`, and every other part's plan is the one laid out then. The masters at `masters`
    /// hold otherwise too and have no plan; a slide that inherits from one and that a plan lays
    /// out or whose diagrams are drawn is laid out again from what the last layout was given. It
    /// changes nothing here. `None` where the whole deck is to be laid out: with another font set
    /// or other files under `fonts/`, for a slide whose text asked for a family another face
    /// answers and did not before, or no longer asks for one it did, and where a slide does not
    /// lay out.
    ///
    /// Run in steps (`typecore_registry::steps`): it yields before each slide it lays out and
    /// after each diagram it draws.
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn lay_out_again(
        &self,
        deck: &mut Deck,
        (plan, order): (&LayoutPlan, &PartOrder),
        (slides, masters): (&[usize], &[usize]),
        info: &LayoutInfo,
        files: &dyn DocumentFiles,
        fonts: Option<&Arc<AppFonts>>,
        folder: &mut DocumentFaces,
    ) -> Option<Relaid> {
        let last = self.last.as_deref()?;
        if !last.fonts.is(fonts)
            || last.slides.len() != deck.slides.len()
            || info.parts.len() != plan.parts.len()
        {
            return None;
        }
        // Read before measuring: a face arriving meanwhile makes the next layout measure again.
        let measured_with = FontsSeen::of(fonts);
        let report = Arc::new(FontReport::default());
        let (faces, unread_faces) = faces_of(deck, files, fonts, folder, &report).ok()?;
        if folder.folder_faces() != last.folder || unread_faces != info.unread_faces {
            return None;
        }
        // Nothing is measured yet; what building the chain asked belongs to no slide.
        substitutions(&report);
        report.take_installed();
        report.take_asked();
        let kinsoku = deck_kinsoku(&deck.presentation);
        let measuring = Measuring {
            faces: &faces,
            kinsoku: &kinsoku,
            report: &report,
            size: slide_size(&deck.presentation),
        };
        let mut relaid = Relaid {
            info: info.clone(),
            fresh: Vec::new(),
            slides: Vec::with_capacity(slides.len()),
            masters: (!masters.is_empty()).then(|| deck.masters.clone()),
            fonts: measured_with,
            laid_out: 0,
            drawn: smartart::Drawn::default(),
        };
        let follows = |kept: &Kept| {
            let master = kept.inherits.map(|(m, _)| m);
            master.is_some_and(|m| masters.contains(&m))
        };
        let mut again: Vec<usize> = slides.to_vec();
        if !masters.is_empty() {
            for (s, kept) in last.slides.iter().enumerate() {
                let laid = kept.part.is_some() || !kept.drawings.is_empty();
                if laid && follows(kept) && slides.binary_search(&s).is_err() {
                    deck.slides[s] = Arc::clone(kept.given.as_ref()?);
                    smartart::undraw_slide(deck, s, &kept.drawings);
                    again.push(s);
                }
            }
            again.sort_unstable();
        }
        for s in again {
            yield_now().await;
            let before = last.slides.get(s)?;
            let mut kept = Kept {
                inherits: inherits(deck, s),
                given: Some(Arc::clone(deck.slides.get(s)?)),
                ..Kept::default()
            };
            // Where the slide layout and the master stand, a slide on the layout it was on has
            // what it inherited, and the very slide given then is laid out as it was.
            let stands = before.inherits == kept.inherits && !follows(&kept);
            let context = stands.then_some(before);
            let taken = context.filter(|before| before.given_as(deck, s));
            if taken.is_none() {
                relaid.fresh.push(s);
            }
            let place = plan.place(order, SLIDE, &deck.slides[s].key);
            if place.is_some() != before.part.is_some() {
                return None;
            }
            if let Some(place) = place {
                let (part, reused) = measuring.slide(deck, s, &plan.parts[place], taken).ok()?;
                relaid.laid_out += u64::from(!reused);
                relaid.info.parts[place] = Arc::clone(&part.info);
                kept.part = Some(part);
            }
            let drawn = &mut relaid.drawn;
            kept.drawings = smartart::draw_slide(deck, s, &measuring, taken, context, drawn)
                .await
                .ok()?;
            if !kept.answered_as(before) {
                return None;
            }
            let notes = &mut relaid.info.diagram_notes;
            let from = notes.partition_point(|note| note.slide < s);
            let to = notes.partition_point(|note| note.slide <= s);
            notes.splice(from..to, kept.drawings.iter().flat_map(|d| notes_of(s, d)));
            kept.laid = deck.slides.get(s).cloned();
            relaid.slides.push((s, kept));
        }
        Some(relaid)
    }

    /// Makes the layout [`LayoutMemo::lay_out_again`] gave the last one, as a layout of the whole
    /// deck would leave it, and answers what it found of the deck.
    pub(crate) fn keep(&mut self, relaid: Relaid) -> LayoutInfo {
        let Relaid {
            info,
            fresh,
            slides,
            masters,
            fonts,
            laid_out,
            drawn,
        } = relaid;
        // A memo forked from this one keeps the last layout as it stands, on a copy of its own.
        let Some(last) = self.last.as_mut().map(Arc::make_mut) else {
            return info;
        };
        last.fonts = fonts;
        if let Some(masters) = masters {
            last.masters = masters;
        }
        for (s, kept) in slides {
            if let Some(held) = last.slides.get_mut(s) {
                last.drawings = last.drawings - held.drawings.len() + kept.drawings.len();
                *held = kept;
            }
        }
        // Every other slide's layout and drawings stand.
        self.laid_out += laid_out;
        self.reused += last.planned as u64 - laid_out;
        self.drawn += drawn.drawn;
        self.drawings_reused += last.drawings as u64 - drawn.drawn;
        self.hashed += fresh.len() as u64;
        self.fresh = fresh;
        self.reused_from.clear();
        info
    }
}

impl Kept {
    /// Whether the text of this slide and of its diagrams was answered by the faces `other`'s
    /// was, where another face than the one it names answered: what a layout reports of the
    /// deck's fonts then stands.
    fn answered_as(&self, other: &Kept) -> bool {
        fn part(kept: &Kept) -> impl Iterator<Item = &FontSubstitution> {
            kept.part.iter().flat_map(|p| &p.measured.rows)
        }
        fn drawings(kept: &Kept) -> impl Iterator<Item = &FontSubstitution> {
            kept.drawings.iter().flat_map(|d| &d.rows)
        }
        let installed = |kept: &Kept| {
            let mut uses = InstalledUses::default();
            kept.installed().for_each(|record| uses.add(0, record));
            uses
        };
        part(self).eq(part(other))
            && drawings(self).eq(drawings(other))
            && installed(self) == installed(other)
    }
}
