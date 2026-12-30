//! Binary presentations (`.ppt`, `.pps`, `.pot`, [MS-PPT]) read into the package PowerPoint
//! would save them as.
//!
//! A binary presentation is a compound file whose `PowerPoint Document` stream holds the
//! presentation's records. Reading follows the newest user edit to the document container, then
//! writes each main master as a slide master with its theme and text styles, each slide with the
//! layout its master and layout geometry give, each notes page as a notes slide, and each picture
//! of the blip store as a media part. The parts are then read as any package's parts are, so the
//! deck that comes out is the model's own; writing it gives a `.pptx`.

mod body;
mod bullets;
mod comments;
mod crypt;
mod document;
mod embedded_fonts;
mod escher;
mod font;
mod further;
mod held;
#[cfg(test)]
mod hostile_tests;
mod language;
mod levels;
#[cfg(test)]
mod limit_tests;
mod links;
mod locks;
mod look;
mod media;
mod newer;
mod objects;
mod older_timing;
mod preset;
mod properties;
mod record;
mod shade;
mod sheet;
mod shows;
mod sounds;
mod table;
mod tags;
#[cfg(test)]
mod test_records;
mod text;
mod theme;
mod timing;
mod transition;
mod unread;
mod views;
mod written;
mod xml;

use std::cell::{Cell, RefCell};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::mem;
use std::rc::Rc;
use std::sync::Arc;

use crate::ids::ShapeNumbers;
use crate::layout_table::{
    FOOTERS, LayoutText, Placeholder, StandardLayout, at, slide_side, styled, unbulleted,
};
use body::{Kerned, style_levels};
use bullets::Bullets;
use comments::{Authors, comments_xml};
use document::{Pages, Streams};
use embedded_fonts::EmbeddedFonts;
use escher::{Props, blip_store, prop};
use font::Fonts;
use further::OutlineTexts;
use further::styles::FurtherStyles;
use held::Held;
pub(crate) use held::most_loaded;
use language::Language;
use levels::{Deeper, further_levels};
use links::Hyperlinks;
use locks::black_and_white;
use look::fill_xml;
use media::Media;
use newer::Copies;
use newer::pages::{
    LayoutCopy, PLACES, Place, ThemeCopy, footers, master_number, named_layout, own_shapes,
};
use newer::styles::StyleLooks;
use objects::Objects;
use properties::Properties;
use record::{Record, kind};
use shade::Tone;
use sheet::{HeadersFooters, Scheme, Shape, Sheet, program_tag, read_sheet};
use shows::{NamedShows, settings_xml};
use sounds::Sounds;
use tags::Tags;
use text::{Defaults, LAST_TEXT_TYPE, MasterStyle, Styles, Text, read_texts};
use theme::{Design, color_map, theme_xml};
use timing::page_timing;
use unread::{Left, PRESENTATION, Unread};
use views::{print_xml, views_xml};
use written::{Parts, Written};
use xml::{Colors, Context, Rels, esc, footer_places, shape_numbers, write_shapes};

use crate::PptxError;
use crate::assemble::content_type;
use typecore_package::Finding;
use typecore_package::limits::ReadLimits;

pub(crate) use document::is_binary_presentation;

const NS: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
const DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
const CT: &str = "application/vnd.openxmlformats-officedocument.";

/// The scheme of a sheet that states none: PowerPoint's default colours.
const DEFAULT_SCHEME: Scheme = [
    [0xFF, 0xFF, 0xFF],
    [0x00, 0x00, 0x00],
    [0x80, 0x80, 0x80],
    [0x00, 0x00, 0x00],
    [0x00, 0xCC, 0x99],
    [0x33, 0x33, 0xCC],
    [0xCC, 0xCC, 0xFF],
    [0xB2, 0xB2, 0xB2],
];

/// The slide list of one kind ([MS-PPT] `SlideListWithTextContainer`): each sheet's persist
/// identifier, slide identifier and the texts its outline holds.
struct ListEntry {
    persist: u32,
    slide_id: u32,
    texts: Vec<Arc<Text>>,
}

