//! How long a media file plays, read from its headers alone, and when a slide's narration ends
//! (`docs/design/playback.md`, 「내레이션」). The builder decodes no media: a WAV file states its
//! length by its chunks and an MPEG-4 file (`.m4a`, `.mp4`, `.mov`) by its movie header; the
//! length of any other file is known only where the slide's play command states it.

use std::collections::{BTreeMap, BTreeSet};

use typeslides_model::deck::Deck;

use crate::SlideTimeline;
use crate::sound::{EffectSound, MediaSource, SlideSound};

/// The most chunk headers [`wav_length_ms`] reads before it gives up.
const WAV_CHUNKS: usize = 64;

/// The most box headers [`mp4_box`] reads of one level before it gives up.
const MP4_BOXES: usize = 64;

/// How long the RIFF WAVE file `bytes` plays, in ms: its `data` chunk's size over the byte rate
/// its `fmt ` chunk states; `None` for another file or one whose chunks do not read. Reads at
/// most [`WAV_CHUNKS`] chunk headers.
pub(crate) fn wav_length_ms(bytes: &[u8]) -> Option<f64> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut at = 12;
    let (mut rate, mut data) = (None, None);
    for _ in 0..WAV_CHUNKS {
        let header = bytes.get(at..at + 8)?;
        let size = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        match &header[0..4] {
            b"fmt " => {
                // Format, channels and sample rate come before the byte rate.
                let fmt = bytes.get(at + 8..at + 20)?;
                rate = Some(u32::from_le_bytes([fmt[8], fmt[9], fmt[10], fmt[11]]));
            }
            b"data" => data = Some(size),
            _ => {}
        }
        if let (Some(rate), Some(data)) = (rate, data) {
            return (rate > 0).then(|| data as f64 * 1000.0 / f64::from(rate));
        }
        // Chunks are padded to an even size.
        at = at.checked_add(8 + (size & 1))?.checked_add(size)?;
    }
    None
}

/// How long the MPEG-4 file `bytes` plays, in ms: the duration its movie header states over its
/// time scale (ISO/IEC 14496-12, 8.2.2); `None` for another file and for one that leaves its
/// length unknown.
fn mp4_length_ms(bytes: &[u8]) -> Option<f64> {
    let header = mp4_box(mp4_box(bytes, b"moov")?, b"mvhd")?;
    // The version and flags, then the times the file was made and changed, 4 or 8 bytes each.
    let (scale, length) = match header.first()? {
        0 => {
            let length = be32(header.get(16..20)?)?;
            (
                be32(header.get(12..16)?)?,
                (length != u32::MAX).then_some(u64::from(length))?,
            )
        }
        1 => {
            let length = be64(header.get(24..32)?)?;
            (
                be32(header.get(20..24)?)?,
                (length != u64::MAX).then_some(length)?,
            )
        }
        _ => return None,
    };
    (scale > 0 && length > 0).then(|| length as f64 * 1000.0 / f64::from(scale))
}

/// What the first box named `name` among those `bytes` is made of holds. Reads at most
/// [`MP4_BOXES`] box headers.
fn mp4_box<'a>(mut bytes: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    for _ in 0..MP4_BOXES {
        let kind = bytes.get(4..8)?;
        // A size of 1 is stated after the name in 8 bytes, a size of 0 reaches the end.
        let (start, size) = match be32(&bytes[..4])? {
            0 => (8, bytes.len()),
            1 => (16, usize::try_from(be64(bytes.get(8..16)?)?).ok()?),
            size => (8, size as usize),
        };
        let content = bytes.get(start..size)?;
        if kind == name {
            return Some(content);
        }
        bytes = &bytes[size..];
    }
    None
}

fn be32(bytes: &[u8]) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.try_into().ok()?))
}

fn be64(bytes: &[u8]) -> Option<u64> {
    Some(u64::from_be_bytes(bytes.try_into().ok()?))
}

/// How long each of `played`, the names of effects' sounds among `sounds`, plays, in ms, where it is
/// a WAV file of the deck. A file is read once, however many names lead to it.
pub(crate) fn sound_lengths(
    deck: &Deck,
    sounds: &BTreeMap<String, EffectSound>,
    played: &BTreeSet<&str>,
) -> BTreeMap<String, f64> {
    let mut files: BTreeMap<&str, Option<f64>> = BTreeMap::new();
    let length = |name: &&str| {
        let MediaSource::Embedded(path) = &sounds.get(*name)?.source else {
            return None;
        };
        let ms = files
            .entry(path)
            .or_insert_with(|| wav_length_ms(&deck.assets.load(path).ok()?));
        Some(((*name).to_owned(), (*ms)?))
    };
    played.iter().filter_map(length).collect()
}

