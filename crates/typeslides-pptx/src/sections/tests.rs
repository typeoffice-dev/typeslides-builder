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

/// A deck of the probe: its name, its slide list, its sections and what PowerPoint wrote.
type Case<'a> = (&'a str, &'a [i64], &'a [&'a [i64]], &'a str);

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
fn an_empty_section_stays_and_a_first_slide_in_none_begins_the_first_section() {
    let three = [2, 6, 7, 1, 4, 5, 8, 3];
    let four = [5, 3, 1, 8, 7, 4, 6, 2];
    let seven = [2, 7, 8, 5, 1, 6, 4, 3];
    let eight = [6, 3, 4, 5, 1, 8, 2, 7];
    let nine = [4, 7, 5, 1, 8, 2, 3, 6];
    let eleven = [3, 7, 1, 2, 6, 5, 4, 8];
    let cases: &[Case] = &[
        (
            "empty-first",
            &IN_ORDER,
            &[&[], &[1, 2, 3], &[4, 5, 6], &[7, 8]],
            "A: B:1,2,3 C:4,5,6 D:7,8",
        ),
        (
            "empty-middle",
            &IN_ORDER,
            &[&[1, 2, 3], &[], &[4, 5, 6], &[7, 8]],
            "A:1,2,3 B: C:4,5,6 D:7,8",
        ),
        (
            "empty-last",
            &IN_ORDER,
            &[&[1, 2, 3], &[4, 5, 6], &[7, 8], &[]],
            "A:1,2,3 B:4,5,6 C:7,8 D:",
        ),
        (
            "unknown-alone",
            &IN_ORDER,
            &[&[1, 2, 3], &[99], &[4, 5, 6], &[7, 8]],
            "A:1,2,3 B: C:4,5,6 D:7,8",
        ),
        ("empty-all", &IN_ORDER, &[&[], &[]], "A:1,2,3,4,5,6,7,8 B:"),
        ("empty-one", &IN_ORDER, &[&[]], "A:1,2,3,4,5,6,7,8"),
        (
            "empty-between-turned",
            &IN_ORDER,
            &[&[7, 8], &[], &[1, 2, 3], &[], &[4, 5, 6], &[]],
            "B: C:1,2,3 D: E:4,5,6 A:7,8 F:",
        ),
        ("no-slide", &[], &[&[], &[]], "A: B:"),
        (
            "mixed-0",
            &IN_ORDER,
            &[&[5], &[4, 7], &[3], &[2], &[6], &[8]],
            "A:1 D:2 C:3 B:4,5 E:6,7 F:8",
        ),
        (
            "mixed-2",
            &IN_ORDER,
            &[&[2], &[3, 6, 8], &[7]],
            "A:1,2 B:3,4,5,6 C:7,8",
        ),
        (
            "mixed-3",
            &three,
            &[&[2, 6], &[7], &[1], &[4, 5], &[8, 98], &[]],
            "A:2,6 B:7 C:1 D:4,5 E:8,3 F:",
        ),
        (
            "mixed-4",
            &four,
            &[&[8, 6], &[4, 1, 3], &[2, 91, 7]],
            "A:5 B:3,1,8 C:7,4,6,2",
        ),
        (
            "mixed-5",
            &IN_ORDER,
            &[&[1], &[5, 6], &[8]],
            "A:1,2,3,4 B:5,6,7 C:8",
        ),
        (
            "mixed-6",
            &IN_ORDER,
            &[&[1], &[], &[3], &[], &[5, 8], &[91, 2, 7]],
            "A:1 F:2 B: C:3,4 D: E:5,6,7,8",
        ),
        (
            "mixed-7",
            &seven,
            &[&[8, 91], &[3, 7], &[98, 1, 2]],
            "C:2 B:7 A:8,5,1,6,4,3",
        ),
        (
            "mixed-8",
            &eight,
            &[&[6, 8], &[94], &[5], &[3, 4, 1, 7]],
            "A:6 D:3,4 B: C:5,1,8,2,7",
        ),
        (
            "mixed-9",
            &nine,
            &[&[4, 7], &[1, 8], &[6]],
            "A:4,7,5 B:1,8,2,3 C:6",
        ),
        (
            "mixed-10",
            &IN_ORDER,
            &[&[8, 2, 1], &[7, 3, 6, 4], &[97]],
            "A:1,2 B:3,4,5,6,7,8 C:",
        ),
        (
            "mixed-11",
            &eleven,
            &[&[7, 97, 95], &[1, 2], &[6, 5], &[]],
            "A:3,7 B:1,2 C:6,5,4,8 D:",
        ),
    ];
    for (name, slides, sections, expected) in cases {
        assert_eq!(cut(slides, sections).0, *expected, "{name}");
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
