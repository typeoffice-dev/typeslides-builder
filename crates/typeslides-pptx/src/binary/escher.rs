//! The drawings of a binary presentation ([MS-ODRAW]): shape containers, their property
//! tables and anchors, and the pictures of the blip store.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::document::exceeded;
use super::held::Held;
use super::record::{Record, kind, text_of, u16_at, u32_at};
use crate::PptxError;
use typecore_package::limits::Limit;

/// A property table ([MS-ODRAW] 2.2.9 `OfficeArtFOPT`): each property's value and, for a
/// complex property, its data. What a table leaves out has the default of the property itself:
/// the defaults the file states for all of its drawings (2.2.12 `OfficeArtDggContainer`) are not
/// laid under it, as PowerPoint 16.114 reads and writes shapes
/// (`testing/powerpoint-probes/binary-ppt`).
#[derive(Debug, Clone, Default)]
pub(crate) struct Props {
    values: BTreeMap<u16, u32>,
    complex: BTreeMap<u16, Arc<[u8]>>,
}

impl Props {
    /// Reads the table of `record`, whose instance is the number of properties.
    pub fn read(record: &Record<'_>) -> Props {
        let mut props = Props::default();
        let count = record.instance as usize;
        let data = record.data;
        let mut complex_at = count * 6;
        for i in 0..count {
            let (Some(id), Some(value)) = (u16_at(data, i * 6), u32_at(data, i * 6 + 2)) else {
                break;
            };
            let number = id & 0x3FFF;
            props.values.insert(number, value);
            if id & 0x8000 != 0 {
                let end = complex_at.saturating_add(value as usize).min(data.len());
                props.complex.insert(
                    number,
                    Arc::from(data.get(complex_at..end).unwrap_or_default()),
                );
                complex_at = end;
            }
        }
        props
    }

    /// `self` with the properties of `over` laid on it. Of a property that packs booleans, the last
    /// of each set of 64, only those `over` states are laid.
    pub fn merge(&mut self, over: &Props) {
        for (id, value) in &over.values {
            let below = self.values.entry(*id).or_insert(*value);
            *below = if id & 0x3F == 0x3F {
                let stated = value >> 16;
                let both = stated << 16 | stated;
                *below & !both | value & both
            } else {
                *value
            };
        }
        self.complex.extend(
            over.complex
                .iter()
                .map(|(k, v)| (k.to_owned(), Arc::clone(v))),
        );
    }

    pub fn get(&self, id: u16) -> Option<u32> {
        self.values.get(&id).copied()
    }

    /// The properties the table states, by number.
    pub fn stated(&self) -> impl Iterator<Item = (u16, u32)> + '_ {
        self.values.iter().map(|(id, value)| (*id, *value))
    }

    pub fn complex(&self, id: u16) -> Option<&[u8]> {
        self.complex.get(&id).map(|data| &**data)
    }

    /// A boolean of a packed boolean property ([MS-ODRAW] 2.3): bit `n` holds the value and
    /// bit `n + 16` says it is stated.
    pub fn flag(&self, id: u16, n: u32) -> Option<bool> {
        let v = self.get(id)?;
        (v & (1 << (n + 16)) != 0).then_some(v & (1 << n) != 0)
    }

    /// A UTF-16 string of a complex property, without its terminator, as long as [`text_of`] reads.
    pub fn string(&self, id: u16) -> Option<String> {
        let (units, _) = self.complex(id)?.as_chunks::<2>();
        let units = units.iter().map(|unit| u16::from_le_bytes(*unit));
        Some(text_of(units.take_while(|unit| *unit != 0)))
    }
}

