//! What a binary presentation holds and the reader leaves behind, named for the import report.
//!
//! The document container and every object the persist directory names are walked record by
//! record. A record the reader takes, or one that says nothing of the presentation, is passed
//! over by name in the match of the container it stands in; every other one is counted as the
//! kind of content it is ([`Left`]), and one no match knows is reported by its number. So a
//! record is silent only where this file says so.
//!
//! The walk keeps its own stack. A file whose records follow one another holds no more bytes in
//! them than it is long, so the walk ends, with a word in the report, once it has looked at
//! more: persist objects that overlap are not looked at again and again.

mod left;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use typecore_package::Finding;

use super::document::Streams;
use super::escher::{Props, ShapeRecord, prop};
use super::preset::adjust::taken;
use super::preset::text_warp;
use super::record::{Children, Record, kind};
use super::sheet::MAX_GROUP_DEPTH;
pub(super) use left::Left;

/// The part the report names what concerns the whole presentation with.
pub(super) const PRESENTATION: &str = "ppt/presentation.xml";
/// The numbers of unknown records or properties one line names before it only counts them.
const NUMBERS_NAMED: usize = 16;

/// The records of a kind the report names whole, by what they hold.
mod unread_kind {
    pub const VBA_INFO: u16 = 0x03FF;
    pub const VBA_INFO_ATOM: u16 = 0x0400;
    pub const KINSOKU: u16 = 0x0FC8;
    pub const KINSOKU_ATOM: u16 = 0x0FD2;
    pub const HANDOUT: u16 = 0x0FC9;
    pub const EX_CONTROL: u16 = 0x0FEE;
    pub const PROG_STRING_TAG: u16 = 0x1389;
}
use unread_kind as other;

/// The container whose records are being looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Within {
    Document,
    Environment,
    Fonts,
    DrawingGroup,
    DocInfo,
    Sheet {
        /// Whether it is a slide rather than a master or a notes page.
        slide: bool,
    },
    Tags,
    TagData,
    Extension,
    Drawing,
    /// A group's children, with the group's nesting.
    Group(usize),
    Shape,
    ClientData,
    Text,
}

/// What becomes of one record.
enum Step<'a> {
    /// The reader takes it, or it says nothing of the presentation.
    Pass,
    Into(Within, Children<'a>),
    Leave(Left),
}

/// What a shape property means to the report.
enum Setting {
    /// The reader takes it, or its value changes nothing.
    Pass,
    Leave(Left),
}

/// What was counted, by part and kind.
#[derive(Debug, Default)]
pub(super) struct Unread {
    counts: BTreeMap<String, BTreeMap<Left, usize>>,
}

impl Unread {
    /// Counts one more of `left` on `part`, or on the presentation for a kind that concerns it.
    pub fn add(&mut self, part: &str, left: Left) {
        self.add_n(part, left, 1);
    }

    /// Counts what the writers of `part` found and could not write.
    pub fn take(&mut self, part: &str, left: &RefCell<BTreeMap<Left, usize>>) {
        for (left, n) in left.take() {
            self.add_n(part, left, n);
        }
    }

    /// Counts `n` more of `left`, as [`add`](Unread::add) counts one.
    pub fn add_n(&mut self, part: &str, left: Left, n: usize) {
        if n == 0 {
            return;
        }
        let part = if left.of_presentation() {
            PRESENTATION
        } else {
            part
        };
        if !self.counts.contains_key(part) {
            self.counts.insert(part.to_string(), BTreeMap::new());
        }
        if let Some(kinds) = self.counts.get_mut(part) {
            *kinds.entry(left).or_default() += n;
        }
    }

    /// One finding for each part something was left behind on.
    pub fn findings(&self) -> Vec<Finding> {
        self.counts
            .iter()
            .map(|(part, kinds)| {
                let mut words: Vec<String> =
                    kinds.iter().filter_map(|(l, n)| l.words(*n)).collect();
                let numbers = |of: fn(&Left) -> Option<u16>| kinds.keys().filter_map(of).collect();
                words.extend(numbered(
                    "shape properties",
                    numbers(|l| match l {
                        Left::Property(id) => Some(*id),
                        _ => None,
                    }),
                ));
                words.extend(numbered(
                    "records of the types",
                    numbers(|l| match l {
                        Left::Record(kind) => Some(*kind),
                        _ => None,
                    }),
                ));
                Finding {
                    part: part.clone(),
                    message: format!("not read from the binary file: {}", words.join("; ")),
                }
            })
            .collect()
    }
}

