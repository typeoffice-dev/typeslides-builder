//! Naming the pages `pdftocairo` writes.

use std::path::PathBuf;

use typeslides_reference::raster::{RasterError, number_pages};

/// A folder of `count` pages named as `pdftocairo` names them: zero-padded to the width of
/// the last page number.
fn pages_as_written(count: u32) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "typeslides-reference-raster-{count}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("made");
    let width = count.to_string().len();
    for page in 1..=count {
        std::fs::write(
            dir.join(format!("slide-{page:0width$}.png")),
            page.to_string(),
        )
        .expect("written");
    }
    dir
}

#[test]
fn every_page_is_named_once_in_a_deck_of_hundreds() {
    for count in [9, 99, 231, 1200] {
        let dir = pages_as_written(count);
        let pages = number_pages(&dir, count).expect("named");
        let expected: Vec<PathBuf> = (1..=count)
            .map(|page| dir.join(format!("slide-{page}.png")))
            .collect();
        assert_eq!(pages, expected, "{count} pages");
        for (page, path) in (1..=count).zip(&pages) {
            assert_eq!(
                std::fs::read_to_string(path).expect("read"),
                page.to_string()
            );
        }
        std::fs::remove_dir_all(&dir).expect("removed");
    }
}

#[test]
fn pages_that_are_not_one_to_the_count_are_refused_with_the_numbers() {
    let dir = pages_as_written(12);
    std::fs::remove_file(dir.join("slide-07.png")).expect("removed");
    std::fs::write(dir.join("slide-3.png"), "3").expect("written");
    std::fs::write(dir.join("slide-15.png"), "15").expect("written");
    let refused = number_pages(&dir, 12);
    let names = std::fs::read_dir(&dir).expect("listed").count();
    std::fs::remove_dir_all(&dir).expect("removed");
    match refused {
        Err(RasterError::PageNames {
            page_count,
            missing,
            repeated,
            beyond,
            ..
        }) => {
            assert_eq!(
                (page_count, missing, repeated, beyond),
                (12, vec![7], vec![3], vec![15])
            );
        }
        other => panic!("expected PageNames, got {other:?}"),
    }
    assert_eq!(names, 13, "nothing is renamed when the pages are refused");
}

#[test]
fn a_page_count_other_than_the_files_written_is_refused() {
    let dir = pages_as_written(5);
    let refused = number_pages(&dir, 6);
    std::fs::remove_dir_all(&dir).expect("removed");
    assert!(matches!(refused, Err(RasterError::PageNames { ref missing, .. }) if *missing == [6]));
}
