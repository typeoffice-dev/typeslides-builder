//! The slides, masters and notes of a binary presentation read into plain values: their shapes
//! with geometry, fill, line and text, their colour schemes, backgrounds and transitions.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;

use super::escher::{Props, ShapeRecord, prop};
use super::record::{Record, kind};
use super::text::{Text, read_auto_numbers, read_texts};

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
}

/// A shape read from a drawing.
#[derive(Debug, Clone)]
pub(crate) struct Shape {
    /// The shape identifier the drawing gives it (`OfficeArtFSP.spid`): the drawing's number
    /// times 1024 plus the shape's number in it.
    pub spid: u32,
    pub shape_type: u16,
    /// Left, top, width, height in EMU in the parent's coordinates.
    pub rect: [i64; 4],
    pub flip_h: bool,
    pub flip_v: bool,
    /// Degrees clockwise.
    pub rotation: f64,
    pub props: Props,
    /// The properties the shape states itself, without the drawing's defaults.
    pub own: Props,
    pub placeholder: Option<Placeholder>,
    pub text: Option<Arc<Text>>,
    pub hidden: bool,
    /// For a group: its children and its own coordinate space (left, top, width, height in EMU).
    pub children: Vec<Shape>,
    pub child_space: Option<[i64; 4]>,
    /// A click action on the shape: the `InteractiveInfoAtom` fields (action, jump, hyperlink
    /// identifier).
    pub click: Option<Interactive>,
    /// Hyperlinks on ranges of the text: character start, end and action.
    pub text_links: Vec<(usize, usize, Interactive)>,
}

/// An `InteractiveInfoAtom` ([MS-PPT]): what clicking does: the action (3 a jump, 4 a
/// hyperlink), the jump (1 next, 2 previous, 3 first, 4 last slide, 5 last viewed, 6 end of
/// show) and the `ExHyperlink` identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Interactive {
    pub action: u8,
    pub jump: u8,
    pub hyperlink: u32,
}

