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

use std::collections::{BTreeMap, BTreeSet};

use typecore_package::Finding;

use super::document::Streams;
use super::escher::{Props, ShapeRecord, prop};
use super::preset::{preset, takes_first_adjust};
use super::record::{Children, Record, kind};
use super::sheet::MAX_GROUP_DEPTH;
use super::text::{ParaLeft, read_master_style, read_texts};
use super::transition_effect;
pub(super) use left::Left;

/// The part the report names what concerns the whole presentation with.
pub(super) const PRESENTATION: &str = "ppt/presentation.xml";
/// The numbers of unknown records or properties one line names before it only counts them.
const NUMBERS_NAMED: usize = 16;

/// The records of a kind the report names whole, by what they hold.
mod unread_kind {
    pub const VBA_INFO: u16 = 0x03FF;
    pub const VBA_INFO_ATOM: u16 = 0x0400;
    pub const DOC_INFO_LIST: u16 = 0x07D0;
    pub const SOUND_COLLECTION: u16 = 0x07E4;
    pub const EX_OBJ_REF_ATOM: u16 = 0x0BC1;
    pub const EX_OLE_OBJ_ATOM: u16 = 0x0FC3;
    pub const KINSOKU: u16 = 0x0FC8;
    pub const KINSOKU_ATOM: u16 = 0x0FD2;
    pub const HANDOUT: u16 = 0x0FC9;
    pub const EX_OLE_EMBED: u16 = 0x0FCC;
    pub const EX_OLE_LINK: u16 = 0x0FCE;
    pub const EX_CONTROL: u16 = 0x0FEE;
    pub const EX_MEDIA_ATOM: u16 = 0x1004;
    pub const EX_OBJ_STG: u16 = 0x1011;
    pub const PROG_STRING_TAG: u16 = 0x1389;
    pub const SOLVER_CONTAINER: u16 = 0xF005;
    pub const SECONDARY_FOPT: u16 = 0xF121;
    pub const EXT_TIME_NODE: u16 = 0xF144;
    pub const BUILD_LIST: u16 = 0x2B02;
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
    Timing,
    Drawing,
    /// A group's children, with the group's nesting.
    Group(usize),
    Shape,
    ClientData,
    Text {
        /// Whether the text stands in the slide list rather than in its shape.
        outline: bool,
    },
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
    /// The hyperlinks of the document that were read.
    hyperlinks: &'a [(u32, String, String)],
    /// The bytes that may still be looked at.
    left: usize,
}