/// Property identifiers ([MS-ODRAW] 2.3).
pub(crate) mod prop {
    pub const ROTATION: u16 = 0x0004;
    pub const PROTECTION_BOOLEANS: u16 = 0x007F;
    pub const TEXT_LEFT: u16 = 0x0081;
    pub const TEXT_TOP: u16 = 0x0082;
    pub const TEXT_RIGHT: u16 = 0x0083;
    pub const TEXT_BOTTOM: u16 = 0x0084;
    pub const WRAP_TEXT: u16 = 0x0085;
    pub const ANCHOR_TEXT: u16 = 0x0087;
    pub const TEXT_FLOW: u16 = 0x0088;
    pub const TEXT_BOOLEANS: u16 = 0x00BF;
    pub const GTEXT_UNICODE: u16 = 0x00C0;
    pub const GTEXT_SIZE: u16 = 0x00C3;
    pub const GTEXT_FONT: u16 = 0x00C5;
    pub const GTEXT_BOOLEANS: u16 = 0x00FF;
    pub const CROP_TOP: u16 = 0x0100;
    pub const CROP_BOTTOM: u16 = 0x0101;
    pub const CROP_LEFT: u16 = 0x0102;
    pub const CROP_RIGHT: u16 = 0x0103;
    pub const PIB: u16 = 0x0104;
    pub const PICTURE_TRANSPARENT: u16 = 0x0107;
    pub const PICTURE_CONTRAST: u16 = 0x0108;
    pub const PICTURE_BRIGHTNESS: u16 = 0x0109;
    pub const PICTURE_BOOLEANS: u16 = 0x013F;
    pub const GEO_LEFT: u16 = 0x0140;
    pub const GEO_TOP: u16 = 0x0141;
    pub const GEO_RIGHT: u16 = 0x0142;
    pub const GEO_BOTTOM: u16 = 0x0143;
    pub const VERTICES: u16 = 0x0145;
    pub const SEGMENTS: u16 = 0x0146;
    pub const ADJUST_FIRST: u16 = 0x0147;
    pub const ADJUST_LAST: u16 = 0x014E;
    pub const FILL_TYPE: u16 = 0x0180;
    pub const FILL_COLOR: u16 = 0x0181;
    pub const FILL_OPACITY: u16 = 0x0182;
    pub const FILL_BACK_COLOR: u16 = 0x0183;
    pub const FILL_BACK_OPACITY: u16 = 0x0184;
    pub const FILL_BLIP: u16 = 0x0186;
    pub const FILL_ANGLE: u16 = 0x018B;
    pub const FILL_FOCUS: u16 = 0x018C;
    pub const FILL_TO_LEFT: u16 = 0x018D;
    pub const FILL_TO_TOP: u16 = 0x018E;
    pub const FILL_TO_RIGHT: u16 = 0x018F;
    pub const FILL_TO_BOTTOM: u16 = 0x0190;
    pub const FILL_SHADE_COLORS: u16 = 0x0197;
    pub const FILL_BOOLEANS: u16 = 0x01BF;
    pub const LINE_COLOR: u16 = 0x01C0;
    pub const LINE_OPACITY: u16 = 0x01C1;
    pub const LINE_WIDTH: u16 = 0x01CB;
    pub const LINE_MITER_LIMIT: u16 = 0x01CC;
    pub const LINE_STYLE: u16 = 0x01CD;
    pub const LINE_DASHING: u16 = 0x01CE;
    pub const LINE_START_ARROW: u16 = 0x01D0;
    pub const LINE_END_ARROW: u16 = 0x01D1;
    pub const LINE_START_WIDTH: u16 = 0x01D2;
    pub const LINE_START_LENGTH: u16 = 0x01D3;
    pub const LINE_END_WIDTH: u16 = 0x01D4;
    pub const LINE_END_LENGTH: u16 = 0x01D5;
    pub const LINE_JOIN: u16 = 0x01D6;
    pub const LINE_CAP: u16 = 0x01D7;
    pub const LINE_BOOLEANS: u16 = 0x01FF;
    pub const SHADOW_TYPE: u16 = 0x0200;
    pub const SHADOW_COLOR: u16 = 0x0201;
    pub const SHADOW_OPACITY: u16 = 0x0204;
    pub const SHADOW_OFFSET_X: u16 = 0x0205;
    pub const SHADOW_OFFSET_Y: u16 = 0x0206;
    /// The matrix of a shadow that is scaled or slanted, in parts of 65536: what of the width goes
    /// into the width, of the height into the width, of the width into the height, and of the
    /// height into the height.
    pub const SHADOW_SCALE_X: u16 = 0x0209;
    pub const SHADOW_SLANT_X: u16 = 0x020A;
    pub const SHADOW_SLANT_Y: u16 = 0x020B;
    pub const SHADOW_SCALE_Y: u16 = 0x020C;
    pub const SHADOW_ORIGIN_X: u16 = 0x0210;
    pub const SHADOW_ORIGIN_Y: u16 = 0x0211;
    pub const SHADOW_SOFTNESS: u16 = 0x021C;
    pub const SHADOW_BOOLEANS: u16 = 0x023F;
    pub const BW_MODE: u16 = 0x0304;
    pub const BW_MODE_PURE: u16 = 0x0305;
    pub const BW_MODE_GREY: u16 = 0x0306;
    pub const NAME: u16 = 0x0380;
    pub const DESCRIPTION: u16 = 0x0381;
    pub const TABLE: u16 = 0x039F;
    /// The newer copy of the shape, a package of its own.
    pub const NEWER_COPY: u16 = 0x03A9;
    pub const GROUP_BOOLEANS: u16 = 0x03BF;
}

