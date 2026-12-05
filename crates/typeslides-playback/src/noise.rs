//! The dissolve and random bars patterns PowerPoint 16.114 draws (`docs/design/playback.md`,
//! 「디졸브와 임의 막대」), measured on its movie export (`testing/vrt/cases/playback-filters`).
//!
//! Every pattern comes from one recurrence, the Microsoft C runtime's `rand`: a 32-bit state
//! stepped as `state * 214013 + 2531011`. Each pattern starts it afresh, so a pattern is the
//! same on every slide, deck, run and target.
//!
//! - The `p:dissolve` transition splits the slide into 54 by 42 cells whatever its size. Each
//!   cell takes the first of two `rand` values from state 0, cells generated row by row from
//!   the bottom row up, each row left to right. A cell fades in on a cosine over an eighth of
//!   the transition, starting at seven eighths of its value.
//! - The `p:randomBar` transition is a strip of 100 bars whose 101 edges each carry two values
//!   (both ends of the edge), the first of two `rand` values after one pair is skipped: for
//!   horizontal bars the edges from the bottom up, each left end then right end; for vertical
//!   bars every edge's bottom end from the left, then every top end. Each value's alpha fades in
//!   on a cosine over half the transition, starting at half its value, and is interpolated over
//!   the bar's two triangles, whose diagonal alternates from bar to bar.
//! - The `dissolve` filter stretches a 256 by 256 texture over the shape's box, each texel 255
//!   less bits 16 to 23 of the state stepped once from 0, row by row from the top. The
//!   `randombar` filter stretches 256 values from state 1 across the box, down for horizontal
//!   bars and across for vertical ones. Both are sampled bilinearly, clamped at the edges, and
//!   the box shows `(v - 1 + p (1 + w)) / w` clamped, `w` the feather: the playback draws the
//!   texture as a picture in the mask and maps its alpha with a linear transfer.
//!   Both textures' size and fill order are measured on the movie: the `randombar` values
//!   from state 1 equal the bar order measured on the movie byte for byte. The feather is
//!   fitted on the movie.

use std::sync::Arc;

use typecore_draw::{Alpha, ImageData, ImageFormat};

/// The Microsoft C runtime's `rand` recurrence.
#[derive(Clone, Copy, Debug)]
struct Recurrence(u32);

impl Recurrence {
    fn step(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(214_013).wrapping_add(2_531_011);
        self.0
    }

    /// `rand`: bits 16 to 30 of the next state, over its largest value.
    fn unit(&mut self) -> f64 {
        f64::from((self.step() >> 16) & 0x7fff) / 32767.0
    }

    /// Bits 16 to 23 of the next state.
    fn byte(&mut self) -> u8 {
        // Truncation keeps bits 16 to 23.
        (self.step() >> 16) as u8
    }
}

/// The dissolve transition's cells across and down the slide.
pub(crate) const DISSOLVE_COLUMNS: usize = 54;
pub(crate) const DISSOLVE_ROWS: usize = 42;

/// The share of the transition over which one dissolve cell fades in.
const DISSOLVE_FADE: f64 = 0.125;

/// The random bars transition's bars.
pub(crate) const BARS: usize = 100;

/// The share of the transition over which one random bars value fades in.
const BAR_FADE: f64 = 0.5;

/// The share of the value range over which the `dissolve` and `randombar` filters' edge fades
/// (0.143 to 0.146 fitted on the movie).
pub(crate) const FILTER_FEATHER: f64 = 0.143;

/// The side of the `dissolve` filter's texture, and the length of the `randombar` filter's.
const TEXELS: usize = 256;

/// The samples a random bars transition's mask image takes across one bar, and along the bars.
const BAR_SAMPLES_ACROSS: usize = 8;
const BAR_SAMPLES_ALONG: usize = 256;

/// The cosine ease from 0 to 1 over `x` in `0..=1`, clamped outside.
fn ease(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    (1.0 - libm::cos(std::f64::consts::PI * x)) / 2.0
}

