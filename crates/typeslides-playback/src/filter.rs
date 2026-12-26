//! The filters of `p:animEffect` (`fade`, `wipe(up)`, `barn(inVertical)`, `box(in)`, ...):
//! which part of a shape's box shows at a progress, as a group's opacity, alpha mask or shift.
//!
//! PowerPoint 16.114 draws every shaped filter through a texture stretched over the box
//! (`crate::texture`, the dissolve and random bars ones in `crate::noise`): a texel of value `v`
//! shows `(v - 1 + p (1 + w)) / w` clamped at progress `p`, `w` the feather 0.143, and the
//! direction the filter names turns, mirrors, flips or inverts the texture. A leaving filter plays
//! backwards, a shaped one through its texture inverted, so its edge moves the way the entrance's
//! does. `slide` moves the shape in through its box widened by the feather. Each rule was measured
//! on its movie (`testing/vrt/cases/playback-filters`, `playback-shapes`).

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Fill, FillRule, GradientStop, ImageData, Item, LinearGradient, Mask, MaskKind, Paint, Path,
    PathItem, Point, Rect, Spread, Stops,
};

use crate::noise;
use crate::texture::{self, Generator, Orientation};

/// The spokes a wheel transition takes when it states none it can be drawn with:
/// `p:wheel@spokes`'s default in ECMA-376.
pub(crate) const WHEEL_SPOKES: u32 = 4;

/// A side of a box: where a wipe starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

/// A filter of `p:animEffect`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterSpec {
    Fade,
    /// `wipe(up)` starts at the top edge, `wipe(down)` at the bottom (the library writes
    /// `wipe(down)` for a wipe from the bottom, as PowerPoint does), `wipe(left)` and
    /// `wipe(right)` at those edges.
    Wipe(Side),
    /// `barn`: two edges meeting at (`in`) or leaving (`out`) the centre line, which is
    /// vertical or horizontal.
    Barn {
        vertical: bool,
        inward: bool,
    },
    /// `box`, `circle`, `diamond`, `plus`: a shape growing from the centre (`out`) or
    /// closing towards it (`in`).
    Shape {
        shape: Shape,
        inward: bool,
    },
    /// `wedge`: a fan opening both ways from the top.
    Wedge,
    /// `wheel(n)`: `n` spokes turning clockwise.
    Wheel(u32),
    /// `strips(downLeft)` and the other corners: a diagonal wipe from the corner opposite the
    /// direction named.
    Strips {
        right: bool,
        down: bool,
    },
    /// `blinds(horizontal)`, `blinds(vertical)`: bands each wiping.
    Blinds {
        horizontal: bool,
    },
    /// `checkerboard(across)`, `checkerboard(down)`.
    Checkerboard {
        across: bool,
    },
    /// `slide(fromTop)` and the other sides: the shape moved in from that side inside its box.
    Slide(Side),
    /// `randombar(horizontal)`, `randombar(vertical)`.
    RandomBar {
        horizontal: bool,
    },
    Dissolve,
}

/// A shape a filter grows or closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Box,
    Circle,
    Diamond,
    Plus,
}

impl FilterSpec {
    /// The filter `text` draws, a list of filters separated by `;`: the first one there is
    /// (ECMA-376 Part 1, 19.5.3). `None` when there is none, and the shape then shows whole:
    /// PowerPoint 16.114 drew nothing for a name it does not know, for a filter that has directions
    /// and names none or one that is not its own, for a direction on a filter that has none, for a
    /// blank after a name without a bracket, before the bracket or around the direction and for a
    /// bracket left open
    /// (`testing/powerpoint-probes/time-dials`), and for `image`, which its Transparency emphasis
    /// writes beside the `style.opacity` set that does the fading
    /// (`testing/vrt/cases/playback-motion`).
    #[must_use]
    pub fn first(text: &str) -> Option<Self> {
        text.split(';').find_map(Self::parse)
    }

