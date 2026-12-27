use super::*;

fn ids(of: &[i64]) -> Vec<Option<i64>> {
    of.iter().copied().map(Some).collect()
}

/// The sections of slides whose list names them in the order `slides`, each by its name `A`,
/// `B` and so on with its slides, for the slides `sections` lists.
fn cut(slides: &[i64], sections: &[&[i64]]) -> (String, Arrangement) {
    let listed: Vec<_> = sections.iter().map(|s| ids(s)).collect();
    let arranged = arrange(&ids(slides), &listed);
    let mut rest = slides.iter();
    let cut: Vec<String> = arranged
        .runs
        .iter()
        .map(|&(at, count)| {
            let held: Vec<String> = rest.by_ref().take(count).map(ToString::to_string).collect();
            format!("{}:{}", char::from(b'A' + at as u8), held.join(","))
        })
        .collect();
    assert_eq!(rest.next(), None, "every slide stands in a section");
    (cut.join(" "), arranged)
}

const IN_ORDER: [i64; 8] = [1, 2, 3, 4, 5, 6, 7, 8];

/// Every expectation is what PowerPoint 16.114 wrote for the deck of the same name
/// (`testing/powerpoint-probes/sections`).
#[test]
fn a_slide_in_no_section_stands_in_the_section_of_the_slide_before_it() {
    for (name, sections, expected) in [
        (
            "clean",
            [&[1, 2, 3][..], &[4, 5, 6], &[7, 8]],
            "A:1,2,3 B:4,5,6 C:7,8",
        ),
        (
            "stray-first",
            [&[2, 3], &[4, 5, 6], &[7, 8]],
            "A:1,2,3 B:4,5,6 C:7,8",
        ),
        (
            "stray-section-start",
            [&[1, 2, 3], &[5, 6], &[7, 8]],
            "A:1,2,3,4 B:5,6 C:7,8",
        ),
        (
            "stray-last",
            [&[1, 2, 3], &[4, 5, 6], &[7]],
            "A:1,2,3 B:4,5,6 C:7,8",
        ),
        (
            "stray-several",
            [&[1, 3], &[6], &[7]],
            "A:1,2,3,4,5 B:6 C:7,8",
        ),
        (
            "stray-first-two",
            [&[3], &[4, 5, 6], &[7, 8]],
            "A:1,2,3 B:4,5,6 C:7,8",
        ),
        (
            "stray-all-of-one",
            [&[1, 2, 3], &[], &[7, 8]],
            "A:1,2,3,4,5,6 B: C:7,8",
        ),
    ] {
        assert_eq!(cut(&IN_ORDER, &sections).0, expected, "{name}");
    }
}

#[test]
fn the_slide_list_gives_the_order_and_a_section_begins_at_its_first_slide() {
    for (name, slides, sections, expected) in [
        (
            "order-one-moved",
            [5, 1, 2, 3, 4, 6, 7, 8],
            [&[1, 2, 3][..], &[4, 5, 6], &[7, 8]],
            "B:5 A:1,2,3,4,6 C:7,8",
        ),
        (
            "order-within",
            IN_ORDER,
            [&[1, 2, 3], &[6, 4, 5], &[7, 8]],
            "A:1,2,3 B:4,5,6 C:7,8",
        ),
        (
            "order-sections",
            IN_ORDER,
            [&[7, 8], &[1, 2, 3], &[4, 5, 6]],
            "B:1,2,3 C:4,5,6 A:7,8",
        ),
        (
            "order-mixed",
            IN_ORDER,
            [&[1, 3, 5], &[2, 4, 6], &[7, 8]],
            "A:1 B:2,3,4,5,6 C:7,8",
        ),
        (
            "order-reversed",
            IN_ORDER,
            [&[8, 7, 6], &[5, 4, 3], &[2, 1]],
            "C:1,2 B:3,4,5 A:6,7,8",
        ),
    ] {
        assert_eq!(cut(&slides, &sections).0, expected, "{name}");
    }
}

#[test]
fn what_was_put_right_is_said_by_slide() {
    let (_, clean) = cut(&IN_ORDER, &[&[1, 2, 3], &[4, 5, 6], &[7, 8]]);
    assert_eq!(
        clean,
        Arrangement {
            runs: vec![(0, 3), (1, 3), (2, 2)],
            ..Arrangement::default()
        }
    );
    let (_, mixed) = cut(&IN_ORDER, &[&[1, 3, 99], &[2, 4], &[8]]);
    assert_eq!(mixed.strays, [4, 5, 6]);
    assert_eq!(mixed.moved, [2]);
    assert!(mixed.repeated.is_empty());
    assert_eq!(mixed.unknown, 1);
    assert!(!mixed.reordered);
    assert!(cut(&IN_ORDER, &[&[5], &[1]]).1.reordered);
}

#[test]
fn a_presentation_without_a_section_list_has_no_sections() {
    assert_eq!(arrange(&ids(&IN_ORDER), &[]), Arrangement::default());
}

#[test]
fn slides_without_an_identifier_or_with_one_of_another_slide_keep_their_place() {
    let arranged = arrange(&[None, Some(1), Some(1), None], &[ids(&[1]), vec![None]]);
    assert_eq!(arranged.runs, [(0, 4), (1, 0)]);
    assert_eq!(arranged.unknown, 1);
}

#[test]
fn a_list_that_names_a_slide_twice_gives_no_sections() {
    for (name, sections) in [
        ("twice-later", [&[1, 2, 3][..], &[3, 4, 5, 6], &[7, 8]]),
        ("twice-earlier", [&[1, 2, 3, 5], &[4, 5, 6], &[7, 8]]),
        ("twice-in-one", [&[1, 2, 2, 3], &[4, 5, 6], &[7, 8]]),
    ] {
        let listed: Vec<_> = sections.iter().map(|s| ids(s)).collect();
        let arranged = arrange(&ids(&IN_ORDER), &listed);
        assert!(arranged.runs.is_empty(), "{name}");
        assert_eq!(arranged.repeated.len(), 1, "{name}");
    }
}

#[test]
fn long_lists_are_settled_in_one_walk() {
    let slides: Vec<i64> = (0..5_000).collect();
    let again = arrange(&ids(&slides), &vec![ids(&[7; 100]); 5_000]);
    assert!(again.runs.is_empty());
    assert_eq!(again.repeated, [7]);
    let unknown = arrange(&ids(&slides), &vec![ids(&[-1; 100]); 5_000]);
    assert_eq!(unknown.runs.len(), 5_000);
    assert_eq!(unknown.runs[0], (0, 5_000));
    assert_eq!(unknown.unknown, 500_000);
}
