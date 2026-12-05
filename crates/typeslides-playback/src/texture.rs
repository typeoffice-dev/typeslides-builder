//! The textures PowerPoint 16.114 reveals a shape through for the shaped filters of
//! `p:animEffect` (`docs/design/playback.md`, 「효과 필터」): read from its graphics library's
//! texture generators, one per shape, each a grid of byte values that the effect stretches over
//! the shape's box and thresholds with the progress, as the dissolve filter's texture
//! (`crate::noise`). A high value shows first.
//!
//! - `box`, `circle`, `diamond`, `plus`: 256 by 256, the top left quadrant computed and mirrored
//!   across both centre lines; the value falls from the box's edge or corners to its centre.
//! - `wedge`: 256 by 256, the left half computed and mirrored; the value falls with the angle
//!   from straight up, either way round.
//! - `wheel(n)`: 512 by 512; the value falls clockwise from straight up, `n` times round.
//! - `strips`: 256 by 256 in 16 by 16 steps, falling from the top left corner to the bottom
//!   right along the diagonal.
//! - `blinds`: 512 values, six ramps; `checkerboard`: 256 by 256, six ramps across in six rows,
//!   the odd rows half a ramp along.
//! - `wipe`: 256 values falling from the left; `barn`: 512, falling from both ends to the middle.
//!
//! The direction a filter names (`in` or `out`, across or down, the corner it heads for) turns,
//! mirrors or inverts the texture; an exit plays the entrance's progress backwards.

use std::sync::{Arc, Mutex, OnceLock};

use typecore_draw::{Alpha, ImageData, ImageFormat};

/// The texture of a shaped filter before its direction is applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Generator {
    Box,
    Circle,
    Diamond,
    Plus,
    Wedge,
    /// A wheel of 1, 2, 3, 4 or 8 spokes: the wheels PowerPoint makes.
    Wheel(u32),
    Strips,
    Blinds,
    Checkerboard,
    /// `wipe`: 256 values falling from the left.
    Wipe,
    /// `barn`: 512 values falling from both ends to the middle.
    Split,
}

/// The wheels PowerPoint's graphics library makes a texture for.
pub(crate) const WHEELS: [u32; 5] = [1, 2, 3, 4, 8];

/// The slats of the blinds texture and the cells across and down the checkerboard's.
const SLATS: i32 = 6;

/// The steps across and down the strips texture.
const STEPS: i32 = 16;

/// How the direction a filter names changes its texture, in this order: `transpose` swaps
/// across and down, `mirror` reverses each row, `flip` reverses the rows, `invert` turns each
/// value `v` into `255 - v`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Orientation {
    pub transpose: bool,
    pub mirror: bool,
    pub flip: bool,
    pub invert: bool,
}

/// A grid of byte values, row by row from the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Texture {
    pub width: usize,
    pub height: usize,
    pub values: Vec<u8>,
}

impl Texture {
    /// A texture `width` by `height` whose value at column `c` and row `r` is `at(c, r)`.
    fn from_fn(width: usize, height: usize, at: impl Fn(i32, i32) -> u8) -> Self {
        let mut values = Vec::with_capacity(width * height);
        for r in 0..height {
            for c in 0..width {
                // Both sides are at most 512.
                values.push(at(c as i32, r as i32));
            }
        }
        Self {
            width,
            height,
            values,
        }
    }

    /// A texture `side` by `side` from the top left quadrant `quadrant` gives, mirrored across
    /// both centre lines.
    fn mirrored_both(side: usize, quadrant: impl Fn(i32, i32) -> u8) -> Self {
        let half = (side / 2) as i32;
        let last = side as i32 - 1;
        Self::from_fn(side, side, |c, r| {
            quadrant(
                if c < half { c } else { last - c },
                if r < half { r } else { last - r },
            )
        })
    }

    /// A texture `width` by `height` from the left half `left` gives, each row mirrored.
    fn mirrored_across(width: usize, height: usize, left: impl Fn(i32, i32) -> u8) -> Self {
        let half = (width / 2) as i32;
        let last = width as i32 - 1;
        Self::from_fn(width, height, |c, r| {
            left(if c < half { c } else { last - c }, r)
        })
    }

