//! The films and sounds a page plays ([MS-PPT] 2.10.4 to 2.10.9, 2.10.25, 2.10.26 and 2.10.31 to
//! 2.10.33), which a picture on it names by number. A sound may be one the presentation holds;
//! everything else stands in a file beside it.

use std::collections::BTreeMap;

use super::links::file_address;
use super::record::{Record, kind};
use super::sounds::Sounds;
use super::unread::Left;
use super::xml::{Numbered, Rels};

const REL_AUDIO: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio";
const REL_VIDEO: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/video";

#[derive(Debug)]
enum Source {
    /// A film in the file at this address.
    Film(String),
    /// A sound in the file at this address.
    Sound(String),
    /// A sound the presentation holds, by its number.
    Held(u32),
    /// A part of a CD: the track and the second it begins and ends with.
    Disc([(u8, u32); 2]),
}

/// The films and sounds of the presentation by the number a page names them with.
#[derive(Debug, Default)]
pub(crate) struct Media {
    named: BTreeMap<u32, Result<Source, Left>>,
}

impl Media {
    /// The films and sounds the document `doc` lists.
    pub fn read(doc: &Record<'_>) -> Media {
        let mut media = Media::default();
        for r in doc
            .child(kind::EX_OBJ_LIST)
            .into_iter()
            .flat_map(|list| list.children())
        {
            // An AVI movie and one a media control plays hold the record of any film.
            let holder = match r.kind {
                kind::EX_AVI_MOVIE | kind::EX_MCI_MOVIE => r.child(kind::EX_VIDEO),
                kind::EX_VIDEO
                | kind::EX_MIDI_AUDIO
                | kind::EX_CD_AUDIO
                | kind::EX_WAV_EMBEDDED
                | kind::EX_WAV_LINK => Some(r),
                _ => None,
            };
            let Some((holder, id)) = holder.and_then(|h| {
                let id = h.child(kind::EX_MEDIA_ATOM)?.u32(0)?;
                Some((h, id))
            }) else {
                continue;
            };
            let file = || {
                holder
                    .child(kind::CSTRING)
                    .map(|path| path.string())
                    .filter(|path| !path.is_empty())
                    .map(|path| file_address(&path))
            };
            let (source, left) = match r.kind {
                kind::EX_CD_AUDIO => (disc(&holder), Left::Sound),
                kind::EX_WAV_EMBEDDED => (
                    holder
                        .child(kind::EX_WAV_EMBEDDED_ATOM)
                        .and_then(|a| a.u32(0))
                        .map(Source::Held),
                    Left::Sound,
                ),
                kind::EX_MIDI_AUDIO | kind::EX_WAV_LINK => (file().map(Source::Sound), Left::Sound),
                _ => (file().map(Source::Film), Left::Movie),
            };
            media.named.entry(id).or_insert(source.ok_or(left));
        }
        media
    }

    /// The element that makes a picture on the page `rels` belong to play `id`; none when the
    /// presentation lists no such film or sound, and what is left out when it does not say where
    /// it stands.
    pub fn element(
        &self,
        id: u32,
        sounds: &Sounds<'_>,
        rels: &mut Rels,
    ) -> Option<Result<String, Left>> {
        Some(match self.named.get(&id)? {
            Ok(Source::Film(file)) => Ok(format!(
                "<a:videoFile r:link=\"{}\"/>",
                rels.numbered(Numbered::Media(id), REL_VIDEO, || file.clone())
            )),
            Ok(Source::Sound(file)) => Ok(format!(
                "<a:audioFile r:link=\"{}\"/>",
                rels.numbered(Numbered::Media(id), REL_AUDIO, || file.clone())
            )),
            Ok(Source::Held(sound)) => sounds
                .attributes(*sound, rels)
                .map(|named| format!("<a:wavAudioFile {named}/>"))
                .ok_or(Left::Sound),
            Ok(Source::Disc([(from, at), (to, until)])) => Ok(format!(
                "<a:audioCd><a:st track=\"{from}\" time=\"{at}\"/><a:end track=\"{to}\" time=\"{until}\"/></a:audioCd>"
            )),
            Err(left) => Err(*left),
        })
    }
}

/// The part of a CD `holder` states.
fn disc(holder: &Record<'_>) -> Option<Source> {
    let atom = holder.child(kind::EX_CD_AUDIO_ATOM)?;
    // The track, the minute, the second and the frame, a seventy-fifth of a second.
    let moment = |at: usize| {
        let [track, minute, second, _] = atom.u32(at)?.to_le_bytes();
        Some((track, u32::from(minute) * 60 + u32::from(second)))
    };
    Some(Source::Disc([moment(0)?, moment(4)?]))
}

#[cfg(test)]
mod tests;