/// The list of kind `instance` in `doc`: 0 the slides, 1 the masters, 2 the notes pages, its texts
/// with what `further` states for them. A page listed again is counted in `unread`.
fn slide_list(
    doc: &Record<'_>,
    instance: u16,
    further: &OutlineTexts,
    streams: &Streams,
    pages: &Pages<'_>,
    unread: &mut Unread,
) -> Result<Vec<ListEntry>, PptxError> {
    let Some(list) = doc
        .children()
        .find(|r| r.kind == kind::SLIDE_LIST_WITH_TEXT && r.instance == instance)
    else {
        return Ok(Vec::new());
    };
    pages.texts(&list)?;
    let mut entries: Vec<(ListEntry, Vec<Record<'_>>)> = Vec::new();
    // A sheet is persisted once: a list that names it again, by the same persist identifier or by
    // another one for the same place in the stream, is damaged, and writing the sheet again for
    // each mention would make the output grow with the product of the list and the sheet. The
    // records after a repeated entry belong to it and are dropped.
    let mut seen = BTreeSet::new();
    let mut repeated = false;
    for r in list.children() {
        if r.kind == kind::SLIDE_PERSIST_ATOM {
            let persist = r.u32(0).unwrap_or(0);
            repeated = !seen.insert(streams.offset(persist).ok_or(persist));
            if repeated {
                unread.add(PRESENTATION, Left::RepeatedSlide);
                continue;
            }
            entries.push((
                ListEntry {
                    persist,
                    slide_id: r.u32(12).unwrap_or(0),
                    texts: Vec::new(),
                },
                Vec::new(),
            ));
        } else if !repeated && let Some((_, records)) = entries.last_mut() {
            records.push(r);
        }
    }
    Ok(entries
        .into_iter()
        .map(|(mut e, records)| {
            let mut texts = read_texts(records.into_iter());
            further.add_to(e.slide_id, &mut texts);
            e.texts = texts.into_iter().map(Arc::new).collect();
            e
        })
        .collect())
}

/// A main master read, with the theme number and title master it is written with.
struct Master {
    slide_id: u32,
    sheet: Sheet,
    scheme: Scheme,
    styles: Styles,
    number: usize,
    /// The title master whose shapes the master's title layout takes.
    title: Option<Sheet>,
    /// What the pages that follow it take from its placeholders.
    given: Given,
    /// The number it states for the pages that name it, by a newer version.
    original: Option<u32>,
    /// The slide layouts it is written with, and how many the masters before it have.
    layouts: Vec<Layout>,
    layouts_before: usize,
}

/// What the pages that follow a master take from its placeholders, the first of each type.
#[derive(Default)]
struct Given {
    /// The rectangles.
    rects: Rects,
    /// Those of its title master, for the title layout.
    title_rects: Option<Rects>,
    /// The anchorings the placeholders state.
    anchors: Vec<(&'static str, u32)>,
    /// The date, footer and slide number, which a layout beside the master shows as they are.
    footers: Vec<Shape>,
}

/// The rectangle of each placeholder type ([`xml::rect_type`]).
type Rects = Vec<(&'static str, [i64; 4])>;

/// A slide layout a master is written with.
enum Layout {
    /// The standard layout of an index into [`STANDARD_LAYOUTS`]; the first takes the shapes of
    /// the title master where the master has one.
    Standard(usize),
    /// A newer copy, by its number, with the master of its own that holds it merged with this one.
    Newer {
        copy: Box<LayoutCopy>,
        composite: Option<Box<Composite>>,
        places: Vec<Place>,
    },
}

/// A main master that is a slide layout merged with the master it belongs to.
struct Composite {
    slide_id: u32,
    persist: u32,
    /// The number of the master it belongs to.
    of: u32,
    sheet: Sheet,
    styles: Styles,
}

impl Master {
    /// The part of its layout `index`.
    fn layout_part(&self, index: usize) -> String {
        layout_part(self.layouts_before + index + 1)
    }

    /// Where its layouts hold the standard layout `standard`.
    fn standard(&self, standard: usize) -> usize {
        self.layouts
            .iter()
            .position(|layout| matches!(layout, Layout::Standard(i) if *i == standard))
            .unwrap_or(0)
    }

    /// The text styles of the slides that follow its layout `index`.
    fn styles_of(&self, index: usize) -> &[(u16, Arc<MasterStyle>)] {
        match self.layouts.get(index) {
            Some(Layout::Newer {
                composite: Some(composite),
                ..
            }) => &composite.styles,
            _ => &self.styles,
        }
    }
}

/// What has a master besides the slides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Notes,
    Handout,
}

impl Side {
    /// The element of its master, which names the part and the relationship too.
    fn element(self) -> &'static str {
        match self {
            Side::Notes => "notesMaster",
            Side::Handout => "handoutMaster",
        }
    }

    /// The type of the record that holds its master.
    fn record(self) -> u16 {
        match self {
            Side::Notes => kind::NOTES,
            Side::Handout => kind::HANDOUT,
        }
    }
}

/// A binary presentation converted.
#[derive(Debug)]
pub(crate) struct Converted {
    /// The package's parts.
    pub parts: Parts,
    /// What the file holds that the parts do not: a finding per part it belongs to.
    pub unread: Vec<Finding>,
}

/// The package of the binary presentation `bytes`, decrypted with `password` when it is
/// encrypted, and what the file holds that is not in it.
pub(crate) fn convert(
    bytes: &[u8],
    password: Option<&str>,
    limits: &ReadLimits,
) -> Result<Converted, PptxError> {
    let mut streams = document::open(bytes, password, limits)?;
    let pictures = mem::take(&mut streams.pictures);
    let held = Rc::new(Held::new(limits, bytes.len()));
    let doc = streams
        .document_container()
        .ok_or_else(|| PptxError::Zip("binary presentation: no document container".into()))?;
    let atom = doc.child(kind::DOCUMENT_ATOM);
    let size = |at: usize, default: i32| atom.and_then(|a| a.i32(at)).unwrap_or(default);
    let side = |at: usize, default: i32| slide_side(xml::emu(f64::from(size(at, default))));
    let (width, height) = (side(0, 5760), side(4, 4320));
    let (notes_w, notes_h) = (
        xml::emu(f64::from(size(8, 4320))),
        xml::emu(f64::from(size(12, 5760))),
    );
    let notes_master_ref = atom.and_then(|a| a.u32(24)).unwrap_or(0);
    // `DocumentAtom.fOmitTitlePlace`: the header and footer leave title slides out.
    let omit_title_place = atom.and_then(|a| a.u8(37)).is_some_and(|b| b != 0);
    // The header and footer settings of slides (instance 3), where a slide states none, and of
    // notes and handouts (instance 4).
    let headers_footers = |instance: u16| {
        doc.children()
            .find(|r| r.kind == kind::HEADERS_FOOTERS && r.instance == instance)
            .and_then(|c| HeadersFooters::read(&c))
    };
    let slide_headers_footers = headers_footers(3);
    let notes_headers_footers = headers_footers(4);
    let first_number = atom.and_then(|a| a.u16(32)).unwrap_or(1);

    let environment = doc.child(kind::ENVIRONMENT);
    let font_lists = [
        environment.and_then(|e| e.child(kind::FONT_COLLECTION)),
        (doc.child(kind::DOC_INFO_LIST))
            .and_then(|list| program_tag(&list, "___PPT10"))
            .and_then(|tag| tag.held().find(|r| r.kind == kind::FONT_COLLECTION_10)),
    ];
    let fonts = Fonts::read(font_lists[0].as_ref(), font_lists[1].as_ref());
    // The first style of each text type, in the order they stand: the lookups find the first.
    let mut document_styles = Styles::new();
    let mut defaults = environment.as_ref().map(Defaults::read).unwrap_or_default();
    // What PowerPoint 2000 and 2002 add to the styles, those of the document under a master's own.
    let further_styles = doc
        .child(kind::DOC_INFO_LIST)
        .map(|list| FurtherStyles::read(&list))
        .unwrap_or_default();
    defaults.add(&further_styles);
    for r in environment
        .iter()
        .flat_map(|e| e.children())
        .filter(|r| r.kind == kind::TX_MASTER_STYLE_ATOM && r.instance <= LAST_TEXT_TYPE)
    {
        if !document_styles.iter().any(|(t, _)| *t == r.instance) {
            let mut style = text::read_master_style(&r);
            further_styles.add_to(r.instance, &mut style);
            document_styles.push((r.instance, Arc::new(defaults.under(r.instance, style))));
        }
    }

    // The language of the text that states none of its own.
    let language = environment
        .iter()
        .filter_map(|e| e.child(kind::TEXT_SI_EXCEPTION_ATOM))
        .find_map(|r| Some(Language::read(r.data, 0)?.0))
        .unwrap_or_default();

    let dgg = doc.find(kind::DGG_CONTAINER);
    let mut parts = Written::new(limits, &held);
    let table_steps = Cell::new(table::steps(limits));
    let blips = blip_store(
        dgg.and_then(|d| d.child(kind::BSTORE_CONTAINER)),
        &pictures,
        &held,
    )?;
    drop(pictures);
    let media_names = blips.names;
    parts.push_held(blips.parts)?;
    let marks = Bullets::read(&doc, media_names.len() + 1, &held)?;
    parts.push_held(marks.parts)?;
    let hyperlinks = Hyperlinks::read(&doc);

    let mut unread = Unread::default();
    for _ in 0..marks.unread {
        unread.add(PRESENTATION, Left::PictureBullet);
    }
    // The part each persist object is written as.
    let mut written: BTreeMap<u32, String> = BTreeMap::new();
    let sheets = Pages::new(&streams, &held);
    let none = OutlineTexts::default();
    let outline = OutlineTexts::read(&doc, &held).map_err(PptxError::Limit)?;
    let master_list = slide_list(&doc, 1, &none, &streams, &sheets, &mut unread)?;
    let slide_entries = slide_list(&doc, 0, &outline, &streams, &sheets, &mut unread)?;
    let notes_entries = slide_list(&doc, 2, &none, &streams, &sheets, &mut unread)?;

    // Main masters: each a slide master with its theme; title masters become their main
    // master's title layout.
    let copies = Copies::new(Rc::clone(&held));
    let mut masters: Vec<Master> = Vec::new();
    let mut title_masters: Vec<(u32, u32, Sheet)> = Vec::new();
    let mut composites: Vec<(LayoutCopy, Composite)> = Vec::new();
    let mut unread_copies = 0;
    let mut listed: Vec<(&ListEntry, Record<'_>)> = Vec::new();
    for e in &master_list {
        match sheets.page(e.persist, &[kind::MAIN_MASTER, kind::SLIDE])? {
            Some(container) => listed.push((e, container)),
            None => unread.add(PRESENTATION, Left::MissingSlide),
        }
    }
    let originals: BTreeSet<u32> = listed
        .iter()
        .filter(|(_, c)| c.child(kind::COMPOSITE_MASTER_ID).is_none())
        .filter_map(|(_, c)| master_number(c, kind::ORIGINAL_MASTER_ID))
        .collect();
    for (e, container) in listed {
        let mut sheet = read_sheet(&container, &e.texts);
        copies.join(&mut sheet.shapes);
        if container.kind == kind::MAIN_MASTER {
            let mut styles = document_styles.clone();
            let own_further = FurtherStyles::read(&container);
            for (ty, mut style) in mem::take(&mut sheet.styles) {
                styles.retain(|(t, _)| *t != ty);
                further_styles.add_to(ty, &mut style);
                own_further.add_to(ty, &mut style);
                styles.push((ty, Arc::new(defaults.under(ty, style))));
            }
            let (copied, unread) = copies.layouts(&container);
            unread_copies += unread;
            let of = master_number(&container, kind::COMPOSITE_MASTER_ID)
                .filter(|of| originals.contains(of));
            let mut copied = copied.into_iter();
            if let Some(of) = of
                && let Some(copy) = copied.next()
            {
                copies.mark_altered(&container, Some(&copy), &mut styles);
                composites.push((
                    copy,
                    Composite {
                        slide_id: e.slide_id,
                        persist: e.persist,
                        of,
                        sheet,
                        styles,
                    },
                ));
                continue;
            }
            copies.mark_altered(&container, None, &mut styles);
            let number = masters.len() + 1;
            written.insert(e.persist, master_part(number));
            masters.push(Master {
                slide_id: e.slide_id,
                scheme: sheet.scheme.unwrap_or(DEFAULT_SCHEME),
                styles,
                sheet,
                number,
                title: None,
                given: Given::default(),
                original: master_number(&container, kind::ORIGINAL_MASTER_ID),
                layouts: copied
                    .map(|copy| Layout::Newer {
                        copy: Box::new(copy),
                        composite: None,
                        places: Vec::new(),
                    })
                    .collect(),
                layouts_before: 0,
            });
        } else {
            title_masters.push((e.slide_id, e.persist, sheet));
        }
    }
    if masters.is_empty() {
        masters.push(Master {
            slide_id: 0,
            sheet: Sheet::default(),
            scheme: DEFAULT_SCHEME,
            styles: document_styles.clone(),
            number: 1,
            title: None,
            given: Given::default(),
            original: None,
            layouts: Vec::new(),
            layouts_before: 0,
        });
    }
    // The first master that states each number.
    let mut master_by_number: BTreeMap<u32, usize> = BTreeMap::new();
    for (i, m) in masters.iter().enumerate() {
        if let Some(number) = m.original {
            master_by_number.entry(number).or_insert(i);
        }
    }
    for (copy, composite) in composites {
        let main = master_by_number.get(&composite.of).copied().unwrap_or(0);
        masters[main].layouts.push(Layout::Newer {
            copy: Box::new(copy),
            composite: Some(Box::new(composite)),
            places: Vec::new(),
        });
    }
    for m in &mut masters {
        m.given = Given::of(&m.sheet);
        let footer_places = footer_places(&m.given.footers);
        m.layouts.sort_by_key(|layout| match layout {
            Layout::Newer { copy, .. } => copy.instance,
            Layout::Standard(_) => u16::MAX,
        });
        for layout in &mut m.layouts {
            if let Layout::Newer {
                copy,
                composite,
                places,
            } = layout
            {
                *places = copy.places(&m.given.rects);
                if composite.is_none() {
                    places.extend(footer_places.iter().cloned());
                }
                places.truncate(PLACES);
            }
        }
    }
    // The first master that names each slide identifier.
    let mut master_ids_by_index: BTreeMap<u32, usize> = BTreeMap::new();
    for (i, m) in masters.iter().enumerate() {
        master_ids_by_index.entry(m.slide_id).or_insert(i);
    }
    let master_index = |id: u32| master_ids_by_index.get(&id).copied().unwrap_or(0);

    let mut slides: Vec<(u32, Sheet)> = Vec::new();
    // The master and the layout each slide names by their numbers.
    let mut named_layouts: Vec<Option<(u32, u16)>> = Vec::new();
    for e in &slide_entries {
        let Some(c) = sheets.page(e.persist, &[kind::SLIDE])? else {
            unread.add(PRESENTATION, Left::MissingSlide);
            continue;
        };
        let mut sheet = read_sheet(&c, &e.texts);
        copies.join(&mut sheet.shapes);
        slides.push((e.slide_id, sheet));
        named_layouts.push(named_layout(&c));
        written.insert(e.persist, slide_part(slides.len()));
    }
    // Sorted by slide identifier, the first slide that names an identifier first, so a link to
    // a slide is a binary search.
    let mut slide_parts: Vec<(u32, String)> = slides
        .iter()
        .enumerate()
        .map(|(i, (id, _))| (*id, slide_part(i + 1)))
        .collect();
    slide_parts.sort_by_key(|(id, _)| *id);
    slide_parts.dedup_by_key(|(id, _)| *id);

    // Layouts: a master has the newer copies it holds, and of the standard layouts those its slides
    // take beside them, or all eleven where it holds none; a title master's shapes go into its main
    // master's title layout. A slide takes the copy it names, else the layout its geometry names.
    // The master each title master names, by the title master's slide identifier, the first
    // title master of an identifier winning.
    let mut title_main: BTreeMap<u32, usize> = BTreeMap::new();
    let mut title_persists: Vec<(usize, u32)> = Vec::new();
    for (id, persist, t) in title_masters {
        let main = master_index(t.master_id);
        title_main.entry(id).or_insert(main);
        let master = &mut masters[main];
        if master.title.is_none() {
            master.given.title_rects = Some(placeholder_rects(&t));
            master.title = Some(t);
            title_persists.push((main, persist));
        }
    }
    // The first composite master of each slide identifier.
    let mut merged: BTreeMap<u32, (usize, usize)> = BTreeMap::new();
    // The first newer layout of each number a master holds.
    let mut newer: BTreeMap<(usize, u16), usize> = BTreeMap::new();
    for (main, m) in masters.iter().enumerate() {
        for (i, layout) in m.layouts.iter().enumerate() {
            if let Layout::Newer {
                copy, composite, ..
            } = layout
            {
                newer.entry((main, copy.instance)).or_insert(i);
                if let Some(composite) = composite {
                    merged.entry(composite.slide_id).or_insert((main, i));
                }
            }
        }
    }
    // The master of each slide with its newer layout, or with the standard one it takes.
    let taken: Vec<(usize, Result<usize, usize>)> = slides
        .iter()
        .zip(&named_layouts)
        .map(|((_, slide), named)| {
            if let Some((main, layout)) = merged.get(&slide.master_id) {
                return (*main, Ok(*layout));
            }
            if let Some(main) = title_main.get(&slide.master_id) {
                return (*main, Err(0));
            }
            let main = master_index(slide.master_id);
            let layout = named
                .filter(|(number, _)| masters[main].original == Some(*number))
                .and_then(|(_, instance)| newer.get(&(main, instance)).copied());
            (main, layout.ok_or(layout_of_geometry(slide.geom)))
        })
        .collect();
    let mut standard: Vec<BTreeSet<usize>> = masters
        .iter()
        .map(|m| match m.layouts.is_empty() {
            true => (0..STANDARD_LAYOUTS.len()).collect(),
            false => m.title.iter().map(|_| 0).collect(),
        })
        .collect();
    for (main, layout) in &taken {
        if let Err(index) = layout {
            standard[*main].insert(*index);
        }
    }
    let mut layouts_before = 0;
    for (m, standard) in masters.iter_mut().zip(standard) {
        m.layouts.extend(standard.into_iter().map(Layout::Standard));
        m.layouts_before = layouts_before;
        layouts_before += m.layouts.len();
        for (i, layout) in m.layouts.iter().enumerate() {
            if let Layout::Newer {
                composite: Some(composite),
                ..
            } = layout
            {
                written.insert(composite.persist, m.layout_part(i));
            }
        }
    }
    for (main, persist) in title_persists {
        let master = &masters[main];
        written.insert(persist, master.layout_part(master.standard(0)));
    }
    let slide_layout: Vec<(usize, usize)> = taken
        .into_iter()
        .map(|(main, layout)| (main, layout.unwrap_or_else(|i| masters[main].standard(i))))
        .collect();

    let tags = Tags::new(Rc::clone(&held));
    let sounds = Sounds::read(&doc);
    let objects = Objects::read(&doc, &streams, &held)?;
    let media = Media::read(&doc);
    let shows = NamedShows::read(&doc);
    // The page each part of a master, a layout or a slide is written from.
    let pages: BTreeMap<String, Record<'_>> = written
        .iter()
        .filter_map(|(persist, part)| Some((part.clone(), streams.object(*persist)?)))
        .collect();

    let mut content_types: Vec<(String, String)> = Vec::new();
    let mut theme_count = 0;

    // Masters, their themes and layouts.
    let mut master_ids = String::new();
    let mut presentation_rels = Rels::default();
    for m in &masters {
        theme_count += 1;
        let theme_name = format!("ppt/theme/theme{theme_count}.xml");
        let name = master_part(m.number);
        let page = pages.get(&name);
        let theme = page.and_then(|page| copies.theme(page, &m.scheme));
        if theme.is_none() && page.is_some_and(|page| page.child(kind::THEME).is_some()) {
            unread_copies += 1;
        }
        let color_map = color_map_of(theme.as_ref(), &m.scheme);
        push_theme(&mut parts, &mut content_types, &theme_name, theme, || {
            theme_xml(&m.sheet.design, &m.scheme, &fonts, &m.styles)
        })?;
        let mut rels = Rels::default();
        let mut layout_ids = String::new();
        for i in 0..m.layouts.len() {
            let n = m.layouts_before + i + 1;
            let rid = rels.add(
                &format!("{REL}slideLayout"),
                &format!("../slideLayouts/slideLayout{n}.xml"),
                false,
            );
            let _ = write!(
                layout_ids,
                "<p:sldLayoutId id=\"{}\" r:id=\"{rid}\"/>",
                2_147_483_649u64 + m.number as u64 - 1 + n as u64 - 1
            );
        }
        rels.add(
            &format!("{REL}theme"),
            &format!("../theme/theme{theme_count}.xml"),
            false,
        );
        let stop = parts.stop(&name);
        let colors = Colors::Named(&m.scheme);
        let ground = Tone::of_page(m.sheet.background.as_ref(), &colors);
        let mut cx = Context {
            colors,
            ground,
            fonts: &fonts,
            pictures: &media_names,
            bullets: &marks.bullets,
            hyperlinks: &hyperlinks,
            slide_parts: &slide_parts,
            styles: &m.styles,
            master_rects: &[],
            layout: &[],
            places: &[],
            master_anchors: &[],
            part: &name,
            slide_number: None,
            cap: stop.bytes,
            table_steps: &table_steps,
            exceeded: Cell::new(false),
            left: RefCell::default(),
            objects: &objects,
            media: &media,
            copies: &copies,
            language,
            sounds: &sounds,
            shows: &shows,
            said: (m.sheet.headers_footers.as_ref()).or(slide_headers_footers.as_ref()),
            tags: &tags,
        };
        let mut shapes = String::new();
        let mut ids = shape_numbers(&m.sheet.shapes);
        write_shapes(&mut shapes, &m.sheet.shapes, &cx, &mut rels, &mut ids);
        let background = background_xml(m.sheet.background.as_ref(), &cx, &mut rels)
            .unwrap_or_else(|| {
                "<p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg>".into()
            });
        let motion = motion_xml(pages.get(&name), &m.sheet, &cx, &mut rels);
        stop.refuse(&cx, &name)?;
        unread.take(&name, &cx.left);
        let looks = styles_of(
            page,
            kind::TEXT_STYLES,
            &copies,
            &mut unread_copies,
            &mut rels,
        );
        let tagged = tags.list(&m.sheet.tags, true, &mut rels);
        let shown = m
            .sheet
            .shown_xml(slide_headers_footers.as_ref(), &SLIDE_FOOTERS);
        let mut style = |ty: u16| {
            let own = m.styles.iter().find(|(t, _)| *t == ty);
            own.map(|(_, s)| nine_levels(s, &looks, ty, &cx, &mut rels))
                .unwrap_or_default()
        };
        let xml = format!(
            "{DECL}<p:sldMaster {NS}><p:cSld{}>{background}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree>{tagged}</p:cSld>{color_map}<p:sldLayoutIdLst>{layout_ids}</p:sldLayoutIdLst>{motion}{shown}<p:txStyles><p:titleStyle>{}</p:titleStyle><p:bodyStyle>{}</p:bodyStyle><p:otherStyle>{}</p:otherStyle></p:txStyles></p:sldMaster>",
            m.sheet.name_attribute(),
            style(0),
            style(1),
            looks.other(),
        );
        parts.push(&name, xml)?;
        parts.push(&rels_name(&name), rels.xml())?;
        content_types.push((name.clone(), format!("{CT}presentationml.slideMaster+xml")));
        let rid = presentation_rels.add(
            &format!("{REL}slideMaster"),
            &format!("slideMasters/slideMaster{}.xml", m.number),
            false,
        );
        let _ = write!(
            master_ids,
            "<p:sldMasterId id=\"{}\" r:id=\"{rid}\"/>",
            2_147_483_648u64 + m.number as u64 - 1 + m.layouts_before as u64
        );

        for (i, layout) in m.layouts.iter().enumerate() {
            let lname = m.layout_part(i);
            let stop = parts.stop(&lname);
            let index = match layout {
                Layout::Standard(index) => *index,
                Layout::Newer {
                    copy, composite, ..
                } => {
                    let cx = Context {
                        colors,
                        ground,
                        fonts: &fonts,
                        pictures: &media_names,
                        bullets: &marks.bullets,
                        hyperlinks: &hyperlinks,
                        slide_parts: &slide_parts,
                        styles: m.styles_of(i),
                        master_rects: &m.given.rects,
                        layout: &[],
                        places: &[],
                        master_anchors: &[],
                        part: &lname,
                        slide_number: None,
                        cap: stop.bytes,
                        table_steps: &table_steps,
                        exceeded: Cell::new(false),
                        left: RefCell::default(),
                        objects: &objects,
                        media: &media,
                        copies: &copies,
                        language,
                        sounds: &sounds,
                        shows: &shows,
                        said: (m.sheet.headers_footers.as_ref()).or(slide_headers_footers.as_ref()),
                        tags: &tags,
                    };
                    let own = composite
                        .as_ref()
                        .map(|composite| own_shapes(&composite.sheet.shapes));
                    let (before, after): (&[Shape], &[Shape]) = match &own {
                        Some((before, after)) => (before, after),
                        None => (&[], &m.given.footers),
                    };
                    let mut rels = copy.rels();
                    let mut ids = ShapeNumbers::new(copy.numbers());
                    let mut write = |shapes: &[Shape]| {
                        let mut out = String::new();
                        write_shapes(&mut out, shapes, &cx, &mut rels, &mut ids);
                        out
                    };
                    let (before, after) = (write(before), write(after));
                    stop.refuse(&cx, &lname)?;
                    let xml = copy.written(&before, &after).or_else(|| {
                        cx.leave(Left::NewerCopy);
                        copy.written("", "")
                    });
                    unread.take(&lname, &cx.left);
                    rels.add(
                        &format!("{REL}slideMaster"),
                        &format!("../slideMasters/slideMaster{}.xml", m.number),
                        false,
                    );
                    parts.push(&lname, xml.unwrap_or_default())?;
                    parts.push(&rels_name(&lname), rels.xml())?;
                    content_types.push((lname, format!("{CT}presentationml.slideLayout+xml")));
                    continue;
                }
            };
            let layout = &STANDARD_LAYOUTS[index];
            let mut lrels = Rels::default();
            lrels.add(
                &format!("{REL}slideMaster"),
                &format!("../slideMasters/slideMaster{}.xml", m.number),
                false,
            );
            cx.cap = stop.bytes;
            let mut lshapes = String::new();
            let mut motion = String::new();
            match (&m.title, index) {
                (Some(t), 0) => {
                    let mut ids = shape_numbers(&t.shapes);
                    write_shapes(&mut lshapes, &t.shapes, &cx, &mut lrels, &mut ids);
                    motion = motion_xml(pages.get(&lname), t, &cx, &mut lrels);
                }
                _ => standard_placeholders(
                    &mut lshapes,
                    layout,
                    width,
                    height,
                    &mut ShapeNumbers::new([]),
                ),
            }
            stop.refuse(&cx, &lname)?;
            unread.take(&lname, &cx.left);
            let xml = format!(
                "{DECL}<p:sldLayout {NS} type=\"{}\" preserve=\"1\"><p:cSld name=\"{}\"><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{lshapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{motion}</p:sldLayout>",
                layout.kind, layout.name
            );
            parts.push(&lname, xml)?;
            parts.push(&rels_name(&lname), lrels.xml())?;
            content_types.push((lname, format!("{CT}presentationml.slideLayout+xml")));
        }
    }

    // The masters of the notes and of the handouts; notes have one wherever a slide has notes.
    let mut side_master_ids = String::new();
    for side in [Side::Notes, Side::Handout] {
        let reference = match side {
            Side::Notes => notes_master_ref,
            Side::Handout => atom.and_then(|a| a.u32(28)).unwrap_or(0),
        };
        let page = sheets.page(reference, &[side.record()])?;
        let sheet = page.as_ref().map(|c| {
            let mut sheet = read_sheet(c, &[]);
            copies.join(&mut sheet.shapes);
            sheet
        });
        if sheet.is_none() && (side == Side::Handout || notes_entries.is_empty()) {
            continue;
        }
        let element = side.element();
        let name = format!("ppt/{element}s/{element}1.xml");
        theme_count += 1;
        let theme_name = format!("ppt/theme/theme{theme_count}.xml");
        let scheme = sheet
            .as_ref()
            .and_then(|n| n.scheme)
            .unwrap_or(masters[0].scheme);
        let theme = page.as_ref().and_then(|page| copies.theme(page, &scheme));
        let color_map = color_map_of(theme.as_ref(), &scheme);
        push_theme(&mut parts, &mut content_types, &theme_name, theme, || {
            theme_xml(&Design::default(), &scheme, &fonts, &masters[0].styles)
        })?;
        let mut rels = Rels::default();
        rels.add(
            &format!("{REL}theme"),
            &format!("../theme/theme{theme_count}.xml"),
            false,
        );
        let stop = parts.stop(&name);
        let colors = Colors::Named(&scheme);
        let ground = sheet.as_ref().and_then(|n| n.background.as_ref());
        let cx = Context {
            colors,
            ground: Tone::of_page(ground, &colors),
            fonts: &fonts,
            pictures: &media_names,
            bullets: &marks.bullets,
            hyperlinks: &hyperlinks,
            slide_parts: &slide_parts,
            styles: &masters[0].styles,
            master_rects: &[],
            layout: &[],
            places: &[],
            master_anchors: &[],
            part: &name,
            slide_number: None,
            cap: stop.bytes,
            table_steps: &table_steps,
            exceeded: Cell::new(false),
            left: RefCell::default(),
            objects: &objects,
            media: &media,
            copies: &copies,
            language,
            sounds: &sounds,
            shows: &shows,
            said: notes_headers_footers.as_ref(),
            tags: &tags,
        };
        let mut shapes = String::new();
        let mut background = None;
        let (mut named, mut tagged) = (String::new(), String::new());
        if let Some(n) = &sheet {
            named = n.name_attribute();
            tagged = tags.list(&n.tags, true, &mut rels);
            let mut ids = shape_numbers(&n.shapes);
            write_shapes(&mut shapes, &n.shapes, &cx, &mut rels, &mut ids);
            background = background_xml(n.background.as_ref(), &cx, &mut rels);
            stop.refuse(&cx, &name)?;
            unread.take(&name, &cx.left);
            written.insert(reference, name.clone());
        }
        let background = background.unwrap_or_else(|| {
            "<p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg>".into()
        });
        // The handouts state neither which of their placeholders show nor how their texts look.
        let settings = match side {
            Side::Notes => {
                let kind = kind::NOTES_TEXT_STYLES;
                let looks = styles_of(page.as_ref(), kind, &copies, &mut unread_copies, &mut rels);
                let style = masters[0]
                    .styles
                    .iter()
                    .find(|(t, _)| *t == 2)
                    .map(|(ty, s)| nine_levels(s, &looks, *ty, &cx, &mut rels))
                    .unwrap_or_default();
                let bare = Sheet::default();
                let shown = (sheet.as_ref().unwrap_or(&bare))
                    .shown_xml(notes_headers_footers.as_ref(), &NOTES_FOOTERS);
                format!("{shown}<p:notesStyle>{style}</p:notesStyle>")
            }
            Side::Handout => String::new(),
        };
        let xml = format!(
            "{DECL}<p:{element} {NS}><p:cSld{named}>{background}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree>{tagged}</p:cSld>{color_map}{settings}</p:{element}>"
        );
        parts.push(&name, xml)?;
        parts.push(&rels_name(&name), rels.xml())?;
        content_types.push((name, format!("{CT}presentationml.{element}+xml")));
        let rid = presentation_rels.add(
            &format!("{REL}{element}"),
            &format!("{element}s/{element}1.xml"),
            false,
        );
        let _ = write!(
            side_master_ids,
            "<p:{element}IdLst><p:{element}Id r:id=\"{rid}\"/></p:{element}IdLst>"
        );
    }

    // Slides and their notes; the first notes entry of a slide identifier is the slide's.
    let mut notes_by_slide: BTreeMap<u32, &ListEntry> = BTreeMap::new();
    for e in &notes_entries {
        notes_by_slide.entry(e.slide_id).or_insert(e);
    }
    let mut slide_ids = String::new();
    // The relationship of each slide by its identifier, the first slide that names one winning.
    let mut slide_rels: BTreeMap<u32, String> = BTreeMap::new();
    let mut notes_count = 0;
    // The notes pages read, by their persist identifiers: several slides may name one.
    let mut notes_sheets: BTreeMap<u32, Option<Sheet>> = BTreeMap::new();
    let mut authors = Authors::default();
    let mut comment_parts = 0;
    for (i, ((slide_id, slide), (main, layout_index))) in
        slides.iter().zip(&slide_layout).enumerate()
    {
        let name = slide_part(i + 1);
        let master = &masters[*main];
        let (standard, places): (_, &[Place]) = match &master.layouts[*layout_index] {
            Layout::Standard(index) => (Some(*index), &[]),
            Layout::Newer { places, .. } => (None, places),
        };
        let master_rects = standard.map_or_else(Rects::new, |index| {
            layout_rects(master, index, width, height)
        });
        let layout = master.layouts_before + layout_index + 1;
        let own_scheme = slide.scheme.filter(|_| !slide.follow_master_scheme);
        let colors = match &own_scheme {
            Some(s) => Colors::Resolved(s),
            None => Colors::Named(&master.scheme),
        };
        // A slide on its master's ground shows it in the colours of its own scheme.
        let ground = if slide.follow_master_background {
            &master.sheet.background
        } else {
            &slide.background
        };
        let stop = parts.stop(&name);
        let mut cx = Context {
            colors,
            ground: Tone::of_page(ground.as_ref(), &colors),
            fonts: &fonts,
            pictures: &media_names,
            bullets: &marks.bullets,
            hyperlinks: &hyperlinks,
            slide_parts: &slide_parts,
            styles: master.styles_of(*layout_index),
            master_rects: &master_rects,
            layout: match (&master.title, standard) {
                (Some(_), Some(0)) | (_, None) => &[],
                (_, Some(index)) => STANDARD_LAYOUTS[index].placeholders,
            },
            places,
            master_anchors: &master.given.anchors,
            part: &name,
            slide_number: Some(i + 1),
            cap: stop.bytes,
            table_steps: &table_steps,
            exceeded: Cell::new(false),
            left: RefCell::default(),
            objects: &objects,
            media: &media,
            copies: &copies,
            language,
            sounds: &sounds,
            shows: &shows,
            said: None,
            tags: &tags,
        };
        let mut rels = Rels::default();
        rels.add(
            &format!("{REL}slideLayout"),
            &format!("../slideLayouts/slideLayout{layout}.xml"),
            false,
        );
        let mut shapes = String::new();
        let mut ids = shape_numbers(&slide.shapes);
        write_shapes(&mut shapes, &slide.shapes, &cx, &mut rels, &mut ids);
        stop.refuse(&cx, &name)?;
        unread.take(&name, &cx.left);
        let title_slide = omit_title_place
            && match &master.layouts[*layout_index] {
                Layout::Standard(index) => *index == 0,
                Layout::Newer { copy, .. } => copy.is_title(),
            };
        if let Some(hf) = slide
            .headers_footers
            .as_ref()
            .or(slide_headers_footers.as_ref())
            && !title_slide
        {
            headers_footers_xml(
                &mut shapes,
                hf,
                &SLIDE_FOOTERS,
                &slide.shapes,
                &cx,
                &mut ids,
            );
        }
        let background = if slide.follow_master_background {
            String::new()
        } else {
            background_xml(slide.background.as_ref(), &cx, &mut rels).unwrap_or_default()
        };
        let show = if slide.hidden { " show=\"0\"" } else { "" };
        let master_shapes = if slide.follow_master_objects {
            ""
        } else {
            " showMasterSp=\"0\""
        };
        let motion = motion_xml(pages.get(&name), slide, &cx, &mut rels);
        stop.refuse(&cx, &name)?;
        unread.take(&name, &cx.left);
        let notes = notes_by_slide
            .get(&slide.notes_id)
            .filter(|_| slide.notes_id != 0);
        if let Some(notes) = notes
            && let Entry::Vacant(unread) = notes_sheets.entry(notes.persist)
        {
            let page = sheets.page(notes.persist, &[kind::NOTES])?;
            unread.insert(page.map(|c| {
                let mut sheet = read_sheet(&c, &notes.texts);
                copies.join(&mut sheet.shapes);
                sheet
            }));
        }
        if let Some(notes) = notes
            && let Some(Some(nsheet)) = notes_sheets.get(&notes.persist)
        {
            notes_count += 1;
            let nname = format!("ppt/notesSlides/notesSlide{notes_count}.xml");
            let stop = parts.stop(&nname);
            cx.cap = stop.bytes;
            written.insert(notes.persist, nname.clone());
            let mut nrels = Rels::default();
            nrels.add(
                &format!("{REL}notesMaster"),
                "../notesMasters/notesMaster1.xml",
                false,
            );
            nrels.add(
                &format!("{REL}slide"),
                &format!("../slides/slide{}.xml", i + 1),
                false,
            );
            let mut nshapes = String::new();
            let mut ids = shape_numbers(&nsheet.shapes);
            write_shapes(&mut nshapes, &nsheet.shapes, &cx, &mut nrels, &mut ids);
            if let Some(hf) = (nsheet.headers_footers.as_ref()).or(notes_headers_footers.as_ref()) {
                headers_footers_xml(
                    &mut nshapes,
                    hf,
                    &NOTES_FOOTERS,
                    &nsheet.shapes,
                    &cx,
                    &mut ids,
                );
            }
            stop.refuse(&cx, &nname)?;
            unread.take(&name, &cx.left);
            let named = nsheet.name_attribute();
            let xml = format!(
                "{DECL}<p:notes {NS}><p:cSld{named}><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{nshapes}</p:spTree>{}</p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>",
                tags.list(&nsheet.tags, true, &mut nrels)
            );
            parts.push(&nname, xml)?;
            parts.push(&rels_name(&nname), nrels.xml())?;
            content_types.push((nname, format!("{CT}presentationml.notesSlide+xml")));
            rels.add(
                &format!("{REL}notesSlide"),
                &format!("../notesSlides/notesSlide{notes_count}.xml"),
                false,
            );
        }
        let part = format!("ppt/comments/comment{}.xml", comment_parts + 1);
        let stop = parts.stop(&part);
        cx.cap = stop.bytes;
        let comments = pages
            .get(&name)
            .and_then(|page| program_tag(page, "___PPT10"))
            .and_then(|tag| comments_xml(&tag, &mut authors, &cx, DECL, NS));
        stop.refuse(&cx, &part)?;
        if let Some(xml) = comments {
            comment_parts += 1;
            rels.add(
                &format!("{REL}comments"),
                &format!("../comments/comment{comment_parts}.xml"),
                false,
            );
            parts.push(&part, xml)?;
            content_types.push((part, format!("{CT}presentationml.comments+xml")));
        }
        let named = slide.name_attribute();
        let xml = format!(
            "{DECL}<p:sld {NS}{show}{master_shapes}><p:cSld{named}>{background}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree>{}</p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{motion}</p:sld>",
            tags.list(&slide.tags, true, &mut rels)
        );
        parts.push(&name, xml)?;
        parts.push(&rels_name(&name), rels.xml())?;
        content_types.push((name, format!("{CT}presentationml.slide+xml")));
        let rid = presentation_rels.add(
            &format!("{REL}slide"),
            &format!("slides/slide{}.xml", i + 1),
            false,
        );
        let _ = write!(slide_ids, "<p:sldId id=\"{}\" r:id=\"{rid}\"/>", 256 + i);
        slide_rels.entry(*slide_id).or_insert(rid);
    }

    let stop = parts.stop("ppt/presentation.xml");
    let colors = Colors::Named(&masters[0].scheme);
    let default_cx = Context {
        colors,
        ground: Tone::of_page(None, &colors),
        fonts: &fonts,
        pictures: &media_names,
        bullets: &marks.bullets,
        hyperlinks: &hyperlinks,
        slide_parts: &slide_parts,
        styles: &masters[0].styles,
        master_rects: &[],
        layout: &[],
        places: &[],
        master_anchors: &[],
        part: "ppt/presentation.xml",
        slide_number: None,
        cap: stop.bytes,
        table_steps: &table_steps,
        exceeded: Cell::new(false),
        left: RefCell::default(),
        objects: &objects,
        media: &media,
        copies: &copies,
        language,
        sounds: &sounds,
        shows: &shows,
        said: None,
        tags: &tags,
    };
    // The texts that are no title and no body, by the style the document states: that of a master is
    // written with the texts it is of.
    let default_style = document_styles
        .iter()
        .find(|(t, _)| *t == 4)
        .map(|(_, s)| {
            let s = &defaults.over(s);
            let rels = &mut presentation_rels;
            let kerned = Kerned::Every;
            let own = style_levels(s, &[], kerned, &default_cx, rels);
            own + &further_levels(s, &[], Deeper::Letters, kerned, &default_cx, rels)
        })
        .unwrap_or_default();
    let views = doc.child(kind::DOC_INFO_LIST).and_then(|list| {
        let tag = program_tag(&list, "___PPT10");
        if let Some(tag) = &tag {
            authors.stated(tag);
        }
        views_xml(&list, tag.as_ref(), streams.last_view)
    });
    if let Some(xml) = authors.xml(DECL, NS) {
        let part = "ppt/commentAuthors.xml";
        presentation_rels.add(&format!("{REL}commentAuthors"), "commentAuthors.xml", false);
        parts.push(part, xml)?;
        content_types.push((
            part.into(),
            format!("{CT}presentationml.commentAuthors+xml"),
        ));
    }
    let settings: String = [
        doc.child(kind::PRINT_OPTIONS_ATOM).map(|r| print_xml(&r)),
        doc.child(kind::SHOW_SETTINGS)
            .and_then(|r| settings_xml(&r, &shows, &default_cx.colors)),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !settings.is_empty() {
        let part = "ppt/presProps.xml";
        presentation_rels.add(&format!("{REL}presProps"), "presProps.xml", false);
        parts.push(
            part,
            format!("{DECL}<p:presentationPr {NS}>{settings}</p:presentationPr>"),
        )?;
        content_types.push((part.into(), format!("{CT}presentationml.presProps+xml")));
    }
    if let Some(xml) = views {
        let part = "ppt/viewProps.xml";
        presentation_rels.add(&format!("{REL}viewProps"), "viewProps.xml", false);
        parts.push(part, xml)?;
        content_types.push((part.into(), format!("{CT}presentationml.viewProps+xml")));
    }
    if let Some(styles) = copies.table_styles(&doc) {
        let part = "ppt/tableStyles.xml";
        presentation_rels.add(&format!("{REL}tableStyles"), "tableStyles.xml", false);
        parts.push(part, styles)?;
        content_types.push((part.into(), content_type::TABLE_STYLES.into()));
    } else if doc.child(kind::TABLE_STYLES).is_some() {
        unread_copies += 1;
    }
    for _ in 0..unread_copies {
        unread.add(PRESENTATION, Left::NewerCopy);
    }
    let embedded = EmbeddedFonts::read(&font_lists, &mut presentation_rels);
    for (part, data) in embedded.parts {
        parts.push(&part, data)?;
    }
    for _ in 0..embedded.unread {
        unread.add(PRESENTATION, Left::EmbeddedFont);
    }
    let (font_list, carries_fonts) = match embedded.list {
        list if list.is_empty() => (list, ""),
        list => (list, " embedTrueTypeFonts=\"1\""),
    };
    let custom_shows = shows.xml(&slide_rels, &default_cx);
    stop.refuse(&default_cx, "ppt/presentation.xml")?;
    let first = if first_number == 1 {
        String::new()
    } else {
        format!(" firstSlideNum=\"{first_number}\"")
    };
    let tagged = doc.child(kind::DOC_INFO_LIST).map(|list| tags::read(&list));
    let tagged = tags.list(&tagged.unwrap_or_default(), false, &mut presentation_rels);
    let presentation = format!(
        "{DECL}<p:presentation {NS}{first}{carries_fonts} saveSubsetFonts=\"1\"><p:sldMasterIdLst>{master_ids}</p:sldMasterIdLst>{side_master_ids}{}<p:sldSz cx=\"{width}\" cy=\"{height}\"/><p:notesSz cx=\"{notes_w}\" cy=\"{notes_h}\"/>{font_list}{custom_shows}{tagged}<p:defaultTextStyle><a:defPPr><a:defRPr{}/></a:defPPr>{default_style}</p:defaultTextStyle></p:presentation>",
        if slide_ids.is_empty() {
            String::new()
        } else {
            format!("<p:sldIdLst>{slide_ids}</p:sldIdLst>")
        },
        language.attributes(Language::default())
    );
    content_types.push((
        "ppt/presentation.xml".into(),
        format!("{CT}presentationml.presentation.main+xml"),
    ));
    let mut root = Rels::default();
    root.add(
        &format!("{REL}officeDocument"),
        "ppt/presentation.xml",
        false,
    );
    held.take("docProps", properties::weight(&streams))
        .map_err(PptxError::Limit)?;
    let described = Properties::read(&streams.summary, &streams.document_summary, &mut root);
    for (name, content_type, xml) in described.parts {
        parts.push(name, xml)?;
        content_types.push((name.into(), content_type.into()));
    }
    unread.add_n(PRESENTATION, Left::DocumentProperty, described.unread);
    for (part, data) in sounds.played() {
        parts.push(part, data)?;
    }
    parts.push_held(objects.shown())?;
    let tagged = tags.take().map_err(PptxError::Limit)?;
    content_types
        .extend((tagged.iter()).map(|(name, _)| (name.clone(), content_type::TAGS.into())));
    parts.push_held(tagged)?;
    let copied = copies.take().map_err(PptxError::Limit)?;
    parts.push_held(copied.parts)?;
    content_types.extend(copied.content_types);

    let mut types = format!(
        "{DECL}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>"
    );
    let mut extensions: Vec<&str> = parts
        .names()
        .filter(|n| {
            ["ppt/media/", "ppt/embeddings/", "ppt/fonts/"]
                .iter()
                .any(|folder| n.starts_with(folder))
        })
        .filter_map(|n| n.rsplit('.').next())
        .collect();
    extensions.sort_unstable();
    extensions.dedup();
    for ext in extensions {
        let ct = match ext {
            "png" => "image/png",
            "jpeg" | "jpg" => "image/jpeg",
            "gif" => "image/gif",
            "svg" => "image/svg+xml",
            "wdp" => "image/vnd.ms-photo",
            "emf" => "image/x-emf",
            "wmf" => "image/x-wmf",
            "pict" => "image/pict",
            "bmp" => "image/bmp",
            "tiff" | "tif" => "image/tiff",
            "wav" => "audio/x-wav",
            "aiff" => "audio/x-aiff",
            "mid" => "audio/mid",
            "mp3" => "audio/mpeg",
            "fntdata" => "application/x-fontdata",
            "bin" => "application/vnd.openxmlformats-officedocument.oleObject",
            _ => "application/octet-stream",
        };
        let _ = write!(types, "<Default Extension=\"{ext}\" ContentType=\"{ct}\"/>");
    }
    for (name, ct) in &content_types {
        let _ = write!(
            types,
            "<Override PartName=\"/{}\" ContentType=\"{ct}\"/>",
            esc(name)
        );
    }
    types.push_str("</Types>");
    // What a reader looks for first stands before all others.
    let leading = [
        ("[Content_Types].xml", types),
        ("_rels/.rels", root.xml()),
        ("ppt/presentation.xml", presentation),
        ("ppt/_rels/presentation.xml.rels", presentation_rels.xml()),
    ];
    let count = leading.len();
    for (name, xml) in leading {
        parts.push(name, xml)?;
    }
    let pictures: Vec<bool> = media_names.iter().map(Option::is_some).collect();
    unread::survey(&mut unread, &streams, &doc, &written, &pictures);
    Ok(Converted {
        parts: parts.finish(count),
        unread: unread.findings(),
    })
}

/// The part of slide `n`, counted from one.
fn slide_part(n: usize) -> String {
    format!("ppt/slides/slide{n}.xml")
}

/// The part of master `number`, counted from one.
fn master_part(number: usize) -> String {
    format!("ppt/slideMasters/slideMaster{number}.xml")
}

/// The part of the slide layout `number`, counted from one over every master.
fn layout_part(number: usize) -> String {
    format!("ppt/slideLayouts/slideLayout{number}.xml")
}

fn rels_name(part: &str) -> String {
    match part.rsplit_once('/') {
        Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
        None => format!("_rels/{part}.rels"),
    }
}

impl Placeholder {
    /// The value of attribute `name` of the placeholder's `p:ph`.
    fn attribute(&self, name: &str) -> Option<&'static str> {
        self.attributes
            .split(&format!("{name}=\""))
            .nth(1)
            .and_then(|r| r.split('"').next())
    }

    /// The placeholder type its rectangle is matched by ([`xml::rect_type`]).
    fn rect_type(&self) -> &'static str {
        self.attribute("type").map_or("body", xml::rect_type)
    }

    /// The placeholder's index, which a slide's placeholder of that index takes it by.
    fn idx(&self) -> Option<u32> {
        self.attribute("idx").and_then(|i| i.parse().ok())
    }
}

const STANDARD_LAYOUTS: [StandardLayout; 11] = [
    StandardLayout {
        kind: "title",
        name: "Title Slide",
        placeholders: &[
            styled(
                "type=\"ctrTitle\"",
                Some([1143000, 1122363, 6858000, 2387600]),
                LayoutText::Title {
                    size: 6000,
                    centred: true,
                },
            ),
            styled(
                "type=\"subTitle\" idx=\"1\"",
                Some([1143000, 3602038, 6858000, 1655762]),
                LayoutText::Levels {
                    sizes: [2400, 2000, 1800, 1600],
                    unbulleted: true,
                    centred: true,
                    bold: false,
                    bottom: false,
                    muted: false,
                },
            ),
            FOOTERS[0],
            FOOTERS[1],
            FOOTERS[2],
        ],
    },
    StandardLayout {
        kind: "obj",
        name: "Title and Content",
        placeholders: &[
            at("type=\"title\"", None),
            at("idx=\"1\"", None),
            FOOTERS[0],
            FOOTERS[1],
            FOOTERS[2],
        ],
    },
    StandardLayout {
        kind: "secHead",
        name: "Section Header",
        placeholders: &[
            styled(
                "type=\"title\"",
                Some([623888, 1709738, 7886700, 2852737]),
                LayoutText::Title {
                    size: 6000,
                    centred: false,
                },
            ),
            styled(
                "type=\"body\" idx=\"1\"",
                Some([623888, 4589463, 7886700, 1500187]),
                unbulleted([2400, 2000, 1800, 1600], false, false),
            ),
            FOOTERS[0],
            FOOTERS[1],
            FOOTERS[2],
        ],
    },
    StandardLayout {
        kind: "twoObj",
        name: "Two Content",
        placeholders: &[
            at("type=\"title\"", None),
            at(
                "sz=\"half\" idx=\"1\"",
                Some([457200, 1600200, 4038600, 4525963]),
            ),
            at(
                "sz=\"half\" idx=\"2\"",
                Some([4648200, 1600200, 4038600, 4525963]),
            ),
            FOOTERS[0],
            FOOTERS[1],
            FOOTERS[2],
        ],
    },
    StandardLayout {
        kind: "twoTxTwoObj",
        name: "Comparison",
        placeholders: &[
            at("type=\"title\"", Some([630238, 365125, 7886700, 1325563])),
            styled(
                "type=\"body\" idx=\"1\"",
                Some([630238, 1681163, 3868737, 823912]),
                unbulleted([2400, 2000, 1800, 1600], true, true),
            ),
            at(
                "sz=\"half\" idx=\"2\"",
                Some([630238, 2505075, 3868737, 3684588]),
            ),
            styled(
                "type=\"body\" sz=\"quarter\" idx=\"3\"",
                Some([4629150, 1681163, 3887788, 823912]),
                unbulleted([2400, 2000, 1800, 1600], true, true),
            ),
            at(
                "sz=\"quarter\" idx=\"4\"",
                Some([4629150, 2505075, 3887788, 3684588]),
            ),
            FOOTERS[0],
            FOOTERS[1],
            FOOTERS[2],
        ],
    },
    StandardLayout {
        kind: "titleOnly",
        name: "Title Only",
        placeholders: &[
            at("type=\"title\"", None),
            FOOTERS[0],
            FOOTERS[1],
            FOOTERS[2],
        ],
    },
    StandardLayout {
        kind: "blank",
        name: "Blank",
        placeholders: &[FOOTERS[0], FOOTERS[1], FOOTERS[2]],
    },
    StandardLayout {
        kind: "objTx",
        name: "Content with Caption",
        placeholders: &[
            styled(
                "type=\"title\"",
                Some([630238, 457200, 2949575, 1600200]),
                LayoutText::Title {
                    size: 3200,
                    centred: false,
                },
            ),
            styled(
                "idx=\"1\"",
                Some([3887788, 987425, 4629150, 4873625]),
                LayoutText::Levels {
                    sizes: [3200, 2800, 2400, 2000],
                    unbulleted: false,
                    centred: false,
                    bold: false,
                    bottom: false,
                    muted: false,
                },
            ),
            styled(
                "type=\"body\" sz=\"half\" idx=\"2\"",
                Some([630238, 2057400, 2949575, 3811588]),
                unbulleted([1600, 1400, 1200, 1000], false, false),
            ),
            FOOTERS[0],
            FOOTERS[1],
            FOOTERS[2],
        ],
    },
    StandardLayout {
        kind: "picTx",
        name: "Picture with Caption",
        placeholders: &[
            styled(
                "type=\"title\"",
                Some([630238, 457200, 2949575, 1600200]),
                LayoutText::Title {
                    size: 3200,
                    centred: false,
                },
            ),
            styled(
                "type=\"pic\" idx=\"1\"",
                Some([3887788, 987425, 4629150, 4873625]),
                unbulleted([3200, 2800, 2400, 2000], false, false),
            ),
            styled(
                "type=\"body\" sz=\"half\" idx=\"2\"",
                Some([630238, 2057400, 2949575, 3811588]),
                unbulleted([1600, 1400, 1200, 1000], false, false),
            ),
            FOOTERS[0],
            FOOTERS[1],
            FOOTERS[2],
        ],
    },
    StandardLayout {
        kind: "vertTx",
        name: "Title and Vertical Text",
        placeholders: &[
            at("type=\"title\"", None),
            styled(
                "type=\"body\" orient=\"vert\" idx=\"1\"",
                None,
                LayoutText::Vertical,
            ),
            FOOTERS[0],
            FOOTERS[1],
            FOOTERS[2],
        ],
    },
    StandardLayout {
        kind: "vertTitleAndTx",
        name: "Vertical Title and Text",
        placeholders: &[
            styled(
                "type=\"title\" orient=\"vert\"",
                Some([6629400, 274638, 2057400, 5851525]),
                LayoutText::Vertical,
            ),
            styled(
                "type=\"body\" orient=\"vert\" idx=\"1\"",
                Some([457200, 274638, 6019800, 5851525]),
                LayoutText::Vertical,
            ),
            FOOTERS[0],
            FOOTERS[1],
            FOOTERS[2],
        ],
    },
];

impl Given {
    /// What the placeholders of the master `sheet` give.
    fn of(sheet: &Sheet) -> Given {
        let mut anchors: Vec<(&'static str, u32)> = Vec::new();
        for shape in &sheet.shapes {
            if let Some(ty) = placeholder_rect_type(shape)
                && let Some(anchor) = shape.props.get(prop::ANCHOR_TEXT)
                && !anchors.iter().any(|(t, _)| *t == ty)
            {
                anchors.push((ty, anchor));
            }
        }
        Given {
            rects: placeholder_rects(sheet),
            title_rects: None,
            anchors,
            footers: footers(&sheet.shapes),
        }
    }
}

/// The type the rectangle of the placeholder `shape` is matched by ([`xml::rect_type`]).
fn placeholder_rect_type(shape: &Shape) -> Option<&'static str> {
    Some(xml::rect_type(xml::placeholder_type(
        shape.placeholder?.kind,
    )?))
}

/// The rectangle of the first placeholder of each type `sheet` holds.
fn placeholder_rects(sheet: &Sheet) -> Rects {
    let mut rects = Rects::new();
    for shape in &sheet.shapes {
        if let Some(ty) = placeholder_rect_type(shape)
            && !rects.iter().any(|(t, _)| *t == ty)
        {
            rects.push((ty, shape.rect));
        }
    }
    rects
}

/// The nine levels of the style `style` of the texts of type `ty`, whose newer copy says `looks`.
fn nine_levels(
    style: &MasterStyle,
    looks: &StyleLooks,
    ty: u16,
    cx: &Context<'_>,
    rels: &mut Rels,
) -> String {
    let (looks, deeper, kerned) = (looks.looks(ty), looks.deeper(ty), Kerned::of(ty));
    let own = style_levels(style, looks, kerned, cx, rels);
    own + &further_levels(style, looks, deeper, kerned, cx, rels)
}

/// How the letters of the text styles of the master `page` look by their newer copy, a record of
/// type `kind`; one that cannot be read is counted in `unread`.
fn styles_of(
    page: Option<&Record<'_>>,
    kind: u16,
    copies: &Copies,
    unread: &mut usize,
    rels: &mut Rels,
) -> StyleLooks {
    let Some(atom) = page.and_then(|page| page.child(kind)) else {
        return StyleLooks::default();
    };
    copies.styles(&atom, rels).unwrap_or_else(|| {
        *unread += 1;
        StyleLooks::default()
    })
}

/// The `p:clrMap` of a master: the copy's, or the one the older colour scheme needs.
fn color_map_of(copy: Option<&ThemeCopy>, scheme: &Scheme) -> String {
    copy.map_or_else(
        || format!("<p:clrMap {}/>", color_map(scheme)),
        |theme| theme.color_map.clone(),
    )
}

/// Adds the theme `name`: the newer copy of it, else the one `made` of the older colour scheme.
fn push_theme(
    parts: &mut Written<'_>,
    content_types: &mut Vec<(String, String)>,
    name: &str,
    copy: Option<ThemeCopy>,
    made: impl FnOnce() -> String,
) -> Result<(), PptxError> {
    match copy {
        Some(theme) => {
            parts.push(name, theme.xml)?;
            if !theme.rels.entries.is_empty() {
                parts.push(&rels_name(name), theme.rels.xml())?;
            }
        }
        None => parts.push(name, made())?,
    }
    content_types.push((name.to_string(), format!("{CT}theme+xml")));
    Ok(())
}

/// The rectangle each placeholder of a master's layout takes, by placeholder type: the
/// layout's own, or the master's placeholder of that type. A title master's layout takes its
/// placeholders' own rectangles.
fn layout_rects(master: &Master, index: usize, width: i64, height: i64) -> Rects {
    if index == 0
        && let Some(rects) = &master.given.title_rects
    {
        return rects.clone();
    }
    STANDARD_LAYOUTS[index]
        .placeholders
        .iter()
        .filter_map(|placeholder| {
            let ty = placeholder.rect_type();
            let rect = match placeholder.rect {
                Some([x, y, w, h]) => [
                    x * width / 9_144_000,
                    y * height / 6_858_000,
                    w * width / 9_144_000,
                    h * height / 6_858_000,
                ],
                None => master.given.rects.iter().find(|(t, _)| *t == ty)?.1,
            };
            Some((ty, rect))
        })
        .collect()
}

/// The standard layout (index into [`STANDARD_LAYOUTS`]) a slide of layout geometry `geom`
/// ([MS-PPT] `SlideLayoutType`) takes.
fn layout_of_geometry(geom: i32) -> usize {
    match geom {
        0 => 0,
        7 => 5,
        8 | 9 | 10 | 11 | 13 => 3,
        14 => 4,
        16 => 6,
        17 => 10,
        18 => 9,
        _ => 1,
    }
}

/// The placeholders of a standard layout, each without text of its own and at the rectangle the
/// layout states (scaled from a 4:3 slide to `width` by `height`) or at its master's.
fn standard_placeholders(
    out: &mut String,
    layout: &StandardLayout,
    width: i64,
    height: i64,
    ids: &mut ShapeNumbers,
) {
    for Placeholder {
        attributes,
        rect,
        text,
    } in layout.placeholders
    {
        let id = ids.fresh();
        let sp_pr = match rect {
            Some([x, y, w, h]) => format!(
                "<p:spPr><a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm></p:spPr>",
                x * width / 9_144_000,
                y * height / 6_858_000,
                w * width / 9_144_000,
                h * height / 6_858_000
            ),
            None => "<p:spPr/>".into(),
        };
        let _ = write!(
            out,
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"Placeholder {}\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph {attributes}/></p:nvPr></p:nvSpPr>{sp_pr}<p:txBody>{}<a:p><a:endParaRPr lang=\"en-US\"/></a:p></p:txBody></p:sp>",
            id - 1,
            text.xml()
        );
    }
}

fn background_xml(props: Option<&Props>, cx: &Context<'_>, rels: &mut Rels) -> Option<String> {
    let props = props?;
    // A page is white in black and white unless it states another mode.
    let mode = black_and_white(props).filter(|mode| *mode != "white");
    let mode = mode
        .map(|mode| format!(" bwMode=\"{mode}\""))
        .unwrap_or_default();
    if let Some(data) = props.complex(prop::NEWER_COPY) {
        match cx.copies.background(data, rels) {
            Some(copy) => return Some(copy),
            None => cx.leave(Left::NewerCopy),
        }
    }
    let fill = fill_xml(props, cx, rels, true);
    Some(format!(
        "<p:bg{mode}><p:bgPr>{fill}<a:effectLst/></p:bgPr></p:bg>"
    ))
}

/// The transition to the page `page`, read as `sheet`, and its animations; what of them is left out
/// is counted.
fn motion_xml(
    page: Option<&Record<'_>>,
    sheet: &Sheet,
    cx: &Context<'_>,
    rels: &mut Rels,
) -> String {
    let transition = sheet
        .transition
        .map(|t| {
            t.xml(|id| {
                let named = cx.sounds.attributes(id, rels);
                if named.is_none() {
                    cx.leave(Left::TransitionSound);
                }
                named
            })
        })
        .unwrap_or_default();
    let timing = page
        .map(|page| page_timing(page, &sheet.shapes, cx, rels))
        .unwrap_or_default();
    transition + &timing
}

/// A placeholder the header and footer settings put on a page: its type, its name, its attributes.
type FooterPlace = (&'static str, &'static str, &'static str);

/// Those of a slide, and those of a notes page, which has a header too.
const SLIDE_FOOTERS: [FooterPlace; 3] = [
    ("dt", "Date Placeholder", " sz=\"half\" idx=\"10\""),
    ("ftr", "Footer Placeholder", " sz=\"quarter\" idx=\"11\""),
    (
        "sldNum",
        "Slide Number Placeholder",
        " sz=\"quarter\" idx=\"12\"",
    ),
];
const NOTES_FOOTERS: [FooterPlace; 4] = [
    ("hdr", "Header Placeholder", " sz=\"quarter\""),
    ("dt", "Date Placeholder", " idx=\"1\""),
    ("ftr", "Footer Placeholder", " sz=\"quarter\" idx=\"4\""),
    (
        "sldNum",
        "Slide Number Placeholder",
        " sz=\"quarter\" idx=\"5\"",
    ),
];

/// The placeholders `places` the header and footer settings `hf` put on a slide or a notes page,
/// after its own shapes, as PowerPoint 16.114 writes them when it converts a binary presentation
/// (its conversions of POI's headers_footers.ppt and slide_master.ppt): each one the page does not
/// already hold, numbered after its shapes, with the date as a `datetime` field of the settings'
/// form or the user's text, the texts of the header and the footer and a slide number field.
fn headers_footers_xml(
    out: &mut String,
    hf: &HeadersFooters,
    places: &[FooterPlace],
    shapes: &[Shape],
    cx: &Context<'_>,
    ids: &mut ShapeNumbers,
) {
    let holds = |ty: &str| {
        shapes
            .iter()
            .any(|s| s.placeholder.and_then(|p| xml::placeholder_type(p.kind)) == Some(ty))
    };
    let mut number = 1;
    for (ty, name, attributes) in places {
        if !hf.shows(ty) || holds(ty) {
            continue;
        }
        // A slide whose shapes hold every number leaves its headers and footers out.
        let Some(id) = ids.past_largest() else {
            continue;
        };
        let run = |text: &str| {
            if text.is_empty() {
                String::new()
            } else {
                format!("<a:r><a:rPr lang=\"en-US\"/><a:t>{}</a:t></a:r>", esc(text))
            }
        };
        let field = |ty: &str, shown: &str| {
            format!(
                "<a:fld id=\"{}\" type=\"{ty}\"><a:rPr lang=\"en-US\"/><a:t>{}</a:t></a:fld>",
                xml::field_id(cx.part, id, 0),
                esc(shown)
            )
        };
        let content = match *ty {
            "hdr" => run(&hf.header_text),
            "dt" if hf.today => field(&format!("datetime{}", u32::from(hf.format) + 1), ""),
            "dt" => run(&hf.user_date),
            "ftr" => run(&hf.footer_text),
            _ => field(
                "slidenum",
                &cx.slide_number.map(|n| n.to_string()).unwrap_or_default(),
            ),
        };
        let _ = write!(
            out,
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name} {number}\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"{ty}\"{attributes}/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p>{content}<a:endParaRPr lang=\"en-US\"/></a:p></p:txBody></p:sp>"
        );
        number += 1;
    }
}