/// Each dissolve cell's value, by row from the top and column from the left
/// (`row * DISSOLVE_COLUMNS + column`).
pub(crate) fn dissolve_cells() -> Vec<f64> {
    let mut values = vec![0.0; DISSOLVE_COLUMNS * DISSOLVE_ROWS];
    let mut rand = Recurrence(0);
    for row in (0..DISSOLVE_ROWS).rev() {
        for column in 0..DISSOLVE_COLUMNS {
            values[row * DISSOLVE_COLUMNS + column] = rand.unit();
            rand.step();
        }
    }
    values
}

/// How far a dissolve cell of value `r` has faded in at progress `u` of the transition.
pub(crate) fn dissolve_cell_alpha(r: f64, u: f64) -> f64 {
    ease((u - (1.0 - DISSOLVE_FADE) * r) / DISSOLVE_FADE)
}

/// The values at both ends of each random bars edge, edges from the bottom (horizontal bars)
/// or from the left (vertical bars): `[near end, far end]`, the near end the left one or the
/// bottom one.
fn bar_edges(horizontal: bool) -> Vec<[f64; 2]> {
    let mut rand = Recurrence(0);
    let mut next = || {
        let v = rand.unit();
        rand.step();
        v
    };
    next();
    let mut edges = vec![[0.0; 2]; BARS + 1];
    if horizontal {
        for edge in &mut edges {
            edge[0] = next();
            edge[1] = next();
        }
    } else {
        for side in 0..2 {
            for edge in &mut edges {
                edge[side] = next();
            }
        }
    }
    edges
}

/// The random bars transition's alpha at progress `u`, at a point `across` bars from the
/// first edge (`0..=BARS`) and `along` the bars from their near end (`0..=1`).
fn bar_alpha(alphas: &[[f64; 2]], across: f64, along: f64) -> f64 {
    let bar = (libm::floor(across).max(0.0) as usize).min(BARS - 1);
    let f = (across - bar as f64).clamp(0.0, 1.0);
    let x = along.clamp(0.0, 1.0);
    let ([a0, a1], [b0, b1]) = (alphas[bar], alphas[bar + 1]);
    if bar.is_multiple_of(2) {
        // The diagonal from the first edge's far end to the second edge's near end.
        if x + f <= 1.0 {
            a0 * (1.0 - x - f) + a1 * x + b0 * f
        } else {
            a1 * (1.0 - f) + b1 * (x + f - 1.0) + b0 * (1.0 - x)
        }
    } else if x >= f {
        // The diagonal from the first edge's near end to the second edge's far end.
        a0 * (1.0 - x) + a1 * (x - f) + b1 * f
    } else {
        a0 * (1.0 - f) + b0 * (f - x) + b1 * x
    }
}

/// The random bars transition at progress `u` as an alpha image over the slide, rows top
/// first: horizontal bars down it, vertical ones across.
pub(crate) fn bars_image(horizontal: bool, u: f64) -> ImageData {
    let alphas: Vec<[f64; 2]> = bar_edges(horizontal)
        .iter()
        .map(|e| e.map(|r| ease((u - (1.0 - BAR_FADE) * r) / BAR_FADE)))
        .collect();
    let across = BARS * BAR_SAMPLES_ACROSS;
    let (width, height) = if horizontal {
        (BAR_SAMPLES_ALONG, across)
    } else {
        (across, BAR_SAMPLES_ALONG)
    };
    alpha_image(width, height, |x, y| {
        // Sample centres in the slide's unit square, y down.
        let (px, py) = (
            (x as f64 + 0.5) / width as f64,
            (y as f64 + 0.5) / height as f64,
        );
        if horizontal {
            bar_alpha(&alphas, (1.0 - py) * BARS as f64, px)
        } else {
            bar_alpha(&alphas, px * BARS as f64, 1.0 - py)
        }
    })
}