    /// The one filter `text` names, in any case and as ECMA-376 writes it; `None` for a name it does
    /// not list, for a direction the filter does not have, stated or left out, and for `image`. Blanks
    /// before the name and after the closing bracket count for nothing.
    fn parse(text: &str) -> Option<Self> {
        let text = text.trim_start_matches(' ').to_ascii_lowercase();
        let (name, arg) = match text.split_once('(') {
            Some((name, rest)) => (name, rest.trim_end_matches(' ').strip_suffix(')')?),
            None => (text.as_str(), ""),
        };
        // Which of the two directions a filter has `arg` names: whether it is `one`.
        let either = |one: &str, other: &str| match arg {
            a if a == one => Some(true),
            a if a == other => Some(false),
            _ => None,
        };
        let shape = |shape: Shape| either("in", "out").map(|inward| Self::Shape { shape, inward });
        match name {
            "fade" if arg.is_empty() => Some(Self::Fade),
            "wipe" => Some(Self::Wipe(match arg {
                "up" => Side::Top,
                "down" => Side::Bottom,
                "left" => Side::Left,
                "right" => Side::Right,
                _ => return None,
            })),
            "barn" => {
                let (vertical, way) = match arg.strip_suffix("vertical") {
                    Some(way) => (true, way),
                    None => (false, arg.strip_suffix("horizontal")?),
                };
                let inward = match way {
                    "in" => true,
                    "out" => false,
                    _ => return None,
                };
                Some(Self::Barn { vertical, inward })
            }
            "box" => shape(Shape::Box),
            "circle" => shape(Shape::Circle),
            "diamond" => shape(Shape::Diamond),
            "plus" => shape(Shape::Plus),
            "wedge" if arg.is_empty() => Some(Self::Wedge),
            "wheel" if arg.starts_with(|first: char| matches!(first, '1'..='9')) => {
                arg.parse().ok().map(Self::Wheel)
            }
            "strips" => {
                let (right, down) = match arg {
                    "downleft" => (false, true),
                    "downright" => (true, true),
                    "upleft" => (false, false),
                    "upright" => (true, false),
                    _ => return None,
                };
                Some(Self::Strips { right, down })
            }
            "blinds" => {
                either("horizontal", "vertical").map(|horizontal| Self::Blinds { horizontal })
            }
            "checkerboard" => either("across", "down").map(|across| Self::Checkerboard { across }),
            "slide" => Some(Self::Slide(match arg {
                "fromtop" => Side::Top,
                "frombottom" => Side::Bottom,
                "fromleft" => Side::Left,
                "fromright" => Side::Right,
                _ => return None,
            })),
            "randombar" => {
                either("horizontal", "vertical").map(|horizontal| Self::RandomBar { horizontal })
            }
            "dissolve" if arg.is_empty() => Some(Self::Dissolve),
            _ => None,
        }
    }

    /// How a box `w` by `h` shows at `progress` of the filter's run (0 at its start, 1 at its
    /// end), entering or `leaving`. PowerPoint 16.114 plays a leaving filter as its entrance
    /// backwards, and for a shaped filter with the texture's values inverted too: its edge
    /// moves the way the entrance's does, so what the entrance shows first hides first (box(in)
    /// and wheel(4) leaving; the dissolve leaving keeps its texture). A `slide` leaving moves the
    /// shape back out the side it enters from, through the same feathered box (measured with
    /// testing/powerpoint-probes/slide-filter-exit).
    pub(crate) fn reveal(self, w: f64, h: f64, progress: f64, leaving: bool) -> Reveal {
        let p = progress.clamp(0.0, 1.0);
        let shown = if leaving { 1.0 - p } else { p };
        let textured = |image: ImageData, inverted: bool| {
            let (slope, intercept) = noise::filter_transfer(shown);
            // An inverted texture maps `v` to `1 - v`: `slope (1 - v) + intercept`.
            let (slope, intercept) = if inverted {
                (-slope, slope + intercept)
            } else {
                (slope, intercept)
            };
            Reveal::Texture {
                image,
                slope,
                intercept,
            }
        };
        if let Some((generator, orientation)) = self.texture() {
            return textured(texture::image(generator, orientation), leaving);
        }
        match self {
            Self::Fade => Reveal::Opacity(shown),
            Self::Slide(side) => slide(w, h, side, shown),
            Self::RandomBar { horizontal } => textured(noise::bar_texture_image(horizontal), false),
            Self::Dissolve => textured(noise::dissolve_texture_image(), false),
            // A wheel of a count PowerPoint makes no texture for shows the shape as it is.
            _ => Reveal::Opacity(1.0),
        }
    }

