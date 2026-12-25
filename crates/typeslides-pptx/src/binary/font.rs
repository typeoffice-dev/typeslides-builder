//! The fonts of a binary presentation ([MS-PPT] 2.9.8 to 2.9.10), as text names them.

use std::collections::BTreeMap;

use super::record::{Record, kind};
use super::xml::esc;

/// A font of the presentation: its typeface, and what tells a program that lacks it which to take
/// in its place.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Font {
    pub typeface: String,
    /// The pitch in the lower two bits and the family in the upper four.
    pitch_family: u8,
    charset: u8,
}

impl Font {
    /// The font the record `atom` states: its typeface of at most 32 characters, its character
    /// set, its flags, its pitch and its family.
    fn read(atom: &Record<'_>) -> Font {
        let units: Vec<u16> = atom.data[..atom.data.len().min(64)]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|unit| u16::from_le_bytes(*unit))
            .take_while(|unit| *unit != 0)
            .collect();
        Font {
            typeface: String::from_utf16_lossy(&units),
            charset: atom.u8(64).unwrap_or_default(),
            pitch_family: atom.u8(67).unwrap_or_default(),
        }
    }

    /// The element `a:tag` that names the font. A pitch and family no package can hold is left
    /// out, and so is one that states neither.
    pub fn element(&self, tag: &str) -> String {
        let (pitch, family) = (self.pitch_family & 0x0F, self.pitch_family >> 4);
        let mut stated = String::new();
        if pitch <= 2 && family <= 5 && self.pitch_family != 0 {
            stated = format!(" pitchFamily=\"{}\"", self.pitch_family);
        }
        format!(
            "<a:{tag} typeface=\"{}\"{stated} charset=\"{}\"/>",
            esc(&self.typeface),
            self.charset.cast_signed()
        )
    }
}

/// The fonts of the collection `list` by the number text names them with; a number it skips stands
/// for a font without a name.
pub(crate) fn read_fonts(list: &Record<'_>) -> Vec<Font> {
    // The numbers are the instances of the records, of which there are no more than 4096.
    let stated: BTreeMap<usize, Font> = list
        .children()
        .filter(|r| r.kind == kind::FONT_ENTITY_ATOM)
        .map(|atom| (usize::from(atom.instance), Font::read(&atom)))
        .collect();
    let count = stated.keys().max().map_or(0, |last| last + 1);
    (0..count)
        .map(|number| stated.get(&number).cloned().unwrap_or_default())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::binary::test_records::{container, record};

    /// The record of the font `number`.
    fn font(number: u16, typeface: &str, charset: u8, pitch_family: u8) -> Vec<u8> {
        let mut data: Vec<u8> = typeface.encode_utf16().flat_map(u16::to_le_bytes).collect();
        data.resize(64, 0);
        data.extend([charset, 0, 4, pitch_family]);
        record(0, number, kind::FONT_ENTITY_ATOM, &data)
    }

    #[test]
    fn fonts_state_their_character_set_and_the_pitch_a_package_can_hold() {
        let list = container(
            kind::FONT_COLLECTION,
            &[
                font(0, "Wingdings", 2, 2),
                font(2, "맑은 고딕", 129, 34),
                font(3, "Odd", 0, 0xF3),
            ],
        );
        let (list, _) = Record::read(&list).unwrap();
        let elements: Vec<String> = read_fonts(&list)
            .iter()
            .map(|font| font.element("ea"))
            .collect();
        assert_eq!(
            elements,
            [
                "<a:ea typeface=\"Wingdings\" pitchFamily=\"2\" charset=\"2\"/>",
                "<a:ea typeface=\"\" charset=\"0\"/>",
                "<a:ea typeface=\"맑은 고딕\" pitchFamily=\"34\" charset=\"-127\"/>",
                "<a:ea typeface=\"Odd\" charset=\"0\"/>",
            ]
        );
    }

    #[test]
    fn a_font_cut_short_keeps_what_stands_of_its_name() {
        let cut = record(0, 0, kind::FONT_ENTITY_ATOM, &[0x41, 0, 0x72, 0, 0x69]);
        let (atom, _) = Record::read(&cut).unwrap();
        assert_eq!(Font::read(&atom).typeface, "Ar");
    }
}
