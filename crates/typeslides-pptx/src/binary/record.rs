//! The record layer of a binary presentation ([MS-PPT] 2.3.1) and of the drawings in it
//! ([MS-ODRAW] 2.1.1): every record begins with an eight-byte header (version and instance,
//! type, length), and a record whose version is `0xF` is a container of records.

/// A record whose version is this holds records rather than data.
const CONTAINER: u16 = 0xF;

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

    /// The UTF-16 text the data holds.
    pub fn string(&self) -> String {
        let units: Vec<u16> = self
            .data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|unit| u16::from_le_bytes(*unit))
            .collect();
        String::from_utf16_lossy(&units)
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
    pub const TEXT_HEADER_ATOM: u16 = 0x0F9F;
    pub const TEXT_CHARS_ATOM: u16 = 0x0FA0;
    pub const STYLE_TEXT_PROP_ATOM: u16 = 0x0FA1;
    pub const TEXT_RULER_ATOM: u16 = 0x0FA6;
    pub const TX_MASTER_STYLE_ATOM: u16 = 0x0FA3;
    pub const TEXT_BYTES_ATOM: u16 = 0x0FA8;
    pub const FONT_ENTITY_ATOM: u16 = 0x0FB7;
    pub const CSTRING: u16 = 0x0FBA;
    pub const SLIDE_LIST_WITH_TEXT: u16 = 0x0FF0;
    pub const USER_EDIT_ATOM: u16 = 0x0FF5;
    pub const PERSIST_DIRECTORY_ATOM: u16 = 0x1772;
    pub const INTERACTIVE_INFO: u16 = 0x0FF2;
    pub const INTERACTIVE_INFO_ATOM: u16 = 0x0FF3;
    pub const TEXT_INTERACTIVE_INFO_ATOM: u16 = 0x0FDF;
    pub const EX_OBJ_LIST: u16 = 0x0409;
    pub const EX_HYPERLINK: u16 = 0x0FD7;
    pub const EX_HYPERLINK_ATOM: u16 = 0x0FD3;
    pub const CRYPT_SESSION_10: u16 = 0x2F14;
    pub const SLIDE_NUMBER_MC_ATOM: u16 = 0x0FD8;
    pub const HEADERS_FOOTERS: u16 = 0x0FD9;
    pub const PROG_TAGS: u16 = 0x1388;
    pub const PROG_BINARY_TAG: u16 = 0x138A;
    pub const BINARY_TAG_DATA_BLOB: u16 = 0x138B;
    pub const STYLE_TEXT_PROP_9_ATOM: u16 = 0x0FAC;
    pub const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
    pub const DATE_TIME_MC_ATOM: u16 = 0x0FF7;
    pub const GENERIC_DATE_MC_ATOM: u16 = 0x0FF8;
    pub const FOOTER_MC_ATOM: u16 = 0x0FF9;
    pub const HEADER_MC_ATOM: u16 = 0x0FFA;

    pub const DGG_CONTAINER: u16 = 0xF000;
    pub const BSTORE_CONTAINER: u16 = 0xF001;
    pub const DG_CONTAINER: u16 = 0xF002;
    pub const SPGR_CONTAINER: u16 = 0xF003;
    pub const SP_CONTAINER: u16 = 0xF004;
    pub const FBSE: u16 = 0xF007;
    pub const FSPGR: u16 = 0xF009;
    pub const FSP: u16 = 0xF00A;
    pub const FOPT: u16 = 0xF00B;
    pub const CLIENT_TEXTBOX: u16 = 0xF00D;
    pub const CHILD_ANCHOR: u16 = 0xF00F;
    pub const CLIENT_ANCHOR: u16 = 0xF010;
    pub const CLIENT_DATA: u16 = 0xF011;
    pub const TERTIARY_FOPT: u16 = 0xF122;
}
