//! The slides, masters and notes of a binary presentation read into plain values: their shapes
//! with geometry, fill, line and text, their colour schemes, backgrounds and transitions.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use super::FooterPlace;
use super::escher::{Props, ShapeRecord, prop};
use super::further::Further;
use super::links::{Interactive, TextLinks};
use super::older_timing::Animation;
use super::record::{Record, kind};
use super::tags::{self, Named};
use super::text::{LAST_TEXT_TYPE, MasterStyle, Text, read_master_style, read_texts};
use super::theme::{self, Design};
use super::transition::Transition;
use super::xml::esc;

/// EMU per master unit: a master unit is 1/576 inch.
pub(crate) const EMU_PER_MASTER: f64 = 914_400.0 / 576.0;

/// A colour scheme: background, text and lines, shadows, title text, fills, accent, accent and
/// hyperlink, accent and followed hyperlink.
pub(crate) type Scheme = [[u8; 3]; 8];

/// A placeholder ([MS-PPT] `PlaceholderEnum`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placeholder {
    pub kind: u8,
    pub position: i32,
    /// The size it is meant to have ([MS-PPT] `PlaceholderSize`): of the master's text, half of it
    /// or a quarter.
    pub size: u8,
}

/// A shape read from a drawing.
#[derive(Debug, Clone, Default)]
pub(crate) struct Shape {
    /// The shape identifier the drawing gives it (`OfficeArtFSP.spid`): the drawing's number
    /// times 1024 plus the shape's number in it.
    pub spid: u32,
    pub shape_type: u16,
    /// Left, top, width, height: in EMU, for a shape of a group in the units of the group's space.
    pub rect: [i64; 4],
    pub flip_h: bool,
    pub flip_v: bool,
    /// Degrees clockwise.
    pub rotation: f64,
    pub props: Props,
    pub placeholder: Option<Placeholder>,
    pub text: Option<Arc<Text>>,
    pub hidden: bool,
    /// For a group: its children and its own coordinate space (left, top, width, height).
    pub children: Vec<Shape>,
    pub child_space: Option<[i64; 4]>,
    /// What a click on the shape does, and what the pointer over it does.
    pub click: Option<Interactive>,
    pub pointed: Option<Interactive>,
    /// The number of the external object the shape shows.
    pub object: Option<u32>,
    /// The number of the shape this one follows, by a newer version: of a slide's placeholder the
    /// slide layout's, of a shape of a layout merged with its master the master's.
    pub follows: Option<u32>,
    /// For a connector: the shape its start is attached to and the one its end is, each with the
    /// number of the connection site.
    pub attached: [Option<(u32, u32)>; 2],
    /// The animation the shape states the way versions before PowerPoint 2002 do.
    pub animation: Option<Animation>,
    /// The tags programs put on the shape.
    pub tags: Named,
}

/// A slide, master or notes page.
#[derive(Debug, Clone, Default)]
pub(crate) struct Sheet {
    /// The tags programs put on the page.
    pub tags: Named,
    pub shapes: Vec<Shape>,
    pub scheme: Option<Scheme>,
    /// The name a person or a macro gave the page.
    pub name: Option<String>,
    /// The name and the further colour schemes of a main master.
    pub design: Design,
    pub background: Option<Props>,
    /// `SlideAtom` fields: layout geometry, master identifier, notes identifier, flags.
    pub geom: i32,
    pub master_id: u32,
    pub notes_id: u32,
    pub follow_master_objects: bool,
    pub follow_master_scheme: bool,
    pub follow_master_background: bool,
    /// `SlideShowSlideInfoAtom` fields.
    pub transition: Option<Transition>,
    pub hidden: bool,
    /// The master text styles a main master states, by text type.
    pub styles: Vec<(u16, MasterStyle)>,
    /// The header and footer settings the sheet states for itself.
    pub headers_footers: Option<HeadersFooters>,
    /// Which headers and footers the pages of a master show, as PowerPoint 2007 and later versions
    /// state it ([MS-PPT] 2.11.15 `RoundTripHeaderFooterDefaults12Atom`).
    pub shown: Option<u8>,
}

