//! The newer copies beside a master ([MS-PPT] 2.11.9 to 2.11.12, 2.11.27): its theme, its colour
//! map and its slide layouts.
//!
//! PowerPoint 16.114 writes a slide layout in one of two ways. One whose shapes the older format
//! can take from the master stands beside the master, and the slides that follow it name it. One
//! with shapes of its own stands beside a master of its own, the layout merged with the master it
//! belongs to, which the slides follow.

use typecore_model::schema::a;
use typecore_ooxml::{Value, write_fragment};
use typeslides_model::read_part;
use typeslides_model::schema::p;

use super::Copies;
use crate::binary::record::{Record, kind};
use crate::binary::sheet::{Scheme, Shape};
use crate::binary::xml::{Rels, esc, rect_type};
use crate::binary::{DECL, NS};

/// A placeholder of a slide layout, as the slides that follow the layout take it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    /// The number of its shape, by which a slide's shape names it.
    pub id: u32,
    /// Its `p:ph`.
    pub element: String,
    pub index: Option<i64>,
    /// The placeholder type its rectangle is matched by ([`rect_type`]).
    pub rect_type: &'static str,
    /// Where it stands: by itself, else where the master's stands.
    pub rect: Option<[i64; 4]>,
}

/// The most placeholders of a slide layout a slide's are matched with, one by one.
pub(crate) const PLACES: usize = 256;

/// The newer copy of a slide layout.
#[derive(Debug, Clone)]
pub(crate) struct LayoutCopy {
    /// The number the slides name it by, beside its master's.
    pub instance: u16,
    layout: p::SlideLayout,
    rels: Rels,
}

/// The newer copy of a master's theme.
#[derive(Debug)]
pub(crate) struct ThemeCopy {
    pub xml: String,
    pub rels: Rels,
    /// The `p:clrMap` of the master.
    pub color_map: String,
}

/// The number of the master `page` was, or of the master it is merged with: a composite states it
/// by `kind::COMPOSITE_MASTER_ID`, the master itself by `kind::ORIGINAL_MASTER_ID`.
pub(crate) fn master_number(page: &Record<'_>, kind: u16) -> Option<u32> {
    page.child(kind)?.u32(0)
}

/// The slide layout the slide `page` names: the number of its master and the layout's own.
pub(crate) fn named_layout(page: &Record<'_>) -> Option<(u32, u16)> {
    let atom = page.child(kind::CONTENT_MASTER_ID)?;
    Some((atom.u32(0)?, atom.u16(4)?))
}

impl LayoutCopy {
    /// Whether it is a title slide's, which the settings of headers and footers may leave out.
    pub fn is_title(&self) -> bool {
        self.layout.type_ == Some(p::SlideLayoutType::Title)
    }

    fn shapes(&self) -> &[p::GroupShapeChoiceChoice] {
        self.layout
            .c_sld
            .as_ref()
            .and_then(|slide| slide.sp_tree.as_ref())
            .map_or(&[], |tree| &tree.choice)
    }

    /// The text styles of its placeholders of the text type `ty` ([MS-PPT] 2.13.33 `TextTypeEnum`):
    /// those of the titles (0) or of the bodies (1).
    pub fn list_styles(&self, ty: u16) -> impl Iterator<Item = &a::TextListStyle> {
        let placed = move |shape: &&p::GroupShapeChoiceChoice| {
            let placeholder = properties(shape).and_then(|(_, placeholder, _)| placeholder);
            placeholder.is_some_and(|placeholder| {
                let kind = placeholder.type_.as_ref().map(Value::format);
                match rect_type(kind.as_deref().unwrap_or("obj")) {
                    "title" | "ctrTitle" => ty == 0,
                    "subTitle" | "body" => ty == 1,
                    _ => false,
                }
            })
        };
        let shapes = self.shapes().iter().filter(placed).take(PLACES);
        shapes.filter_map(|shape| match shape {
            p::GroupShapeChoiceChoice::Sp(shape) => shape.tx_body.as_deref()?.lst_style.as_deref(),
            _ => None,
        })
    }

    /// The numbers its shapes hold.
    pub fn numbers(&self) -> Vec<u32> {
        self.shapes()
            .iter()
            .filter_map(|shape| u32::try_from(properties(shape)?.0.id?).ok())
            .collect()
    }