/// `what` with the numbers it is known by, the first [`NUMBERS_NAMED`] of them named.
fn numbered(what: &str, numbers: Vec<u16>) -> Option<String> {
    if numbers.is_empty() {
        return None;
    }
    let named: Vec<String> = numbers
        .iter()
        .take(NUMBERS_NAMED)
        .map(|n| format!("0x{n:04X}"))
        .collect();
    let more = match numbers.len().saturating_sub(NUMBERS_NAMED) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    Some(format!("{what} {}{more}", named.join(", ")))
}

/// The walk over a file's records.
struct Walk<'a> {
    unread: &'a mut Unread,
    /// Whether each picture of the blip store was read.
    pictures: &'a [bool],
    /// The external objects of the document, by identifier.
    objects: BTreeMap<u32, Left>,
    /// The objects a shape shows.
    shown: BTreeSet<u32>,
    /// The bytes that may still be looked at.
    left: usize,
}

/// Counts into `unread` what the records of `streams` hold that the reader leaves behind: `doc`
/// is the document container, `parts` the part each persist object was written as, and
/// `pictures` whether each picture of the blip store was read.
pub(super) fn survey(
    unread: &mut Unread,
    streams: &Streams,
    doc: &Record<'_>,
    parts: &BTreeMap<u32, String>,
    pictures: &[bool],
) {
    let mut walk = Walk {
        unread,
        pictures,
        objects: external_objects(doc),
        shown: BTreeSet::new(),
        // Each record once, and a shape's container once more for its properties.
        left: streams.document.len().saturating_mul(2),
    };
    walk.walk(PRESENTATION, Within::Document, doc.children());
    for list in doc
        .children()
        .filter(|r| r.kind == kind::SLIDE_LIST_WITH_TEXT)
    {
        walk.outline(&list, parts);
    }
    let mut seen: BTreeSet<usize> = streams
        .persist
        .get(&streams.document_ref)
        .copied()
        .into_iter()
        .collect();
    // The objects a list names first: one of them another identifier names too is its page.
    let listed = streams
        .persist
        .iter()
        .filter(|(id, _)| parts.contains_key(id));
    let rest = streams
        .persist
        .iter()
        .filter(|(id, _)| !parts.contains_key(id));
    for (id, offset) in listed.chain(rest) {
        if !seen.insert(*offset) {
            continue;
        }
        let Some(object) = Record::at(&streams.document, *offset) else {
            continue;
        };
        match parts.get(id) {
            Some(part) => {
                let slide = object.kind == kind::SLIDE;
                walk.walk(part, Within::Sheet { slide }, object.children());
            }
            None => walk.unlisted(&object),
        }
    }
    let unshown: Vec<Left> = walk
        .objects
        .iter()
        .filter(|(id, _)| !walk.shown.contains(id))
        .map(|(_, left)| *left)
        .collect();
    for left in unshown {
        walk.unread.add(PRESENTATION, left);
    }
}

/// The external objects `doc` lists that the reader takes nothing from, by identifier.
fn external_objects(doc: &Record<'_>) -> BTreeMap<u32, Left> {
    let mut objects = BTreeMap::new();
    let Some(list) = doc.child(kind::EX_OBJ_LIST) else {
        return objects;
    };
    for object in list.children() {
        let ole = |left| Some((object.child(kind::EX_OLE_OBJ_ATOM)?.u32(8)?, left));
        let media = |left| Some((object.find(kind::EX_MEDIA_ATOM)?.u32(0)?, left));
        let entry = match object.kind {
            kind::EX_OLE_EMBED => ole(Left::EmbeddedObject),
            kind::EX_OLE_LINK => ole(Left::LinkedObject),
            other::EX_CONTROL => ole(Left::Control),
            kind::EX_VIDEO | kind::EX_AVI_MOVIE | kind::EX_MCI_MOVIE => media(Left::Movie),
            kind::EX_MIDI_AUDIO | kind::EX_CD_AUDIO | kind::EX_WAV_EMBEDDED | kind::EX_WAV_LINK => {
                media(Left::Sound)
            }
            _ => None,
        };
        if let Some((id, left)) = entry {
            objects.entry(id).or_insert(left);
        }
    }
    objects
}