/// The `dissolve` filter's texture, row 0 at the top of the box: `TEXELS` by `TEXELS` values
/// in `0..=255`.
fn dissolve_texture() -> Vec<u8> {
    let mut rand = Recurrence(0);
    (0..TEXELS * TEXELS).map(|_| 255 - rand.byte()).collect()
}

/// The `randombar` filter's values, from the top or the left of the box.
fn bar_texture() -> Vec<u8> {
    let mut rand = Recurrence(1);
    (0..TEXELS).map(|_| 255 - rand.byte()).collect()
}

/// The `dissolve` filter's texture as an image stretched over the box, its alpha the texel's
/// value: a backend samples it bilinearly, clamped at the edges, as PowerPoint does.
pub(crate) fn dissolve_texture_image() -> ImageData {
    let texture = dissolve_texture();
    alpha_image(TEXELS, TEXELS, |x, y| {
        f64::from(texture[y * TEXELS + x]) / 255.0
    })
}

/// The linear map, `(slope, intercept)`, that turns a filter's sampled value into its alpha
/// when it has shown `p` of the box; the result is clamped to `0..=1` where it is applied.
pub(crate) fn filter_transfer(p: f64) -> (f64, f64) {
    (
        1.0 / FILTER_FEATHER,
        (p * (1.0 + FILTER_FEATHER) - 1.0) / FILTER_FEATHER,
    )
}

/// The `randombar` filter's values as an image stretched over the box, its alpha the value:
/// one column of 256 rows for horizontal bars, one row of 256 columns for vertical ones.
pub(crate) fn bar_texture_image(horizontal: bool) -> ImageData {
    let values = bar_texture();
    let (width, height) = if horizontal { (1, TEXELS) } else { (TEXELS, 1) };
    alpha_image(width, height, |x, y| f64::from(values[x + y]) / 255.0)
}