impl Sheet {
    /// The `p:hf` of a master whose pages show those of `places` that are set to, which names what
    /// does not show; none where nothing does (PowerPoint 16.114's conversion of POI's
    /// headers_footers.ppt). A master PowerPoint 2007 or a later version saved states them itself;
    /// for another its own settings do, or `document`, those of the presentation.
    pub fn shown_xml(&self, document: Option<&HeadersFooters>, places: &[FooterPlace]) -> String {
        let settings = self.headers_footers.as_ref().or(document);
        let shown = |ty: &str| {
            let bit = match ty {
                "dt" => 1,
                "ftr" => 2,
                "hdr" => 4,
                _ => 8,
            };
            places.iter().any(|(own, ..)| *own == ty)
                && self.shown.map_or_else(
                    || settings.is_some_and(|settings| settings.shows(ty)),
                    |shown| shown & bit != 0,
                )
        };
        let left_out: Vec<&str> = (["sldNum", "hdr", "ftr", "dt"].into_iter())
            .filter(|ty| !shown(ty))
            .collect();
        if left_out.len() == 4 {
            return String::new();
        }
        let left_out: String = left_out.iter().map(|ty| format!(" {ty}=\"0\"")).collect();
        format!("<p:hf{left_out}/>")
    }

    /// The attribute of `p:cSld` that names the page.
    pub fn name_attribute(&self) -> String {
        match self.name.as_deref() {
            None | Some("") => String::new(),
            Some(name) => format!(" name=\"{}\"", esc(name)),
        }
    }
}

/// A `HeadersFootersContainer` ([MS-PPT] 2.4.15.1): which of the date, the slide number and
/// the footer show, the date's form, and the texts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct HeadersFooters {
    /// `formatId`: the date form, a `datetime` field index.
    pub format: u8,
    pub date: bool,
    /// The date is today's (a field) rather than the user's text.
    pub today: bool,
    pub slide_number: bool,
    pub header: bool,
    pub footer: bool,
    pub user_date: String,
    pub header_text: String,
    pub footer_text: String,
}

impl HeadersFooters {
    /// The settings `container` states.
    pub fn read(container: &Record<'_>) -> Option<HeadersFooters> {
        let atom = container.child(kind::HEADERS_FOOTERS_ATOM)?;
        let flags = atom.u16(2).unwrap_or(0);
        let text = |instance: u16| {
            container
                .children()
                .find(|r| r.kind == kind::CSTRING && r.instance == instance)
                .map(|r| r.string())
                .unwrap_or_default()
        };
        Some(HeadersFooters {
            format: u8::try_from(atom.i16(0).unwrap_or(0).clamp(0, 12)).unwrap_or(0),
            date: flags & 0x01 != 0,
            today: flags & 0x02 != 0,
            slide_number: flags & 0x08 != 0,
            header: flags & 0x10 != 0,
            footer: flags & 0x20 != 0,
            user_date: text(0),
            header_text: text(1),
            footer_text: text(2),
        })
    }

    /// Whether the placeholder of type `ty` shows: a date with neither today's date nor a text of
    /// the user's does not, and neither does a header or a footer without a text (PowerPoint
    /// 16.114's conversion of POI's slide_master.ppt).
    pub fn shows(&self, ty: &str) -> bool {
        match ty {
            "sldNum" => self.slide_number,
            "hdr" => self.header && !self.header_text.is_empty(),
            "ftr" => self.footer && !self.footer_text.is_empty(),
            "dt" => self.date && (self.today || !self.user_date.is_empty()),
            _ => false,
        }
    }

    /// The text of the placeholder of type `ty`, a header or a footer.
    pub fn text(&self, ty: &str) -> &str {
        match ty {
            "hdr" => &self.header_text,
            _ => &self.footer_text,
        }
    }
}

/// The texts the slide list holds for a sheet, each handed to one shape: an
/// `OutlineTextRefAtom` that names a text another shape took holds no text, so a text is
/// written once however many shapes name it.
pub(crate) struct Outline<'a> {
    texts: &'a [Arc<Text>],
    taken: RefCell<BTreeSet<u32>>,
}

impl<'a> Outline<'a> {
    pub(crate) fn new(texts: &'a [Arc<Text>]) -> Self {
        Outline {
            texts,
            taken: RefCell::default(),
        }
    }