/// A slide, master or notes page.
#[derive(Debug, Clone, Default)]
pub(crate) struct Sheet {
    pub shapes: Vec<Shape>,
    pub scheme: Option<Scheme>,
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
    pub styles: Vec<(u16, super::text::MasterStyle)>,
    /// The header and footer settings the sheet states for itself.
    pub headers_footers: Option<HeadersFooters>,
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
    pub footer: bool,
    pub user_date: String,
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
                .map(|r| {
                    let units: Vec<u16> = r
                        .data
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|c| u16::from_le_bytes(*c))
                        .collect();
                    String::from_utf16_lossy(&units)
                })
                .unwrap_or_default()
        };
        Some(HeadersFooters {
            format: u8::try_from(atom.i16(0).unwrap_or(0).clamp(0, 12)).unwrap_or(0),
            date: flags & 0x01 != 0,
            today: flags & 0x02 != 0,
            slide_number: flags & 0x08 != 0,
            footer: flags & 0x20 != 0,
            user_date: text(0),
            footer_text: text(2),
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Transition {
    pub effect: u8,
    pub direction: u8,
    pub speed: u8,
    pub advance_ms: Option<i32>,
    pub manual: bool,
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
/// (what an `OutlineTextRefAtom` indexes) and `defaults` the drawing group's default
/// properties.
pub(crate) fn read_sheet(
    container: &Record<'_>,
    outline: &[Arc<Text>],
    defaults: &Arc<Props>,
) -> Sheet {
    let outline = Outline::new(outline);
    let outline = &outline;
    let mut sheet = Sheet {
        follow_master_objects: true,
        follow_master_scheme: true,
        follow_master_background: true,
        ..Sheet::default()
    };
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
        .and_then(|r| {
            let mut s = [[0u8; 3]; 8];
            for (i, c) in s.iter_mut().enumerate() {
                let d = r.data.get(i * 4..i * 4 + 3)?;
                *c = [d[0], d[1], d[2]];
            }
            Some(s)
        });
    if let Some(info) = container.child(kind::SLIDE_SHOW_SLIDE_INFO_ATOM) {
        let flags = info.u16(10).unwrap_or(0);
        sheet.hidden = flags & 0x4 != 0;
        sheet.transition = Some(Transition {
            effect: info.u8(9).unwrap_or(0),
            direction: info.u8(8).unwrap_or(0),
            speed: info.u8(12).unwrap_or(1),
            advance_ms: (flags & 0x400 != 0).then(|| info.i32(0).unwrap_or(0)),
            manual: flags & 0x1 != 0,
        });
    }
    sheet.styles = container
        .children()
        .filter(|r| r.kind == kind::TX_MASTER_STYLE_ATOM)
        .map(|r| (r.instance, super::text::read_master_style(&r)))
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
        sheet.background = Some(Props::over(defaults, &bg.props));
    }
    if let Some(group) = dg.child(kind::SPGR_CONTAINER) {
        sheet.shapes = read_group_children(&group, outline, defaults, None, 0);
    }
    sheet
}

/// Groups nested deeper than this are not read: the reader's bound, which keeps the shape tree
/// and the XML written from it within the thread's stack.
const MAX_GROUP_DEPTH: usize = 64;

/// The shapes a group container holds after its own shape container. `space` is the group's
/// coordinate space, for children placed by child anchors; `depth` is the group's nesting.
fn read_group_children(
    group: &Record<'_>,
    outline: &Outline<'_>,
    defaults: &Arc<Props>,
    space: Option<[i32; 4]>,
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
                    && let Some(shape) = read_shape(&s, outline, defaults, space, Vec::new(), None)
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
                let inner = own.group_space;
                let children = read_group_children(&r, outline, defaults, inner, depth + 1);
                if let Some(shape) =
                    read_shape(&own, outline, defaults, space, children, inner.map(to_box))
                {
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
    defaults: &Arc<Props>,
    space: Option<[i32; 4]>,
    children: Vec<Shape>,
    child_space: Option<[i64; 4]>,
) -> Option<Shape> {
    let props = Props::over(defaults, &s.props);
    let rotation = s
        .props
        .get(prop::ROTATION)
        .map(|v| f64::from(v as i32) / 65536.0)
        .unwrap_or(0.0);
    let rect = match (s.child_anchor, s.anchor) {
        (Some(c), _) if space.is_some() => to_box(c),
        (_, Some([top, left, right, bottom])) => to_box([left, top, right, bottom]),
        (Some(c), None) => to_box(c),
        (None, None) => return None,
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
    let mut click = None;
    if let Some(data) = &s.client_data {
        if let Some(p) = data.find(kind::PLACEHOLDER_ATOM) {
            placeholder = Some(Placeholder {
                kind: p.u8(4).unwrap_or(0),
                position: p.i32(0).unwrap_or(-1),
            });
        }
        click = data
            .children()
            .filter(|r| r.kind == kind::INTERACTIVE_INFO && r.instance == 0)
            .find_map(|r| r.child(kind::INTERACTIVE_INFO_ATOM))
            .and_then(interactive);
    }
    let mut text = None;
    let mut text_links = Vec::new();
    if let Some(tb) = &s.client_textbox {
        if let Some(r) = tb.child(kind::OUTLINE_TEXT_REF_ATOM) {
            text = r.u32(0).and_then(|i| outline.take(i));
        } else {
            text = read_texts(tb.children()).into_iter().next().map(Arc::new);
        }
        let mut pending: Option<Interactive> = None;
        for r in tb.children() {
            match r.kind {
                kind::INTERACTIVE_INFO => {
                    pending = r.child(kind::INTERACTIVE_INFO_ATOM).and_then(interactive);
                }
                // TextInteractiveInfoAtom: the range the preceding action applies to.
                0x0FDF => {
                    if let (Some(link), Some(start), Some(end)) =
                        (pending.take(), r.u32(0), r.u32(4))
                    {
                        text_links.push((start as usize, end as usize, link));
                    }
                }
                _ => {}
            }
        }
    }
    // The automatic numbering the PowerPoint 2000 tag of the shape's client data states: each
    // paragraph run takes the entry its first character's run names.
    if let (Some(t), Some(data)) = (text.as_mut(), &s.client_data) {
        let numbers = data
            .children()
            .filter(|r| r.kind == kind::PROG_TAGS)
            .flat_map(|r| r.children())
            .filter(|r| r.kind == kind::PROG_BINARY_TAG)
            .find(|r| {
                r.child(kind::CSTRING).is_some_and(|name| {
                    let units: Vec<u16> = name
                        .data
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|c| u16::from_le_bytes(*c))
                        .collect();
                    String::from_utf16_lossy(&units) == "___PPT9"
                })
            })
            .and_then(|r| r.child(kind::BINARY_TAG_DATA_BLOB))
            .and_then(|r| r.held().find(|r| r.kind == kind::STYLE_TEXT_PROP_9_ATOM))
            .map(|r| read_auto_numbers(r.data))
            .unwrap_or_default();
        // The text is shared with the outline: the shape numbers a copy of its own, the one
        // case a shared text is copied.
        if !numbers.is_empty() {
            let t = Arc::make_mut(t);
            let mut start = 0usize;
            let mut char_runs = t.runs.iter().scan(0usize, |end, r| {
                *end = end.saturating_add(r.count);
                Some((*end, r.props.pp9rt))
            });
            let mut current = char_runs.next();
            for run in &mut t.paras {
                while current.is_some_and(|(end, _)| end <= start) {
                    current = char_runs.next();
                }
                let entry = current.and_then(|(_, rt)| rt).unwrap_or(0);
                if let Some(number) = numbers.get(usize::from(entry)).copied().flatten() {
                    run.props.auto_number = Some(number);
                }
                start = start.saturating_add(run.count);
            }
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
        props,
        own: s.props.clone(),
        placeholder: placeholder.filter(|p| p.kind != 0),
        text,
        hidden,
        children,
        child_space,
        click,
        text_links,
    })
}

fn interactive(r: Record<'_>) -> Option<Interactive> {
    Some(Interactive {
        action: r.u8(8)?,
        jump: r.u8(10)?,
        hyperlink: r.u32(4)?,
    })
}