    /// Its placeholders, those that state no place at the master's of their type (`master`).
    pub fn places(&self, master: &[(&'static str, [i64; 4])]) -> Vec<Place> {
        self.shapes()
            .iter()
            .filter_map(|shape| {
                let (named, placeholder, place) = properties(shape)?;
                let placeholder = placeholder?;
                let kind = placeholder
                    .type_
                    .as_ref()
                    .map_or("obj".into(), Value::format);
                let rect_type = rect_type(&kind);
                let mut element = String::from("<p:ph");
                for (name, value) in [
                    ("type", placeholder.type_.as_ref().map(Value::format)),
                    ("orient", placeholder.orient.as_ref().map(Value::format)),
                    ("sz", placeholder.sz.as_ref().map(Value::format)),
                    ("idx", placeholder.idx.as_ref().map(Value::format)),
                ] {
                    if let Some(value) = value {
                        element.push_str(&format!(" {name}=\"{}\"", esc(&value)));
                    }
                }
                element.push_str("/>");
                Some(Place {
                    id: u32::try_from(named.id?).ok()?,
                    element,
                    index: placeholder.idx,
                    rect_type,
                    rect: match place {
                        Some(place) => rectangle(place),
                        None => master
                            .iter()
                            .find(|(of, _)| *of == rect_type)
                            .map(|(_, rect)| *rect),
                    },
                })
            })
            .take(PLACES)
            .collect()
    }

    /// The layout's part with the shapes only the older format holds: `before` stand before the
    /// copy's, `after` behind them. None when they cannot be read back.
    pub fn written(&self, before: &str, after: &str) -> Option<String> {
        let mut layout = self.layout.clone();
        let tree = layout.c_sld.as_mut()?.sp_tree.as_mut()?;
        let own = |shapes: &str| -> Option<Vec<p::GroupShapeChoiceChoice>> {
            if shapes.is_empty() {
                return Some(Vec::new());
            }
            let xml = format!(
                "<p:spTree {NS}><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree>"
            );
            let tree: p::GroupShape = read_part(xml.as_bytes()).ok()?;
            Some(tree.choice)
        };
        let mut shapes = own(before)?;
        shapes.append(&mut tree.choice);
        shapes.extend(own(after)?);
        tree.choice = shapes;
        Some(format!("{DECL}{}", write_fragment(&layout, "p:sldLayout")))
    }

    /// The relationships its shapes name, which its part's others are added to.
    pub fn rels(&self) -> Rels {
        self.rels.clone()
    }
}

/// The name, the placeholder and the place of a shape of a page.
fn properties(
    shape: &p::GroupShapeChoiceChoice,
) -> Option<(
    &a::NonVisualDrawingProps,
    Option<&p::Placeholder>,
    Option<&a::Transform2D>,
)> {
    use p::GroupShapeChoiceChoice::{CxnSp, GraphicFrame, GrpSp, Pic, Sp};
    let (named, applied, place) = match shape {
        Sp(shape) => {
            let own = shape.nv_sp_pr.as_ref()?;
            (&own.c_nv_pr, &own.nv_pr, place_of(shape.sp_pr.as_deref()))
        }
        Pic(picture) => {
            let own = picture.nv_pic_pr.as_ref()?;
            (&own.c_nv_pr, &own.nv_pr, place_of(picture.sp_pr.as_deref()))
        }
        CxnSp(connector) => {
            let own = connector.nv_cxn_sp_pr.as_ref()?;
            (
                &own.c_nv_pr,
                &own.nv_pr,
                place_of(connector.sp_pr.as_deref()),
            )
        }
        GraphicFrame(frame) => {
            let own = frame.nv_graphic_frame_pr.as_ref()?;
            (&own.c_nv_pr, &own.nv_pr, frame.xfrm.as_deref())
        }
        GrpSp(group) => {
            let own = group.nv_grp_sp_pr.as_ref()?;
            (&own.c_nv_pr, &own.nv_pr, None)
        }
        _ => return None,
    };
    Some((
        named.as_deref()?,
        applied.as_ref().and_then(|a| a.ph.as_deref()),
        place,
    ))
}

fn place_of(properties: Option<&a::ShapeProperties>) -> Option<&a::Transform2D> {
    properties?.xfrm.as_deref()
}

/// The rectangle a place states; none for a turned or mirrored one.
fn rectangle(place: &a::Transform2D) -> Option<[i64; 4]> {
    if place.rot.is_some_and(|turn| turn.0 != 0)
        || place.flip_h == Some(true)
        || place.flip_v == Some(true)
    {
        return None;
    }
    let (at, size) = (place.off.as_ref()?, place.ext.as_ref()?);
    Some([at.x?.0, at.y?.0, size.cx?.0, size.cy?.0])
}

/// The shapes of a composite master that are the layout's own: neither the master's, which name
/// the master's shape they were made of, nor the titles and texts, which the copy holds. Those
/// before the titles and texts, and those behind them.
pub(crate) fn own_shapes(composite: &[Shape]) -> (Vec<Shape>, Vec<Shape>) {
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let mut passed = false;
    for shape in composite {
        match shape.placeholder {
            Some(placeholder) if (1..=6).contains(&placeholder.kind) => passed = true,
            None if shape.follows.is_some() => {}
            _ if passed => after.push(shape.clone()),
            _ => before.push(shape.clone()),
        }
    }
    (before, after)
}

/// The date, footer and slide number of a master, the first of each, which a layout beside it
/// shows as they are.
pub(crate) fn footers(master: &[Shape]) -> Vec<Shape> {
    let mut footers: Vec<Shape> = Vec::new();
    let kind = |shape: &Shape| shape.placeholder.map(|placeholder| placeholder.kind);
    for shape in master {
        if matches!(kind(shape), Some(7..=9)) && !footers.iter().any(|f| kind(f) == kind(shape)) {
            footers.push(shape.clone());
        }
    }
    footers
}

impl Copies {
    /// The slide layouts the main master `page` holds copies of, by their number, and how many of
    /// them could not be read.
    pub fn layouts(&self, page: &Record<'_>) -> (Vec<LayoutCopy>, usize) {
        let mut unread = 0;
        let mut layouts: Vec<LayoutCopy> = Vec::new();
        for record in page
            .children()
            .filter(|r| r.kind == kind::CONTENT_MASTER_INFO)
        {
            let known = layouts.iter().any(|l| l.instance == record.instance);
            match (!known).then(|| self.layout(&record)).flatten() {
                Some(layout) => layouts.push(layout),
                None => unread += 1,
            }
        }
        (layouts, unread)
    }

    fn layout(&self, record: &Record<'_>) -> Option<LayoutCopy> {
        let opened = self.open(record.data)?;
        let (part, xml) = opened.main("/slideLayout")?;
        let mut rels = Rels::default();
        let xml = self.linked(
            &opened,
            &part,
            std::str::from_utf8(xml).ok()?.to_string(),
            &mut rels,
        )?;
        let layout: p::SlideLayout = read_part(xml.as_bytes()).ok()?;
        layout.c_sld.as_ref()?.sp_tree.as_ref()?;
        Some(LayoutCopy {
            instance: record.instance,
            layout,
            rels,
        })
    }

    /// The theme and the colour map the master `page` holds copies of, when the colours they give
    /// are those of `scheme`, the older description: a version that knows no themes changes the
    /// scheme alone.
    pub fn theme(&self, page: &Record<'_>, scheme: &Scheme) -> Option<ThemeCopy> {
        let map = page.child(kind::COLOR_MAPPING)?.data;
        self.read_as_xml("clrMap", map)?;
        let map: a::ColorMapping = read_part(map).ok()?;
        let opened = self.open(page.child(kind::THEME)?.data)?;
        let (part, xml) = opened.theme()?;
        let theme: a::OfficeStyleSheet = read_part(xml).ok()?;
        let colors = theme.theme_elements.as_ref()?.clr_scheme.as_ref()?;
        if older_scheme(colors, &map)? != *scheme {
            return None;
        }
        let mut rels = Rels::default();
        let xml = self.linked(
            &opened,
            &part,
            std::str::from_utf8(xml).ok()?.to_string(),
            &mut rels,
        )?;
        Some(ThemeCopy {
            xml,
            rels,
            color_map: write_fragment(&map, "p:clrMap"),
        })
    }

    /// The table styles the document holds a copy of, as their part.
    pub fn table_styles(&self, document: &Record<'_>) -> Option<Vec<u8>> {
        let opened = self.open(document.child(kind::TABLE_STYLES)?.data)?;
        let (_, xml) = opened.main("/tableStyles")?;
        read_part::<a::TableStyleList>(xml).ok()?;
        Some(xml.to_vec())
    }
}

/// The eight colours of the older format ([MS-PPT] 2.4.17 `SlideSchemeColorSchemeAtom`) by a
/// theme's colours and a master's colour map.
fn older_scheme(colors: &a::ColorScheme, map: &a::ColorMapping) -> Option<Scheme> {
    let color = |index: &Option<a::ColorSchemeIndex>| {
        use a::ColorSchemeIndex::{
            Accent1, Accent2, Accent3, Accent4, Accent5, Accent6, Dk1, Dk2, FolHlink, Hlink, Lt1,
            Lt2,
        };
        let color = match index.as_ref()? {
            Dk1 => &colors.dk1,
            Lt1 => &colors.lt1,
            Dk2 => &colors.dk2,
            Lt2 => &colors.lt2,
            Accent1 => &colors.accent1,
            Accent2 => &colors.accent2,
            Accent3 => &colors.accent3,
            Accent4 => &colors.accent4,
            Accent5 => &colors.accent5,
            Accent6 => &colors.accent6,
            Hlink => &colors.hlink,
            FolHlink => &colors.fol_hlink,
            a::ColorSchemeIndex::Unknown(_) => return None,
        };
        let hex = match color.as_ref()?.choice.as_ref()? {
            a::Color2ChoiceChoice::SrgbClr(color) => color.val.as_deref()?,
            a::Color2ChoiceChoice::SysClr(color) => color.last_clr.as_deref()?,
            _ => return None,
        };
        let value = u32::from_str_radix(hex, 16)
            .ok()
            .filter(|_| hex.len() == 6)?;
        let [_, red, green, blue] = value.to_be_bytes();
        Some([red, green, blue])
    };
    Some([
        color(&map.bg1)?,
        color(&map.tx1)?,
        color(&map.bg2)?,
        color(&map.tx2)?,
        color(&map.accent1)?,
        color(&map.accent2)?,
        color(&map.hlink)?,
        color(&map.fol_hlink)?,
    ])
}