    /// The text `index` names, shared; `None` past the texts and for a text already taken.
    fn take(&self, index: u32) -> Option<Arc<Text>> {
        let text = self.texts.get(index as usize)?;
        self.taken
            .borrow_mut()
            .insert(index)
            .then(|| Arc::clone(text))
    }
}

/// Reads the sheet container `container`, with `outline` the texts the slide list holds for it
/// (what an `OutlineTextRefAtom` indexes).
pub(crate) fn read_sheet(container: &Record<'_>, outline: &[Arc<Text>]) -> Sheet {
    let outline = Outline::new(outline);
    let outline = &outline;
    let mut sheet = Sheet {
        follow_master_objects: true,
        follow_master_scheme: true,
        follow_master_background: true,
        ..Sheet::default()
    };
    sheet.tags = tags::read(container);
    sheet.shown = program_tag(container, "___PPT12")
        .and_then(|tag| tag.held().find(|r| r.kind == kind::HEADER_FOOTER_DEFAULTS))
        .and_then(|r| r.u8(0));
    sheet.headers_footers = container
        .child(kind::HEADERS_FOOTERS)
        .and_then(|c| HeadersFooters::read(&c));
    if let Some(atom) = container
        .child(kind::SLIDE_ATOM)
        .or_else(|| container.child(kind::NOTES_ATOM))
    {
        if atom.kind == kind::SLIDE_ATOM {
            sheet.geom = atom.i32(0).unwrap_or(0);
            sheet.master_id = atom.u32(12).unwrap_or(0);
            sheet.notes_id = atom.u32(16).unwrap_or(0);
            let flags = atom.u16(20).unwrap_or(0x7);
            sheet.follow_master_objects = flags & 0x1 != 0;
            sheet.follow_master_scheme = flags & 0x2 != 0;
            sheet.follow_master_background = flags & 0x4 != 0;
        } else {
            sheet.master_id = atom.u32(0).unwrap_or(0);
            let flags = atom.u16(4).unwrap_or(0x7);
            sheet.follow_master_objects = flags & 0x1 != 0;
            sheet.follow_master_scheme = flags & 0x2 != 0;
            sheet.follow_master_background = flags & 0x4 != 0;
        }
    }
    sheet.scheme = container
        .children()
        .find(|r| r.kind == kind::COLOR_SCHEME_ATOM && r.instance == 1)
        .and_then(|r| theme::scheme(&r));
    sheet.design = Design::read(container);
    sheet.name = container
        .children()
        .find(|r| r.kind == kind::CSTRING && r.instance == 3)
        .map(|r| r.string());
    if let Some(info) = container.child(kind::SLIDE_SHOW_SLIDE_INFO_ATOM) {
        let flags = info.u16(10).unwrap_or(0);
        sheet.hidden = flags & 0x4 != 0;
        sheet.transition = Some(Transition::read(&info));
    }
    sheet.styles = container
        .children()
        .filter(|r| r.kind == kind::TX_MASTER_STYLE_ATOM && r.instance <= LAST_TEXT_TYPE)
        .map(|r| (r.instance, read_master_style(&r)))
        .collect();
    let Some(dg) = container
        .child(kind::DRAWING)
        .and_then(|d| d.child(kind::DG_CONTAINER))
    else {
        return sheet;
    };
    if let Some(bg) = dg
        .children()
        .filter(|r| r.kind == kind::SP_CONTAINER)
        .filter_map(|r| ShapeRecord::read(&r))
        .find(|s| s.background)
    {
        sheet.background = Some(bg.props);
    }
    if let Some(group) = dg.child(kind::SPGR_CONTAINER) {
        sheet.shapes = read_group_children(&group, outline, None, 0);
    }
    if let Some(rules) = dg.child(kind::SOLVER_CONTAINER) {
        attach(&mut sheet.shapes, &attachments(&rules));
    }
    sheet
}

/// What the connector rules of a drawing ([MS-ODRAW] 2.2.36 `OfficeArtFConnectorRule`) attach each
/// connector to, by the number of the connector.
fn attachments(rules: &Record<'_>) -> HashMap<u32, [Option<(u32, u32)>; 2]> {
    /// The site of an end that is attached to no shape.
    const NO_SITE: u32 = 0xFFFF_FFFF;
    rules
        .children()
        .filter(|r| r.kind == kind::CONNECTOR_RULE)
        .filter_map(|r| {
            let end = |shape: usize, site: usize| {
                let (shape, site) = (r.u32(shape)?, r.u32(site)?);
                (shape != 0 && site != NO_SITE).then_some((shape, site))
            };
            Some((r.u32(12)?, [end(4, 16), end(8, 20)]))
        })
        .collect()
}