    /// The texture with `o` applied.
    fn oriented(&self, o: Orientation) -> Self {
        let (width, height) = if o.transpose {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        };
        let mut values = Vec::with_capacity(self.values.len());
        for r in 0..height {
            for c in 0..width {
                let c = if o.mirror { width - 1 - c } else { c };
                let r = if o.flip { height - 1 - r } else { r };
                let (sc, sr) = if o.transpose { (r, c) } else { (c, r) };
                let v = self.values[sr * self.width + sc];
                values.push(if o.invert { 255 - v } else { v });
            }
        }
        Self {
            width,
            height,
            values,
        }
    }

    /// The texture as an image whose alpha is the value, the colour white.
    fn image(&self) -> ImageData {
        let mut bytes = Vec::with_capacity(self.values.len() * 4);
        for &v in &self.values {
            bytes.extend_from_slice(&[255, 255, 255, v]);
        }
        ImageData {
            format: ImageFormat::Rgba8(Alpha::Straight),
            bytes: Arc::from(bytes),
            // Both sides are at most 512.
            width: self.width as u32,
            height: self.height as u32,
        }
    }
}

/// `255 - x` for a value already in `0..=255` once its low byte is kept, as the generators
/// write `~x & 0xff`.
fn complement(x: i32) -> u8 {
    // The mask keeps the low byte.
    (!x & 0xff) as u8
}

/// The generator's texture as PowerPoint's graphics library fills it.
fn generate(g: Generator) -> Texture {
    match g {
        Generator::Box => Texture::mirrored_both(256, |c, r| complement(c.min(r) * 255 / 127)),
        Generator::Plus => Texture::mirrored_both(256, |c, r| complement(c.max(r) * 255 / 127)),
        Generator::Diamond => {
            Texture::mirrored_both(256, |c, r| complement((((c + r) * 255) >> 1) / 127))
        }
        Generator::Circle => {
            // The reach from the centre to a corner: 127.5 times the square root of two.
            let k = 1.0_f32 / (127.5 * core::f32::consts::SQRT_2);
            Texture::mirrored_both(256, |c, r| {
                let (dx, dy) = (c as f32 - 127.5, r as f32 - 127.5);
                let f = (1.0 - libm::sqrtf(dx * dx + dy * dy) * k) * 255.0;
                // Rounded half away from zero, as the generator adds a signed half and truncates.
                let rounded = if f >= 0.0 { f + 0.5 } else { f - 0.5 };
                complement(rounded as i32)
            })
        }
        Generator::Wedge => {
            let pi = libm::acosf(-1.0);
            Texture::mirrored_across(256, 256, |c, r| {
                let a = libm::atan2f(127.5 - c as f32, 127.5 - r as f32);
                complement((libm::fabsf(a) * 256.0 / pi) as i32)
            })
        }
        Generator::Wheel(n) => {
            let turn = libm::acosf(-1.0) * 2.0;
            // At most 8 spokes, so the product stays well inside an `f32`'s exact integers.
            let spokes = (n.min(8) << 8) as f32;
            Texture::from_fn(512, 512, |c, r| {
                let a = libm::atan2f(255.5 - c as f32, r as f32 - 255.5);
                complement(((a / turn + 0.5) * spokes) as i32)
            })
        }
        Generator::Strips => Texture::from_fn(256, 256, |c, r| {
            let steps = ((STEPS * r) >> 8) + ((STEPS * c) >> 8);
            complement((steps * 255 / (STEPS - 1)) >> 1)
        }),
        Generator::Blinds => Texture::from_fn(512, 1, |c, _| complement(SLATS * c * 256 / 512)),
        Generator::Checkerboard => Texture::from_fn(256, 256, |c, r| {
            let offset = if ((SLATS * r) >> 8) % 2 == 1 { 128 } else { 0 };
            complement(SLATS * c + offset)
        }),
        Generator::Wipe => Texture::from_fn(256, 1, |c, _| complement(c)),
        Generator::Split => Texture::mirrored_across(512, 1, |c, _| complement(c)),
    }
}

