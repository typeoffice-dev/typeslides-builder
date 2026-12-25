//! The sounds a presentation holds ([MS-PPT] 2.4.16), which transitions, actions, animations and
//! media name by number.

use std::cell::Cell;
use std::collections::BTreeMap;

use super::record::{Record, kind};
use super::xml::{Rels, esc};

/// The relationship of a page to a sound it plays.
const REL_AUDIO: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio";

/// A sound: its name, the part it is written as and its data.
#[derive(Debug)]
struct Sound<'a> {
    name: String,
    part: String,
    data: &'a [u8],
    /// Whether a page plays it: the package holds no part no page names.
    played: Cell<bool>,
}

/// The sounds of the presentation by the number they are named with.
#[derive(Debug, Default)]
pub(crate) struct Sounds<'a> {
    named: BTreeMap<u32, Sound<'a>>,
}

impl<'a> Sounds<'a> {
    /// The sounds the document `doc` holds. One without data, and one whose number another has, is
    /// left out.
    pub fn read(doc: &Record<'a>) -> Sounds<'a> {
        let mut sounds = Sounds::default();
        for r in doc
            .child(kind::SOUND_COLLECTION)
            .into_iter()
            .flat_map(|list| list.children())
            .filter(|r| r.kind == kind::SOUND)
        {
            let string = |instance: u16| {
                r.children()
                    .find(|c| c.kind == kind::CSTRING && c.instance == instance)
                    .map(|c| c.string())
            };
            let Some(id) = string(2).and_then(|n| n.trim().parse::<u32>().ok()) else {
                continue;
            };
            let Some(data) = r.child(kind::SOUND_DATA).filter(|d| !d.data.is_empty()) else {
                continue;
            };
            if sounds.named.contains_key(&id) {
                continue;
            }
            let extension = extension(string(1).as_deref().unwrap_or_default(), data.data);
            let part = format!("ppt/media/audio{}.{extension}", sounds.named.len() + 1);
            sounds.named.insert(
                id,
                Sound {
                    name: string(0).unwrap_or_default(),
                    part,
                    data: data.data,
                    played: Cell::new(false),
                },
            );
        }
        sounds
    }

    /// The attributes that name the sound `id` on the page `rels` belong to; none when the
    /// presentation does not hold it.
    pub fn attributes(&self, id: u32, rels: &mut Rels) -> Option<String> {
        let sound = self.named.get(&id)?;
        sound.played.set(true);
        let target = sound.part.replacen("ppt/", "../", 1);
        let rid = rels.add(REL_AUDIO, &target, false);
        Some(format!("r:embed=\"{rid}\" name=\"{}\"", esc(&sound.name)))
    }

    /// The parts of the sounds a page plays.
    pub fn played(&self) -> impl Iterator<Item = (String, Vec<u8>)> {
        self.named
            .values()
            .filter(|s| s.played.get())
            .map(|s| (s.part.clone(), s.data.to_vec()))
    }
}

/// The extension of a sound's part: what its data begin with, else what the file states.
fn extension(stated: &str, data: &[u8]) -> &'static str {
    match data {
        [b'R', b'I', b'F', b'F', ..] => "wav",
        [b'F', b'O', b'R', b'M', ..] => "aiff",
        [b'M', b'T', b'h', b'd', ..] => "mid",
        [b'I', b'D', b'3', ..] | [0xFF, 0xE0..=0xFF, ..] => "mp3",
        _ => match stated.to_ascii_lowercase().as_str() {
            ".aif" | "aiff" => "aiff",
            _ => "wav",
        },
    }
}