fn attach(shapes: &mut [Shape], attached: &HashMap<u32, [Option<(u32, u32)>; 2]>) {
    for shape in shapes {
        if let Some(ends) = attached.get(&shape.spid) {
            shape.attached = *ends;
        }
        attach(&mut shape.children, attached);
    }
}

/// Groups nested deeper than this are not read: the reader's bound, which keeps the shape tree
/// and the XML written from it within the thread's stack.
pub(crate) const MAX_GROUP_DEPTH: usize = 64;

/// How the coordinates of a group's children are taken.
#[derive(Debug, Clone, Copy)]
enum Units {
    /// As they stand, in the units of the group's own space, as PowerPoint 16.114 writes them.
    Own,
    /// As units of the slide, in EMU: a table's, whose rows are rounded in them.
    Slide,
}

impl Units {
    /// Left, top, right, bottom to left, top, width, height.
    fn to_box(self, edges: [i32; 4]) -> [i64; 4] {
        let [l, t, r, b] = edges.map(i64::from);
        match self {
            Units::Own => [l, t, r - l, b - t],
            Units::Slide => to_box(edges),
        }
    }
}

/// The shapes a group container holds after its own shape container. `units` are those of the
/// group's space, for children placed by child anchors; `depth` is the group's nesting.
fn read_group_children(
    group: &Record<'_>,
    outline: &Outline<'_>,
    units: Option<Units>,
    depth: usize,
) -> Vec<Shape> {
    let mut shapes = Vec::new();
    for (i, r) in group.children().enumerate() {
        if i == 0 && r.kind == kind::SP_CONTAINER {
            continue;
        }
        match r.kind {
            kind::SP_CONTAINER => {
                if let Some(s) = ShapeRecord::read(&r).filter(|s| !s.deleted && !s.patriarch)
                    && let Some(shape) = read_shape(&s, outline, units, Vec::new(), None)
                {
                    shapes.push(shape);
                }
            }
            kind::SPGR_CONTAINER if depth < MAX_GROUP_DEPTH => {
                let Some(own) = r
                    .child(kind::SP_CONTAINER)
                    .and_then(|c| ShapeRecord::read(&c))
                else {
                    continue;
                };
                let inner = match own.props.get(prop::TABLE) {
                    Some(_) => Units::Slide,
                    None => Units::Own,
                };
                let space = own.group_space;
                let children = read_group_children(&r, outline, space.map(|_| inner), depth + 1);
                let space = space.map(|edges| inner.to_box(edges));
                if let Some(shape) = read_shape(&own, outline, units, children, space) {
                    shapes.push(shape);
                }
            }
            _ => {}
        }
    }
    shapes
}

/// Left, top, right, bottom to left, top, width, height in EMU.
fn to_box([l, t, r, b]: [i32; 4]) -> [i64; 4] {
    let e = |v: i32| (f64::from(v) * EMU_PER_MASTER).round() as i64;
    [e(l), e(t), e(r) - e(l), e(b) - e(t)]
}

