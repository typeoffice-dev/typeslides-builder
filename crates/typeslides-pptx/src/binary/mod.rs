//! Binary presentations (`.ppt`, `.pps`, `.pot`, [MS-PPT]) read into the package PowerPoint
//! would save them as.
//!
//! A binary presentation is a compound file whose `PowerPoint Document` stream holds the
//! presentation's records. Reading follows the newest user edit to the document container, then
//! writes each main master as a slide master with its theme and text styles, each slide with the
//! layout its master and layout geometry give, each notes page as a notes slide, and each picture
//! of the blip store as a media part. The parts are then read as any package's parts are, so the
//! deck that comes out is the model's own; writing it gives a `.pptx`.

mod crypt;
mod document;
mod escher;
#[cfg(test)]
mod limit_tests;
mod preset;
mod record;
mod sheet;
mod text;
mod xml;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::sync::Arc;

use crate::ids::ShapeNumbers;
use escher::{Props, blip_store, prop};
use record::{Record, kind};
use sheet::{HeadersFooters, Scheme, Sheet, read_sheet};
use text::{MasterStyle, Text, read_texts};
use xml::{Colors, Context, Rels, esc, shape_numbers, style_levels, write_shapes};

use crate::PptxError;
use typecore_package::limits::{Limit, LimitExceeded, Produced, ReadLimits};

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

