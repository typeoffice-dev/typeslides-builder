//! The record layer of a binary presentation ([MS-PPT] 2.3.1) and of the drawings in it
//! ([MS-ODRAW] 2.1.1): every record begins with an eight-byte header (version and instance,
//! type, length), and a record whose version is `0xF` is a container of records.

/// A record whose version is this holds records rather than data.
const CONTAINER: u16 = 0xF;

/// The most UTF-16 units of a name, an address or a description: the longest path there is
/// ([MS-OSHARED] 2.3.7.8), which the longest text [MS-PPT] bounds, that of a comment (2.5.27), is
/// shorter than. A page writes such a text again for every mention, so each is read up to here.
pub(crate) const LONGEST_TEXT: usize = 32_767;

/// The text of `units`, up to [`LONGEST_TEXT`] of them.
pub(crate) fn text_of(units: impl Iterator<Item = u16>) -> String {
    let mut units: Vec<u16> = units.take(LONGEST_TEXT).collect();
    // The first half of a character whose second half is past the end stands for nothing.
    if units.len() == LONGEST_TEXT
        && units
            .last()
            .is_some_and(|unit| (0xD800..0xDC00).contains(unit))
    {
        units.pop();
    }
    String::from_utf16_lossy(&units)
}

/// One record: its header fields and the bytes after the header.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Record<'a> {
    pub version: u16,
    pub instance: u16,
    pub kind: u16,
    pub data: &'a [u8],
}

impl<'a> Record<'a> {
    /// The record at the start of `bytes`, and the bytes after it. A record whose length runs
    /// past `bytes` is cut at its end, as PowerPoint reads a stream cut short.
    pub fn read(bytes: &'a [u8]) -> Option<(Record<'a>, &'a [u8])> {
        let header = bytes.get(..8)?;
        let first = u16::from_le_bytes([header[0], header[1]]);
        let kind = u16::from_le_bytes([header[2], header[3]]);
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        let body = &bytes[8..];
        let len = len.min(body.len());
        Some((
            Record {
                version: first & 0xF,
                instance: first >> 4,
                kind,
                data: &body[..len],
            },
            &body[len..],
        ))
    }

    /// The record at `offset` in `stream`.
    pub fn at(stream: &'a [u8], offset: usize) -> Option<Record<'a>> {
        Record::read(stream.get(offset..)?).map(|(r, _)| r)
    }

    pub fn is_container(&self) -> bool {
        self.version == CONTAINER
    }

    /// The records a container holds, in order; none for an atom.
    pub fn children(&self) -> Children<'a> {
        Children {
            rest: if self.is_container() { self.data } else { &[] },
        }
    }

    /// The records the data holds: a container's children, or the records an atom carries as
    /// its data, as a binary tag's data blob carries its extension ([MS-PPT]
    /// `PP9ShapeBinaryTagExtension`, whose header states version 0).
    pub fn held(&self) -> Children<'a> {
        Children { rest: self.data }
    }

    /// The first child of type `kind`.
    pub fn child(&self, kind: u16) -> Option<Record<'a>> {
        self.children().find(|r| r.kind == kind)
    }

    /// The first record of type `kind` at any depth below this one, in document order.
    ///
    /// The walk keeps its own stack of the containers it is in, so a file nested deeper than
    /// the thread's stack allows is walked like any other.
    pub fn find(&self, kind: u16) -> Option<Record<'a>> {
        let mut stack = vec![self.children()];
        while let Some(children) = stack.last_mut() {
            let Some(c) = children.next() else {
                stack.pop();
                continue;
            };
            if c.kind == kind {
                return Some(c);
            }
            stack.push(c.children());
        }
        None
    }

    /// The UTF-16 text the data holds, up to [`LONGEST_TEXT`] units.
    pub fn string(&self) -> String {
        let (units, _) = self.data.as_chunks::<2>();
        text_of(units.iter().map(|unit| u16::from_le_bytes(*unit)))
    }

    pub fn u8(&self, at: usize) -> Option<u8> {
        self.data.get(at).copied()
    }

    pub fn u16(&self, at: usize) -> Option<u16> {
        u16_at(self.data, at)
    }

    pub fn i16(&self, at: usize) -> Option<i16> {
        self.u16(at).map(|v| v as i16)
    }

    pub fn u32(&self, at: usize) -> Option<u32> {
        u32_at(self.data, at)
    }

    pub fn i32(&self, at: usize) -> Option<i32> {
        self.u32(at).map(|v| v as i32)
    }
}

/// The records of a container.
#[derive(Clone)]
pub(crate) struct Children<'a> {
    rest: &'a [u8],
}

