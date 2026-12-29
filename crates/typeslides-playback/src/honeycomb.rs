//! The honeycomb (`p14:honeycomb`), measured in PowerPoint 16.114's movies
//! (`docs/design/playback.md`, 「조각으로 나누는 전환」;
//! `testing/powerpoint-probes/transition-geometry`).
//!
//! Both slides lie flat before the viewer, turned and scaled about the slide by the courses [`OUT`]
//! and [`INTO`], the outgoing one coming nearer until it has passed, the incoming one settling into
//! its place. Each is seen through a mask of upright hexagons, nine across, their rows an eighth of
//! the slide's height apart, that fade one by one ([`FADES`]), and of the wipe's soft band that takes
//! the ground between them away and brings it back.
//!
//! Lengths are in slide heights and angles in degrees, clockwise.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Fill, FillRule, Group, Item, Mask, MaskKind, Paint, PathBuilder, PathItem, Point, Rect,
};

use crate::error::PlaybackError;
use crate::layers::{black, layer};
use crate::masks::{cosine_stops, mask_along};

/// How a slide of the honeycomb lies: one over its scale, its turn, and where its middle stands
/// from the slide's as a share of its scale, across and down.
type Lie = [f64; 4];

/// The outgoing slide's lie at each fortieth of the transition.
const OUT: [Lie; 17] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.9965, -0.1047, 0.0001, -0.0001],
    [0.9852, -0.4396, 0.0006, -0.0003],
    [0.9665, -1.0150, 0.0026, -0.0011],
    [0.9403, -1.8177, 0.0061, -0.0027],
    [0.9069, -2.8903, 0.0114, -0.0050],
    [0.8660, -4.1768, 0.0166, -0.0074],
    [0.8172, -5.6969, 0.0222, -0.0098],
    [0.7612, -7.4789, 0.0287, -0.0129],
    [0.6984, -9.5012, 0.0351, -0.0156],
    [0.6282, -11.7880, 0.0422, -0.0190],
    [0.5513, -14.3178, 0.0484, -0.0222],
    [0.4675, -17.1091, 0.0538, -0.0247],
    [0.3773, -20.1710, 0.0592, -0.0273],
    [0.2816, -23.5270, 0.0626, -0.0290],
    [0.1800, -27.1396, 0.0650, -0.0302],
    [0.0777, -30.2434, 0.0667, -0.0308],
];

/// The outgoing slide has passed the viewer at this share of the transition.
const PASSED: f64 = 0.394;

/// The incoming slide's lie at each fortieth of the transition.
const INTO: [Lie; 41] = [
    [3.1005, 95.0176, 0.0500, -0.0200],
    [3.0847, 94.4566, 0.0498, -0.0199],
    [3.0634, 93.7045, 0.0498, -0.0199],
    [3.0351, 92.7138, 0.0499, -0.0201],
    [3.0000, 91.4861, 0.0503, -0.0204],
    [2.9580, 90.0252, 0.0507, -0.0207],
    [2.9094, 88.3317, 0.0514, -0.0212],
    [2.8540, 86.4053, 0.0522, -0.0219],
    [2.7918, 84.2461, 0.0532, -0.0226],
    [2.7228, 81.8540, 0.0544, -0.0235],
    [2.6472, 79.2300, 0.0557, -0.0244],
    [2.5646, 76.3741, 0.0572, -0.0255],
    [2.4749, 73.2749, 0.0588, -0.0267],
    [2.3799, 69.9190, 0.0609, -0.0279],
    [2.2844, 66.4272, 0.0642, -0.0297],
    [2.1809, 62.9397, 0.0661, -0.0322],
    [2.0755, 59.1561, 0.0674, -0.0318],
    [1.9672, 55.1100, 0.0667, -0.0327],
    [1.8534, 50.7605, 0.0651, -0.0315],
    [1.7395, 46.2456, 0.0615, -0.0300],
    [1.6263, 41.5198, 0.0567, -0.0271],
    [1.5201, 36.8919, 0.0505, -0.0249],
    [1.4260, 32.5420, 0.0434, -0.0224],
    [1.3440, 28.5284, 0.0368, -0.0193],
    [1.2747, 24.8419, 0.0305, -0.0163],
    [1.2150, 21.4572, 0.0249, -0.0134],
    [1.1658, 18.3789, 0.0195, -0.0108],
    [1.1251, 15.5632, 0.0143, -0.0089],
    [1.0920, 13.0240, 0.0107, -0.0067],
    [1.0660, 10.7689, 0.0074, -0.0053],
    [1.0453, 8.7649, 0.0060, -0.0032],
    [1.0304, 7.0128, 0.0029, -0.0031],
    [1.0191, 5.4820, 0.0019, -0.0019],
    [1.0116, 4.1339, 0.0004, -0.0019],
    [1.0063, 3.0238, -0.0003, -0.0014],
    [1.0031, 2.0995, -0.0010, -0.0014],
    [1.0008, 1.3464, -0.0006, -0.0007],
    [1.0004, 0.7421, -0.0003, -0.0003],
    [1.0005, 0.3228, -0.0005, -0.0005],
    [1.0002, 0.0766, -0.0001, -0.0001],
    [1.0, 0.0, 0.0, 0.0],
];

