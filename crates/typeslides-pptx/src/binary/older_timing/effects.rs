//! The effects of versions before PowerPoint 2002 as the presets newer versions know, with what
//! each does while it lasts.

/// How long an effect takes that states no time of its own, in milliseconds.
const LASTS: u32 = 500;

/// One thing an effect does while it lasts.
pub(super) enum Act {
    /// The shape shows by a filter (`p:animEffect`).
    Shows(&'static str),
    /// An attribute goes from a value to the one it has.
    Moves(Moves),
}

pub(super) struct Moves {
    pub attribute: &'static str,
    pub from: Value,
    pub to: Value,
    /// Whether it adds to what is under it, and whether its end is held.
    pub adds: bool,
    pub holds: bool,
}

pub(super) enum Value {
    Text(&'static str),
    Number(&'static str),
    /// A formula of the time from 0 to 1.
    Formula(&'static str),
}

/// An effect as a newer version knows it: its preset and the kind of it, and what it does.
pub(super) struct Effect {
    pub preset: u16,
    pub kind: u16,
    /// How long it takes in milliseconds.
    pub lasts: u32,
    /// Whether the shape shows only while the effect lasts.
    pub flashes: bool,
    pub acts: Vec<Act>,
}

impl Effect {
    /// The preset of the effect that only shows the shape.
    pub const APPEAR: u16 = 1;

    /// An effect that shows the shape at its end and does nothing before.
    fn plain(preset: u16) -> Effect {
        Effect {
            preset,
            kind: 0,
            lasts: LASTS,
            flashes: false,
            acts: Vec::new(),
        }
    }

    fn filter(preset: u16, kind: u16, filter: &'static str) -> Effect {
        Effect {
            preset,
            kind,
            lasts: LASTS,
            flashes: false,
            acts: vec![Act::Shows(filter)],
        }
    }

    fn moves(preset: u16, kind: u16, lasts: u32, acts: Vec<Act>) -> Effect {
        Effect {
            preset,
            kind,
            lasts,
            flashes: false,
            acts,
        }
    }

    /// The effect `effect` towards `direction` ([MS-PPT] 2.13.3); none for a pair the format does
    /// not know. One that newer versions have no effect for only appears, as preset 0.
    pub fn read(effect: u8, direction: u8) -> Option<Effect> {
        Some(match (effect, direction) {
            (0, 0) => Effect::plain(Effect::APPEAR),
            (1, _) => Effect::plain(24),
            (0, 1 | 2) | (4 | 7, 0..=7) | (6, 0) => Effect::plain(0),
            (2, 0) => Effect::filter(3, 5, "blinds(vertical)"),
            (2, 1) => Effect::filter(3, 10, "blinds(horizontal)"),
            (3, 0) => Effect::filter(5, 10, "checkerboard(across)"),
            (3, 1) => Effect::filter(5, 5, "checkerboard(down)"),
            (5, 0) => Effect::filter(9, 0, "dissolve"),
            (8, 0) => Effect::filter(14, 10, "randombar(horizontal)"),
            (8, 1) => Effect::filter(14, 5, "randombar(vertical)"),
            (9, 4) => Effect::filter(18, 9, "strips(upLeft)"),
            (9, 5) => Effect::filter(18, 3, "strips(upRight)"),
            (9, 6) => Effect::filter(18, 12, "strips(downLeft)"),
            (9, 7) => Effect::filter(18, 6, "strips(downRight)"),
            (10, 0) => Effect::filter(22, 2, "wipe(right)"),
            (10, 1) => Effect::filter(22, 4, "wipe(down)"),
            (10, 2) => Effect::filter(22, 8, "wipe(left)"),
            (10, 3) => Effect::filter(22, 1, "wipe(up)"),
            (11, 0) => Effect::filter(4, 32, "box(out)"),
            (11, 1) => Effect::filter(4, 16, "box(in)"),
            (12, direction) => Effect::entrance(direction)?,
            (13, 0) => Effect::filter(16, 42, "barn(outHorizontal)"),
            (13, 1) => Effect::filter(16, 26, "barn(inHorizontal)"),
            (13, 2) => Effect::filter(16, 37, "barn(outVertical)"),
            (13, 3) => Effect::filter(16, 21, "barn(inVertical)"),
            (14, speed @ 0..=2) => Effect {
                lasts: [75, 500, 1000][usize::from(speed)],
                flashes: true,
                ..Effect::plain(11)
            },
            (17, 0) => Effect::filter(8, 32, "diamond(out)"),
            (18, 0) => Effect::filter(13, 32, "plus(out)"),
            (19, 0) => Effect::filter(20, 0, "wedge"),
            (26, 1) => Effect::filter(21, 1, "wheel(1)"),
            (26, 2) => Effect::filter(21, 2, "wheel(2)"),
            (26, 3) => Effect::filter(21, 3, "wheel(3)"),
            (26, 4) => Effect::filter(21, 4, "wheel(4)"),
            (26, 8) => Effect::filter(21, 8, "wheel(8)"),
            (27, 0) => Effect::filter(6, 32, "circle(out)"),
            _ => return None,
        })
    }

    /// The effects that bring a shape to its place or its size, which share one number.
    fn entrance(direction: u8) -> Option<Effect> {
        use Value::{Formula, Number, Text};
        let act = |attribute, from, to, adds, holds| {
            Act::Moves(Moves {
                attribute,
                from,
                to,
                adds,
                holds,
            })
        };
        let sizes = |width, height| {
            vec![
                act("ppt_w", width, Text("#ppt_w"), false, true),
                act("ppt_h", height, Text("#ppt_h"), false, true),
            ]
        };
        let places = |x, y, adds| {
            vec![
                act("ppt_x", x, Text("#ppt_x"), adds, true),
                act("ppt_y", y, Text("#ppt_y"), adds, true),
            ]
        };
        let (left, right) = ("0-#ppt_w/2", "1+#ppt_w/2");
        let (above, below) = ("0-#ppt_h/2", "1+#ppt_h/2");
        let from = |x, y| places(Text(x), Text(y), true);
        let peek = |kind, attribute, from, filter| {
            let to = Text(if attribute == "ppt_x" {
                "#ppt_x"
            } else {
                "#ppt_y"
            });
            let moves = act(attribute, Text(from), to, true, false);
            Effect::moves(12, kind, LASTS, vec![moves, Act::Shows(filter)])
        };
        let zoom = |kind, width, height| Effect::moves(23, kind, LASTS, sizes(width, height));
        let stretch = |kind, x, y, width, height| {
            let mut acts = places(Text(x), Text(y), false);
            acts.extend(sizes(width, height));
            Effect::moves(17, kind, LASTS, acts)
        };
        Some(match direction {
            0 => Effect::moves(2, 8, LASTS, from(left, "#ppt_y")),
            1 => Effect::moves(2, 1, LASTS, from("#ppt_x", above)),
            2 => Effect::moves(2, 2, LASTS, from(right, "#ppt_y")),
            3 => Effect::moves(2, 4, LASTS, from("#ppt_x", below)),
            4 => Effect::moves(2, 9, LASTS, from(left, above)),
            5 => Effect::moves(2, 3, LASTS, from(right, above)),
            6 => Effect::moves(2, 12, LASTS, from(left, below)),
            7 => Effect::moves(2, 6, LASTS, from(right, below)),
            8 => peek(8, "ppt_x", "#ppt_x-#ppt_w*1.125000", "wipe(right)"),
            9 => peek(4, "ppt_y", "#ppt_y+#ppt_h*1.125000", "wipe(up)"),
            10 => peek(2, "ppt_x", "#ppt_x+#ppt_w*1.125000", "wipe(left)"),
            11 => peek(1, "ppt_y", "#ppt_y-#ppt_h*1.125000", "wipe(down)"),
            12 => Effect::moves(7, 8, 5000, from(left, "#ppt_y")),
            13 => Effect::moves(7, 1, 5000, from("#ppt_x", above)),
            14 => Effect::moves(7, 2, 5000, from(right, "#ppt_y")),
            15 => Effect::moves(7, 4, 5000, from("#ppt_x", below)),
            16 => zoom(16, Number("0"), Number("0")),
            17 => zoom(272, Text("2/3*#ppt_w"), Text("2/3*#ppt_h")),
            18 => zoom(32, Text("4*#ppt_w"), Text("4*#ppt_h")),
            19 => zoom(288, Text("4/3*#ppt_w"), Text("4/3*#ppt_h")),
            20 => {
                let mut effect = zoom(528, Number("0"), Number("0"));
                effect
                    .acts
                    .extend(places(Number("0.5"), Number("0.5"), false));
                effect
            }
            21 => {
                let mut effect = zoom(
                    36,
                    Text("(6*min(max(#ppt_w*#ppt_h,.3),1)-7.4)/-.7*#ppt_w"),
                    Text("(6*min(max(#ppt_w*#ppt_h,.3),1)-7.4)/-.7*#ppt_h"),
                );
                effect.acts.extend(places(
                    Number("0.5"),
                    Text("1+(6*min(max(#ppt_w*#ppt_h,.3),1)-7.4)/-.7*#ppt_h/2"),
                    false,
                ));
                effect
            }
            22 => Effect::moves(17, 10, LASTS, sizes(Number("0"), Text("#ppt_h"))),
            23 => stretch(8, "#ppt_x-#ppt_w/2", "#ppt_y", Number("0"), Text("#ppt_h")),
            24 => stretch(1, "#ppt_x", "#ppt_y-#ppt_h/2", Text("#ppt_w"), Number("0")),
            25 => stretch(2, "#ppt_x+#ppt_w/2", "#ppt_y", Number("0"), Text("#ppt_h")),
            26 => stretch(4, "#ppt_x", "#ppt_y+#ppt_h/2", Text("#ppt_w"), Number("0")),
            27 => Effect::moves(
                19,
                10,
                5000,
                sizes(Formula("#ppt_w*sin(2.5*pi*$)"), Text("#ppt_h")),
            ),
            28 => {
                let mut acts = sizes(Number("0"), Number("0"));
                acts.extend(places(
                    Formula("#ppt_x+(cos(-2*pi*(1-$))*-#ppt_x-sin(-2*pi*(1-$))*(1-#ppt_y))*(1-$)"),
                    Formula("#ppt_y+(sin(-2*pi*(1-$))*-#ppt_x+cos(-2*pi*(1-$))*(1-#ppt_y))*(1-$)"),
                    false,
                ));
                Effect::moves(15, 0, 1000, acts)
            }
            _ => return None,
        })
    }
}