impl<'a> Children<'a> {
    /// The records before the next one of type `kind`, all of them when none is; `self` goes on
    /// with that one.
    pub fn before(&mut self, kind: u16) -> Children<'a> {
        let from = self.rest;
        loop {
            let here = self.rest;
            if self.next().is_some_and(|r| r.kind != kind) {
                continue;
            }
            self.rest = here;
            return Children {
                rest: &from[..from.len() - here.len()],
            };
        }
    }
}

impl<'a> Iterator for Children<'a> {
    type Item = Record<'a>;

    fn next(&mut self) -> Option<Record<'a>> {
        let (record, rest) = Record::read(self.rest)?;
        self.rest = rest;
        Some(record)
    }
}

pub(crate) fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

pub(crate) fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// Record types of [MS-PPT] 2.13.24 and [MS-ODRAW] 2.1.1 the reader follows.
pub(crate) mod kind {
    pub const DOCUMENT: u16 = 0x03E8;
    pub const DOCUMENT_ATOM: u16 = 0x03E9;
    pub const SLIDE: u16 = 0x03EE;
    pub const SLIDE_ATOM: u16 = 0x03EF;
    pub const NOTES: u16 = 0x03F0;
    pub const NOTES_ATOM: u16 = 0x03F1;
    pub const ENVIRONMENT: u16 = 0x03F2;
    pub const SLIDE_PERSIST_ATOM: u16 = 0x03F3;
    pub const MAIN_MASTER: u16 = 0x03F8;
    pub const SLIDE_SHOW_SLIDE_INFO_ATOM: u16 = 0x03F9;
    pub const DRAWING_GROUP: u16 = 0x040B;
    pub const DRAWING: u16 = 0x040C;
    pub const COLOR_SCHEME_ATOM: u16 = 0x07F0;
    pub const FONT_COLLECTION: u16 = 0x07D5;
    pub const PLACEHOLDER_ATOM: u16 = 0x0BC3;
    pub const OUTLINE_TEXT_REF_ATOM: u16 = 0x0F9E;
    pub const OUTLINE_TEXT_PROPS_HEADER_ATOM: u16 = 0x0FAF;
    pub const TEXT_HEADER_ATOM: u16 = 0x0F9F;
    pub const TEXT_CHARS_ATOM: u16 = 0x0FA0;
    pub const STYLE_TEXT_PROP_ATOM: u16 = 0x0FA1;
    pub const TEXT_RULER_ATOM: u16 = 0x0FA6;
    pub const TX_MASTER_STYLE_ATOM: u16 = 0x0FA3;
    /// The outline levels of a master's sample text.
    pub const MASTER_TEXT_PROP_ATOM: u16 = 0x0FA2;
    pub const TEXT_BYTES_ATOM: u16 = 0x0FA8;
    /// The character and paragraph properties beneath the text styles.
    pub const TEXT_CF_EXCEPTION_ATOM: u16 = 0x0FA4;
    pub const TEXT_PF_EXCEPTION_ATOM: u16 = 0x0FA5;
    /// The language of text that states none.
    pub const TEXT_SI_EXCEPTION_ATOM: u16 = 0x0FA9;
    pub const TEXT_SPECIAL_INFO_ATOM: u16 = 0x0FAA;
    pub const FONT_ENTITY_ATOM: u16 = 0x0FB7;
    /// A face of the font before it.
    pub const FONT_EMBED_DATA_BLOB: u16 = 0x0FB8;
    pub const CSTRING: u16 = 0x0FBA;
    pub const SLIDE_LIST_WITH_TEXT: u16 = 0x0FF0;
    pub const USER_EDIT_ATOM: u16 = 0x0FF5;
    pub const PRINT_OPTIONS_ATOM: u16 = 0x1770;
    pub const SLIDE_VIEW: u16 = 0x03FA;
    pub const SLIDE_VIEW_ATOM: u16 = 0x03FE;
    pub const GUIDE_ATOM: u16 = 0x03FB;
    pub const VIEW_INFO_ATOM: u16 = 0x03FD;
    pub const OUTLINE_VIEW: u16 = 0x0407;
    pub const SORTER_VIEW: u16 = 0x0408;
    pub const NOTES_TEXT_VIEW: u16 = 0x0413;
    pub const NORMAL_VIEW: u16 = 0x0414;
    pub const NORMAL_VIEW_ATOM: u16 = 0x0415;
    pub const GRID_SPACING_10_ATOM: u16 = 0x040D;
    pub const PERSIST_DIRECTORY_ATOM: u16 = 0x1772;
    pub const ANIMATION_INFO: u16 = 0x1014;
    pub const ANIMATION_INFO_ATOM: u16 = 0x0FF1;
    pub const INTERACTIVE_INFO: u16 = 0x0FF2;
    pub const INTERACTIVE_INFO_ATOM: u16 = 0x0FF3;
    pub const TEXT_INTERACTIVE_INFO_ATOM: u16 = 0x0FDF;
    pub const EX_OBJ_LIST: u16 = 0x0409;
    pub const EX_HYPERLINK: u16 = 0x0FD7;
    pub const EX_HYPERLINK_ATOM: u16 = 0x0FD3;
    pub const BUILD_LIST: u16 = 0x2B02;
    pub const CHART_BUILD: u16 = 0x2B04;
    pub const DIAGRAM_BUILD: u16 = 0x2B06;
    pub const PARA_BUILD: u16 = 0x2B08;
    pub const VISUAL_SHAPE_ATOM: u16 = 0x2AFB;
    pub const VISUAL_PAGE_ATOM: u16 = 0x2B01;
    pub const SOUND_COLLECTION: u16 = 0x07E4;
    pub const THEME: u16 = 0x040E;
    pub const COLOR_MAPPING: u16 = 0x040F;
    pub const ORIGINAL_MASTER_ID: u16 = 0x041C;
    pub const COMPOSITE_MASTER_ID: u16 = 0x041D;
    pub const CONTENT_MASTER_INFO: u16 = 0x041E;
    pub const SHAPE_ID: u16 = 0x041F;
    pub const HEADER_FOOTER_PLACEHOLDER: u16 = 0x0420;
    pub const NEW_PLACEHOLDER_ID: u16 = 0x0BDD;
    pub const CONTENT_MASTER_ID: u16 = 0x0422;
    pub const TEXT_STYLES: u16 = 0x0423;
    pub const HEADER_FOOTER_DEFAULTS: u16 = 0x0424;
    pub const NOTES_TEXT_STYLES: u16 = 0x0427;
    pub const TABLE_STYLES: u16 = 0x0428;
    pub const SHOW_SETTINGS: u16 = 0x0401;
    pub const NAMED_SHOWS: u16 = 0x0410;
    pub const NAMED_SHOW: u16 = 0x0411;
    pub const NAMED_SHOW_SLIDES: u16 = 0x0412;
    pub const DOC_INFO_LIST: u16 = 0x07D0;
    pub const PROG_STRING_TAG: u16 = 0x1389;
    pub const EX_HYPERLINK_9: u16 = 0x0FE4;
    pub const EX_HYPERLINK_FLAGS_ATOM: u16 = 0x1018;
    pub const COMMENT_10: u16 = 0x2EE0;
    pub const COMMENT_10_ATOM: u16 = 0x2EE1;
    pub const COMMENT_INDEX_10: u16 = 0x2EE4;
    pub const COMMENT_INDEX_10_ATOM: u16 = 0x2EE5;
    pub const EX_OBJ_REF_ATOM: u16 = 0x0BC1;
    pub const EX_OLE_OBJ_ATOM: u16 = 0x0FC3;
    pub const EX_OLE_EMBED: u16 = 0x0FCC;
    pub const EX_OLE_EMBED_ATOM: u16 = 0x0FCD;
    pub const EX_OLE_LINK: u16 = 0x0FCE;
    pub const EX_OLE_LINK_ATOM: u16 = 0x0FD1;
    pub const EX_OLE_OBJ_STG: u16 = 0x1011;
    pub const EX_MEDIA_ATOM: u16 = 0x1004;
    pub const EX_VIDEO: u16 = 0x1005;
    pub const EX_AVI_MOVIE: u16 = 0x1006;
    pub const EX_MCI_MOVIE: u16 = 0x1007;
    pub const EX_MIDI_AUDIO: u16 = 0x100D;
    pub const EX_CD_AUDIO: u16 = 0x100E;
    pub const EX_WAV_EMBEDDED: u16 = 0x100F;
    pub const EX_WAV_LINK: u16 = 0x1010;
    pub const EX_CD_AUDIO_ATOM: u16 = 0x1012;
    pub const EX_WAV_EMBEDDED_ATOM: u16 = 0x1013;
    pub const SOUND: u16 = 0x07E6;
    pub const SOUND_DATA: u16 = 0x07E7;
    pub const CRYPT_SESSION_10: u16 = 0x2F14;
    pub const SLIDE_NUMBER_MC_ATOM: u16 = 0x0FD8;
    pub const HEADERS_FOOTERS: u16 = 0x0FD9;
    pub const PROG_TAGS: u16 = 0x1388;
    pub const PROG_BINARY_TAG: u16 = 0x138A;
    pub const BINARY_TAG_DATA_BLOB: u16 = 0x138B;
    pub const STYLE_TEXT_PROP_9_ATOM: u16 = 0x0FAC;
    pub const STYLE_TEXT_PROP_10_ATOM: u16 = 0x0FB1;
    /// What PowerPoint 2000 and 2002 add to the texts of the outline, to the text styles and beneath
    /// them, and the pictures of bullets.
    pub const OUTLINE_TEXT_PROPS_9: u16 = 0x0FAE;
    pub const OUTLINE_TEXT_PROPS_10: u16 = 0x0FB3;
    pub const TX_MASTER_STYLE_9_ATOM: u16 = 0x0FAD;
    pub const TX_MASTER_STYLE_10_ATOM: u16 = 0x0FB2;
    pub const TEXT_DEFAULTS_9_ATOM: u16 = 0x0FB0;
    pub const TEXT_DEFAULTS_10_ATOM: u16 = 0x0FB4;
    pub const BLIP_COLLECTION_9: u16 = 0x07F8;
    pub const BLIP_ENTITY_9_ATOM: u16 = 0x07F9;
    pub const FONT_COLLECTION_10: u16 = 0x07D6;
    pub const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
    pub const DATE_TIME_MC_ATOM: u16 = 0x0FF7;
    pub const GENERIC_DATE_MC_ATOM: u16 = 0x0FF8;
    pub const HEADER_MC_ATOM: u16 = 0x0FF9;
    pub const FOOTER_MC_ATOM: u16 = 0x0FFA;