/// The hexagons of the honeycomb across the slide.
const ACROSS: u8 = 9;
/// The rows of hexagons lie at the slide's eighths, those on its upper and lower edges included.
const ROWS: u8 = 8;
/// The share of its place in the lattice a hexagon fills each way.
const HEXAGON: f64 = 0.9;
/// When each whole hexagon of the outgoing slide is half gone, row by row from the top: nine in
/// the odd rows, eight in the even ones, which stand half a hexagon to the right. One of the
/// incoming slide is half there [`INTO_PACE`] times that before the end.
const FADES: [&[f64]; 7] = [
    &[
        0.8319, 0.4868, 0.4799, 0.6462, 0.2341, 0.4330, 0.4996, 0.4837, 0.5460,
    ],
    &[
        0.8106, 0.6007, 0.5326, 0.2922, 0.4406, 1.1000, 0.8213, 0.4809,
    ],
    &[
        0.6675, 0.3074, 0.6975, 0.5343, 0.2332, 0.2951, 0.1655, 0.1715, 0.3981,
    ],
    &[
        0.2934, 0.6312, 0.1421, 0.1524, 0.6675, 0.4516, 0.1529, 0.4729,
    ],
    &[
        0.8213, 0.2924, 0.6975, 0.7287, 0.3907, 0.4543, 0.1508, 0.6975, 0.5326,
    ],
    &[
        0.1239, 0.8779, 0.7700, 0.3147, 0.3908, 0.6272, 0.8519, 0.3229,
    ],
    &[
        0.2929, 0.4158, 0.3275, 0.1269, 0.6051, 0.4950, 0.7800, 0.6675, 0.5125,
    ],
];
/// When a hexagon the slide's edge cuts is half gone.
const EDGE_FADE: f64 = 0.1127;
/// How long a hexagon of the outgoing slide takes to fade.
const FADE: f64 = 0.0253;
/// The time of the incoming slide's hexagons against the outgoing one's.
const INTO_PACE: f64 = 0.8;
/// How long the ground between the hexagons takes to leave the outgoing slide.
const GROUND: f64 = 0.25;

/// The lie of `course` at progress `u`.
fn lie(course: &[Lie], u: f64) -> Lie {
    let at = (u * 40.0).clamp(0.0, (course.len() - 1) as f64);
    // Truncation keeps the mark before `at`, which is inside the course.
    let k = (at as usize).min(course.len() - 2);
    let t = at - k as f64;
    std::array::from_fn(|n| course[k][n] + (course[k + 1][n] - course[k][n]) * t)
}

/// The honeycomb at progress `u`: black, the incoming slide, and the outgoing one over it.
pub(crate) fn honeycomb(
    a: Group,
    b: Group,
    bounds: Rect,
    u: f64,
) -> Result<Vec<Item>, PlaybackError> {
    let mut items = vec![black(bounds)?];
    items.push(combed(b, bounds, lie(&INTO, u), (1.0 - u) / INTO_PACE)?);
    if u < PASSED {
        items.push(combed(a, bounds, lie(&OUT, u), u)?);
    }
    Ok(items)
}