    /// The texture PowerPoint reveals the box through for the filter, and how the filter's
    /// direction turns it (`crate::texture`); `None` for the filters drawn otherwise. The
    /// directions are PowerPoint 16.114's, measured on its movie (`testing/vrt/cases/playback-shapes`).
    fn texture(self) -> Option<(Generator, Orientation)> {
        let plain = Orientation::default();
        Some(match self {
            Self::Wipe(side) => (
                Generator::Wipe,
                match side {
                    Side::Left => plain,
                    Side::Right => Orientation {
                        mirror: true,
                        ..plain
                    },
                    Side::Top => Orientation {
                        transpose: true,
                        ..plain
                    },
                    Side::Bottom => Orientation {
                        transpose: true,
                        flip: true,
                        ..plain
                    },
                },
            ),
            Self::Barn { vertical, inward } => (
                Generator::Split,
                Orientation {
                    transpose: !vertical,
                    invert: !inward,
                    ..plain
                },
            ),
            Self::Shape { shape, inward } => (
                match shape {
                    Shape::Box => Generator::Box,
                    Shape::Circle => Generator::Circle,
                    Shape::Diamond => Generator::Diamond,
                    Shape::Plus => Generator::Plus,
                },
                Orientation {
                    invert: !inward,
                    ..plain
                },
            ),
            Self::Wedge => (Generator::Wedge, plain),
            Self::Wheel(n) if wheel_drawn(n) => (Generator::Wheel(n), plain),
            // The strips start at the corner opposite the one they head for.
            Self::Strips { right, down } => (
                Generator::Strips,
                Orientation {
                    mirror: !right,
                    flip: !down,
                    ..plain
                },
            ),
            Self::Blinds { horizontal } => (
                Generator::Blinds,
                Orientation {
                    transpose: horizontal,
                    ..plain
                },
            ),
            Self::Checkerboard { across } => (
                Generator::Checkerboard,
                Orientation {
                    transpose: !across,
                    ..plain
                },
            ),
            _ => return None,
        })
    }
}

/// Whether PowerPoint draws `wheel(n)`: PowerPoint 16.114 draws 1, 2, 3, 4 and 8 spokes only and
/// shows a shape entering by any other count whole from the effect's start
/// (`testing/vrt/cases/playback-shapes`, 6 and 16 spokes).
fn wheel_drawn(n: u32) -> bool {
    texture::WHEELS.contains(&n)
}

/// How a filtered box shows, in the box's own space (its top left at the origin).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Reveal {
    Opacity(f64),
    /// An image stretched over the box, its alpha mapped by `slope * alpha + intercept` and
    /// clamped: the mask's alpha.
    Texture {
        image: ImageData,
        slope: f64,
        intercept: f64,
    },
    /// The drawing moved by `dx`, `dy` and seen through `mask`.
    Shift {
        dx: f64,
        dy: f64,
        mask: Mask,
    },
}

/// An alpha stop at `offset`.
fn stop(offset: f64, alpha: f64) -> GradientStop {
    GradientStop {
        offset,
        color: ResolvedColor::new(Rgb::new(255, 255, 255), alpha.clamp(0.0, 1.0)),
    }
}

/// The alpha profile `points` (position along `0..length`, alpha) as gradient stops: points
/// outside the gradient's span are cut at its ends, the alpha there interpolated.
fn stops(points: &[(f64, f64)], length: f64) -> Option<Stops> {
    if length <= 0.0 || points.is_empty() {
        return None;
    }
    let alpha_at = |x: f64| -> f64 {
        if x <= points[0].0 {
            return points[0].1;
        }
        for w in points.windows(2) {
            let ((x0, a0), (x1, a1)) = (w[0], w[1]);
            if x <= x1 {
                return if x1 > x0 {
                    a0 + (a1 - a0) * (x - x0) / (x1 - x0)
                } else {
                    a1
                };
            }
        }
        points[points.len() - 1].1
    };
    let mut out = vec![stop(0.0, alpha_at(0.0))];
    for &(x, a) in points {
        if x > 0.0 && x < length {
            out.push(stop(x / length, a));
        }
    }
    out.push(stop(1.0, alpha_at(length)));
    Stops::new(out).ok()
}

