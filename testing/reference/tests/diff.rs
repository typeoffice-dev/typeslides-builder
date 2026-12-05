//! The per-slide difference figure and its verdict against the tolerance.

use std::io::BufWriter;

use typeslides_reference::compare::read_pairs;
use typeslides_reference::diff::{
    Difference, Rgb, Verdict, difference, nearest, read_png, verdict,
};

fn image(width: u32, height: u32, fill: u8) -> Rgb {
    Rgb {
        width,
        height,
        pixels: vec![fill; (width * height * 3) as usize],
    }
}

#[test]
fn identical_renders_differ_in_nothing() {
    assert_eq!(
        difference(&image(4, 3, 200), &image(4, 3, 200)),
        Difference::NONE
    );
}

#[test]
fn one_changed_channel_is_one_pixel_and_its_delta() {
    let a = image(4, 3, 200);
    let mut b = a.clone();
    b.pixels[3 * 5 + 2] = 190;
    assert_eq!(
        difference(&a, &b),
        Difference {
            pixels: 1,
            max_delta: 10,
            size_mismatch: false
        }
    );
}

#[test]
fn renders_of_different_sizes_differ_everywhere() {
    let found = difference(&image(4, 3, 0), &image(5, 3, 0));
    assert!(found.size_mismatch);
    assert_eq!(found.pixels, 15);
}

#[test]
fn a_difference_no_larger_than_the_tolerance_is_within_it() {
    let tolerance = Difference {
        pixels: 10,
        max_delta: 4,
        size_mismatch: false,
    };
    assert_eq!(verdict(Difference::NONE, Difference::NONE), Verdict::Within);
    assert_eq!(verdict(tolerance, tolerance), Verdict::Within);
}

#[test]
fn more_pixels_or_a_larger_delta_than_the_tolerance_exceeds_it() {
    let tolerance = Difference {
        pixels: 10,
        max_delta: 4,
        size_mismatch: false,
    };
    assert_eq!(
        verdict(
            Difference {
                pixels: 11,
                ..tolerance
            },
            tolerance
        ),
        Verdict::Exceeds
    );
    assert_eq!(
        verdict(
            Difference {
                max_delta: 5,
                ..tolerance
            },
            tolerance
        ),
        Verdict::Exceeds
    );
    assert_eq!(
        verdict(
            Difference {
                pixels: 1,
                max_delta: 1,
                size_mismatch: false
            },
            Difference::NONE
        ),
        Verdict::Exceeds
    );
}

#[test]
fn a_size_mismatch_exceeds_any_tolerance() {
    let found = Difference {
        pixels: 1,
        max_delta: 1,
        size_mismatch: true,
    };
    let tolerance = Difference {
        pixels: u64::MAX,
        max_delta: u8::MAX,
        size_mismatch: false,
    };
    assert_eq!(verdict(found, tolerance), Verdict::Exceeds);
}

#[test]
fn an_rgba_png_is_read_as_its_rgb_channels() {
    let path = std::env::temp_dir().join(format!(
        "typeslides-reference-diff-{}.png",
        std::process::id()
    ));
    {
        let file = std::fs::File::create(&path).expect("created");
        let mut encoder = png::Encoder::new(BufWriter::new(file), 2, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("header");
        writer
            .write_image_data(&[1, 2, 3, 255, 4, 5, 6, 0])
            .expect("data");
    }
    let read = read_png(&path);
    std::fs::remove_file(&path).expect("removed");
    assert_eq!(
        read.expect("read"),
        Rgb {
            width: 2,
            height: 1,
            pixels: vec![1, 2, 3, 4, 5, 6]
        }
    );
}

#[test]
fn a_pair_line_is_two_tab_separated_paths() {
    let pairs = read_pairs("a.pptx\tout/a.pptx\n\nb.pptx\tout/b.pptx\n").expect("reads");
    assert_eq!(pairs.len(), 2);
    assert_eq!(pairs[1].1.to_str(), Some("out/b.pptx"));
    assert!(read_pairs("a.pptx out/a.pptx\n").is_err());
    assert!(read_pairs("a\tb\tc\n").is_err());
}

#[test]
fn a_copy_is_judged_against_the_nearer_render_of_the_original() {
    // shadow-transform slide 1 on 2026-10-21: the original's two exports differed in 434
    // pixels at the shadow's far end and the copy in 476 from the first and 324 from the
    // second; the copy is drawn like the second.
    let first = image(4, 3, 200);
    let mut second = first.clone();
    second.pixels[0] = 190;
    let mut copy = second.clone();
    copy.pixels[3] = 195;
    let found = nearest(&copy, &first, &second);
    assert_eq!(found.pixels, 1);
    assert_eq!(found.max_delta, 5);
    assert_eq!(verdict(found, difference(&first, &second)), Verdict::Within);
    assert_eq!(
        verdict(difference(&first, &copy), difference(&first, &second)),
        Verdict::Exceeds
    );
}