impl Walk<'_> {
    /// Takes `bytes` off what may still be looked at; `false` once nothing is left of it.
    fn look(&mut self, bytes: usize) -> bool {
        match self.left.checked_sub(bytes) {
            Some(left) => {
                self.left = left;
                true
            }
            None => {
                if self.left > 0 {
                    self.left = 0;
                    self.unread.add(PRESENTATION, Left::Overlap);
                }
                false
            }
        }
    }

    /// Walks `records`, what `within` holds, and every container below them that is not named
    /// or passed over whole.
    fn walk(&mut self, part: &str, within: Within, records: Children<'_>) {
        let mut stack = vec![(within, records)];
        while let Some((within, records)) = stack.last_mut() {
            let within = *within;
            let Some(record) = records.next() else {
                stack.pop();
                continue;
            };
            let step = self.step(part, within, &record);
            let own = match step {
                Step::Into(..) => 8,
                _ => record.data.len().saturating_add(8),
            };
            if !self.look(own) {
                return;
            }
            match step {
                Step::Pass => {}
                Step::Into(inner, children) => stack.push((inner, children)),
                Step::Leave(left) => self.unread.add(part, left),
            }
        }
    }

    /// What becomes of `record` in `within`.
    fn step<'r>(&mut self, part: &str, within: Within, record: &Record<'r>) -> Step<'r> {
        use Step::{Into, Leave, Pass};
        let into = |inner| Into(inner, record.children());
        match (within, record.kind) {
            // The tags programs and later versions put on a presentation, a page or a shape.
            (
                Within::Document | Within::DocInfo | Within::Sheet { .. } | Within::ClientData,
                kind::PROG_TAGS,
            ) => into(Within::Tags),
            (Within::Tags, other::PROG_STRING_TAG) => Leave(Left::CustomTag),
            (Within::Tags, kind::PROG_BINARY_TAG) => match super::sheet::tag_name(record) {
                Some(name) if name.starts_with("___PPT") => into(Within::TagData),
                _ => Leave(Left::CustomTag),
            },
            (Within::TagData, kind::BINARY_TAG_DATA_BLOB) => Into(Within::Extension, record.held()),
            (Within::TagData, kind::CSTRING) => Pass,

            (Within::Document, k) => document_step(k, record),
            (Within::DocInfo, k) => doc_info_step(k, record),
            // The reader counts the faces it cannot read.
            (Within::Fonts, kind::FONT_ENTITY_ATOM | kind::FONT_EMBED_DATA_BLOB) => Pass,
            (Within::DrawingGroup, kind::DGG_CONTAINER) => into(Within::DrawingGroup),
            // Shape identifier clusters and the pictures.
            (Within::DrawingGroup, 0xF006 | kind::BSTORE_CONTAINER) => Pass,
            (Within::DrawingGroup, kind::FOPT | kind::SECONDARY_FOPT | kind::TERTIARY_FOPT) => {
                self.settings(PRESENTATION, &Props::read(record), None);
                Pass
            }
            // The colours used last and those of the buttons of a program, which PowerPoint leaves
            // out too.
            (Within::DrawingGroup, 0xF11A | 0xF11E) => Pass,
            (Within::Extension, k) => extension_step(k, record),
            (Within::Sheet { .. } | Within::Environment, kind::TX_MASTER_STYLE_ATOM) => Pass,
            (Within::Sheet { slide }, k) => sheet_step(k, slide, record),
            (Within::Environment, k) => environment_step(k, record),
            (Within::Drawing, _) | (Within::Group(_), _) => self.drawing_step(part, within, record),
            (Within::Shape, k) => match k {
                kind::FSP
                | kind::FOPT
                | kind::SECONDARY_FOPT
                | kind::TERTIARY_FOPT
                | kind::FSPGR
                | kind::CHILD_ANCHOR
                | kind::CLIENT_ANCHOR => Pass,
                kind::CLIENT_DATA => into(Within::ClientData),
                kind::CLIENT_TEXTBOX => into(Within::Text),
                // The shape a deleted one stood on.
                0xF11D => Pass,
                k => Leave(Left::Record(k)),
            },
            (Within::ClientData, k) => match k {
                kind::PLACEHOLDER_ATOM => Pass,
                kind::INTERACTIVE_INFO => Pass,
                kind::EX_OBJ_REF_ATOM => match record.u32(0) {
                    Some(id) => {
                        let object = self.objects.get(&id).copied();
                        self.shown.insert(id);
                        match object {
                            Some(Left::Control) => Leave(Left::Control),
                            // The writer counts any other whose data it cannot read.
                            _ => Pass,
                        }
                    }
                    None => Pass,
                },
                // The animation for versions before PowerPoint 2002: the writer counts one that is
                // not a copy of the page's animations.
                kind::ANIMATION_INFO => Pass,
                0x0FE7 => Leave(Left::PictureColors),
                // Whether PowerPoint 95 drew it on top, and whether it is a photo album's.
                0x0BDB | 0x0BDC => Pass,
                // What a newer version follows the shape by, and the sums of its look and its text by
                // which that version tells whether an older one changed them.
                kind::NEW_PLACEHOLDER_ID
                | kind::HEADER_FOOTER_PLACEHOLDER
                | kind::SHAPE_ID
                | 0x0426 => Pass,
                k => Leave(Left::Record(k)),
            },
            (Within::Text, k) => match k {
                kind::OUTLINE_TEXT_REF_ATOM
                | kind::TEXT_HEADER_ATOM
                | kind::TEXT_CHARS_ATOM
                | kind::TEXT_BYTES_ATOM
                | kind::STYLE_TEXT_PROP_ATOM
                | kind::TEXT_RULER_ATOM
                | kind::TEXT_SPECIAL_INFO_ATOM
                | kind::MASTER_TEXT_PROP_ATOM
                | kind::SLIDE_NUMBER_MC_ATOM
                | kind::DATE_TIME_MC_ATOM
                | kind::GENERIC_DATE_MC_ATOM
                | kind::HEADER_MC_ATOM
                | kind::FOOTER_MC_ATOM => Pass,
                // An action and the range it stands on: the writer counts what it leaves out.
                kind::INTERACTIVE_INFO | kind::TEXT_INTERACTIVE_INFO_ATOM => Pass,
                0x0FA7 => Leave(Left::Bookmark),
                0x1015 => Leave(Left::DateField),
                k => Leave(Left::Record(k)),
            },
            (_, k) => Leave(Left::Record(k)),
        }
    }

    /// What becomes of `record` in a page's drawing or in one of its groups.
    fn drawing_step<'r>(&mut self, part: &str, within: Within, record: &Record<'r>) -> Step<'r> {
        let depth = match within {
            Within::Group(depth) => Some(depth),
            _ => None,
        };
        match record.kind {
            kind::DG_CONTAINER if depth.is_none() => Step::Into(Within::Drawing, record.children()),
            // How many shapes the drawing holds and the last number one took.
            0xF008 if depth.is_none() => Step::Pass,
            // The regroup hints of shapes ungrouped.
            0xF118 if depth.is_none() => Step::Pass,
            // The rules of connectors are read; those of arcs and callouts repeat what their shapes
            // state.
            kind::SOLVER_CONTAINER if depth.is_none() => Step::Pass,
            kind::SPGR_CONTAINER => match depth {
                None => Step::Into(Within::Group(0), record.children()),
                Some(depth) if depth < MAX_GROUP_DEPTH => {
                    Step::Into(Within::Group(depth + 1), record.children())
                }
                Some(_) => Step::Leave(Left::DeepGroup),
            },
            kind::SP_CONTAINER => {
                if !self.look(record.data.len()) {
                    return Step::Pass;
                }
                let Some(shape) = ShapeRecord::read(record) else {
                    return Step::Leave(Left::Unplaced);
                };
                if shape.deleted {
                    return Step::Pass;
                }
                let placed = shape.anchor.is_some() || shape.child_anchor.is_some();
                if !placed && !shape.patriarch && !shape.background {
                    return Step::Leave(Left::Unplaced);
                }
                self.settings(part, &shape.props, Some(shape.shape_type));
                Step::Into(Within::Shape, record.children())
            }
            k => Step::Leave(Left::Record(k)),
        }
    }

    /// Counts what the properties `props` of one shape, of type `shape_type` when it is one, say
    /// that the reader does not take, each kind once.
    fn settings(&mut self, part: &str, props: &Props, shape_type: Option<u16>) {
        // The writer takes how a shape looks from its newer copy, and counts a copy it cannot read.
        let copied = props.complex(prop::NEWER_COPY).is_some()
            && shape_type.is_none_or(|ty| text_warp(ty).is_none());
        let mut found = BTreeSet::new();
        for (id, value) in props.stated() {
            let taken = match id {
                prop::ADJUST_FIRST..=prop::ADJUST_LAST => {
                    usize::from(id - prop::ADJUST_FIRST) < shape_type.map_or(0, taken)
                }
                // The shadow of a shape is taken, one of a whole group is not.
                prop::SHADOW_BOOLEANS => shape_type.is_some(),
                _ => false,
            };
            if !taken
                && let Setting::Leave(left) = self.setting(id, value, props)
                && !(copied && left.is_look())
            {
                found.insert(left);
            }
        }
        for left in found {
            self.unread.add(part, left);
        }
    }

    /// What the property `id` of value `value` in `props` means.
    fn setting(&self, id: u16, value: u32, props: &Props) -> Setting {
        use Setting::{Leave, Pass};
        let when = |stated: bool, left| if stated { Leave(left) } else { Pass };
        let on = |bit: u32| props.flag(id, bit) == Some(true);
        match id {
            prop::PIB | prop::FILL_BLIP => {
                let read = (value as usize)
                    .checked_sub(1)
                    .is_none_or(|i| self.pictures.get(i).copied().unwrap_or(false));
                when(!read, Left::Picture)
            }
            prop::ROTATION
            | prop::TEXT_LEFT..=prop::WRAP_TEXT
            | prop::ANCHOR_TEXT
            | prop::TEXT_FLOW
            | prop::TEXT_BOOLEANS
            | prop::GTEXT_UNICODE
            | prop::GTEXT_SIZE
            | prop::GTEXT_FONT
            | prop::CROP_TOP..=prop::CROP_RIGHT
            | prop::GEO_LEFT..=prop::GEO_BOTTOM
            | prop::VERTICES
            | prop::SEGMENTS
            | prop::FILL_TYPE..=prop::FILL_BACK_OPACITY
            | prop::FILL_ANGLE..=prop::FILL_TO_BOTTOM
            | prop::FILL_BOOLEANS
            | prop::LINE_COLOR
            | prop::LINE_OPACITY
            | prop::LINE_WIDTH
            | prop::LINE_STYLE
            | prop::LINE_DASHING
            | prop::LINE_START_ARROW..=prop::LINE_JOIN
            | prop::LINE_BOOLEANS
            | prop::NAME
            | prop::DESCRIPTION
            | prop::GROUP_BOOLEANS => Pass,
            // What a group's transform repeats of its anchor, and flags of the page view.
            0x0000..=0x0003 | 0x0005 | 0x003F => Pass,
            // The aspect of a picture is locked in the package too.
            0x007F => when((0..10).any(|bit| bit != 7 && on(bit)), Left::Locks),
            // The identifier of the text, whose records stand in the shape.
            0x0080 => Pass,
            0x0089 | 0x008A => when(value != 0, Left::TextBoxDetail),
            // Which way the text runs is stated again by its paragraphs.
            0x008B => Pass,
            0x00C2 | 0x00C4 | 0x00C6 => Leave(Left::WordArtDetail),
            // Bold and italic are taken; an underline, a shadow, small capitals and a line through
            // the text are not drawn ([MS-ODRAW] 2.3.22).
            prop::GTEXT_BOOLEANS => when((6..13).any(on), Left::WordArtDetail),
            // Names and origins of pictures, and what it was before a colour change.
            0x0105 | 0x0106 | 0x010B..=0x0111 => Pass,
            prop::PICTURE_TRANSPARENT..=prop::PICTURE_BRIGHTNESS | prop::PICTURE_BOOLEANS => Pass,
            0x011A => Leave(Left::PictureColors),
            0x0112 => Leave(Left::Movie),
            // Whether the vertices are lines or curves, which the segments state.
            0x0144 => Pass,
            prop::ADJUST_FIRST..=prop::ADJUST_LAST => Leave(Left::Adjustment),
            0x0151..=0x0158 => when(value != 0, Left::GeometryDetail),
            0x017F => Pass,
            0x0187..=0x018A | 0x0195 | 0x0198..=0x019C => Pass,
            prop::FILL_SHADE_COLORS => Pass,
            // The preset a gradient was picked from; its colours are stated.
            0x0191..=0x0194 | 0x0196 => Pass,
            0x01C2 | 0x01C3 | 0x01C5..=0x01CA | 0x01CC => Pass,
            0x01C4 | 0x01CF => when(value != 0, Left::LineDetail),
            prop::LINE_CAP => Pass,
            prop::SHADOW_BOOLEANS => when(on(1), Left::Shadow),
            0x027F => when(on(0), Left::Perspective),
            0x02BF => when(on(3), Left::ThreeD),
            // What the shadow, the perspective and the depth look like where one is on.
            0x0200..=0x023E | 0x0240..=0x027E | 0x0280..=0x02BE | 0x02C0..=0x02FF => Pass,
            0x0304..=0x0306 => when(value != 1, Left::BlackAndWhite),
            // The shape of the master, the kind of connector and the comment's anchor.
            0x0301 | 0x0303 | 0x0307 | 0x033F => Pass,
            0x0309..=0x030B | 0x0500..=0x053F => Leave(Left::Diagram),
            0x030C => Leave(Left::Equation),
            0x0341..=0x037F => Leave(Left::CalloutDetail),
            0x0382 | 0x038D => Leave(Left::ScreenTip),
            // The wrapping, the regroup number and the border colours a word processor uses.
            0x0383..=0x038C | 0x038F..=0x0396 | 0x039B..=0x039E | 0x03AA => Pass,
            // A table and the least heights of its rows: the writer counts a table it cannot write.
            0x039F | 0x03A0 => Pass,
            // The writer counts a copy it cannot read.
            prop::NEWER_COPY => Pass,
            0x0540..=0x063F => Leave(Left::SideLine),
            0x0700..=0x073F => Leave(Left::Ink),
            // The second form of a colour, which names a theme's for a newer version.
            0x0115..=0x0119 | 0x011B..=0x011F | 0x019E..=0x01A7 | 0x01D9..=0x01E2 => {
                Leave(Left::NewerCopy)
            }
            _ => Leave(Left::Property(id)),
        }
    }

    /// Counts what the slide list `list` holds beside the texts, each on the page it is of.
    fn outline(&mut self, list: &Record<'_>, parts: &BTreeMap<u32, String>) {
        let mut records = list.children();
        // What stands before the first page belongs to none.
        let mut part = PRESENTATION;
        loop {
            let page = records.before(kind::SLIDE_PERSIST_ATOM);
            self.walk(part, Within::Text, page);
            let Some(next) = records.next() else {
                return;
            };
            part = next
                .u32(0)
                .and_then(|id| parts.get(&id))
                .map_or(PRESENTATION, String::as_str);
        }
    }

    /// Counts a persist object that was written as no part.
    fn unlisted(&mut self, object: &Record<'_>) {
        let left = match object.kind {
            kind::SLIDE | kind::MAIN_MASTER => Left::UnlistedSheet,
            kind::NOTES => Left::LostNotes,
            other::HANDOUT => Left::HandoutMaster,
            // The storage of an object, a control or the macros, named with what refers to it;
            // the encryption session; the document's older versions and the edits themselves.
            kind::EX_OLE_OBJ_STG
            | kind::CRYPT_SESSION_10
            | kind::DOCUMENT
            | kind::USER_EDIT_ATOM
            | kind::PERSIST_DIRECTORY_ATOM => return,
            k => Left::Record(k),
        };
        self.unread.add(PRESENTATION, left);
    }
}