    pub const DGG_CONTAINER: u16 = 0xF000;
    pub const HANDOUT: u16 = 0x0FC9;
    pub const BSTORE_CONTAINER: u16 = 0xF001;
    pub const DG_CONTAINER: u16 = 0xF002;
    pub const SPGR_CONTAINER: u16 = 0xF003;
    pub const SP_CONTAINER: u16 = 0xF004;
    pub const FBSE: u16 = 0xF007;
    pub const SOLVER_CONTAINER: u16 = 0xF005;
    pub const FSPGR: u16 = 0xF009;
    pub const FSP: u16 = 0xF00A;
    pub const FOPT: u16 = 0xF00B;
    pub const CLIENT_TEXTBOX: u16 = 0xF00D;
    pub const CHILD_ANCHOR: u16 = 0xF00F;
    pub const CLIENT_ANCHOR: u16 = 0xF010;
    pub const CLIENT_DATA: u16 = 0xF011;
    pub const CONNECTOR_RULE: u16 = 0xF012;
    pub const SECONDARY_FOPT: u16 = 0xF121;
    pub const TERTIARY_FOPT: u16 = 0xF122;
    pub const TIME_CONDITION: u16 = 0xF125;
    pub const TIME_NODE_ATOM: u16 = 0xF127;
    pub const TIME_CONDITION_ATOM: u16 = 0xF128;
    pub const TIME_MODIFIER: u16 = 0xF129;
    pub const TIME_BEHAVIOR: u16 = 0xF12A;
    pub const TIME_ANIMATE_BEHAVIOR: u16 = 0xF12B;
    pub const TIME_COLOR_BEHAVIOR: u16 = 0xF12C;
    pub const TIME_EFFECT_BEHAVIOR: u16 = 0xF12D;
    pub const TIME_MOTION_BEHAVIOR: u16 = 0xF12E;
    pub const TIME_ROTATION_BEHAVIOR: u16 = 0xF12F;
    pub const TIME_SCALE_BEHAVIOR: u16 = 0xF130;
    pub const TIME_SET_BEHAVIOR: u16 = 0xF131;
    pub const TIME_COMMAND_BEHAVIOR: u16 = 0xF132;
    pub const TIME_BEHAVIOR_ATOM: u16 = 0xF133;
    pub const TIME_CLIENT_VISUAL_ELEMENT: u16 = 0xF13C;
    pub const TIME_PROPERTY_LIST: u16 = 0xF13D;
    pub const TIME_STRING_LIST: u16 = 0xF13E;
    pub const TIME_ANIMATION_VALUE_LIST: u16 = 0xF13F;
    pub const TIME_ITERATE_DATA: u16 = 0xF140;
    pub const TIME_SEQUENCE_DATA: u16 = 0xF141;
    pub const TIME_VARIANT: u16 = 0xF142;
    pub const TIME_ANIMATION_VALUE_ATOM: u16 = 0xF143;
    pub const EXT_TIME_NODE: u16 = 0xF144;
    pub const TIME_SUB_EFFECT: u16 = 0xF145;
}