/// An image `width` by `height` whose alpha at each pixel `alpha` gives, the colour white: as
/// many bytes as its size asks for, which the display list's `validate` checks.
fn alpha_image(width: usize, height: usize, alpha: impl Fn(usize, usize) -> f64) -> ImageData {
    let mut bytes = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            // A share in 0..=1 scaled to a byte; the clamp keeps the cast in range.
            let a = libm::round(alpha(x, y).clamp(0.0, 1.0) * 255.0) as u8;
            bytes.extend_from_slice(&[255, 255, 255, a]);
        }
    }
    ImageData {
        format: ImageFormat::Rgba8(Alpha::Straight),
        bytes: Arc::from(bytes),
        // Both sides are at most `TEXELS` or `BARS * BAR_SAMPLES_ACROSS`.
        width: width as u32,
        height: height as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The filter's alpha for a texture value `v` (`0..=1`) when it has shown `p` of the box.
    fn filter_alpha(v: f64, p: f64) -> f64 {
        let (slope, intercept) = filter_transfer(p);
        (slope * v + intercept).clamp(0.0, 1.0)
    }

    #[test]
    fn the_recurrence_is_the_c_runtime_rand() {
        // The first values `rand` gives after `srand(1)`, the runtime's documented start.
        let mut rand = Recurrence(1);
        let first: Vec<u32> = (0..5).map(|_| (rand.step() >> 16) & 0x7fff).collect();
        assert_eq!(first, [41, 18467, 6334, 26500, 19169]);
    }

    #[test]
    fn dissolve_cells_start_at_the_bottom_left() {
        let cells = dissolve_cells();
        assert_eq!(cells.len(), 2268);
        let mut rand = Recurrence(0);
        let first = rand.unit();
        rand.step();
        let second = rand.unit();
        let bottom = (DISSOLVE_ROWS - 1) * DISSOLVE_COLUMNS;
        assert_eq!(cells[bottom], first);
        assert_eq!(cells[bottom + 1], second);
        assert_eq!(cells, dissolve_cells(), "the same pattern every time");
    }

    #[test]
    fn a_dissolve_cell_fades_over_an_eighth() {
        let r = 0.5;
        assert_eq!(dissolve_cell_alpha(r, 0.4375), 0.0);
        assert!((dissolve_cell_alpha(r, 0.5) - 0.5).abs() < 1e-12);
        assert_eq!(dissolve_cell_alpha(r, 0.5625), 1.0);
        assert_eq!(dissolve_cell_alpha(1.0, 1.0), 1.0);
        assert_eq!(dissolve_cell_alpha(0.0, 0.0), 0.0);
    }

    #[test]
    fn bar_edges_skip_one_pair_and_follow_the_bars() {
        let mut rand = Recurrence(0);
        let mut firsts = Vec::new();
        for _ in 0..203 {
            firsts.push(rand.unit());
            rand.step();
        }
        let h = bar_edges(true);
        assert_eq!(h[0], [firsts[1], firsts[2]]);
        assert_eq!(h[100], [firsts[201], firsts[202]]);
        let v = bar_edges(false);
        assert_eq!(v[0], [firsts[1], firsts[102]]);
        assert_eq!(v[100], [firsts[101], firsts[202]]);
    }

    #[test]
    fn bars_interpolate_their_corners() {
        let alphas: Vec<[f64; 2]> = (0..=BARS).map(|k| [k as f64 / 100.0, 0.5]).collect();
        // At an edge the value is the edge's, mixed along it.
        assert!((bar_alpha(&alphas, 3.0, 0.0) - 0.03).abs() < 1e-12);
        assert!((bar_alpha(&alphas, 3.0, 1.0) - 0.5).abs() < 1e-12);
        assert!((bar_alpha(&alphas, 3.0, 0.5) - 0.265).abs() < 1e-12);
        // Inside a bar, on its diagonal, the two triangles agree.
        let even = (
            bar_alpha(&alphas, 2.25, 0.75 - 1e-9),
            bar_alpha(&alphas, 2.25, 0.75 + 1e-9),
        );
        assert!((even.0 - even.1).abs() < 1e-6);
        let odd = (
            bar_alpha(&alphas, 3.25, 0.25 - 1e-9),
            bar_alpha(&alphas, 3.25, 0.25 + 1e-9),
        );
        assert!((odd.0 - odd.1).abs() < 1e-6);
    }

    #[test]
    fn the_filter_textures_are_the_recurrence() {
        let t = dissolve_texture();
        assert_eq!(t.len(), 65_536);
        let mut rand = Recurrence(0);
        assert_eq!(t[0], 255 - ((rand.step() >> 16) & 0xff) as u8);
        let bars = bar_texture();
        // 255 less the low byte of rand's first value after srand(1), 41.
        assert_eq!(bars[0], 255 - 41);
        assert_eq!(bars[1], 255 - (18467 & 0xff) as u8);
    }

    #[test]
    fn a_filter_shows_nothing_at_the_start_and_all_at_the_end() {
        assert_eq!(filter_alpha(1.0, 0.0), 0.0);
        assert_eq!(filter_alpha(0.0, 1.0), 1.0);
        assert!(
            (filter_alpha(
                1.0 - FILTER_FEATHER / 2.0,
                FILTER_FEATHER / (1.0 + FILTER_FEATHER)
            ) - 0.5)
                .abs()
                < 1e-12
        );
        let image = dissolve_texture_image();
        assert!(image.check_pixels().is_ok());
        assert_eq!((image.width, image.height), (256, 256));
        let t = dissolve_texture();
        assert!(image.bytes.chunks(4).zip(&t).all(|(px, &v)| px[3] == v));
    }

    #[test]
    fn the_bar_texture_runs_along_the_bars_axis() {
        let tall = bar_texture_image(true);
        assert_eq!((tall.width, tall.height), (1, 256));
        let wide = bar_texture_image(false);
        assert_eq!((wide.width, wide.height), (256, 1));
        assert_eq!(tall.bytes, wide.bytes);
        assert!(tall.check_pixels().is_ok());
        assert_eq!(tall.bytes[3], 255 - 41);
    }
}
