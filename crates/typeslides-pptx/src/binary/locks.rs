//! What a person who edits a page may not do to a shape, and how the shape is shown where a page is
//! shown in black and white ([MS-ODRAW] 2.3.3 and 2.3.2.3 to 2.3.2.5).

use std::borrow::Cow;
use std::fmt::Write;

use super::escher::{Props, prop};

/// The locks a shape of one kind can state, each by its bit of the property; the others mean nothing
/// for it, such as that of the text for a picture.
type Kind = &'static [(u32, &'static str)];

const NO_GROUPING: (u32, &str) = (0, "noGrp");
const NO_ADJUSTING: (u32, &str) = (1, "noAdjustHandles");
const NO_TEXT: (u32, &str) = (2, "noTextEdit");
const NO_POINTS: (u32, &str) = (3, "noEditPoints");
const NO_CROPPING: (u32, &str) = (4, "noCrop");
const NO_SELECTING: (u32, &str) = (5, "noSelect");
const NO_MOVING: (u32, &str) = (6, "noMove");
const NO_OTHER_ASPECT: (u32, &str) = (7, "noChangeAspect");
const NO_TURNING: (u32, &str) = (8, "noRot");
const NO_UNGROUPING: (u32, &str) = (9, "noUngrp");

pub(crate) const SHAPE: Kind = &[
    NO_GROUPING,
    NO_SELECTING,
    NO_TURNING,
    NO_OTHER_ASPECT,
    NO_MOVING,
    NO_POINTS,
    NO_ADJUSTING,
    NO_TEXT,
];
pub(crate) const PICTURE: Kind = &[
    NO_GROUPING,
    NO_SELECTING,
    NO_TURNING,
    NO_OTHER_ASPECT,
    NO_MOVING,
    NO_POINTS,
    NO_ADJUSTING,
    NO_CROPPING,
];
pub(crate) const LINE: Kind = &[
    NO_GROUPING,
    NO_SELECTING,
    NO_TURNING,
    NO_OTHER_ASPECT,
    NO_MOVING,
    NO_POINTS,
    NO_ADJUSTING,
];
pub(crate) const GROUP: Kind = &[
    NO_GROUPING,
    NO_UNGROUPING,
    NO_SELECTING,
    NO_TURNING,
    NO_OTHER_ASPECT,
    NO_MOVING,
];
pub(crate) const FRAME: Kind = &[NO_GROUPING, NO_SELECTING, NO_OTHER_ASPECT, NO_MOVING];

/// The locks of a shape with `props`, of the kind `kind` and written as `element`; those of
/// `always` stand unless the shape states that they do not. Empty without a lock.
pub(crate) fn locks_xml(props: &Props, kind: Kind, element: &str, always: &[&str]) -> String {
    let mut held = String::new();
    for (bit, name) in kind {
        let stated = props.flag(prop::PROTECTION_BOOLEANS, *bit);
        if stated.unwrap_or_else(|| always.contains(name)) {
            let _ = write!(held, " {name}=\"1\"");
        }
    }
    if held.is_empty() {
        held
    } else {
        format!("<a:{element}{held}/>")
    }
}

/// How a shape with `props` is shown in black and white, where it states it. The older format holds
/// one mode for both ways of showing a page without its colours, or, where that one is automatic,
/// one for each; the package has the one, which is then the mode in shades of grey.
pub(crate) fn black_and_white(props: &Props) -> Option<&'static str> {
    let modes = [prop::BW_MODE, prop::BW_MODE_GREY, prop::BW_MODE_PURE];
    let mut stated = modes.into_iter().filter_map(|id| props.get(id)).peekable();
    stated.peek()?;
    Some(match stated.find(|mode| *mode != 1).unwrap_or(1) {
        0 => "clr",
        2 => "gray",
        3 => "ltGray",
        4 => "invGray",
        5 => "grayWhite",
        6 => "blackGray",
        7 => "blackWhite",
        8 => "black",
        9 => "white",
        10 => "hidden",
        _ => "auto",
    })
}

/// The properties `properties` of a shape, an element `p:spPr`, with the mode `mode` in place of the
/// one they state.
pub(crate) fn in_mode<'a>(properties: &'a str, mode: Option<&str>) -> Cow<'a, str> {
    const START: &str = "<p:spPr";
    const NAME: &str = " bwMode=\"";
    let (Some(mode), Some(rest)) = (mode, properties.strip_prefix(START)) else {
        return Cow::Borrowed(properties);
    };
    let head = rest.find('>').unwrap_or(rest.len());
    let own = rest[..head].find(NAME).and_then(|at| {
        let value = at + NAME.len();
        Some((at, value + rest[value..head].find('"')? + 1))
    });
    let (before, after) = match own {
        Some((from, to)) => (&rest[..from], &rest[to..]),
        None => ("", rest),
    };
    Cow::Owned(format!("{START}{before}{NAME}{mode}\"{after}"))
}

#[cfg(test)]
mod tests;