/// What becomes of a record of type `k` in the document container.
fn document_step<'r>(k: u16, record: &Record<'r>) -> Step<'r> {
    use Step::{Into, Leave, Pass};
    let into = |inner| Into(inner, record.children());
    match k {
        kind::DOCUMENT_ATOM => Pass,
        0x03EA => Pass,
        // The objects are named on the page that shows them, the sounds with what plays them.
        kind::EX_OBJ_LIST | kind::SOUND_COLLECTION => Pass,
        // The pages' texts, which are looked at with the pages.
        kind::SLIDE_LIST_WITH_TEXT => Pass,
        // The settings of the slides; instance 4 holds those of the notes and handouts.
        kind::HEADERS_FOOTERS if record.instance == 3 => Pass,
        kind::HEADERS_FOOTERS => Leave(Left::FooterSettings),
        kind::ENVIRONMENT => into(Within::Environment),
        kind::DRAWING_GROUP => into(Within::DrawingGroup),
        kind::DOC_INFO_LIST => into(Within::DocInfo),
        kind::SHOW_SETTINGS | kind::NAMED_SHOWS => Pass,
        0x0402 => Leave(Left::Bookmark),
        0x0406 => Leave(Left::MailEnvelope),
        // The reader counts the table styles when it cannot read them.
        kind::TABLE_STYLES => Pass,
        kind::PRINT_OPTIONS_ATOM => Pass,
        k => Leave(Left::Record(k)),
    }
}

