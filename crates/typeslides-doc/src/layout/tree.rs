//! Finding a laid-out element in a part's shape tree.

use std::sync::Arc;

use typecore_layout::LeafSize;
use typecore_registry::layout::ElementKind;
use typeslides_model::deck::Deck;
use typeslides_model::schema::p;
use typeslides_registry::layout::PartRef;

pub(crate) fn tree_of(deck: &Deck, part: PartRef) -> Option<&p::GroupShape> {
    let c_sld = match part {
        PartRef::Master(m) => deck.masters.get(m)?.master.c_sld.as_deref(),
        PartRef::Layout { master, layout } => deck
            .masters
            .get(master)?
            .layouts
            .get(layout)?
            .layout
            .c_sld
            .as_deref(),
        PartRef::Slide(s) => deck.slides.get(s)?.slide.c_sld.as_deref(),
        PartRef::NotesMaster => deck.notes_master.as_ref()?.master.c_sld.as_deref(),
        PartRef::HandoutMaster => deck.handout_master.as_ref()?.master.c_sld.as_deref(),
    };
    c_sld?.sp_tree.as_deref()
}

pub(super) fn tree_of_mut(deck: &mut Deck, part: PartRef) -> Option<&mut p::GroupShape> {
    let c_sld = match part {
        PartRef::Master(m) => deck.masters.get_mut(m)?.master.c_sld.as_deref_mut(),
        PartRef::Layout { master, layout } => deck
            .masters
            .get_mut(master)?
            .layouts
            .get_mut(layout)?
            .layout
            .c_sld
            .as_deref_mut(),
        PartRef::Slide(s) => Arc::make_mut(deck.slides.get_mut(s)?)
            .slide
            .c_sld
            .as_deref_mut(),
        PartRef::NotesMaster => deck.notes_master.as_mut()?.master.c_sld.as_deref_mut(),
        PartRef::HandoutMaster => deck.handout_master.as_mut()?.master.c_sld.as_deref_mut(),
    };
    c_sld?.sp_tree.as_deref_mut()
}

/// The shape-tree entry at `location`.
pub(crate) fn entry_at<'a>(
    tree: &'a p::GroupShape,
    location: &[usize],
) -> Option<&'a p::GroupShapeChoiceChoice> {
    let (first, rest) = location.split_first()?;
    let entry = tree.choice.get(*first)?;
    if rest.is_empty() {
        return Some(entry);
    }
    match entry {
        p::GroupShapeChoiceChoice::GrpSp(g) => entry_at(g, rest),
        _ => None,
    }
}

pub(super) fn entry_at_mut<'a>(
    tree: &'a mut p::GroupShape,
    location: &[usize],
) -> Option<&'a mut p::GroupShapeChoiceChoice> {
    let (first, rest) = location.split_first()?;
    let entry = tree.choice.get_mut(*first)?;
    if rest.is_empty() {
        return Some(entry);
    }
    match entry {
        p::GroupShapeChoiceChoice::GrpSp(g) => entry_at_mut(g, rest),
        _ => None,
    }
}

pub(super) fn kind_of(entry: &p::GroupShapeChoiceChoice) -> Option<ElementKind> {
    match entry {
        p::GroupShapeChoiceChoice::Sp(_) => Some(ElementKind::Shape),
        p::GroupShapeChoiceChoice::Pic(_) => Some(ElementKind::Picture),
        p::GroupShapeChoiceChoice::GraphicFrame(_) => Some(ElementKind::Frame),
        p::GroupShapeChoiceChoice::CxnSp(_) => Some(ElementKind::Connector),
        p::GroupShapeChoiceChoice::GrpSp(_) => Some(ElementKind::Group),
        p::GroupShapeChoiceChoice::ContentPart(_) | p::GroupShapeChoiceChoice::ContentPart14(_) => {
            None
        }
    }
}

/// The size an entry's own frame states, in EMU.
pub(super) fn own_extent(entry: &p::GroupShapeChoiceChoice) -> LeafSize {
    let ext = match entry {
        p::GroupShapeChoiceChoice::Sp(s) => s
            .sp_pr
            .as_deref()
            .and_then(|x| x.xfrm.as_deref())
            .and_then(|x| x.ext.as_deref()),
        p::GroupShapeChoiceChoice::Pic(s) => s
            .sp_pr
            .as_deref()
            .and_then(|x| x.xfrm.as_deref())
            .and_then(|x| x.ext.as_deref()),
        p::GroupShapeChoiceChoice::CxnSp(s) => s
            .sp_pr
            .as_deref()
            .and_then(|x| x.xfrm.as_deref())
            .and_then(|x| x.ext.as_deref()),
        p::GroupShapeChoiceChoice::GraphicFrame(s) => {
            s.xfrm.as_deref().and_then(|x| x.ext.as_deref())
        }
        p::GroupShapeChoiceChoice::GrpSp(g) => g
            .grp_sp_pr
            .as_deref()
            .and_then(|x| x.xfrm.as_deref())
            .and_then(|x| x.ext.as_deref()),
        p::GroupShapeChoiceChoice::ContentPart(_) | p::GroupShapeChoiceChoice::ContentPart14(_) => {
            None
        }
    };
    LeafSize {
        width: ext.and_then(|e| e.cx).map_or(0.0, |c| c.0 as f64),
        height: ext.and_then(|e| e.cy).map_or(0.0, |c| c.0 as f64),
    }
}