fn read_shape(
    s: &ShapeRecord<'_>,
    outline: &Outline<'_>,
    units: Option<Units>,
    children: Vec<Shape>,
    child_space: Option<[i64; 4]>,
) -> Option<Shape> {
    let props = &s.props;
    let rotation = s
        .props
        .get(prop::ROTATION)
        .map(|v| f64::from(v as i32) / 65536.0)
        .unwrap_or(0.0);
    let rect = match (s.child_anchor, units, s.anchor) {
        (Some(c), Some(units), _) => units.to_box(c),
        (_, _, Some([top, left, right, bottom])) => to_box([left, top, right, bottom]),
        (Some(c), None, None) => to_box(c),
        (None, _, None) => return None,
    };
    // A shape turned by 45 to 135 degrees (or 225 to 315) is anchored by its turned bounds;
    // its own rectangle has the same centre with width and height exchanged.
    let turned = rotation.rem_euclid(360.0);
    let rect = if (45.0..135.0).contains(&turned) || (225.0..315.0).contains(&turned) {
        let [x, y, w, h] = rect;
        [x + (w - h) / 2, y + (h - w) / 2, h, w]
    } else {
        rect
    };
    let mut placeholder = None;
    let (mut click, mut pointed) = (None, None);
    let mut object = None;
    let mut animation = None;
    let mut follows = None;
    let mut tags = Named::new();
    if let Some(data) = &s.client_data {
        tags = tags::read(data);
        animation = (data.child(kind::ANIMATION_INFO)).and_then(|info| Animation::read(&info));
        object = data.child(kind::EX_OBJ_REF_ATOM).and_then(|r| r.u32(0));
        if let Some(p) = data.find(kind::PLACEHOLDER_ATOM) {
            placeholder = Some(Placeholder {
                kind: p.u8(4).unwrap_or(0),
                position: p.i32(0).unwrap_or(-1),
                size: p.u8(5).unwrap_or(0),
            });
        }
        // A newer version keeps a placeholder the older format has no kind for as a shape without
        // one, or as one of another kind.
        if let Some(kind) = [kind::HEADER_FOOTER_PLACEHOLDER, kind::NEW_PLACEHOLDER_ID]
            .into_iter()
            .find_map(|kind| data.child(kind)?.u8(0))
        {
            let (position, size) = placeholder.map_or((-1, 0), |p| (p.position, p.size));
            placeholder = Some(Placeholder {
                kind,
                position,
                size,
            });
        }
        follows = data.child(kind::SHAPE_ID).and_then(|r| r.u32(0));
        let action = |pointed: bool| {
            data.children()
                .filter(|r| r.kind == kind::INTERACTIVE_INFO && (r.instance != 0) == pointed)
                .find_map(|r| Interactive::read(&r))
        };
        (click, pointed) = (action(false), action(true));
    }
    let mut text = None;
    if let Some(tb) = &s.client_textbox {
        if let Some(r) = tb.child(kind::OUTLINE_TEXT_REF_ATOM) {
            text = r.u32(0).and_then(|i| outline.take(i));
            // The links of such a text stand with it in the outline; one that has some here too
            // is copied, as a text with numbering below is.
            let mut links = TextLinks::default();
            let own: Vec<_> = tb.children().filter_map(|r| links.take(&r)).collect();
            if let Some(t) = text.as_mut().filter(|_| !own.is_empty()) {
                Arc::make_mut(t).links.extend(own);
            }
        } else {
            text = read_texts(tb.children()).into_iter().next().map(Arc::new);
        }
    }
    if let (Some(text), Some(data)) = (text.as_mut(), &s.client_data) {
        let further = Further::of_shape(data);
        // The text is shared with the outline: the shape changes a copy of its own, the one case a
        // shared text is copied.
        if !further.is_empty() {
            further.add_to(Arc::make_mut(text));
        }
    }
    let hidden = props.flag(prop::GROUP_BOOLEANS, 1).unwrap_or(false);
    Some(Shape {
        spid: s.id,
        shape_type: s.shape_type,
        rect,
        flip_h: s.flip_h,
        flip_v: s.flip_v,
        rotation,
        props: s.props.clone(),
        placeholder: placeholder.filter(|p| p.kind != 0),
        text,
        hidden,
        children,
        child_space,
        click,
        pointed,
        object,
        follows,
        attached: [None; 2],
        animation,
        tags,
    })
}

/// The name of the program tag `tag`; `___PPT9` to `___PPT12` are those PowerPoint 2000 to 2007
/// put on a presentation, a page or a shape.
pub(crate) fn tag_name(tag: &Record<'_>) -> Option<String> {
    tag.child(kind::CSTRING).map(|name| name.string())
}

/// What the program tag `name` of `holder`, a page, a shape's client data or the document's list
/// of further settings, holds.
pub(crate) fn program_tag<'a>(holder: &Record<'a>, name: &str) -> Option<Record<'a>> {
    holder
        .children()
        .filter(|r| r.kind == kind::PROG_TAGS)
        .flat_map(|r| r.children())
        .filter(|r| r.kind == kind::PROG_BINARY_TAG)
        .find(|r| tag_name(r).is_some_and(|n| n == name))
        .and_then(|r| r.child(kind::BINARY_TAG_DATA_BLOB))
}

#[cfg(test)]
mod tests;