/// What becomes of a record of type `k` in the document's list of further settings.
fn doc_info_step<'r>(k: u16, record: &Record<'r>) -> Step<'r> {
    match k {
        // The views of slides, notes, the outline and the sorter.
        kind::SLIDE_VIEW
        | kind::OUTLINE_VIEW
        | kind::SORTER_VIEW
        | kind::NOTES_TEXT_VIEW
        | kind::NORMAL_VIEW => Step::Pass,
        other::VBA_INFO => {
            let holds = record
                .child(other::VBA_INFO_ATOM)
                .and_then(|atom| atom.u32(4))
                .is_some_and(|has| has != 0);
            match holds {
                true => Step::Leave(Left::Macros),
                false => Step::Pass,
            }
        }
        k => Step::Leave(Left::Record(k)),
    }
}

/// What becomes of a record of type `k` in the document's text settings.
fn environment_step<'r>(k: u16, record: &Record<'r>) -> Step<'r> {
    match k {
        kind::FONT_COLLECTION => Step::Into(Within::Fonts, record.children()),
        other::KINSOKU => line_breaking(record),
        kind::TEXT_CF_EXCEPTION_ATOM
        | kind::TEXT_PF_EXCEPTION_ATOM
        | kind::TEXT_SI_EXCEPTION_ATOM => Step::Pass,
        0x0FAB => Step::Leave(Left::DefaultRuler),
        k => Step::Leave(Left::Record(k)),
    }
}