/// An alpha mask over `area` whose alpha runs along the line from `from` to `to` by `points`
/// (positions measured from `from`, in the line's units).
fn linear_mask(area: Rect, from: Point, to: Point, points: &[(f64, f64)]) -> Mask {
    let length = libm::hypot(to.x - from.x, to.y - from.y);
    let items = match (stops(points, length), Path::rect(area)) {
        (Some(stops), Ok(path)) => vec![Item::Path(PathItem::filled(
            path,
            Fill {
                paint: Paint::Linear(Box::new(LinearGradient {
                    start: from,
                    end: to,
                    stops,
                    spread: Spread::Pad,
                    transform: typecore_draw::Affine::IDENTITY,
                })),
                rule: FillRule::NonZero,
            },
        ))],
        _ => Vec::new(),
    };
    Mask {
        kind: MaskKind::Alpha,
        items,
    }
}

/// The `slide` filter from `side` at progress `p`: the shape moves in from that side over its
/// extent plus the feather, seen through its box extended by the feather on that side, where
/// the alpha rises linearly from the outer edge to the box. PowerPoint 16.114 draws it so
/// (`testing/vrt/cases/playback-shapes`): the shape's leading edge is hard, and a band as deep
/// as the feather over the box's side shows the shape fading in as it enters.
fn slide(w: f64, h: f64, side: Side, p: f64) -> Reveal {
    let feather = noise::FILTER_FEATHER;
    let extent = match side {
        Side::Top | Side::Bottom => h,
        Side::Left | Side::Right => w,
    };
    let band = feather * extent;
    let travel = (1.0 - p) * (1.0 + feather) * extent;
    let (dx, dy, area, from, to) = match side {
        Side::Top => (
            0.0,
            -travel,
            Rect::new(0.0, -band, w, h + band),
            Point::new(0.0, -band),
            Point::new(0.0, h),
        ),
        Side::Bottom => (
            0.0,
            travel,
            Rect::new(0.0, 0.0, w, h + band),
            Point::new(0.0, h + band),
            Point::new(0.0, 0.0),
        ),
        Side::Left => (
            -travel,
            0.0,
            Rect::new(-band, 0.0, w + band, h),
            Point::new(-band, 0.0),
            Point::new(w, 0.0),
        ),
        Side::Right => (
            travel,
            0.0,
            Rect::new(0.0, 0.0, w + band, h),
            Point::new(w + band, 0.0),
            Point::new(0.0, 0.0),
        ),
    };
    Reveal::Shift {
        dx,
        dy,
        mask: linear_mask(area, from, to, &[(0.0, 0.0), (band, 1.0)]),
    }
}

/// How many device pixels a slide px is taken to be drawn at for [`fan`]'s spokes: a slide
/// shown at its size on a screen of two device pixels a point. Drawn larger, spokes past the
/// bound show at the box's corners as the bound's, sectors under a device pixel wide.
pub(crate) const FAN_DEVICE_SCALE: f64 = 2.0;

/// The largest slide side ECMA-376 allows (`p:CT_SlideSize@cx` and `@cy`, 51206400 EMU), in
/// slide px at 96 dpi: 5376.
const LARGEST_SIDE_PX: f64 = 51_206_400.0 / 9525.0;

/// The largest device scale the backends draw at: the print path's 300 dpi
/// (`typecore_raster::PRINT_DPI`) over the slide's 96.
const LARGEST_DEVICE_SCALE: f64 = 300.0 / 96.0;

/// The farthest a fan's box corner may reach from its centre for [`fan_spokes`]: half the
/// diagonal of the largest slide. A box larger than any slide shows its spokes there no
/// better than on the slide it is clipped to.
const LARGEST_REACH_PX: f64 = LARGEST_SIDE_PX * std::f64::consts::SQRT_2 / 2.0;

