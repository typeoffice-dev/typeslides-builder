//! The transition to a slide ([MS-PPT] 2.6.6): its effect, its sound and when the show goes on.

use std::fmt::Write as _;

use super::record::Record;

/// The settings of a slide in the show, bit by bit.
const MANUAL: u16 = 1;
const SOUND: u16 = 1 << 4;
const SOUND_LOOPS: u16 = 1 << 6;
const SOUND_STOPS: u16 = 1 << 8;
const TIMED: u16 = 1 << 10;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Transition {
    effect: u8,
    direction: u8,
    speed: u8,
    /// How long the slide stands before the show goes on by itself, in milliseconds.
    advance: Option<i32>,
    /// Whether a click goes on.
    manual: bool,
    sound: Option<Sound>,
}

#[derive(Debug, Clone, Copy)]
enum Sound {
    /// The number of the sound that starts, and whether it plays on until the next one.
    Starts(u32, bool),
    Stops,
}

impl Transition {
    pub fn read(info: &Record<'_>) -> Transition {
        let flags = info.u16(10).unwrap_or(0);
        let on = |bit: u16| flags & bit != 0;
        Transition {
            effect: info.u8(9).unwrap_or(0),
            direction: info.u8(8).unwrap_or(0),
            speed: info.u8(12).unwrap_or(1),
            advance: on(TIMED).then(|| info.i32(0).unwrap_or(0).max(0)),
            manual: on(MANUAL),
            sound: if on(SOUND) {
                info.u32(4).map(|id| Sound::Starts(id, on(SOUND_LOOPS)))
            } else {
                on(SOUND_STOPS).then_some(Sound::Stops)
            },
        }
    }

    /// The `p:transition` of the slide, empty when it changes nothing; `sound` gives the
    /// attributes of a sound by its number.
    pub fn xml(&self, mut sound: impl FnMut(u32) -> Option<String>) -> String {
        let effect = effect(self.effect, self.direction);
        let mut advance = String::new();
        if !self.manual {
            advance.push_str(" advClick=\"0\"");
        }
        if let Some(ms) = self.advance {
            let _ = write!(advance, " advTm=\"{ms}\"");
        }
        let sound = match self.sound {
            Some(Sound::Starts(id, loops)) => sound(id).map(|named| {
                let loops = if loops { " loop=\"1\"" } else { "" };
                format!("<p:sndAc><p:stSnd{loops}><p:snd {named}/></p:stSnd></p:sndAc>")
            }),
            Some(Sound::Stops) => Some("<p:sndAc><p:endSnd/></p:sndAc>".into()),
            None => None,
        }
        .unwrap_or_default();
        let speed = match self.speed {
            0 => "slow",
            1 => "med",
            _ => "fast",
        };
        // PowerPoint 16.114 keeps the speed of a page turned to without an effect.
        if effect.is_empty() && advance.is_empty() && sound.is_empty() && speed == "fast" {
            return String::new();
        }
        format!("<p:transition spd=\"{speed}\"{advance}>{effect}{sound}</p:transition>")
    }
}

/// The sides and the corners a transition comes from, as the file counts them.
const SIDES: [&str; 8] = ["l", "u", "r", "d", "lu", "ru", "ld", "rd"];

/// The element of the effect `effect` in the variant `direction`. A number the specification does
/// not list is a transition without an effect, and only the bits an effect has variants for are
/// read of its direction, as PowerPoint 16.114 reads both.
fn effect(effect: u8, direction: u8) -> String {
    let side = |most: u8| SIDES[usize::from(direction & most)];
    let corner = SIDES[4 + usize::from(direction & 3)];
    let across = if direction & 1 == 0 { "horz" } else { "vert" };
    match effect {
        0 => match direction {
            1 => "<p:cut thruBlk=\"1\"/>".into(),
            2 => String::new(),
            _ => "<p:cut/>".into(),
        },
        1 => "<p:random/>".into(),
        2 if direction & 1 == 0 => "<p:blinds dir=\"vert\"/>".into(),
        2 => "<p:blinds dir=\"horz\"/>".into(),
        3 => format!("<p:checker dir=\"{across}\"/>"),
        4 => format!("<p:cover dir=\"{}\"/>", side(7)),
        5 => "<p:dissolve/>".into(),
        6 => "<p:fade thruBlk=\"1\"/>".into(),
        7 => format!("<p:pull dir=\"{}\"/>", side(7)),
        8 => format!("<p:randomBar dir=\"{across}\"/>"),
        9 => format!("<p:strips dir=\"{corner}\"/>"),
        10 => format!("<p:wipe dir=\"{}\"/>", side(3)),
        11 if direction & 1 == 0 => "<p:zoom dir=\"out\"/>".into(),
        11 => "<p:zoom dir=\"in\"/>".into(),
        13 => format!(
            "<p:split orient=\"{}\" dir=\"{}\"/>",
            if direction & 2 == 0 { "horz" } else { "vert" },
            if direction & 1 == 0 { "out" } else { "in" }
        ),
        15 | 26 => format!("<p:wheel spokes=\"{direction}\"/>"),
        16 | 27 => "<p:circle/>".into(),
        17 => "<p:diamond/>".into(),
        18 => "<p:plus/>".into(),
        19 => "<p:wedge/>".into(),
        20 => format!("<p:push dir=\"{}\"/>", side(3)),
        21 => format!("<p:comb dir=\"{across}\"/>"),
        22 => "<p:newsflash/>".into(),
        23 => "<p:fade/>".into(),
        _ => String::new(),
    }
}