/// The line breaking characters `kinsoku` sets: level 2 is a set of the author's own, the
/// others are the standard and the strict set.
fn line_breaking<'r>(kinsoku: &Record<'_>) -> Step<'r> {
    let own = kinsoku
        .child(other::KINSOKU_ATOM)
        .and_then(|atom| atom.u32(0))
        == Some(2);
    match own {
        true => Step::Leave(Left::LineBreaking),
        false => Step::Pass,
    }
}

/// What becomes of a record of type `k` in a page, a slide when `slide`.
fn sheet_step<'r>(k: u16, slide: bool, record: &Record<'r>) -> Step<'r> {
    use Step::{Into, Leave, Pass};
    match k {
        kind::SLIDE_ATOM | kind::NOTES_ATOM | kind::SLIDE_SHOW_SLIDE_INFO_ATOM => Pass,
        kind::HEADERS_FOOTERS if slide => Pass,
        kind::HEADERS_FOOTERS => Leave(Left::FooterSettings),
        kind::DRAWING => Into(Within::Drawing, record.children()),
        // The scheme of the page, and those a master offers in its place.
        kind::COLOR_SCHEME_ATOM => Pass,
        // The name of a master's design, and the page's own.
        kind::CSTRING if matches!(record.instance, 2 | 3) => Pass,
        0x3714 => Leave(Left::SlideLibrary),
        // The theme and the colour map of a slide of its own.
        kind::THEME | kind::COLOR_MAPPING if slide => Leave(Left::NewerCopy),
        // The theme, the colour map, the text styles and the layouts of a master: the reader counts
        // those it cannot read.
        kind::THEME
        | kind::COLOR_MAPPING
        | kind::ORIGINAL_MASTER_ID
        | kind::COMPOSITE_MASTER_ID
        | kind::CONTENT_MASTER_INFO
        | kind::CONTENT_MASTER_ID
        | kind::TEXT_STYLES
        | kind::NOTES_TEXT_STYLES => Pass,
        k => Leave(Left::Record(k)),
    }
}