/// When the narration of the slide at `index` of `deck` ends, in ms from the slide's start: its
/// file's length, else the length its play command states, less what its trims leave out. None
/// for a slide without a narration, or with one whose length neither tells.
#[must_use]
pub fn narration_end(deck: &Deck, index: usize) -> Option<u32> {
    let sound = SlideSound::read(deck, index);
    let mut narrations = sound.media.values().filter(|m| m.narration).peekable();
    narrations.peek()?;
    let calls = SlideTimeline::read(deck, index).map_or_else(|_| Vec::new(), |t| t.media_calls());
    let mut stated: BTreeMap<&str, f64> = BTreeMap::new();
    for call in &calls {
        if let Some(ms) = call.length {
            stated.entry(&call.spid).or_insert(ms);
        }
    }
    // The files read so far: many narrations may play one.
    let mut files: BTreeMap<&str, Option<f64>> = BTreeMap::new();
    let end = narrations
        .filter_map(|narration| {
            let file = match &narration.source {
                MediaSource::Embedded(path) => *files.entry(path).or_insert_with(|| {
                    let bytes = deck.assets.load(path).ok()?;
                    wav_length_ms(&bytes).or_else(|| mp4_length_ms(&bytes))
                }),
                MediaSource::Linked(_) => None,
            };
            let length = file.or_else(|| stated.get(narration.spid.as_str()).copied())?;
            Some(length - narration.trim.0 - narration.trim.1)
        })
        .max_by(f64::total_cmp)?;
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the end is clamped to the range of u32"
    )]
    let ms = end.clamp(0.0, f64::from(u32::MAX)) as u32;
    Some(ms)
}

#[cfg(test)]
mod tests {
    use super::{mp4_length_ms, wav_length_ms};

    /// A box named `name` holding `content`.
    fn boxed(name: &[u8; 4], content: &[u8]) -> Vec<u8> {
        let size = u32::try_from(content.len() + 8).unwrap();
        [&size.to_be_bytes()[..], name, content].concat()
    }

    /// The movie header of a file made at some time, `length` units of `scale` a second long.
    fn header(version: u8, scale: u32, length: u64) -> Vec<u8> {
        let mut out = vec![version, 0, 0, 0];
        match version {
            0 => {
                out.extend_from_slice(&[0x7F; 8]);
                out.extend_from_slice(&scale.to_be_bytes());
                out.extend_from_slice(&u32::try_from(length).unwrap().to_be_bytes());
            }
            _ => {
                out.extend_from_slice(&[0x7F; 16]);
                out.extend_from_slice(&scale.to_be_bytes());
                out.extend_from_slice(&length.to_be_bytes());
            }
        }
        out.extend_from_slice(&[0; 80]);
        boxed(b"mvhd", &out)
    }

    /// An MPEG-4 file whose movie comes after its samples, as a recorder that streams writes it.
    fn mp4(movie_header: &[u8]) -> Vec<u8> {
        [
            boxed(b"ftyp", b"M4A \0\0\0\0M4A mp42"),
            boxed(b"mdat", &[1; 40]),
            boxed(
                b"moov",
                &[boxed(b"udta", b""), movie_header.to_vec()].concat(),
            ),
        ]
        .concat()
    }

    #[test]
    fn an_mpeg_4_file_states_its_length_in_its_movie_header() {
        let short = mp4(&header(0, 44_100, 651_974));
        assert!((mp4_length_ms(&short).unwrap() - 14_784.0).abs() < 1.0);
        let long = mp4(&header(1, 600, 600 * 7200));
        assert_eq!(mp4_length_ms(&long), Some(7_200_000.0));
        // A box of 8 bytes of size before the movie.
        let wide = [
            &1u32.to_be_bytes()[..],
            b"mdat",
            &24u64.to_be_bytes(),
            &[2; 8],
            &short,
        ]
        .concat();
        assert_eq!(mp4_length_ms(&wide), mp4_length_ms(&short));
    }

    #[test]
    fn a_file_that_does_not_tell_its_length_has_none() {
        assert_eq!(mp4_length_ms(b""), None);
        assert_eq!(mp4_length_ms(b"RIFF\0\0\0\0WAVE"), None);
        assert_eq!(mp4_length_ms(&mp4(&header(0, 0, 100))), None);
        assert_eq!(
            mp4_length_ms(&mp4(&header(0, 600, u64::from(u32::MAX)))),
            None
        );
        assert_eq!(mp4_length_ms(&mp4(&header(1, 600, u64::MAX))), None);
        assert_eq!(mp4_length_ms(&mp4(&header(0, 600, 0))), None);
        // Cut short, and a box that claims less than its own header.
        let whole = mp4(&header(0, 600, 1200));
        assert_eq!(mp4_length_ms(&whole[..whole.len() - 90]), None);
        assert_eq!(mp4_length_ms(b"\0\0\0\x04ftypmoov"), None);
        // Many empty boxes are not read to their end.
        let many = [boxed(b"free", b"").repeat(100_000), whole].concat();
        assert_eq!(mp4_length_ms(&many), None);
        assert_eq!(wav_length_ms(&many), None);
    }
}