/// Counts into `unread` what the records of `streams` hold that the reader leaves behind: `doc`
/// is the document container, `parts` the part each persist object was written as, `pictures`
/// whether each picture of the blip store was read and `hyperlinks` the hyperlinks read, sorted
/// by identifier.
pub(super) fn survey(
    unread: &mut Unread,
    streams: &Streams,
    doc: &Record<'_>,
    parts: &BTreeMap<u32, String>,
    pictures: &[bool],
    hyperlinks: &[(u32, String, String)],
) {
    let mut walk = Walk {
        unread,
        pictures,
        objects: external_objects(doc),
        shown: BTreeSet::new(),
        hyperlinks,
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
                if object.kind == kind::SLIDE {
                    walk.transition(part, &object);
                } else if object.kind == kind::MAIN_MASTER {
                    walk.master_transition(&object);
                }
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
        let ole = |left| Some((object.child(other::EX_OLE_OBJ_ATOM)?.u32(8)?, left));
        let media = |left| Some((object.find(other::EX_MEDIA_ATOM)?.u32(0)?, left));
        let entry = match object.kind {
            other::EX_OLE_EMBED => ole(Left::EmbeddedObject),
            other::EX_OLE_LINK => ole(Left::LinkedObject),
            other::EX_CONTROL => ole(Left::Control),
            // A video, an AVI movie and one a media control plays.
            0x1005..=0x1007 => media(Left::Movie),
            // MIDI, a track of a CD, and a WAVE sound in the file or beside it.
            0x100D..=0x1010 => media(Left::Sound),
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
            // The names of the fonts; the bytes of one embedded follow its name.
            (Within::Fonts, kind::FONT_ENTITY_ATOM) => Pass,
            (Within::Fonts, 0x0FB8) => Leave(Left::EmbeddedFont),
            (Within::DrawingGroup, kind::DGG_CONTAINER) => into(Within::DrawingGroup),
            // Shape identifier clusters and the pictures.
            (Within::DrawingGroup, 0xF006 | kind::BSTORE_CONTAINER) => Pass,
            (Within::DrawingGroup, kind::FOPT | kind::TERTIARY_FOPT) => {
                self.settings(PRESENTATION, &Props::read(record), None);
                Pass
            }
            // The colours last used in menus and dialogs.
            (Within::DrawingGroup, 0xF11A | 0xF11E) => Leave(Left::ViewSettings),
            (Within::Extension, k) => extension_step(k, record),
            // The nodes and conditions of the timeline: an effect is one of its behaviours or
            // the target of one, and a timeline without any animates nothing.
            (Within::Timing, 0xF12B..=0xF132 | 0xF13C | 0x2B03..=0x2B0A) => Leave(Left::Animation),
            (Within::Timing, 0xF125..=0xF12A | 0xF133..=0xF143 | other::EXT_TIME_NODE) => {
                into(Within::Timing)
            }
            (Within::Sheet { .. } | Within::Environment, kind::TX_MASTER_STYLE_ATOM) => {
                let style = read_master_style(record);
                self.paragraph_settings(part, style.levels.iter().map(|(para, _)| para.left));
                Pass
            }
            (Within::Sheet { slide }, k) => sheet_step(k, slide, record),
            (Within::Environment, k) => environment_step(k, record),
            (Within::Drawing, _) | (Within::Group(_), _) => self.drawing_step(part, within, record),
            (Within::Shape, k) => match k {
                kind::FSP
                | kind::FOPT
                | kind::TERTIARY_FOPT
                | kind::FSPGR
                | kind::CHILD_ANCHOR
                | kind::CLIENT_ANCHOR => Pass,
                kind::CLIENT_DATA => into(Within::ClientData),
                kind::CLIENT_TEXTBOX => {
                    self.text_settings(part, record.children());
                    into(Within::Text { outline: false })
                }
                other::SECONDARY_FOPT => {
                    self.settings(part, &Props::read(record), None);
                    Pass
                }
                // The shape a deleted one stood on.
                0xF11D => Pass,
                k => Leave(Left::Record(k)),
            },
            (Within::ClientData, k) => match k {
                kind::PLACEHOLDER_ATOM => Pass,
                kind::INTERACTIVE_INFO => {
                    self.action(part, record);
                    Pass
                }
                other::EX_OBJ_REF_ATOM => match record.u32(0) {
                    Some(id) => {
                        let object = self.objects.get(&id).copied();
                        self.shown.insert(id);
                        object.map_or(Pass, Leave)
                    }
                    None => Pass,
                },
                0x1014 => Leave(Left::Animation),
                0x0FE7 => Leave(Left::PictureColors),
                // Whether PowerPoint 95 drew it on top, and whether it is a photo album's.
                0x0BDB | 0x0BDC => Pass,
                0x0BDD | 0x041F | 0x0420 | 0x0426 => Leave(Left::NewerCopy),
                k => Leave(Left::Record(k)),
            },
            (Within::Text { outline }, k) => match k {
                kind::OUTLINE_TEXT_REF_ATOM
                | kind::TEXT_HEADER_ATOM
                | kind::TEXT_CHARS_ATOM
                | kind::TEXT_BYTES_ATOM
                | kind::STYLE_TEXT_PROP_ATOM
                | kind::TEXT_RULER_ATOM
                | kind::SLIDE_NUMBER_MC_ATOM
                | kind::DATE_TIME_MC_ATOM
                | kind::GENERIC_DATE_MC_ATOM
                | kind::HEADER_MC_ATOM
                | kind::FOOTER_MC_ATOM => Pass,
                kind::INTERACTIVE_INFO if outline && record.instance == 0 => {
                    Leave(Left::OutlineLink)
                }
                kind::INTERACTIVE_INFO => {
                    self.action(part, record);
                    Pass
                }
                // The range the action before it stands on.
                kind::TEXT_INTERACTIVE_INFO_ATOM => Pass,
                0x0FA2 => Leave(Left::MasterLevels),
                0x0FA7 => Leave(Left::Bookmark),
                0x0FAA => Leave(Left::TextLanguage),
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
            other::SOLVER_CONTAINER if depth.is_none() => {
                // The rules of arcs and callouts repeat what their shapes state.
                for _ in record.children().filter(|r| r.kind == 0xF012) {
                    self.unread.add(part, Left::Connection);
                }
                Step::Pass
            }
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
        let mut found = BTreeSet::new();
        for (id, value) in props.stated() {
            // The first adjustment is taken for the presets whose own means the same.
            let taken = id == prop::ADJUST_FIRST
                && shape_type.and_then(preset).is_some_and(takes_first_adjust);
            if !taken && let Setting::Leave(left) = self.setting(id, value, props) {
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
            0x00FF => when(
                (0..13).any(|bit| bit != 5 && on(bit)) || on(5),
                Left::WordArtDetail,
            ),
            // Names and origins of pictures, and what it was before a colour change.
            0x0105 | 0x0106 | 0x010B..=0x0111 => Pass,
            0x0107 | 0x011A => Leave(Left::PictureColors),
            0x0108 => when(value != 0x0001_0000, Left::PictureColors),
            0x0109 => when(value != 0, Left::PictureColors),
            0x0112 => Leave(Left::Movie),
            0x013F => when(on(1) || on(2), Left::PictureColors),
            // Whether the vertices are lines or curves, which the segments state.
            0x0144 => Pass,
            prop::ADJUST_FIRST..=0x014E => Leave(Left::Adjustment),
            0x0151..=0x0158 => when(value != 0, Left::GeometryDetail),
            0x017F => Pass,
            0x0187..=0x018A | 0x0195 | 0x0198..=0x019C => Pass,
            0x0197 => when(
                props
                    .complex(id)
                    .and_then(|stops| super::record::u16_at(stops, 0))
                    .is_some_and(|n| n > 2),
                Left::GradientStops,
            ),
            // The preset a gradient was picked from; its colours are stated.
            0x0191..=0x0194 | 0x0196 => Pass,
            0x01C2 | 0x01C3 | 0x01C5..=0x01CA | 0x01CC => Pass,
            0x01C4 | 0x01CF => when(value != 0, Left::LineDetail),
            // Flat caps are the default of a line.
            0x01D7 => when(value != 2, Left::LineDetail),
            0x023F => when(on(1), Left::Shadow),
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
            0x03A9 => Leave(Left::NewerCopy),
            0x0540..=0x063F => Leave(Left::SideLine),
            0x0700..=0x073F => Leave(Left::Ink),
            // The second form of a colour, which names a theme's for a newer version.
            0x0115..=0x0119 | 0x011B..=0x011F | 0x019E..=0x01A7 | 0x01D9..=0x01E2 => {
                Leave(Left::NewerCopy)
            }
            _ => Leave(Left::Property(id)),
        }
    }

    /// Counts what the paragraphs of the texts in `records` state that the reader does not take.
    fn text_settings(&mut self, part: &str, records: Children<'_>) {
        for text in read_texts(records) {
            let paragraphs = text.paras.iter().map(|run| run.props.left);
            self.paragraph_settings(part, paragraphs.chain([text.ruler_left]));
        }
    }

    /// Counts what the paragraph properties of one text or style, `left`, hold, each kind once.
    fn paragraph_settings(&mut self, part: &str, left: impl Iterator<Item = ParaLeft>) {
        let all = left.fold(ParaLeft::default(), ParaLeft::or);
        for (stated, left) in [
            (all.tabs, Left::TabStops),
            (all.right_to_left, Left::TextDirection),
            (all.line_rules, Left::LineRules),
        ] {
            if stated {
                self.unread.add(part, left);
            }
        }
    }

    /// Counts the action `info` states when the reader leaves it out, and its sound.
    fn action(&mut self, part: &str, info: &Record<'_>) {
        let Some(atom) = info.child(kind::INTERACTIVE_INFO_ATOM) else {
            return;
        };
        if atom.u32(0).unwrap_or(0) != 0 {
            self.unread.add(part, Left::ActionSound);
        }
        let action = atom.u8(8).unwrap_or(0);
        let hyperlink = atom.u32(4).unwrap_or(0);
        let known = |id: u32| {
            self.hyperlinks
                .binary_search_by_key(&id, |(id, ..)| *id)
                .is_ok()
        };
        // Opening an object and playing a movie are part of the object, which is named itself.
        let nothing = matches!(action, 0 | 5 | 6);
        if nothing {
            return;
        }
        if info.instance != 0 {
            self.unread.add(part, Left::PointerAction);
        } else if !matches!((action, atom.u8(10)), (3, Some(1..=6)))
            && !(action == 4 && known(hyperlink))
        {
            self.unread.add(part, Left::ClickAction);
        }
    }

    /// Counts what the slide list `list` holds beside the texts, each on the page it is of.
    fn outline(&mut self, list: &Record<'_>, parts: &BTreeMap<u32, String>) {
        let mut records = list.children();
        // What stands before the first page belongs to none.
        let mut part = PRESENTATION;
        loop {
            let page = records.before(kind::SLIDE_PERSIST_ATOM);
            self.text_settings(part, page.clone());
            self.walk(part, Within::Text { outline: true }, page);
            let Some(next) = records.next() else {
                return;
            };
            part = next
                .u32(0)
                .and_then(|id| parts.get(&id))
                .map_or(PRESENTATION, String::as_str);
        }
    }

    /// Counts the transition of the slide `slide` when its effect is not known, and its sound.
    fn transition(&mut self, part: &str, slide: &Record<'_>) {
        let Some(info) = slide.child(kind::SLIDE_SHOW_SLIDE_INFO_ATOM) else {
            return;
        };
        let (direction, effect) = (info.u8(8).unwrap_or(0), info.u8(9).unwrap_or(0));
        if transition_effect(effect, direction).is_none() {
            self.unread.add(part, Left::Transition);
        }
        // `fSound` and `fStopSound`.
        if info.u16(10).unwrap_or(0) & 0x0110 != 0 {
            self.unread.add(part, Left::TransitionSound);
        }
    }

    /// Counts the transition of the main master `master`.
    fn master_transition(&mut self, master: &Record<'_>) {
        let effect = master
            .child(kind::SLIDE_SHOW_SLIDE_INFO_ATOM)
            .and_then(|info| Some((info.u8(8)?, info.u8(9)?)));
        if effect.is_some_and(|e| e != (0, 0)) {
            self.unread.add(PRESENTATION, Left::MasterTransition);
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
            other::EX_OBJ_STG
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
        kind::EX_OBJ_LIST | other::SOUND_COLLECTION => Pass,
        // The pages' texts, which are looked at with the pages.
        kind::SLIDE_LIST_WITH_TEXT => Pass,
        // The settings of the slides; instance 4 holds those of the notes and handouts.
        kind::HEADERS_FOOTERS if record.instance == 3 => Pass,
        kind::HEADERS_FOOTERS => Leave(Left::FooterSettings),
        kind::ENVIRONMENT => into(Within::Environment),
        kind::DRAWING_GROUP => into(Within::DrawingGroup),
        other::DOC_INFO_LIST => into(Within::DocInfo),
        // A container of the custom shows, each a container of its own.
        0x0410 => into(Within::Document),
        0x0411 => Leave(Left::CustomShow),
        0x0401 => Leave(Left::ShowSettings),
        0x0402 => Leave(Left::Bookmark),
        0x0406 => Leave(Left::MailEnvelope),
        0x0428 => Leave(Left::NewerCopy),
        0x1770 => Leave(Left::PrintSettings),
        k => Leave(Left::Record(k)),
    }
}

/// What becomes of a record of type `k` in the document's list of further settings.
fn doc_info_step<'r>(k: u16, record: &Record<'r>) -> Step<'r> {
    match k {
        // The views of slides, notes, the outline and the sorter.
        0x03FA | 0x0407 | 0x0408 | 0x0413 | 0x0414 => Step::Leave(Left::ViewSettings),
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
        0x0FA4 | 0x0FA5 | 0x0FA9 | 0x0FAB => Step::Leave(Left::TextDefaults),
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
        // The scheme of the page; the others are what its colours may be changed to.
        kind::COLOR_SCHEME_ATOM if record.instance == 1 => Pass,
        kind::COLOR_SCHEME_ATOM => Leave(Left::ColorSchemes),
        kind::CSTRING => Leave(Left::Names),
        0x3714 => Leave(Left::SlideLibrary),
        // The theme, the colour map, the layouts and the text styles as newer versions keep them.
        0x040E | 0x040F | 0x041C..=0x041F | 0x0420..=0x0427 => Leave(Left::NewerCopy),
        k => Leave(Left::Record(k)),
    }
}

/// What becomes of a record of type `k` in what PowerPoint 2000 to 2007 added to a presentation,
/// a page or a shape.
fn extension_step<'r>(k: u16, record: &Record<'r>) -> Step<'r> {
    use Step::{Into, Leave, Pass};
    match k {
        // The numbering of a shape's own paragraphs.
        kind::STYLE_TEXT_PROP_9_ATOM => Pass,
        0x0FAD | 0x0FB0 => Leave(Left::StyleNumbering),
        0x0FAE => Leave(Left::OutlineNumbering),
        0x07F8 => Into(Within::Extension, record.children()),
        0x07F9 => Leave(Left::PictureBullet),
        0x07D6 | 0x0FB1..=0x0FB6 | 0x36B3 => Leave(Left::TextExtras),
        other::KINSOKU => line_breaking(record),
        // A further setting of a link: its screen tip.
        0x0FE4 if record.child(kind::CSTRING).is_some() => Leave(Left::ScreenTip),
        0x0FE4 => Pass,
        other::EXT_TIME_NODE | other::BUILD_LIST => Into(Within::Timing, record.children()),
        0x2EE0 => Leave(Left::Comment),
        // Who wrote the comments, and the colour of each.
        0x2EE4 => Pass,
        0x2EE6 | 0x2EE7 | 0x2EEC..=0x2EF1 => Leave(Left::ReviewerChanges),
        0x2EEA => match record.u32(0) {
            Some(0) | None => Pass,
            Some(_) => Leave(Left::MasterSettings),
        },
        // When the slide was made, and a sum of its animations for older versions.
        0x2EEB | 0x2B00 | 0x2B01 => Pass,
        0x2B0B | 0x2B0D | 0x0424 | 0x0425 => Leave(Left::NewerCopy),
        0x040D | 0x36B1 => Leave(Left::ViewSettings),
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