/// What becomes of a record of type `k` in what PowerPoint 2000 to 2007 added to a presentation,
/// a page or a shape.
fn extension_step<'r>(k: u16, record: &Record<'r>) -> Step<'r> {
    use Step::{Leave, Pass};
    match k {
        // The numbering of a shape's own paragraphs.
        kind::STYLE_TEXT_PROP_9_ATOM => Pass,
        // The further fonts, and the runs that use them.
        kind::FONT_COLLECTION_10 | kind::STYLE_TEXT_PROP_10_ATOM => Pass,
        // What stands before the paragraphs of the outline and of the text styles, and their further
        // fonts.
        kind::OUTLINE_TEXT_PROPS_9
        | kind::OUTLINE_TEXT_PROPS_10
        | kind::TX_MASTER_STYLE_9_ATOM
        | kind::TX_MASTER_STYLE_10_ATOM
        | kind::TEXT_DEFAULTS_9_ATOM
        | kind::TEXT_DEFAULTS_10_ATOM => Pass,
        // The reader counts the pictures of bullets it cannot read.
        kind::BLIP_COLLECTION_9 => Pass,
        0x0FB5 | 0x0FB6 | 0x36B3 => Leave(Left::TextExtras),
        other::KINSOKU => line_breaking(record),
        // The screen tip of a link.
        kind::EX_HYPERLINK_9 => Pass,
        // The animations of a page: the writer counts what it leaves out of them.
        kind::EXT_TIME_NODE | kind::BUILD_LIST => Pass,
        // The comments of a page, and who wrote them with the colour of each.
        kind::COMMENT_10 | kind::COMMENT_INDEX_10 => Pass,
        0x2EE6 | 0x2EE7 | 0x2EEC..=0x2EF1 => Leave(Left::ReviewerChanges),
        0x2EEA => match record.u32(0) {
            Some(0) | None => Pass,
            Some(_) => Leave(Left::MasterSettings),
        },
        // When the slide was made, and a sum of its animations for older versions.
        0x2EEB | 0x2B00 | 0x2B01 => Pass,
        0x2B0B | 0x2B0D | 0x0424 => Leave(Left::NewerCopy),
        // Whether the pictures are to be made smaller when the file is saved.
        0x0425 => Pass,
        // The grid, and which toolbars of a program stood open.
        kind::GRID_SPACING_10_ATOM | 0x36B1 => Pass,
        // What the assistant no longer warns of, which part of a font is embedded, and whether
        // names are taken out when the file is saved.
        0x177A | 0x32C8 | 0x36B0 => Pass,
        0x177B..=0x177F => Leave(Left::WebPublishing),
        0x1784 | 0x1785 => Leave(Left::MailEnvelope),
        kind::CSTRING if record.instance == 3 => Leave(Left::ModifyPassword),
        kind::CSTRING => Leave(Left::DocumentInformation),
        0x36B2 => Leave(Left::PhotoAlbum),
        k => Leave(Left::Record(k)),
    }
}

#[cfg(test)]
mod tests;
