//! The shadow of a shape ([MS-ODRAW] 2.3.13), as PowerPoint 16.114 reads it
//! (`testing/powerpoint-probes/binary-ppt`, deck `old-looks`).

use std::fmt::Write;

use crate::binary::escher::{Color, Props, prop};
use crate::binary::xml::Context;

/// How far a shadow stands off that states no distance, in EMU.
const OFFSET: i32 = 25_400;
/// The colour of a shadow that states none.
const GREY: u32 = 0x0080_8080;

/// The shadow of a property table as an effect list; empty for one without a shadow.
pub(crate) fn shadow_xml(props: &Props, cx: &Context<'_>) -> String {
    if props.flag(prop::SHADOW_BOOLEANS, 1) != Some(true) {
        return String::new();
    }
    let number = |id: u16| props.get(id).map(|v| v as i32);
    let (x, y) = (
        f64::from(number(prop::SHADOW_OFFSET_X).unwrap_or(OFFSET)),
        f64::from(number(prop::SHADOW_OFFSET_Y).unwrap_or(OFFSET)),
    );
    let mut stated = String::new();
    let mut state = |name: &str, value: i64, silent: i64| {
        if value != silent {
            let _ = write!(stated, " {name}=\"{value}\"");
        }
    };
    let turn = |radians: f64| (radians.to_degrees() * 60_000.0).round() as i64;
    let distance = libm::hypot(x, y).round() as i64;
    let direction = turn(libm::atan2(y, x)).rem_euclid(21_600_000);
    let color = cx.colors.color(
        Color::read(props.get(prop::SHADOW_COLOR).unwrap_or(GREY)),
        props.get(prop::SHADOW_OPACITY),
        Some(Color::read(
            props.get(prop::FILL_COLOR).unwrap_or(0x00FF_FFFF),
        )),
    );
    let kind = props.get(prop::SHADOW_TYPE).unwrap_or(0);
    // Two shadows, and the edges of an embossed or engraved shape, are looks of their own.
    if let Some(preset) = match kind {
        1 => Some("shdw13"),
        5 => Some("shdw17"),
        _ => None,
    } {
        state("dist", distance, 0);
        state("dir", direction, 0);
        return format!(
            "<a:effectLst><a:prstShdw prst=\"{preset}\"{stated}>{color}</a:prstShdw></a:effectLst>"
        );
    }
    let blur = number(prop::SHADOW_SOFTNESS).unwrap_or(0).max(0);
    state("blurRad", i64::from(blur), 0);
    state("dist", distance, 0);
    state("dir", direction, 0);
    // One that is scaled or slanted states the numbers of its matrix.
    if kind != 0 {
        let part = |id: u16, silent: f64| number(id).map_or(silent, |v| f64::from(v) / 65536.0);
        let scale = |id: u16| i64::from((part(id, 1.0) * 100_000.0).round() as i32);
        state("sx", scale(prop::SHADOW_SCALE_X), 100_000);
        state("sy", scale(prop::SHADOW_SCALE_Y), 100_000);
        state("kx", turn(libm::atan(part(prop::SHADOW_SLANT_X, 0.0))), 0);
        state("ky", turn(libm::atan(part(prop::SHADOW_SLANT_Y, 0.0))), 0);
    }
    let side = |id: u16, before: &'static str, after: &'static str| match number(id) {
        Some(at) if at <= -0x4000 => before,
        Some(at) if at >= 0x4000 => after,
        _ => "",
    };
    let align = match (
        side(prop::SHADOW_ORIGIN_Y, "t", "b"),
        side(prop::SHADOW_ORIGIN_X, "l", "r"),
    ) {
        ("", "") => "ctr".to_string(),
        (down, across) => format!("{down}{across}"),
    };
    format!(
        "<a:effectLst><a:outerShdw{stated} algn=\"{align}\" rotWithShape=\"0\">{color}</a:outerShdw></a:effectLst>"
    )
}