/// The image of `g`'s texture turned by `o`, made once for each pair the process asks for:
/// the textures depend on nothing but the pair, so an edit never makes one again.
pub(crate) fn image(g: Generator, o: Orientation) -> ImageData {
    type Made = Mutex<Vec<((Generator, Orientation), ImageData)>>;
    static MADE: OnceLock<Made> = OnceLock::new();
    let made = MADE.get_or_init(Default::default);
    if let Ok(list) = made.lock()
        && let Some((_, image)) = list.iter().find(|(k, _)| *k == (g, o))
    {
        return image.clone();
    }
    let image = generate(g).oriented(o).image();
    if let Ok(mut list) = made.lock() {
        list.push(((g, o), image.clone()));
    }
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t: &Texture, c: usize, r: usize) -> u8 {
        t.values[r * t.width + c]
    }

    #[test]
    fn the_shapes_show_their_edge_first_and_their_centre_last() {
        for g in [
            Generator::Box,
            Generator::Circle,
            Generator::Diamond,
            Generator::Plus,
        ] {
            let t = generate(g);
            assert_eq!((t.width, t.height), (256, 256));
            assert_eq!(at(&t, 0, 0), 255, "{g:?} corner");
            assert!(at(&t, 127, 127) <= 2, "{g:?} centre {}", at(&t, 127, 127));
            assert_eq!(at(&t, 3, 9), at(&t, 252, 246), "{g:?} mirrored");
        }
        let plus = generate(Generator::Plus);
        assert!(at(&plus, 127, 0) <= 2, "the plus's arms show last");
        let b = generate(Generator::Box);
        assert_eq!(at(&b, 127, 0), 255, "the box's edges show first");
    }

    #[test]
    fn the_wedge_and_the_wheel_open_from_the_top() {
        let wedge = generate(Generator::Wedge);
        assert_eq!(at(&wedge, 127, 0), 255);
        assert!(at(&wedge, 127, 255) < 2);
        assert_eq!(at(&wedge, 0, 128), at(&wedge, 255, 128));
        let wheel = generate(Generator::Wheel(1));
        assert_eq!((wheel.width, wheel.height), (512, 512));
        // Clockwise: the right of the centre shows before the left.
        assert!(at(&wheel, 511, 255) > at(&wheel, 0, 255));
        let four = generate(Generator::Wheel(4));
        // Four spokes repeat every quarter turn: a point and its turn by 90 degrees clockwise.
        for (c, r) in [(300, 100), (400, 200), (120, 60)] {
            let turned = at(&four, 511 - r, c);
            assert!((i32::from(at(&four, c, r)) - i32::from(turned)).abs() <= 2);
        }
    }

    #[test]
    fn strips_blinds_and_checkers_step_as_powerpoint_fills_them() {
        let strips = generate(Generator::Strips);
        assert_eq!(at(&strips, 0, 0), 255);
        assert_eq!(at(&strips, 15, 15), 255, "one step is 16 texels");
        assert_eq!(at(&strips, 255, 255), 0);
        let blinds = generate(Generator::Blinds);
        assert_eq!(blinds.values.len(), 512);
        assert_eq!(blinds.values[0], 255);
        assert_eq!(blinds.values[85], 0, "a slat is 512 / 6 texels");
        let checker = generate(Generator::Checkerboard);
        assert_eq!(at(&checker, 0, 0), 255);
        assert_eq!(at(&checker, 0, 43), 127, "an odd row is half a ramp along");
    }

    #[test]
    fn an_orientation_turns_mirrors_and_inverts() {
        let blinds = generate(Generator::Blinds);
        let down = blinds.oriented(Orientation {
            transpose: true,
            ..Orientation::default()
        });
        assert_eq!((down.width, down.height), (1, 512));
        assert_eq!(down.values, blinds.values);
        let back = blinds.oriented(Orientation {
            mirror: true,
            invert: true,
            ..Orientation::default()
        });
        assert_eq!(back.values[511], 0);
    }
}
