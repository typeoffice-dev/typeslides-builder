//! Which placeholder of its layout each placeholder of an authored slide goes with
//! (`docs/design/component-model.md`, 「슬라이드 레이아웃」).

use typeslides_model::placeholders::{LayoutSlots, ORPHAN_INDEX, PlaceholderContent, Sought};
use typeslides_model::schema::p::PlaceholderType as T;

/// The index each of `sought` goes to on a layout of the placeholders `layout`; none for one that
/// keeps its own.
fn assigned(layout: &[(T, Option<i64>)], sought: &[Sought]) -> Vec<Option<i64>> {
    let slots: LayoutSlots = layout.iter().cloned().collect();
    let found = slots.assign(sought);
    found.into_iter().map(|slot| Some(slot?.idx)).collect()
}

/// The indexes authored shapes without a box of their own go to.
fn shapes(layout: &[(T, Option<i64>)], sought: &[(T, Option<i64>)]) -> Vec<Option<i64>> {
    let sought = sought.iter().cloned();
    let sought: Vec<Sought> = sought.map(|(ty, idx)| Sought::shape(ty, idx)).collect();
    assigned(layout, &sought)
}

#[test]
fn a_placeholder_goes_to_the_one_of_its_index_and_type() {
    let layout = [
        (T::Title, None),
        (T::Body, Some(1)),
        (T::Body, Some(2)),
        (T::Ftr, Some(11)),
    ];
    let slide = [
        (T::Ftr, Some(11)),
        (T::Body, Some(2)),
        (T::Title, None),
        (T::Body, Some(1)),
    ];
    assert_eq!(
        shapes(&layout, &slide),
        [Some(11), Some(2), Some(0), Some(1)]
    );
    // Two that state one index and its type share it.
    let twice = [(T::Body, Some(2)), (T::Body, Some(2))];
    assert_eq!(shapes(&layout, &twice), [Some(2), Some(2)]);
}

/// A template numbers its footers and its bodies its own way.
#[test]
fn a_placeholder_of_an_index_the_layout_lacks_goes_to_the_next_free_one_of_its_type() {
    let layout = [
        (T::Ftr, Some(4)),
        (T::Title, Some(20)),
        (T::Body, Some(13)),
        (T::Body, Some(14)),
        (T::Obj, Some(15)),
    ];
    let slide = [
        (T::Title, None),
        (T::Body, Some(1)),
        (T::Body, Some(14)),
        (T::Ftr, Some(11)),
        (T::SldNum, Some(12)),
    ];
    assert_eq!(
        shapes(&layout, &slide),
        [Some(20), Some(13), Some(14), Some(4), None]
    );
}

/// The index of a component's own stands for a content placeholder of the template: the footer does
/// not go into it.
#[test]
fn an_index_whose_placeholder_takes_another_content_is_passed_over() {
    let layout = [
        (T::Pic, Some(1)),
        (T::Body, Some(11)),
        (T::Ftr, Some(3)),
        (T::SubTitle, Some(5)),
    ];
    let slide = [(T::SubTitle, Some(1)), (T::Ftr, Some(11))];
    assert_eq!(shapes(&layout, &slide), [Some(5), Some(3)]);
}

/// The one of the same type keeps the index both state; the other goes on.
#[test]
fn an_index_goes_to_the_placeholder_of_its_type_first() {
    let slide = [(T::SubTitle, Some(1)), (T::Body, Some(1))];
    let layout = [(T::Title, None), (T::Body, Some(1)), (T::Body, Some(13))];
    assert_eq!(shapes(&layout, &slide), [Some(13), Some(1)]);
    // With nowhere to go it keeps its index, which is the other's too.
    assert_eq!(shapes(&layout[..2], &slide), [None, Some(1)]);
}

#[test]
fn a_placeholder_without_a_box_goes_to_a_free_one_that_takes_what_it_holds() {
    let layout = [
        (T::Title, None),
        (T::Pic, Some(10)),
        (T::Obj, Some(13)),
        (T::Obj, Some(14)),
    ];
    let picture = Sought {
        holds: Some(PlaceholderContent::Picture),
        ..Sought::shape(T::Pic, Some(1))
    };
    let slide = [
        Sought::shape(T::Body, Some(1)),
        picture.clone(),
        picture,
        Sought::shape(T::Dt, Some(10)),
        Sought::shape(T::Body, Some(2)),
    ];
    assert_eq!(
        assigned(&layout, &slide),
        [Some(13), Some(10), Some(14), None, None]
    );
    // One with a box of its own is drawn without the layout's.
    let placed = Sought {
        placed: true,
        ..Sought::shape(T::Body, Some(1))
    };
    assert_eq!(assigned(&layout, &[placed]), [None]);
}

/// A table or a chart in a placeholder of no type is content of the body, whichever.
#[test]
fn content_not_told_apart_goes_into_any_placeholder_of_the_body() {
    let frame = |idx| Sought {
        holds: None,
        ..Sought::shape(T::Obj, Some(idx))
    };
    let layout = [(T::Title, None), (T::Tbl, Some(14)), (T::Chart, Some(15))];
    assert_eq!(
        assigned(&layout, &[frame(15), frame(0), frame(3)]),
        [Some(15), Some(14), None]
    );
}

/// A placeholder a file states goes where its index says, whatever that takes, and one of the
/// author's does not go there too.
#[test]
fn a_stated_index_holds() {
    let stated = |ty, idx| Sought {
        stated: true,
        ..Sought::shape(ty, idx)
    };
    let layout = [(T::Title, None), (T::Body, Some(1)), (T::Body, Some(2))];
    let slide = [
        Sought::shape(T::Body, Some(9)),
        stated(T::Pic, Some(1)),
        stated(T::Body, Some(7)),
    ];
    assert_eq!(assigned(&layout, &slide), [Some(2), Some(1), None]);
}

#[test]
fn an_orphan_goes_with_none() {
    let layout = [(T::Title, None), (T::Body, Some(ORPHAN_INDEX))];
    let slide = [(T::Title, Some(ORPHAN_INDEX)), (T::Body, Some(1))];
    assert_eq!(shapes(&layout, &slide), [None, None]);
}

/// The first of an index is the layout's of that index: another after it is out of reach.
#[test]
fn a_second_placeholder_of_an_index_is_no_ones() {
    let layout = [(T::Title, None), (T::Body, None), (T::SubTitle, Some(0))];
    let slide = [(T::Body, None), (T::SubTitle, Some(1)), (T::Title, None)];
    assert_eq!(shapes(&layout, &slide), [None, None, Some(0)]);
}

/// A slide and its layout hold as many placeholders as their bytes write.
#[test]
fn many_placeholders_are_gone_through_once() {
    const MANY: i64 = 200_000;
    let layout: Vec<_> = (0..MANY).map(|i| (T::Body, Some(MANY + i))).collect();
    let slide: Vec<_> = (0..MANY).map(|i| (T::Body, Some(i))).collect();
    let want: Vec<_> = (0..MANY).map(|i| Some(MANY + i)).collect();
    assert!(shapes(&layout, &slide) == want);
    let texts: Vec<_> = (0..MANY).map(|i| (T::SubTitle, Some(i))).collect();
    assert!(shapes(&layout, &texts) == want);
}