/// The colours a drawing names, before a colour scheme resolves them ([MS-ODRAW] 2.2.2
/// `OfficeArtCOLORREF`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Color {
    Rgb(u8, u8, u8),
    Scheme(u8),
    /// A system colour index: the shape's own fill or line colour, possibly modified.
    System(u16),
}

impl Color {
    pub fn read(value: u32) -> Color {
        let [r, g, b, flags] = value.to_le_bytes();
        if flags & 0x08 != 0 {
            Color::Scheme(r)
        } else if flags & 0x10 != 0 {
            Color::System(u16::from_le_bytes([r, g]))
        } else {
            Color::Rgb(r, g, b)
        }
    }
}

/// A shape container read: its header, properties, anchors and client records.
#[derive(Debug, Clone)]
pub(crate) struct ShapeRecord<'a> {
    /// The shape type ([MS-ODRAW] 2.4.24 `MSOSPT`).
    pub shape_type: u16,
    pub id: u32,
    pub patriarch: bool,
    pub deleted: bool,
    pub flip_h: bool,
    pub flip_v: bool,
    pub background: bool,
    pub props: Props,
    /// Top, left, right, bottom in master units, from the client anchor.
    pub anchor: Option<[i32; 4]>,
    /// Left, top, right, bottom in the group's coordinates, from the child anchor.
    pub child_anchor: Option<[i32; 4]>,
    /// The group's own coordinate space (`OfficeArtFSPGR`), left, top, right, bottom.
    pub group_space: Option<[i32; 4]>,
    pub client_data: Option<Record<'a>>,
    pub client_textbox: Option<Record<'a>>,
}

impl<'a> ShapeRecord<'a> {
    /// Reads the shape container `sp`.
    pub fn read(sp: &Record<'a>) -> Option<ShapeRecord<'a>> {
        let fsp = sp.child(kind::FSP)?;
        let flags = fsp.u32(4).unwrap_or(0);
        let mut props = Props::default();
        if let Some(p) = sp.child(kind::FOPT) {
            props = Props::read(&p);
        }
        for more in [kind::SECONDARY_FOPT, kind::TERTIARY_FOPT] {
            if let Some(p) = sp.child(more) {
                props.merge(&Props::read(&p));
            }
        }
        let anchor = sp.child(kind::CLIENT_ANCHOR).and_then(|a| {
            if a.data.len() >= 16 {
                Some([a.i32(0)?, a.i32(4)?, a.i32(8)?, a.i32(12)?])
            } else {
                Some([
                    i32::from(a.i16(0)?),
                    i32::from(a.i16(2)?),
                    i32::from(a.i16(4)?),
                    i32::from(a.i16(6)?),
                ])
            }
        });
        let child_anchor = sp
            .child(kind::CHILD_ANCHOR)
            .and_then(|a| Some([a.i32(0)?, a.i32(4)?, a.i32(8)?, a.i32(12)?]));
        let group_space = sp
            .child(kind::FSPGR)
            .and_then(|a| Some([a.i32(0)?, a.i32(4)?, a.i32(8)?, a.i32(12)?]));
        Some(ShapeRecord {
            shape_type: fsp.instance,
            id: fsp.u32(0).unwrap_or(0),
            patriarch: flags & 0x4 != 0,
            deleted: flags & 0x8 != 0,
            flip_h: flags & 0x40 != 0,
            flip_v: flags & 0x80 != 0,
            background: flags & 0x400 != 0,
            props,
            anchor,
            child_anchor,
            group_space,
            client_data: sp.child(kind::CLIENT_DATA),
            client_textbox: sp.child(kind::CLIENT_TEXTBOX),
        })
    }
}

/// A picture of the blip store, as the package will hold it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Picture {
    /// The extension of its part: `png`, `jpeg`, `emf`, `wmf`, `pict`, `bmp`, `tiff`.
    pub extension: &'static str,
    pub bytes: Vec<u8>,
}