/// `slide` as it lies, `since` into the time in which its hexagons go. That of the incoming slide
/// runs backwards from the transition's end.
fn combed(
    mut slide: Group,
    bounds: Rect,
    [away, turn, x, y]: Lie,
    since: f64,
) -> Result<Item, PlaybackError> {
    slide.mask = Some(Box::new(comb(bounds, since)?));
    let (cx, cy) = (
        bounds.x + bounds.width / 2.0,
        bounds.y + bounds.height / 2.0,
    );
    let scale = 1.0 / away;
    let place = Affine::translate(cx, cy)
        .then(Affine::scale(scale, scale))
        .then(Affine::translate(x * bounds.height, y * bounds.height))
        .then(Affine::rotate(turn, 0.0, 0.0))
        .then(Affine::translate(-cx, -cy));
    layer(vec![Item::Group(slide)], place, 1.0)
}

/// What is left of a slide `since` into the time in which its hexagons go: the ground between them,
/// which the wipe's band takes away from the left, and the hexagons over it. The band is as wide
/// as the slide.
fn comb(bounds: Rect, since: f64) -> Result<Mask, PlaybackError> {
    let (left, right) = (
        Point::new(bounds.x, bounds.y),
        Point::new(bounds.right(), bounds.y),
    );
    let lead = since / GROUND * 2.0 * bounds.width;
    let mut points = Vec::new();
    cosine_stops(&mut points, lead - bounds.width, 0.0, lead, 1.0);
    let mut items = mask_along(bounds, left, right, &points).items;
    for row in 0..=ROWS {
        let odd = row % 2 == 1;
        let whole = usize::from(row).checked_sub(1).and_then(|r| FADES.get(r));
        for column in 0..(if odd { ACROSS } else { ACROSS + 1 }) {
            let inner = if odd {
                Some(usize::from(column))
            } else {
                usize::from(column).checked_sub(1)
            };
            let half = whole
                .zip(inner)
                .and_then(|(fades, k)| fades.get(k).copied())
                .unwrap_or(EDGE_FADE);
            let alpha = ((half - since) / FADE + 0.5).clamp(0.0, 1.0);
            if alpha > 0.0 {
                let shift = if odd { 0.5 } else { 0.0 };
                let middle = Point::new(
                    bounds.x + (f64::from(column) + shift) / f64::from(ACROSS) * bounds.width,
                    bounds.y + f64::from(row) / f64::from(ROWS) * bounds.height,
                );
                items.push(hexagon(bounds, middle, alpha)?);
            }
        }
    }
    Ok(Mask {
        kind: MaskKind::Alpha,
        items,
    })
}

/// The hexagon about `middle`, a corner up, within `bounds`, in white of `alpha`.
fn hexagon(bounds: Rect, middle: Point, alpha: f64) -> Result<Item, PlaybackError> {
    let (w, h) = (
        HEXAGON * bounds.width / f64::from(ACROSS) / 2.0,
        HEXAGON * bounds.height / f64::from(ROWS) * 2.0 / 3.0,
    );
    // A slide's own drawing may stand out of the slide: a hexagon its edge cuts ends there.
    let corner = |x: f64, y: f64| {
        Point::new(
            (middle.x + x * w).clamp(bounds.x, bounds.right()),
            (middle.y + y * h).clamp(bounds.y, bounds.bottom()),
        )
    };
    let first = corner(0.0, -1.0);
    let mut outline = PathBuilder::new();
    outline.move_to(first.x, first.y);
    for (x, y) in [
        (1.0, -0.5),
        (1.0, 0.5),
        (0.0, 1.0),
        (-1.0, 0.5),
        (-1.0, -0.5),
    ] {
        let p = corner(x, y);
        outline.line_to(p.x, p.y);
    }
    outline.close();
    Ok(Item::Path(PathItem::filled(
        outline.finish()?,
        Fill {
            paint: Paint::Solid(ResolvedColor::new(Rgb::new(255, 255, 255), alpha)),
            rule: FillRule::NonZero,
        },
    )))
}
