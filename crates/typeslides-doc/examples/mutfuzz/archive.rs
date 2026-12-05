//! The mutations of the archive of a PPTX and of the records of a binary presentation.

use std::fmt::Write as _;
use std::io::{Cursor, Read, Write};

use crate::tables::Rng;

/// Damage of the archive itself: the end record, the central directory, entry data and sizes.
pub(crate) fn damage_zip(bytes: &[u8], rng: &mut Rng) -> (Vec<u8>, String) {
    let mut out = bytes.to_vec();
    let len = out.len();
    if len < 30 {
        return (out, "zip tiny".into());
    }
    match rng.below(6) {
        0 => {
            let cut = rng.below(len);
            out.truncate(cut);
            (out, format!("zip truncate at {cut}"))
        }
        1 => {
            let eocd = out.windows(4).rposition(|w| w == [b'P', b'K', 5, 6]);
            match eocd {
                Some(e) if e + 20 <= out.len() => {
                    let field = rng.below(4);
                    let at = e + [8, 10, 12, 16][field];
                    let value =
                        *rng.pick(&[0u32, 1, 0xFFFF, 0x7FFF_FFFF, 0xFFFF_FFFF, 0x8000_0000]);
                    let width = if field < 2 { 2 } else { 4 };
                    out[at..at + width].copy_from_slice(&value.to_le_bytes()[..width]);
                    (out, format!("zip end record field {field} = {value}"))
                }
                _ => (out, "zip no end record".into()),
            }
        }
        2 => {
            let dir = out.windows(4).position(|w| w == [b'P', b'K', 1, 2]);
            match dir {
                Some(d) if d + 46 <= out.len() => {
                    let field = rng.below(4);
                    let (offset, width) = [(20usize, 4usize), (24, 4), (28, 2), (42, 4)][field];
                    let value =
                        *rng.pick(&[0u32, 1, 0xFFFF, 0x7FFF_FFFF, 0xFFFF_FFFF, 0x8000_0000]);
                    out[d + offset..d + offset + width]
                        .copy_from_slice(&value.to_le_bytes()[..width]);
                    (out, format!("zip central field {field} = {value}"))
                }
                _ => (out, "zip no central".into()),
            }
        }
        3 => {
            let flips = 1 + rng.below(8);
            for _ in 0..flips {
                let i = rng.below(len);
                out[i] ^= 1 << rng.below(8);
            }
            (out, format!("zip flip x{flips}"))
        }
        4 => {
            let at = rng.below(len);
            let run = 1 + rng.below(64);
            for b in out.iter_mut().skip(at).take(run) {
                *b = 0;
            }
            (out, format!("zip zero {run} at {at}"))
        }
        _ => {
            let local = out.windows(4).position(|w| w == [b'P', b'K', 3, 4]);
            match local {
                Some(l) if l + 30 <= out.len() => {
                    let field = rng.below(2);
                    let at = l + [18, 22][field];
                    let value = *rng.pick(&[0u32, 1, 0x7FFF_FFFF, 0xFFFF_FFFF]);
                    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
                    (out, format!("zip local size {field} = {value}"))
                }
                _ => (out, "zip no local".into()),
            }
        }
    }
}

/// Records of a binary presentation stream: (offset of the header, length field, is container).
pub(crate) fn records(stream: &[u8], from: usize, to: usize, depth: usize, out: &mut Vec<usize>) {
    let mut at = from;
    while at + 8 <= to && out.len() < 20000 {
        out.push(at);
        let version = stream[at] & 0x0F;
        let len = u32::from_le_bytes(stream[at + 4..at + 8].try_into().unwrap()) as usize;
        let end = at.saturating_add(8).saturating_add(len);
        if version == 0x0F && depth < 8 && end <= to {
            records(stream, at + 8, end, depth + 1, out);
        }
        if end > to {
            break;
        }
        at = end;
    }
}

pub(crate) fn mutate_compound(bytes: &[u8], rng: &mut Rng) -> Option<(Vec<u8>, String)> {
    let mut file = cfb::CompoundFile::open(Cursor::new(bytes)).ok()?;
    let names: Vec<String> = file
        .walk()
        .filter(|e| e.is_stream())
        .map(|e| e.path().to_string_lossy().into_owned())
        .collect();
    let mut streams: Vec<(String, Vec<u8>)> = Vec::new();
    for name in &names {
        let mut data = Vec::new();
        file.open_stream(name).ok()?.read_to_end(&mut data).ok()?;
        streams.push((name.clone(), data));
    }
    let main = streams
        .iter()
        .position(|(n, _)| n.ends_with("PowerPoint Document"))?;
    let mut note = String::new();
    let rounds = 1 + rng.below(3);
    for _ in 0..rounds {
        let target = if rng.below(8) == 0 {
            rng.below(streams.len())
        } else {
            main
        };
        let data = &mut streams[target].1;
        if data.len() < 16 {
            continue;
        }
        let mut heads = Vec::new();
        records(data, 0, data.len(), 0, &mut heads);
        match rng.below(5) {
            0 | 1 if !heads.is_empty() => {
                let h = *rng.pick(&heads);
                let value = *rng.pick(&[
                    0u32,
                    1,
                    0xFFFF,
                    0x7FFF_FFFF,
                    0x8000_0000,
                    0xFFFF_FFFF,
                    8,
                    0x10000,
                ]);
                data[h + 4..h + 8].copy_from_slice(&value.to_le_bytes());
                let _ = write!(note, "reclen@{h}={value} ");
            }
            2 if !heads.is_empty() => {
                let h = *rng.pick(&heads);
                let value = rng.next() as u16;
                data[h + 2..h + 4].copy_from_slice(&value.to_le_bytes());
                let _ = write!(note, "rectype@{h}={value} ");
            }
            3 if !heads.is_empty() => {
                // A dword inside a record body.
                let h = *rng.pick(&heads);
                let at = (h + 8 + rng.below(64)).min(data.len() - 4);
                let value =
                    *rng.pick(&[0u32, 1, 0x7FFF_FFFF, 0x8000_0000, 0xFFFF_FFFF, 0xFFFF_FFFE]);
                data[at..at + 4].copy_from_slice(&value.to_le_bytes());
                let _ = write!(note, "dword@{at}={value} ");
            }
            _ => {
                let at = rng.below(data.len());
                data[at] ^= 1 << rng.below(8);
                let _ = write!(note, "flip@{at} ");
            }
        }
    }
    let mut out = cfb::CompoundFile::create(Cursor::new(Vec::new())).ok()?;
    for (name, data) in &streams {
        let name = if name.starts_with('/') {
            name.clone()
        } else {
            format!("/{name}")
        };
        out.create_stream(&name).ok()?.write_all(data).ok()?;
    }
    out.flush().ok()?;
    Some((out.into_inner().into_inner(), format!("ppt {note}")))
}