/// The pictures of a blip store.
#[derive(Debug, Default)]
pub(crate) struct Pictures {
    /// Each picture's part, named by its place in the store.
    pub parts: Vec<(String, Vec<u8>)>,
    /// The part of the picture a shape names by a one-based index; none where it cannot be read.
    pub names: Vec<Option<String>>,
}

/// The pictures of the blip store `bstore`, whose blips stand in it or in the stream `pictures`.
///
/// A picture is read once, however many entries name its place in the stream, one that cannot be
/// read included. Each is bounded by the bytes of a part while it inflates, and all of them draw on
/// what the conversion holds.
pub(crate) fn blip_store(
    bstore: Option<Record<'_>>,
    pictures: &[u8],
    held: &Held,
) -> Result<Pictures, PptxError> {
    let mut out = Pictures::default();
    // The part of the picture at each place in the stream.
    let mut read: BTreeMap<usize, Option<String>> = BTreeMap::new();
    for (i, bse) in bstore
        .into_iter()
        .flat_map(|bstore| bstore.children())
        .enumerate()
    {
        let mut picture = |blip: Record<'_>| -> Result<Option<String>, PptxError> {
            let name = format!("ppt/media/image{}", i + 1);
            let Some(picture) = read_blip(&blip, &name, held)? else {
                return Ok(None);
            };
            let name = format!("{name}.{}", picture.extension);
            out.parts.push((name.clone(), picture.bytes));
            Ok(Some(name))
        };
        let name = match (bse.kind, bse.u32(28), blip_inside(&bse)) {
            (kind::FBSE, Some(_), Some(blip)) => picture(blip)?,
            (kind::FBSE, Some(offset), None) => {
                let offset = offset as usize;
                match read.get(&offset) {
                    Some(name) => name.clone(),
                    None => {
                        let name = match Record::at(pictures, offset) {
                            Some(blip) => picture(blip)?,
                            None => None,
                        };
                        read.insert(offset, name.clone());
                        name
                    }
                }
            }
            _ => None,
        };
        out.names.push(name);
    }
    Ok(out)
}

/// The picture `stored` holds for the part `part`, a blip or an entry of the store with its blip
/// inside; refuses one past what a part may hold.
pub(crate) fn stored_blip(
    stored: &Record<'_>,
    part: &str,
    held: &Held,
) -> Result<Option<Picture>, PptxError> {
    if is_blip(stored) {
        return read_blip(stored, part, held);
    }
    match blip_inside(stored) {
        Some(blip) if stored.kind == kind::FBSE => read_blip(&blip, part, held),
        _ => Ok(None),
    }
}

fn is_blip(record: &Record<'_>) -> bool {
    (0xF018..=0xF117).contains(&record.kind)
}

/// The blip saved inside the entry `entry` of the store, which follows its fixed fields and name.
fn blip_inside<'a>(entry: &Record<'a>) -> Option<Record<'a>> {
    entry
        .data
        .get(36 + usize::from(entry.u8(33).unwrap_or(0))..)
        .and_then(Record::read)
        .map(|(blip, _)| blip)
        .filter(is_blip)
}

