//! What the tests of the reader build presentations from: records, in the order [MS-PPT] gives
//! them, and what a page is written with when the presentation holds nothing.

use std::cell::{Cell, RefCell};

use super::DEFAULT_SCHEME;
use super::bullets::Bullets;
use super::font::Fonts;
use super::language::Language;
use super::links::Hyperlinks;
use super::media::Media;
use super::newer::Copies;
use super::objects::Objects;
use super::record::kind;
use super::shade::Tone;
use super::shows::NamedShows;
use super::sounds::Sounds;
use super::tags::Tags;
use super::xml::{Colors, Context};

/// A record of type `kind`: a container when `version` is `0xF`.
pub(crate) fn record(version: u16, instance: u16, kind: u16, data: &[u8]) -> Vec<u8> {
    let mut out = (instance << 4 | version).to_le_bytes().to_vec();
    out.extend(kind.to_le_bytes());
    out.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
    out.extend(data);
    out
}

pub(crate) fn atom(kind: u16, data: &[u8]) -> Vec<u8> {
    record(0, 0, kind, data)
}

pub(crate) fn container(kind: u16, records: &[Vec<u8>]) -> Vec<u8> {
    record(0xF, 0, kind, &records.concat())
}

pub(crate) fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

pub(crate) fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

pub(crate) fn string(instance: u16, text: &str) -> Vec<u8> {
    record(0, instance, kind::CSTRING, &utf16(text))
}

/// The record of the font `number`.
pub(crate) fn font(number: u16, typeface: &str, charset: u8, pitch_family: u8) -> Vec<u8> {
    let mut data = utf16(typeface);
    data.resize(64, 0);
    data.extend([charset, 0, 4, pitch_family]);
    record(0, number, kind::FONT_ENTITY_ATOM, &data)
}

/// The records a version of PowerPoint adds under its tag `name`.
pub(crate) fn tagged(name: &str, records: &[Vec<u8>]) -> Vec<u8> {
    let blob = atom(kind::BINARY_TAG_DATA_BLOB, &records.concat());
    container(
        kind::PROG_TAGS,
        &[container(kind::PROG_BINARY_TAG, &[string(0, name), blob])],
    )
}

/// What the pages of a presentation name by number.
#[derive(Default)]
pub(crate) struct Listed<'a> {
    pub fonts: Fonts,
    pub bullets: Bullets,
    pub hyperlinks: Hyperlinks,
    pub objects: Objects,
    pub media: Media,
    pub copies: Copies,
    pub sounds: Sounds<'a>,
    pub shows: NamedShows,
    pub table_steps: Cell<usize>,
    pub tags: Tags,
}

impl Listed<'_> {
    /// What the first slide is written with, of at most `cap` bytes.
    pub fn context(&self, cap: usize) -> Context<'_> {
        self.table_steps.set(cap);
        Context {
            colors: Colors::Named(&DEFAULT_SCHEME),
            ground: Tone::of_page(None, &Colors::Named(&DEFAULT_SCHEME)),
            fonts: &self.fonts,
            pictures: &[],
            bullets: &self.bullets,
            hyperlinks: &self.hyperlinks,
            slide_parts: &[],
            styles: &[],
            master_rects: &[],
            layout: &[],
            places: &[],
            master_anchors: &[],
            part: "ppt/slides/slide1.xml",
            slide_number: Some(1),
            cap,
            table_steps: &self.table_steps,
            exceeded: Cell::new(false),
            left: RefCell::default(),
            objects: &self.objects,
            media: &self.media,
            copies: &self.copies,
            language: Language::default(),
            sounds: &self.sounds,
            shows: &self.shows,
            said: None,
            tags: &self.tags,
        }
    }
}
