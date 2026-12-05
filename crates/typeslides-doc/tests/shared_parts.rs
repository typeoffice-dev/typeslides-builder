//! A build after an edit takes the chart, extended chart and diagram parts of the slides it did
//! not write as the very parts the build before held, so the cost of an edit does not grow with
//! the parts the deck holds.

use std::path::Path;

use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_model::held::Held;
use typeslides_doc::{DeckModel, ENTRY, Memo, read_folder};

fn feature_deck() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/feature-deck/deck"))
        .expect("the feature deck reads")
}

/// How many of the parts of `a` are the very parts `b` holds in the same places.
fn same<T>(a: &[Held<T>], b: &[Held<T>]) -> usize {
    a.iter().zip(b).filter(|(x, y)| Held::ptr_eq(x, y)).count()
}

#[test]
fn an_edit_leaves_the_parts_of_the_other_slides_the_very_parts_they_were() {
    let mut files = feature_deck();
    let mut memo = Memo::default();
    let first = memo.build(&files, ENTRY, None, &Changed::All).unwrap();
    let first_model = DeckModel::of(&first);
    assert!(
        first_model.deck.charts.len() > 10
            && first_model.deck.extended_charts.len() > 5
            && !first_model.deck.diagrams.is_empty(),
        "the deck holds charts, extended charts and diagrams: {} {} {}",
        first_model.deck.charts.len(),
        first_model.deck.extended_charts.len(),
        first_model.deck.diagrams.len()
    );
    let path = "sections/text/runs.tsx";
    let text = String::from_utf8(files[path].clone()).unwrap();
    files.insert(
        path.into(),
        text.replacen(
            "title=\"Run formatting\"",
            "title=\"Run formatting edited\"",
            1,
        )
        .into_bytes(),
    );
    let changed = Changed::Files([path.to_string()].into_iter().collect());
    let second = memo.build(&files, ENTRY, None, &changed).unwrap();
    let second_model = DeckModel::of(&second);
    assert_eq!(
        first_model.deck.charts.len(),
        second_model.deck.charts.len()
    );
    assert_eq!(
        same(&first_model.deck.charts, &second_model.deck.charts),
        first_model.deck.charts.len()
    );
    assert_eq!(
        same(
            &first_model.deck.extended_charts,
            &second_model.deck.extended_charts
        ),
        first_model.deck.extended_charts.len()
    );
    assert_eq!(
        same(&first_model.deck.diagrams, &second_model.deck.diagrams),
        first_model.deck.diagrams.len()
    );
}