/// The picture a blip record ([MS-ODRAW] 2.2.23) holds, taken for the part `part`; refuses one past
/// what a part may hold.
fn read_blip(blip: &Record<'_>, part: &str, held: &Held) -> Result<Option<Picture>, PptxError> {
    // The instances that state a second identifier, per blip type.
    let two_ids = matches!(
        blip.instance,
        0x3D5 | 0x217 | 0x543 | 0x46B | 0x6E3 | 0x6E1 | 0x7A9 | 0x6E5
    );
    let ids = if two_ids { 32 } else { 16 };
    // A metafile states its bounds and whether it is deflated before its bytes, a bitmap one tag.
    let (extension, metafile) = match blip.kind {
        0xF01A => ("emf", true),
        0xF01B => ("wmf", true),
        0xF01C => ("pict", true),
        0xF01D | 0xF02A => ("jpeg", false),
        0xF01E => ("png", false),
        0xF01F => ("bmp", false),
        0xF029 => ("tiff", false),
        _ => return Ok(None),
    };
    let start = ids + if metafile { 34 } else { 1 };
    let (Some(header), Some(body)) = (blip.data.get(ids..start), blip.data.get(start..)) else {
        return Ok(None);
    };
    let most = held.limits().part_bytes;
    let bytes = if metafile && header[32] == 0 {
        // One byte past the bound tells a picture past it from one that fills it.
        held.inflate(part, body, most.saturating_add(1))
            .map_err(PptxError::Limit)?
    } else {
        held.take(part, body.len() as u64)
            .map_err(PptxError::Limit)?;
        Some(body.to_vec())
    };
    let Some(bytes) = bytes else {
        return Ok(None);
    };
    if bytes.len() as u64 > most {
        return Err(exceeded(Limit::PartBytes, part, most));
    }
    let bytes = match extension {
        // A WMF picture is stored without its placeable header; the header gives the bounds the
        // picture is played into.
        "wmf" => placeable_wmf(header, bytes),
        "pict" => {
            // A PICT file begins with a 512-byte header the record leaves out.
            let mut whole = vec![0u8; 512];
            whole.extend(bytes);
            whole
        }
        "bmp" => match bmp_file(bytes) {
            Some(bytes) => bytes,
            None => return Ok(None),
        },
        _ => bytes,
    };
    Ok(Some(Picture { extension, bytes }))
}

/// A Windows bitmap file from a device-independent bitmap: the 14-byte file header the record
/// leaves out, with the offset of the pixels after the info header and its colour table.
fn bmp_file(dib: Vec<u8>) -> Option<Vec<u8>> {
    let header_size = u32_at(&dib, 0)? as usize;
    let bit_count = u16_at(&dib, 14).unwrap_or(24);
    let used = u32_at(&dib, 32).unwrap_or(0) as usize;
    let colors = if used != 0 {
        used
    } else if bit_count <= 8 {
        1 << bit_count
    } else {
        0
    };
    let masks = if u32_at(&dib, 16) == Some(3) && header_size == 40 {
        12
    } else {
        0
    };
    // The offset and size are 32-bit fields; a header that states more is not a bitmap.
    let offset = u32::try_from(
        colors
            .checked_mul(4)?
            .checked_add(header_size)?
            .checked_add(14 + masks)?,
    )
    .ok()?;
    let size = u32::try_from(dib.len().checked_add(14)?).ok()?;
    let mut out = Vec::with_capacity(dib.len() + 14);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&offset.to_le_bytes());
    out.extend(dib);
    Some(out)
}

/// A WMF file with the placeable header the metafile record leaves out: its bounds, and the
/// units per inch that give the picture the size the record's header states.
fn placeable_wmf(header: &[u8], wmf: Vec<u8>) -> Vec<u8> {
    let bound = |at: usize| u32_at(header, at).unwrap_or(0) as i32 as i16;
    let (left, top, right, bottom) = (bound(4), bound(8), bound(12), bound(16));
    let mut out = Vec::with_capacity(wmf.len() + 22);
    out.extend_from_slice(&0x9AC6_CDD7u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    for v in [left, top, right, bottom] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    // Units per inch, chosen so the bounds come out at the size the header states in EMU.
    let size_x = u32_at(header, 20).unwrap_or(0) as i64;
    let width = i64::from(right) - i64::from(left);
    let inch = if size_x > 0 && width > 0 {
        (width * 914_400 / size_x).clamp(1, i64::from(u16::MAX)) as u16
    } else {
        1440
    };
    out.extend_from_slice(&inch.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    let checksum = out
        .as_chunks::<2>()
        .0
        .iter()
        .take(10)
        .fold(0u16, |a, c| a ^ u16::from_le_bytes(*c));
    out.extend_from_slice(&checksum.to_le_bytes());
    out.extend(wmf);
    out
}