/// The most spokes any fan draws, whatever the box: the largest slide's corner circle in
/// device pixels at the largest device scale, `ceil(2π · 3801.4 · 3.125)`, 74641.
pub(crate) fn most_spokes() -> u32 {
    // About 74641, which `u32` holds.
    (std::f64::consts::TAU * LARGEST_REACH_PX * LARGEST_DEVICE_SCALE).ceil() as u32
}

/// The most spokes [`fan`] draws over `whole`: past the count at which a sector is one
/// device pixel wide where it is widest (at the box's corners, [`FAN_DEVICE_SCALE`] device
/// pixels a slide px), the sectors cannot be told apart and the fan shows as that count's;
/// and never more than [`most_spokes`], the box's reach taken at most [`LARGEST_REACH_PX`],
/// so neither the count nor the box a deck states bounds the work. A deck states the count
/// as an `xsd:unsignedInt`; this bounds the drawing, never the value the model keeps.
pub(crate) fn fan_spokes(whole: Rect, n: u32) -> u32 {
    let reach = libm::hypot(whole.width, whole.height) / 2.0;
    let reach = if reach.is_finite() {
        reach.min(LARGEST_REACH_PX)
    } else {
        LARGEST_REACH_PX
    };
    let pixels = (std::f64::consts::TAU * reach * FAN_DEVICE_SCALE).ceil();
    // `pixels` lies between 0 and the corner circle of the largest slide, which `u32` holds.
    let most = if pixels >= 1.0 { pixels as u32 } else { 1 };
    n.clamp(1, most.clamp(1, most_spokes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_filters_draws_the_first_there_is() {
        assert_eq!(FilterSpec::first("image;fade"), Some(FilterSpec::Fade));
        assert_eq!(
            FilterSpec::first("pixelate;wipe(up);fade"),
            Some(FilterSpec::Wipe(Side::Top))
        );
        assert_eq!(
            FilterSpec::first("BARN(outHorizontal)"),
            Some(FilterSpec::Barn {
                vertical: false,
                inward: false
            })
        );
        for whole in ["", "image", "wipe", "wipe(in)", "nothing(left)"] {
            assert_eq!(FilterSpec::first(whole), None, "{whole}");
        }
    }

    #[test]
    fn a_filter_plays_only_with_a_direction_of_its_own() {
        // Each drew its shape whole all the time in PowerPoint 16.114.
        for whole in [
            "barn",
            "barn(vertical)",
            "box",
            "box(vertical)",
            "circle",
            "diamond",
            "plus",
            "strips",
            "strips(left)",
            "blinds",
            "blinds(in)",
            "checkerboard",
            "slide",
            "randombar",
            "wheel",
            "wheel(0)",
            "wipe",
            "wipe(in)",
            "fade(in)",
            "dissolve(in)",
        ] {
            assert_eq!(FilterSpec::first(whole), None, "{whole}");
        }
        assert_eq!(FilterSpec::first("wedge"), Some(FilterSpec::Wedge));
    }

    #[test]
    fn every_filter_plays_in_the_directions_it_has() {
        for (name, directions) in [
            (
                "barn",
                &["inVertical", "inHorizontal", "outVertical", "outHorizontal"][..],
            ),
            ("blinds", &["horizontal", "vertical"]),
            ("box", &["in", "out"]),
            ("checkerboard", &["across", "down"]),
            ("circle", &["in", "out"]),
            ("diamond", &["in", "out"]),
            ("plus", &["in", "out"]),
            ("randombar", &["horizontal", "vertical"]),
            ("slide", &["fromTop", "fromBottom", "fromLeft", "fromRight"]),
            ("strips", &["downLeft", "downRight", "upLeft", "upRight"]),
            ("wheel", &["1", "2", "3", "4", "8"]),
            ("wipe", &["up", "down", "left", "right"]),
        ] {
            let read: Vec<FilterSpec> = directions
                .iter()
                .map(|way| FilterSpec::first(&format!("{name}({way})")).expect("plays"))
                .collect();
            for (i, one) in read.iter().enumerate() {
                assert!(!read[..i].contains(one), "{name}: {one:?} twice");
            }
        }
    }

    #[test]
    fn the_filters_powerpoint_writes_read() {
        assert_eq!(FilterSpec::parse("fade"), Some(FilterSpec::Fade));
        assert_eq!(
            FilterSpec::parse("wipe(down)"),
            Some(FilterSpec::Wipe(Side::Bottom))
        );
        assert_eq!(
            FilterSpec::parse("wipe(left)"),
            Some(FilterSpec::Wipe(Side::Left))
        );
        assert_eq!(
            FilterSpec::parse("barn(inVertical)"),
            Some(FilterSpec::Barn {
                vertical: true,
                inward: true
            })
        );
        assert_eq!(
            FilterSpec::parse("barn(outHorizontal)"),
            Some(FilterSpec::Barn {
                vertical: false,
                inward: false
            })
        );
        assert_eq!(
            FilterSpec::parse("circle(in)"),
            Some(FilterSpec::Shape {
                shape: Shape::Circle,
                inward: true
            })
        );
        assert_eq!(FilterSpec::parse("wheel(4)"), Some(FilterSpec::Wheel(4)));
        assert_eq!(
            FilterSpec::parse("slide(fromLeft)"),
            Some(FilterSpec::Slide(Side::Left))
        );
        assert_eq!(
            FilterSpec::parse("WIPE(Left)"),
            Some(FilterSpec::Wipe(Side::Left))
        );
        assert_eq!(FilterSpec::parse("wedge()"), Some(FilterSpec::Wedge));
    }

    #[test]
    fn blanks_beside_the_filters_of_a_list_count_for_nothing_but_after_a_bare_name() {
        let wipe = Some(FilterSpec::Wipe(Side::Left));
        for (text, first) in [
            (" fade", Some(FilterSpec::Fade)),
            ("image; fade", Some(FilterSpec::Fade)),
            ("image;;fade", Some(FilterSpec::Fade)),
            ("image;fade ", None),
            ("nosuch(in); wipe(left)", wipe),
            ("wipe(left);", wipe),
            ("wipe(left) ;fade", wipe),
        ] {
            assert_eq!(FilterSpec::first(text), first, "{text:?}");
        }
    }

    #[test]
    fn a_filter_written_another_way_is_none() {
        for text in [
            "fade ",
            "wipe (left)",
            "wipe( left )",
            "wipe(left",
            "wipe(fromLeft)",
            "slide(left)",
            "slide(up)",
            "strips(leftDown)",
            "wheel(04)",
            "wheel(-4)",
            "checkerboard(horizontal)",
            "randombar(across)",
            "blinds(across)",
            "barn(in)",
        ] {
            assert_eq!(FilterSpec::parse(text), None, "{text:?}");
        }
    }

    /// The alpha a textured reveal shows at `(x, y)` of the box, as a fraction of its size:
    /// the texel there (nearest), through the transfer, clamped.
    fn alpha_at(reveal: &Reveal, x: f64, y: f64) -> f64 {
        let Reveal::Texture {
            image,
            slope,
            intercept,
        } = reveal
        else {
            panic!("a texture: {reveal:?}");
        };
        let (w, h) = (f64::from(image.width), f64::from(image.height));
        let c = ((x * w) as usize).min(image.width as usize - 1);
        let r = ((y * h) as usize).min(image.height as usize - 1);
        let v = f64::from(image.bytes[(r * image.width as usize + c) * 4 + 3]) / 255.0;
        (v * slope + intercept).clamp(0.0, 1.0)
    }

    #[test]
    fn a_wipe_from_the_left_fades_over_its_band() {
        let half = FilterSpec::Wipe(Side::Left).reveal(400.0, 200.0, 0.5, false);
        // Half way the shown edge sits where the value is 1 - 0.5 * 1.143, a 0.143 band
        // behind it.
        assert!((alpha_at(&half, 0.1, 0.5) - 1.0).abs() < 1e-9);
        assert!(alpha_at(&half, 0.5, 0.5) > 0.2 && alpha_at(&half, 0.5, 0.5) < 0.8);
        assert!(alpha_at(&half, 0.9, 0.5).abs() < 1e-9);
        let start = FilterSpec::Wipe(Side::Left).reveal(400.0, 200.0, 0.0, false);
        assert!(alpha_at(&start, 0.0, 0.5).abs() < 1e-9);
        let end = FilterSpec::Wipe(Side::Left).reveal(400.0, 200.0, 1.0, false);
        assert!((alpha_at(&end, 0.999, 0.5) - 1.0).abs() < 1e-9);
        let up = FilterSpec::Wipe(Side::Top).reveal(400.0, 200.0, 0.5, false);
        assert!(alpha_at(&up, 0.5, 0.1) > 0.99 && alpha_at(&up, 0.5, 0.9) < 0.01);
    }

    #[test]
    fn a_split_inward_shows_both_edges_first() {
        let m = FilterSpec::Barn {
            vertical: true,
            inward: true,
        }
        .reveal(400.0, 200.0, 0.3, false);
        assert!((alpha_at(&m, 0.0, 0.5) - 1.0).abs() < 1e-9);
        assert!((alpha_at(&m, 0.999, 0.5) - 1.0).abs() < 1e-9);
        assert!(alpha_at(&m, 0.5, 0.5).abs() < 1e-9);
    }

    #[test]
    fn shaped_filters_reveal_through_powerpoints_textures() {
        let parse = |f: &str| FilterSpec::parse(f).expect("reads");
        // In: the edge first; out: the centre first.
        let inward = parse("box(in)").reveal(800.0, 420.0, 0.5, false);
        assert!(alpha_at(&inward, 0.01, 0.5) > 0.99 && alpha_at(&inward, 0.5, 0.5) < 0.01);
        let outward = parse("circle(out)").reveal(800.0, 420.0, 0.5, false);
        assert!(alpha_at(&outward, 0.5, 0.5) > 0.99 && alpha_at(&outward, 0.0, 0.0) < 0.01);
        // The wedge opens from the top; the wheel turns clockwise from it.
        let wedge = parse("wedge").reveal(800.0, 420.0, 0.3, false);
        assert!(alpha_at(&wedge, 0.5, 0.05) > 0.99 && alpha_at(&wedge, 0.5, 0.95) < 0.01);
        let wheel = parse("wheel(1)").reveal(800.0, 420.0, 0.3, false);
        assert!(alpha_at(&wheel, 0.7, 0.1) > 0.99 && alpha_at(&wheel, 0.3, 0.1) < 0.01);
        // Strips heading down and left start at the top right.
        let strips = parse("strips(downLeft)").reveal(800.0, 420.0, 0.3, false);
        assert!(alpha_at(&strips, 0.99, 0.01) > 0.99 && alpha_at(&strips, 0.01, 0.99) < 0.01);
        // Horizontal blinds wipe each of six slats down.
        let blinds = parse("blinds(horizontal)").reveal(800.0, 420.0, 0.5, false);
        assert!(alpha_at(&blinds, 0.5, 0.01) > 0.99 && alpha_at(&blinds, 0.5, 0.16) < 0.01);
        assert!(alpha_at(&blinds, 0.5, 1.0 / 6.0 + 0.01) > 0.99);
    }

    #[test]
    fn a_leaving_shaped_filter_shows_the_complement_of_its_entrance() {
        for f in ["box(in)", "wheel(4)", "wipe(left)"] {
            let spec = FilterSpec::parse(f).expect("reads");
            for p in [0.2, 0.5, 0.8] {
                let entering = spec.reveal(800.0, 420.0, p, false);
                let leaving = spec.reveal(800.0, 420.0, p, true);
                for (x, y) in [(0.01, 0.5), (0.3, 0.3), (0.5, 0.5), (0.8, 0.9)] {
                    let sum = alpha_at(&entering, x, y) + alpha_at(&leaving, x, y);
                    assert!((sum - 1.0).abs() < 1e-9, "{f} at {p}: {sum}");
                }
            }
        }
    }

    #[test]
    fn a_leaving_dissolve_plays_its_entrance_backwards() {
        for p in [0.2, 0.5, 0.8] {
            assert_eq!(
                FilterSpec::Dissolve.reveal(800.0, 420.0, p, true),
                FilterSpec::Dissolve.reveal(800.0, 420.0, 1.0 - p, false)
            );
        }
    }

    #[test]
    fn a_wheel_powerpoint_makes_no_texture_for_shows_the_shape() {
        for n in [5, 6, 16] {
            assert_eq!(
                FilterSpec::Wheel(n).reveal(800.0, 420.0, 0.3, false),
                Reveal::Opacity(1.0)
            );
        }
    }

    #[test]
    fn a_slide_moves_the_shape_in_over_its_extent_and_the_feather() {
        let Reveal::Shift { dx, dy, mask } =
            FilterSpec::Slide(Side::Top).reveal(800.0, 420.0, 0.0, false)
        else {
            panic!("a shift");
        };
        assert_eq!(dx, 0.0);
        assert!((dy + 420.0 * (1.0 + noise::FILTER_FEATHER)).abs() < 1e-9);
        assert_eq!(mask.items.len(), 1);
        let Reveal::Shift { dy, .. } =
            FilterSpec::Slide(Side::Top).reveal(800.0, 420.0, 1.0, false)
        else {
            panic!("a shift");
        };
        assert!(dy.abs() < 1e-9);
    }

    /// A `slide` leaving is its entrance run backwards: at each moment the shape stands where
    /// the entrance has it at the mirrored moment (PowerPoint 16.114,
    /// testing/powerpoint-probes/slide-filter-exit).
    #[test]
    fn a_slide_leaving_is_its_entrance_backwards() {
        for side in [Side::Top, Side::Bottom, Side::Left, Side::Right] {
            for p in [0.0, 0.25, 0.5, 0.75, 1.0] {
                assert_eq!(
                    FilterSpec::Slide(side).reveal(800.0, 420.0, p, true),
                    FilterSpec::Slide(side).reveal(800.0, 420.0, 1.0 - p, false),
                    "{side:?} at {p}"
                );
            }
        }
    }

    #[test]
    fn a_huge_spoke_count_draws_in_bounded_work() {
        assert_eq!(
            FilterSpec::parse("wheel(4294967295)"),
            Some(FilterSpec::Wheel(u32::MAX))
        );
        assert_eq!(
            FilterSpec::parse("wheel(99999999999)"),
            None,
            "a count past xsd:unsignedInt is none"
        );
        let whole = Rect::new(0.0, 0.0, 1280.0, 720.0);
        let most = fan_spokes(whole, u32::MAX);
        assert!(most < 10_000, "{most}");
        assert_eq!(fan_spokes(whole, 4), 4);
        let start = std::time::Instant::now();
        let mask = crate::soft::wheel(whole, 0.5, u32::MAX, true);
        // One unit-square group holding a whole sector and at most one soft slice a spoke.
        let Item::Group(g) = &mask.items[0] else {
            panic!("a group");
        };
        assert!(g.items.len() <= 2 * most as usize, "{}", g.items.len());
        assert!(start.elapsed() < std::time::Duration::from_secs(5));
    }

    #[test]
    fn a_huge_box_does_not_raise_the_spoke_bound() {
        assert_eq!(LARGEST_SIDE_PX, 5376.0);
        assert_eq!(most_spokes(), 74_641, "the bound's derivation");
        for side in [1e12, f64::MAX, f64::NAN] {
            let whole = Rect::new(0.0, 0.0, side, side);
            assert!(fan_spokes(whole, u32::MAX) <= most_spokes());
        }
        let start = std::time::Instant::now();
        let mask = crate::soft::wheel(Rect::new(0.0, 0.0, 1e12, 1e12), 0.5, u32::MAX, true);
        let Item::Group(g) = &mask.items[0] else {
            panic!("a group");
        };
        assert!(g.items.len() <= 2 * most_spokes() as usize);
        assert!(start.elapsed() < std::time::Duration::from_secs(10));
    }

    #[test]
    fn dissolve_and_random_bars_are_textures_through_the_edge() {
        for filter in [
            FilterSpec::Dissolve,
            FilterSpec::RandomBar { horizontal: true },
        ] {
            let Reveal::Texture {
                slope, intercept, ..
            } = filter.reveal(100.0, 50.0, 0.5, false)
            else {
                panic!("a texture");
            };
            assert_eq!((slope, intercept), noise::filter_transfer(0.5));
        }
    }
}