fn slide_list(doc: &Record<'_>, instance: u16) -> Vec<ListEntry> {
    let Some(list) = doc
        .children()
        .find(|r| r.kind == kind::SLIDE_LIST_WITH_TEXT && r.instance == instance)
    else {
        return Vec::new();
    };
    let mut entries: Vec<(ListEntry, Vec<Record<'_>>)> = Vec::new();
    // A sheet is persisted once: a list that names a persist identifier again is damaged, and
    // writing the sheet again for each mention would make the output grow with the product of
    // the list and the sheet. The records after a repeated entry belong to it and are dropped.
    let mut seen = BTreeSet::new();
    let mut repeated = false;
    for r in list.children() {
        if r.kind == kind::SLIDE_PERSIST_ATOM {
            let persist = r.u32(0).unwrap_or(0);
            repeated = !seen.insert(persist);
            if repeated {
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
    entries
        .into_iter()
        .map(|(mut e, records)| {
            e.texts = read_texts(records.into_iter())
                .into_iter()
                .map(Arc::new)
                .collect();
            e
        })
        .collect()
}

/// A main master read, with the theme number and title master it is written with.
struct Master {
    slide_id: u32,
    sheet: Sheet,
    scheme: Scheme,
    styles: Vec<(u16, MasterStyle)>,
    number: usize,
    /// The title master whose shapes the master's title layout takes.
    title: Option<Sheet>,
}

/// A written part: its name and bytes.
type Parts = Vec<(String, Vec<u8>)>;

/// The bytes a part may still hold, the limit that bound is and the bound that limit states.
type Stop = (usize, Limit, u64);

/// What the part `name` may hold given what `produced` counted of the others.
fn stop_of(produced: &Produced<'_>, name: &str) -> Stop {
    let (bytes, limit, stated) = produced.bound_of(name);
    (usize::try_from(bytes).unwrap_or(usize::MAX), limit, stated)
}

/// Refuses the part `name` when writing its shapes passed the bytes it may hold.
fn refuse_past_cap(cx: &Context<'_>, name: &str, stop: Stop) -> Result<(), PptxError> {
    match cx.exceeded.get() {
        false => Ok(()),
        true => Err(PptxError::Limit(LimitExceeded {
            limit: stop.1,
            part: Some(name.to_string()),
            bound: stop.2,
        })),
    }
}

/// The package parts of the binary presentation `bytes`, decrypted with `password` when it is
/// encrypted.
pub(crate) fn convert(
    bytes: &[u8],
    password: Option<&str>,
    limits: &ReadLimits,
) -> Result<Parts, PptxError> {
    let streams = document::open(bytes, password, limits)?;
    let doc = streams
        .document_container()
        .ok_or_else(|| PptxError::Zip("binary presentation: no document container".into()))?;
    let atom = doc.child(kind::DOCUMENT_ATOM);
    let size = |at: usize, default: i32| atom.and_then(|a| a.i32(at)).unwrap_or(default);
    let (width, height) = (
        xml::emu(f64::from(size(0, 5760))),
        xml::emu(f64::from(size(4, 4320))),
    );
    let (notes_w, notes_h) = (
        xml::emu(f64::from(size(8, 4320))),
        xml::emu(f64::from(size(12, 5760))),
    );
    let notes_master_ref = atom.and_then(|a| a.u32(24)).unwrap_or(0);
    // `DocumentAtom.fOmitTitlePlace`: the header and footer leave title slides out.
    let omit_title_place = atom.and_then(|a| a.u8(37)).is_some_and(|b| b != 0);
    // The header and footer settings of slides (instance 3), where a slide states none.
    let slide_headers_footers = doc
        .children()
        .find(|r| r.kind == kind::HEADERS_FOOTERS && r.instance == 3)
        .and_then(|c| HeadersFooters::read(&c));
    let first_number = atom.and_then(|a| a.u16(32)).unwrap_or(1);

    let environment = doc.child(kind::ENVIRONMENT);
    let fonts: Vec<String> = environment
        .and_then(|e| e.child(kind::FONT_COLLECTION))
        .map(|c| {
            let mut fonts = BTreeMap::new();
            for f in c.children().filter(|r| r.kind == kind::FONT_ENTITY_ATOM) {
                let units: Vec<u16> = f.data[..f.data.len().min(64)]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|u| u16::from_le_bytes(*u))
                    .take_while(|u| *u != 0)
                    .collect();
                fonts.insert(f.instance as usize, String::from_utf16_lossy(&units));
            }
            let count = fonts.keys().max().map_or(0, |m| m + 1);
            (0..count)
                .map(|i| fonts.get(&i).cloned().unwrap_or_default())
                .collect()
        })
        .unwrap_or_default();
    // The first style of each text type, in the order they stand: the lookups find the first.
    let mut document_styles: Vec<(u16, MasterStyle)> = Vec::new();
    for r in environment
        .iter()
        .flat_map(|e| e.children())
        .filter(|r| r.kind == kind::TX_MASTER_STYLE_ATOM)
    {
        if !document_styles.iter().any(|(t, _)| *t == r.instance) {
            document_styles.push((r.instance, text::read_master_style(&r)));
        }
    }

    let dgg = doc.find(kind::DGG_CONTAINER);
    let defaults = dgg
        .and_then(|d| d.child(kind::FOPT))
        .map(|f| Props::read(&f))
        .map(Arc::new)
        .unwrap_or_default();
    let blips = blip_store(
        dgg.and_then(|d| d.child(kind::BSTORE_CONTAINER)),
        &streams.pictures,
        limits,
    )?;
    let mut parts: Parts = Vec::new();
    let mut produced = Produced::new(limits);
    let mut media_names: Vec<Option<String>> = Vec::new();
    for (i, blip) in blips.into_iter().enumerate() {
        match blip {
            Some(p) => {
                let name = format!("ppt/media/image{}.{}", i + 1, p.extension);
                parts.push((name.clone(), p.bytes));
                media_names.push(Some(name));
            }
            None => media_names.push(None),
        }
    }
    produced.check(&parts).map_err(PptxError::Limit)?;
    let hyperlinks = read_hyperlinks(&doc);

    let master_list = slide_list(&doc, 1);
    let slide_entries = slide_list(&doc, 0);
    let notes_entries = slide_list(&doc, 2);

    // Main masters: each a slide master with its theme; title masters become their main
    // master's title layout.
    let mut masters: Vec<Master> = Vec::new();
    let mut title_masters: Vec<(u32, Sheet)> = Vec::new();
    for e in &master_list {
        let Some(container) = streams.object(e.persist) else {
            continue;
        };
        let sheet = read_sheet(&container, &e.texts, &defaults);
        if container.kind == kind::MAIN_MASTER {
            let mut styles = document_styles.clone();
            for (ty, st) in &sheet.styles {
                styles.retain(|(t, _)| t != ty);
                styles.push((*ty, st.clone()));
            }
            masters.push(Master {
                slide_id: e.slide_id,
                scheme: sheet.scheme.unwrap_or(DEFAULT_SCHEME),
                styles,
                sheet,
                number: masters.len() + 1,
                title: None,
            });
        } else {
            title_masters.push((e.slide_id, sheet));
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
        });
    }
    // The first master that names each slide identifier.
    let mut master_ids_by_index: BTreeMap<u32, usize> = BTreeMap::new();
    for (i, m) in masters.iter().enumerate() {
        master_ids_by_index.entry(m.slide_id).or_insert(i);
    }
    let master_index = |id: u32| master_ids_by_index.get(&id).copied().unwrap_or(0);

    let slides: Vec<(u32, Sheet)> = slide_entries
        .iter()
        .filter_map(|e| {
            let c = streams
                .object(e.persist)
                .filter(|c| c.kind == kind::SLIDE)?;
            Some((e.slide_id, read_sheet(&c, &e.texts, &defaults)))
        })
        .collect();
    // Sorted by slide identifier, the first slide that names an identifier first, so a link to
    // a slide is a binary search.
    let mut slide_parts: Vec<(u32, String)> = slides
        .iter()
        .enumerate()
        .map(|(i, (id, _))| (*id, format!("ppt/slides/slide{}.xml", i + 1)))
        .collect();
    slide_parts.sort_by_key(|(id, _)| *id);
    slide_parts.dedup_by_key(|(id, _)| *id);

    // Layouts: every master has the eleven standard layouts; a title master's shapes go into
    // its main master's title layout, and each slide takes the layout its geometry names.
    for (_, t) in &title_masters {
        let main = master_index(t.master_id);
        if masters[main].title.is_none() {
            masters[main].title = Some(t.clone());
        }
    }
    // The master each title master names, by the title master's slide identifier, the first
    // title master of an identifier winning.
    let mut title_main: BTreeMap<u32, usize> = BTreeMap::new();
    for (id, t) in &title_masters {
        title_main.entry(*id).or_insert(master_index(t.master_id));
    }
    let slide_layout: Vec<(usize, usize)> = slides
        .iter()
        .map(|(_, slide)| match title_main.get(&slide.master_id) {
            Some(main) => (*main, 0),
            None => (
                master_index(slide.master_id),
                layout_of_geometry(slide.geom),
            ),
        })
        .collect();

    let mut content_types: Vec<(String, String)> = Vec::new();
    let mut theme_count = 0;

    // Masters, their themes and layouts.
    let mut master_ids = String::new();
    let mut presentation_rels = Rels::default();
    for m in &masters {
        theme_count += 1;
        let theme_name = format!("ppt/theme/theme{theme_count}.xml");
        parts.push((
            theme_name.clone(),
            theme_xml(&m.scheme, &fonts, &m.styles).into_bytes(),
        ));
        content_types.push((theme_name.clone(), format!("{CT}theme+xml")));
        let name = format!("ppt/slideMasters/slideMaster{}.xml", m.number);
        let mut rels = Rels::default();
        let mut layout_ids = String::new();
        for i in 0..STANDARD_LAYOUTS.len() {
            let n = (m.number - 1) * STANDARD_LAYOUTS.len() + i + 1;
            let rid = rels.add(
                &format!("{REL}slideLayout"),
                &format!("../slideLayouts/slideLayout{n}.xml"),
                false,
            );
            let _ = write!(
                layout_ids,
                "<p:sldLayoutId id=\"{}\" r:id=\"{rid}\"/>",
                2_147_483_649u64 + (m.number as u64 - 1) * 100 + i as u64
            );
        }
        rels.add(
            &format!("{REL}theme"),
            &format!("../theme/theme{theme_count}.xml"),
            false,
        );
        let stop = stop_of(&produced, &name);
        let cx = Context {
            colors: Colors::Named(&m.scheme),
            fonts: &fonts,
            pictures: &media_names,
            hyperlinks: &hyperlinks,
            slide_parts: &slide_parts,
            styles: &m.styles,
            master_rects: &[],
            layout: &[],
            master_anchors: &[],
            part: &name,
            slide_number: None,
            cap: stop.0,
            exceeded: Cell::new(false),
        };
        let mut shapes = String::new();
        let mut ids = shape_numbers(&m.sheet.shapes);
        write_shapes(&mut shapes, &m.sheet.shapes, &cx, &mut rels, &mut ids);
        refuse_past_cap(&cx, &name, stop)?;
        let background = background_xml(m.sheet.background.as_ref(), &cx, &mut rels)
            .unwrap_or_else(|| {
                "<p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg>".into()
            });
        let style = |types: &[u16]| {
            types
                .iter()
                .find_map(|t| m.styles.iter().find(|(ty, _)| ty == t))
                .map(|(_, s)| style_levels(s, &cx))
                .unwrap_or_default()
        };
        let xml = format!(
            "{DECL}<p:sldMaster {NS}><p:cSld>{background}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld><p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/><p:sldLayoutIdLst>{layout_ids}</p:sldLayoutIdLst><p:txStyles><p:titleStyle>{}</p:titleStyle><p:bodyStyle>{}</p:bodyStyle><p:otherStyle>{}</p:otherStyle></p:txStyles></p:sldMaster>",
            style(&[0]),
            style(&[1]),
            style(&[4]),
        );
        parts.push((name.clone(), xml.into_bytes()));
        parts.push((rels_name(&name), rels.xml().into_bytes()));
        content_types.push((name.clone(), format!("{CT}presentationml.slideMaster+xml")));
        let rid = presentation_rels.add(
            &format!("{REL}slideMaster"),
            &format!("slideMasters/slideMaster{}.xml", m.number),
            false,
        );
        let _ = write!(
            master_ids,
            "<p:sldMasterId id=\"{}\" r:id=\"{rid}\"/>",
            2_147_483_648u64 + (m.number as u64 - 1) * 100
        );

        for (i, layout) in STANDARD_LAYOUTS.iter().enumerate() {
            let n = (m.number - 1) * STANDARD_LAYOUTS.len() + i + 1;
            let lname = format!("ppt/slideLayouts/slideLayout{n}.xml");
            let mut lrels = Rels::default();
            lrels.add(
                &format!("{REL}slideMaster"),
                &format!("../slideMasters/slideMaster{}.xml", m.number),
                false,
            );
            let mut lshapes = String::new();
            match (&m.title, i) {
                (Some(t), 0) => {
                    let mut ids = shape_numbers(&t.shapes);
                    write_shapes(&mut lshapes, &t.shapes, &cx, &mut lrels, &mut ids);
                }
                _ => standard_placeholders(
                    &mut lshapes,
                    layout,
                    width,
                    height,
                    &mut ShapeNumbers::new([]),
                ),
            }
            refuse_past_cap(&cx, &name, stop)?;
            let xml = format!(
                "{DECL}<p:sldLayout {NS} type=\"{}\" preserve=\"1\"><p:cSld name=\"{}\"><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{lshapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>",
                layout.kind, layout.name
            );
            parts.push((lname.clone(), xml.into_bytes()));
            parts.push((rels_name(&lname), lrels.xml().into_bytes()));
            content_types.push((lname, format!("{CT}presentationml.slideLayout+xml")));
        }
        produced.check(&parts).map_err(PptxError::Limit)?;
    }

    // Notes master.
    let notes_master = streams
        .object(notes_master_ref)
        .filter(|r| r.kind == kind::NOTES)
        .map(|c| read_sheet(&c, &[], &defaults));
    let mut notes_master_ids = String::new();
    if !notes_entries.is_empty() || notes_master.is_some() {
        theme_count += 1;
        let theme_name = format!("ppt/theme/theme{theme_count}.xml");
        let scheme = notes_master
            .as_ref()
            .and_then(|n| n.scheme)
            .unwrap_or(masters[0].scheme);
        parts.push((
            theme_name.clone(),
            theme_xml(&scheme, &fonts, &masters[0].styles).into_bytes(),
        ));
        content_types.push((theme_name, format!("{CT}theme+xml")));
        let mut rels = Rels::default();
        rels.add(
            &format!("{REL}theme"),
            &format!("../theme/theme{theme_count}.xml"),
            false,
        );
        let stop = stop_of(&produced, "ppt/notesMasters/notesMaster1.xml");
        let cx = Context {
            colors: Colors::Named(&scheme),
            fonts: &fonts,
            pictures: &media_names,
            hyperlinks: &hyperlinks,
            slide_parts: &slide_parts,
            styles: &masters[0].styles,
            master_rects: &[],
            layout: &[],
            master_anchors: &[],
            part: "ppt/notesMasters/notesMaster1.xml",
            slide_number: None,
            cap: stop.0,
            exceeded: Cell::new(false),
        };
        let mut shapes = String::new();
        if let Some(n) = &notes_master {
            let mut ids = shape_numbers(&n.shapes);
            write_shapes(&mut shapes, &n.shapes, &cx, &mut rels, &mut ids);
            refuse_past_cap(&cx, "ppt/notesMasters/notesMaster1.xml", stop)?;
        }
        let notes_style = masters[0]
            .styles
            .iter()
            .find(|(t, _)| *t == 2)
            .map(|(_, s)| style_levels(s, &cx))
            .unwrap_or_default();
        let name = "ppt/notesMasters/notesMaster1.xml".to_string();
        let xml = format!(
            "{DECL}<p:notesMaster {NS}><p:cSld><p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld><p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/><p:notesStyle>{notes_style}</p:notesStyle></p:notesMaster>"
        );
        parts.push((name.clone(), xml.into_bytes()));
        parts.push((rels_name(&name), rels.xml().into_bytes()));
        content_types.push((name, format!("{CT}presentationml.notesMaster+xml")));
        produced.check(&parts).map_err(PptxError::Limit)?;
        let rid = presentation_rels.add(
            &format!("{REL}notesMaster"),
            "notesMasters/notesMaster1.xml",
            false,
        );
        notes_master_ids =
            format!("<p:notesMasterIdLst><p:notesMasterId r:id=\"{rid}\"/></p:notesMasterIdLst>");
    }

    // Slides and their notes; the first notes entry of a slide identifier is the slide's.
    let mut notes_by_slide: BTreeMap<u32, &ListEntry> = BTreeMap::new();
    for e in &notes_entries {
        notes_by_slide.entry(e.slide_id).or_insert(e);
    }
    let mut slide_ids = String::new();
    let mut notes_count = 0;
    for (i, ((_, slide), (main, layout_index))) in slides.iter().zip(&slide_layout).enumerate() {
        let name = format!("ppt/slides/slide{}.xml", i + 1);
        let master = &masters[*main];
        let master_rects = layout_rects(master, *layout_index, width, height);
        // The first anchoring each placeholder type states: a type has one, however many
        // shapes of it the master holds, so looking one up is a walk of a few entries.
        let mut master_anchors: Vec<(&'static str, u32)> = Vec::new();
        for sh in &master.sheet.shapes {
            if let Some(entry) = sh.placeholder.and_then(|p| {
                Some((
                    xml::rect_type(xml::placeholder_type(p.kind)?),
                    sh.props.get(prop::ANCHOR_TEXT)?,
                ))
            }) && !master_anchors.iter().any(|(t, _)| *t == entry.0)
            {
                master_anchors.push(entry);
            }
        }
        let layout = (master.number - 1) * STANDARD_LAYOUTS.len() + layout_index + 1;
        let own_scheme = slide.scheme.filter(|_| !slide.follow_master_scheme);
        let colors = match &own_scheme {
            Some(s) => Colors::Resolved(s),
            None => Colors::Named(&master.scheme),
        };
        let stop = stop_of(&produced, &name);
        let cx = Context {
            colors,
            fonts: &fonts,
            pictures: &media_names,
            hyperlinks: &hyperlinks,
            slide_parts: &slide_parts,
            styles: &master.styles,
            master_rects: &master_rects,
            layout: match &master.title {
                Some(_) if *layout_index == 0 => &[],
                _ => STANDARD_LAYOUTS[*layout_index].placeholders,
            },
            master_anchors: &master_anchors,
            part: &name,
            slide_number: Some(i + 1),
            cap: stop.0,
            exceeded: Cell::new(false),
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
        refuse_past_cap(&cx, &name, stop)?;
        let title_slide = *layout_index == 0 && omit_title_place;
        if let Some(hf) = slide
            .headers_footers
            .as_ref()
            .or(slide_headers_footers.as_ref())
            && !title_slide
        {
            headers_footers_xml(&mut shapes, hf, &slide.shapes, &cx, &mut ids);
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
        let transition = slide.transition.map(transition_xml).unwrap_or_default();
        if let Some(notes) = notes_by_slide
            .get(&slide.notes_id)
            .filter(|_| slide.notes_id != 0)
            && let Some(c) = streams
                .object(notes.persist)
                .filter(|c| c.kind == kind::NOTES)
        {
            notes_count += 1;
            let nsheet = read_sheet(&c, &notes.texts, &defaults);
            let nname = format!("ppt/notesSlides/notesSlide{notes_count}.xml");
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
            refuse_past_cap(&cx, &name, stop)?;
            let xml = format!(
                "{DECL}<p:notes {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{nshapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>"
            );
            parts.push((nname.clone(), xml.into_bytes()));
            parts.push((rels_name(&nname), nrels.xml().into_bytes()));
            content_types.push((nname, format!("{CT}presentationml.notesSlide+xml")));
            rels.add(
                &format!("{REL}notesSlide"),
                &format!("../notesSlides/notesSlide{notes_count}.xml"),
                false,
            );
        }
        let xml = format!(
            "{DECL}<p:sld {NS}{show}{master_shapes}><p:cSld>{background}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition}</p:sld>"
        );
        parts.push((name.clone(), xml.into_bytes()));
        parts.push((rels_name(&name), rels.xml().into_bytes()));
        content_types.push((name, format!("{CT}presentationml.slide+xml")));
        let rid = presentation_rels.add(
            &format!("{REL}slide"),
            &format!("slides/slide{}.xml", i + 1),
            false,
        );
        let _ = write!(slide_ids, "<p:sldId id=\"{}\" r:id=\"{rid}\"/>", 256 + i);
        produced.check(&parts).map_err(PptxError::Limit)?;
    }

    let default_cx = Context {
        colors: Colors::Named(&masters[0].scheme),
        fonts: &fonts,
        pictures: &media_names,
        hyperlinks: &hyperlinks,
        slide_parts: &slide_parts,
        styles: &masters[0].styles,
        master_rects: &[],
        layout: &[],
        master_anchors: &[],
        part: "ppt/presentation.xml",
        slide_number: None,
        cap: usize::MAX,
        exceeded: Cell::new(false),
    };
    let default_style = masters[0]
        .styles
        .iter()
        .find(|(t, _)| *t == 4)
        .map(|(_, s)| style_levels(s, &default_cx))
        .unwrap_or_default();
    let first = if first_number == 1 {
        String::new()
    } else {
        format!(" firstSlideNum=\"{first_number}\"")
    };
    let presentation = format!(
        "{DECL}<p:presentation {NS}{first} saveSubsetFonts=\"1\"><p:sldMasterIdLst>{master_ids}</p:sldMasterIdLst>{notes_master_ids}{}<p:sldSz cx=\"{width}\" cy=\"{height}\"/><p:notesSz cx=\"{notes_w}\" cy=\"{notes_h}\"/><p:defaultTextStyle>{default_style}</p:defaultTextStyle></p:presentation>",
        if slide_ids.is_empty() {
            String::new()
        } else {
            format!("<p:sldIdLst>{slide_ids}</p:sldIdLst>")
        }
    );
    parts.insert(
        0,
        ("ppt/presentation.xml".into(), presentation.into_bytes()),
    );
    parts.insert(
        1,
        (
            "ppt/_rels/presentation.xml.rels".into(),
            presentation_rels.xml().into_bytes(),
        ),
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
    parts.insert(0, ("_rels/.rels".into(), root.xml().into_bytes()));

    let mut types = format!(
        "{DECL}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>"
    );
    let mut extensions: Vec<&str> = parts
        .iter()
        .filter(|(n, _)| n.starts_with("ppt/media/"))
        .filter_map(|(n, _)| n.rsplit('.').next())
        .collect();
    extensions.sort_unstable();
    extensions.dedup();
    for ext in extensions {
        let ct = match ext {
            "png" => "image/png",
            "jpeg" => "image/jpeg",
            "emf" => "image/x-emf",
            "wmf" => "image/x-wmf",
            "pict" => "image/pict",
            "bmp" => "image/bmp",
            "tiff" => "image/tiff",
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
    parts.insert(0, ("[Content_Types].xml".into(), types.into_bytes()));
    Ok(parts)
}

fn rels_name(part: &str) -> String {
    match part.rsplit_once('/') {
        Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
        None => format!("_rels/{part}.rels"),
    }
}

/// The hyperlinks of the external object list: identifier, address and location, sorted by
/// identifier.
fn read_hyperlinks(doc: &Record<'_>) -> Vec<(u32, String, String)> {
    let Some(list) = doc.child(kind::EX_OBJ_LIST) else {
        return Vec::new();
    };
    let mut links: Vec<(u32, String, String)> = list
        .children()
        .filter(|r| r.kind == kind::EX_HYPERLINK)
        .filter_map(|h| {
            let id = h.child(kind::EX_HYPERLINK_ATOM)?.u32(0)?;
            let string = |instance: u16| {
                h.children()
                    .find(|r| r.kind == kind::CSTRING && r.instance == instance)
                    .map(|r| {
                        let units: Vec<u16> = r
                            .data
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .map(|u| u16::from_le_bytes(*u))
                            .collect();
                        String::from_utf16_lossy(&units)
                    })
                    .unwrap_or_default()
            };
            Some((id, string(1), string(3)))
        })
        .collect();
    // Sorted by identifier, the first hyperlink of an identifier first, so a link's lookup is a
    // binary search.
    links.sort_by_key(|(id, ..)| *id);
    links.dedup_by_key(|(id, ..)| *id);
    links
}

/// One of the standard layouts PowerPoint gives every master of a binary presentation: its
/// type, name and placeholders.
struct StandardLayout {
    kind: &'static str,
    name: &'static str,
    placeholders: &'static [Placeholder],
}

/// A placeholder of a standard layout: its `p:ph` attributes, the rectangle it states on a 4:3
/// slide of 9144000 by 6858000 EMU (scaled to the slide) or none where it takes the master's,
/// and the text style it states over the master's.
#[derive(Clone, Copy)]
struct Placeholder {
    attributes: &'static str,
    rect: Option<[i64; 4]>,
    text: LayoutText,
}

/// The body and list style a standard layout's placeholder states.
#[derive(Clone, Copy)]
enum LayoutText {
    /// The master's, unchanged.
    Inherited,
    /// Vertical East Asian text, the master's style otherwise.
    Vertical,
    /// The first level's size in hundredths of a point, centred or not, anchored at the bottom.
    Title { size: u32, centred: bool },
    /// Each level's size in hundredths of a point (the fourth's for the fifth to the ninth), each
    /// level without a bullet at its step of half an inch where `unbulleted`.
    Levels {
        sizes: [u32; 4],
        unbulleted: bool,
        centred: bool,
        bold: bool,
        bottom: bool,
    },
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

impl LayoutText {
    /// The `a:bodyPr` and `a:lstStyle` elements of this style.
    fn xml(self) -> String {
        let level = |i: usize, attributes: &str, inner: &str| {
            format!("<a:lvl{n}pPr{attributes}>{inner}</a:lvl{n}pPr>", n = i + 1)
        };
        match self {
            LayoutText::Inherited => "<a:bodyPr/><a:lstStyle/>".into(),
            LayoutText::Vertical => "<a:bodyPr vert=\"eaVert\"/><a:lstStyle/>".into(),
            LayoutText::Title { size, centred } => format!(
                "<a:bodyPr anchor=\"b\"/><a:lstStyle>{}</a:lstStyle>",
                level(
                    0,
                    if centred { " algn=\"ctr\"" } else { "" },
                    &format!("<a:defRPr sz=\"{size}\"/>")
                )
            ),
            LayoutText::Levels {
                sizes,
                unbulleted,
                centred,
                bold,
                bottom,
            } => {
                let mut out = String::from(if bottom {
                    "<a:bodyPr anchor=\"b\"/><a:lstStyle>"
                } else {
                    "<a:bodyPr/><a:lstStyle>"
                });
                for i in 0..9 {
                    let mut attributes = String::new();
                    let mut inner = String::new();
                    if unbulleted {
                        let _ = write!(attributes, " marL=\"{}\" indent=\"0\"", i * 457_200);
                        inner.push_str("<a:buNone/>");
                    }
                    if centred {
                        attributes.push_str(" algn=\"ctr\"");
                    }
                    let _ = write!(
                        inner,
                        "<a:defRPr sz=\"{}\"{}/>",
                        sizes[i.min(3)],
                        if bold { " b=\"1\"" } else { "" }
                    );
                    out.push_str(&level(i, &attributes, &inner));
                }
                out.push_str("</a:lstStyle>");
                out
            }
        }
    }
}

/// A placeholder with the master's text style.
const fn at(attributes: &'static str, rect: Option<[i64; 4]>) -> Placeholder {
    styled(attributes, rect, LayoutText::Inherited)
}

/// A placeholder with a text style of its own.
const fn styled(attributes: &'static str, rect: Option<[i64; 4]>, text: LayoutText) -> Placeholder {
    Placeholder {
        attributes,
        rect,
        text,
    }
}

/// The levels of a placeholder without bullets, each at its step of half an inch.
const fn unbulleted(sizes: [u32; 4], bold: bool, bottom: bool) -> LayoutText {
    LayoutText::Levels {
        sizes,
        unbulleted: true,
        centred: false,
        bold,
        bottom,
    }
}

/// The date, footer and slide number placeholders every standard layout holds.
const FOOTERS: [Placeholder; 3] = [
    at("type=\"dt\" sz=\"half\" idx=\"10\"", None),
    at("type=\"ftr\" sz=\"quarter\" idx=\"11\"", None),
    at("type=\"sldNum\" sz=\"quarter\" idx=\"12\"", None),
];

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

/// The rectangle each placeholder of a master's layout takes, by placeholder type: the
/// layout's own, or the master's placeholder of that type. A title master's layout takes its
/// placeholders' own rectangles.
fn layout_rects(
    master: &Master,
    index: usize,
    width: i64,
    height: i64,
) -> Vec<(&'static str, [i64; 4])> {
    let of = |sheet: &Sheet| -> Vec<(&'static str, [i64; 4])> {
        sheet
            .shapes
            .iter()
            .filter_map(|sh| {
                Some((
                    xml::rect_type(xml::placeholder_type(sh.placeholder?.kind)?),
                    sh.rect,
                ))
            })
            .collect()
    };
    if index == 0
        && let Some(t) = &master.title
    {
        return of(t);
    }
    let from_master = of(&master.sheet);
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
                None => from_master.iter().find(|(t, _)| *t == ty)?.1,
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
    let fill = xml::fill_xml(props, cx, rels, true);
    Some(format!(
        "<p:bg><p:bgPr>{fill}<a:effectLst/></p:bgPr></p:bg>"
    ))
}

/// A slide transition ([MS-PPT] `SlideShowSlideInfoAtom`): the effect, its direction, its
/// speed and how the slide advances.
fn transition_xml(t: sheet::Transition) -> String {
    let speed = match t.speed {
        0 => "slow",
        1 => "med",
        _ => "fast",
    };
    let side = |d: u8| match d {
        0 => "l",
        1 => "u",
        2 => "r",
        _ => "d",
    };
    let corner = |d: u8| match d {
        0 => "lu",
        1 => "ru",
        2 => "ld",
        3 => "rd",
        d => side(d - 4),
    };
    let dir_hv = |d: u8| if d == 0 { "horz" } else { "vert" };
    let effect = match t.effect {
        0 if t.direction == 0 => String::new(),
        0 => "<p:fade thruBlk=\"1\"/>".into(),
        1 => "<p:random/>".into(),
        2 => format!("<p:blinds dir=\"{}\"/>", dir_hv(t.direction)),
        3 => format!("<p:checker dir=\"{}\"/>", dir_hv(t.direction)),
        4 => format!("<p:cover dir=\"{}\"/>", corner(t.direction)),
        5 => "<p:dissolve/>".into(),
        6 => "<p:fade/>".into(),
        7 => format!("<p:pull dir=\"{}\"/>", corner(t.direction)),
        8 => format!("<p:randomBar dir=\"{}\"/>", dir_hv(t.direction)),
        9 => format!("<p:strips dir=\"{}\"/>", corner(t.direction)),
        10 => format!("<p:wipe dir=\"{}\"/>", side(t.direction)),
        11 => format!(
            "<p:zoom dir=\"{}\"/>",
            if t.direction == 0 { "out" } else { "in" }
        ),
        13 => format!(
            "<p:split orient=\"{}\" dir=\"{}\"/>",
            if t.direction.is_multiple_of(2) {
                "horz"
            } else {
                "vert"
            },
            if t.direction < 2 { "out" } else { "in" }
        ),
        17 => "<p:diamond/>".into(),
        18 => "<p:plus/>".into(),
        19 => "<p:wedge/>".into(),
        20 => format!("<p:push dir=\"{}\"/>", side(t.direction)),
        21 => format!("<p:comb dir=\"{}\"/>", dir_hv(t.direction)),
        22 => "<p:newsflash/>".into(),
        23 => "<p:fade/>".into(),
        26 => format!("<p:wheel spokes=\"{}\"/>", t.direction.max(1)),
        27 => "<p:circle/>".into(),
        _ => String::new(),
    };
    let advance = match (t.manual, t.advance_ms) {
        (true, Some(ms)) => format!(" advTm=\"{ms}\""),
        (false, Some(ms)) => format!(" advClick=\"0\" advTm=\"{ms}\""),
        _ => String::new(),
    };
    if effect.is_empty() && advance.is_empty() {
        return String::new();
    }
    format!("<p:transition spd=\"{speed}\"{advance}>{effect}</p:transition>")
}

/// The date, footer and slide number placeholders the header and footer settings `hf` put on a
/// slide, after its own shapes, as PowerPoint 16.114 writes them when it converts a binary
/// presentation (its conversions of POI's headers_footers.ppt and slide_master.ppt): each one
/// the slide does not already hold, numbered after the slide's shapes,
/// with the date as a `datetime` field of the settings' form or the user's text, the footer's
/// text and a slide number field.
fn headers_footers_xml(
    out: &mut String,
    hf: &HeadersFooters,
    shapes: &[sheet::Shape],
    cx: &Context<'_>,
    ids: &mut ShapeNumbers,
) {
    let holds = |ty: &str| {
        shapes
            .iter()
            .any(|s| s.placeholder.and_then(|p| xml::placeholder_type(p.kind)) == Some(ty))
    };
    let mut number = 1;
    // A date with neither today's date nor a text of the user's, and a footer with no text,
    // get no placeholder (PowerPoint 16.114's conversion of POI's slide_master.ppt).
    let dated = hf.date && (hf.today || !hf.user_date.is_empty());
    let footed = hf.footer && !hf.footer_text.is_empty();
    for (on, ty, name, size, idx) in [
        (dated, "dt", "Date Placeholder", "half", 10),
        (footed, "ftr", "Footer Placeholder", "quarter", 11),
        (
            hf.slide_number,
            "sldNum",
            "Slide Number Placeholder",
            "quarter",
            12,
        ),
    ] {
        if !on || holds(ty) {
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
        let content = match ty {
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
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name} {number}\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"{ty}\" sz=\"{size}\" idx=\"{idx}\"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p>{content}<a:endParaRPr lang=\"en-US\"/></a:p></p:txBody></p:sp>"
        );
        number += 1;
    }
}

/// A colour channel in linear light.
fn linear(c: u8) -> f64 {
    let v = f64::from(c) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        libm::pow((v + 0.055) / 1.055, 2.4)
    }
}

/// A linear-light channel back in sRGB.
fn encoded(v: f64) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * libm::pow(v, 1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

/// The fifth accent PowerPoint derives from a binary scheme's fill colour: 40% of the way to
/// white in linear light.
fn toward_white(c: [u8; 3]) -> [u8; 3] {
    c.map(|v| encoded(linear(v) + 0.4 * (1.0 - linear(v))))
}

/// The sixth accent PowerPoint derives from a binary scheme's accent colour: 80% of it in
/// linear light.
fn darker(c: [u8; 3]) -> [u8; 3] {
    c.map(|v| encoded(linear(v) * 0.8))
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("<a:srgbClr val=\"{r:02X}{g:02X}{b:02X}\"/>")
}

/// A theme with the master's colour scheme and the title and body fonts of its text styles.
fn theme_xml(scheme: &Scheme, fonts: &[String], styles: &[(u16, MasterStyle)]) -> String {
    let c = |i: usize| {
        let [r, g, b] = scheme[i];
        format!("<a:srgbClr val=\"{r:02X}{g:02X}{b:02X}\"/>")
    };
    let face = |ty: u16, fallback: &str| {
        styles
            .iter()
            .find(|(t, _)| *t == ty)
            .and_then(|(_, s)| s.levels.first())
            .and_then(|(_, ch)| ch.font)
            .and_then(|f| fonts.get(f as usize))
            .filter(|f| !f.is_empty())
            .cloned()
            .unwrap_or_else(|| fallback.to_string())
    };
    let major = esc(&face(0, "Arial"));
    let minor = esc(&face(1, "Arial"));
    format!(
        "{DECL}<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"Office Theme\"><a:themeElements><a:clrScheme name=\"Converted\"><a:dk1>{}</a:dk1><a:lt1>{}</a:lt1><a:dk2>{}</a:dk2><a:lt2>{}</a:lt2><a:accent1>{}</a:accent1><a:accent2>{}</a:accent2><a:accent3>{}</a:accent3><a:accent4>{}</a:accent4><a:accent5>{}</a:accent5><a:accent6>{}</a:accent6><a:hlink>{}</a:hlink><a:folHlink>{}</a:folHlink></a:clrScheme><a:fontScheme name=\"Converted\"><a:majorFont><a:latin typeface=\"{major}\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:majorFont><a:minorFont><a:latin typeface=\"{minor}\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:minorFont></a:fontScheme><a:fmtScheme name=\"Office\"><a:fillStyleLst><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w=\"9525\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln><a:ln w=\"25400\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln><a:ln w=\"38100\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme></a:themeElements><a:objectDefaults/><a:extraClrSchemeLst/></a:theme>",
        c(1),
        c(0),
        c(3),
        c(2),
        c(4),
        c(5),
        hex(scheme[0]),
        hex(scheme[1]),
        hex(toward_white(scheme[4])),
        hex(darker(scheme[5])),
        c(6),
        c(7),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_derived_accents_are_the_ones_powerpoint_writes() {
        // PowerPoint 16.114's own conversions of Apache POI's text_shapes.ppt and
        // with_textbox.ppt.
        assert_eq!(toward_white([0xBB, 0xE0, 0xE3]), [0xDA, 0xED, 0xEF]);
        assert_eq!(toward_white([0x00, 0xCC, 0x99]), [0xAA, 0xE2, 0xCA]);
        assert_eq!(darker([0x33, 0x33, 0x99]), [0x2D, 0x2D, 0x8A]);
        assert_eq!(darker([0x33, 0x33, 0xCC]), [0x2D, 0x2D, 0xB9]);
    }
}

#[cfg(test)]
mod dump {
    use super::*;

    /// Prints the properties of every shape of every slide of the deck `PPT_DUMP` names.
    #[test]
    fn dump_props() {
        let Ok(path) = std::env::var("PPT_DUMP") else {
            return;
        };
        let bytes = std::fs::read(path).unwrap();
        let streams = document::open(&bytes, None, &ReadLimits::default()).unwrap();
        let doc = streams.document_container().unwrap();
        for e in slide_list(&doc, 0) {
            let c = streams.object(e.persist).unwrap();
            let sheet = read_sheet(&c, &e.texts, &Arc::default());
            eprintln!(
                "slide {} geom {} bg {:?}",
                e.slide_id, sheet.geom, sheet.background
            );
            for s in &sheet.shapes {
                eprintln!("  type {} rect {:?} own {:?}", s.shape_type, s.rect, s.own);
            }
        }
    }
}
