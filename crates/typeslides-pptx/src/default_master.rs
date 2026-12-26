//! PowerPoint's default slide master: the master its repair makes of a damaged one, and the
//! master 「슬라이드 마스터 삽입」 adds with its eleven layouts and the default theme (PowerPoint
//! 16.114, measured). Both are written here, so the repair and an insert share one master.
//!
//! The master's and the layouts' rectangles are stated on a slide of 12192000 by 6858000 EMU and
//! fitted to the slide they are written for: x and the width scale with the slide's width, y and
//! the height with its height (measured on 4:3 and on a taller slide). The prompts, the names
//! and the theme's name and faces are in the language of the application ([`RepairText`]).

use std::fmt::Write as _;
use std::io::{Cursor, Write};

use quick_xml::escape::escape;
use typecore_package::DECLARATION;
use typecore_package::RepairDate;
use typeslides_model::page_master::PageMasterWords;

use crate::PptxError;
use crate::layout_table::{LayoutText, Placeholder, at, styled, unbulleted};
use crate::repair_parts::{BACKGROUND, CLR_MAP, GROUP, NAMESPACES, body_levels, text_styles};
use crate::repair_text::{RepairLanguage, RepairText};

/// The slide the master's and the default layouts' rectangles are stated on.
const BASE: (i64, i64) = (12_192_000, 6_858_000);

/// `value` stated on `base` and fitted to `size`, rounded half up.
fn fitted(value: i64, size: i64, base: i64) -> i64 {
    (value * size * 2 + base) / (base * 2)
}

/// What differs between the master the repair makes and the master an insert adds.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MasterForm<'a> {
    /// The language of the application.
    pub(crate) language: RepairLanguage,
    /// The date the date placeholder shows; none leaves it empty.
    pub(crate) today: Option<RepairDate>,
    /// The slide's width and height, in EMU.
    pub(crate) size: (i64, i64),
    /// The master and its layouts are kept when no slide uses them (`preserve`).
    pub(crate) preserve: bool,
    /// The message holding the attributes of a prompt's run.
    pub(crate) run: &'a str,
    /// The last paragraph of a prompt ends with the attributes of its end mark.
    pub(crate) marked: bool,
}

impl MasterForm<'_> {
    /// A rectangle `[x, y, width, height]` stated on [`BASE`], fitted to the slide.
    fn rect(&self, [x, y, w, h]: [i64; 4]) -> [i64; 4] {
        let (width, height) = self.size;
        [
            fitted(x, width, BASE.0),
            fitted(y, height, BASE.1),
            fitted(w, width, BASE.0),
            fitted(h, height, BASE.1),
        ]
    }

    fn preserved(&self) -> &'static str {
        if self.preserve { " preserve=\"1\"" } else { "" }
    }
}

/// The text a placeholder of the default master or its layouts holds.
#[derive(Clone, Copy)]
enum Prompt {
    /// The title's prompt.
    Title,
    /// The subtitle's prompt.
    Subtitle,
    /// The five levels of a body's prompt.
    Levels,
    /// The first level of a body's prompt alone.
    Text,
    /// An empty paragraph.
    Empty,
    /// The date field.
    Date,
    /// The slide number field.
    Number,
}

/// A placeholder of a default layout: the table's placeholder, the message naming its shape and
/// its prompt.
#[derive(Clone, Copy)]
struct DefaultPlaceholder {
    placeholder: Placeholder,
    name: &'static str,
    prompt: Prompt,
}

/// A default layout: its type, the message naming it and its placeholders.
struct DefaultLayout {
    kind: &'static str,
    name: &'static str,
    placeholders: &'static [DefaultPlaceholder],
}

const fn ph(placeholder: Placeholder, name: &'static str, prompt: Prompt) -> DefaultPlaceholder {
    DefaultPlaceholder {
        placeholder,
        name,
        prompt,
    }
}

const TITLE: DefaultPlaceholder = ph(at("type=\"title\"", None), "layout-title", Prompt::Title);
const CONTENT: DefaultPlaceholder =
    ph(at("idx=\"1\"", None), "placeholder-content", Prompt::Levels);
const DATE: DefaultPlaceholder = ph(
    at("type=\"dt\" sz=\"half\" idx=\"10\"", None),
    "placeholder-date",
    Prompt::Date,
);
const FOOTER: DefaultPlaceholder = ph(
    at("type=\"ftr\" sz=\"quarter\" idx=\"11\"", None),
    "placeholder-footer",
    Prompt::Empty,
);
const NUMBER: DefaultPlaceholder = ph(
    at("type=\"sldNum\" sz=\"quarter\" idx=\"12\"", None),
    "placeholder-number",
    Prompt::Number,
);

/// A caption's title, anchored at the bottom in 32 points.
const CAPTION_TITLE: DefaultPlaceholder = ph(
    styled(
        "type=\"title\"",
        Some([839_788, 457_200, 3_932_237, 1_600_200]),
        LayoutText::Title {
            size: 3200,
            centred: false,
        },
    ),
    "layout-title",
    Prompt::Title,
);

/// A caption's text, without bullets, from 16 points.
const CAPTION_TEXT: DefaultPlaceholder = ph(
    styled(
        "type=\"body\" sz=\"half\" idx=\"2\"",
        Some([839_788, 2_057_400, 3_932_237, 3_811_588]),
        unbulleted([1600, 1400, 1200, 1000], false, false),
    ),
    "placeholder-text",
    Prompt::Text,
);

/// The eleven layouts 「슬라이드 마스터 삽입」 gives the master it adds, in its order
/// (PowerPoint 16.114, measured on a 16:9 slide).
const DEFAULT_LAYOUTS: [DefaultLayout; 11] = [
    DefaultLayout {
        kind: "title",
        name: "layout-name-title-slide",
        placeholders: &[
            ph(
                styled(
                    "type=\"ctrTitle\"",
                    Some([1_524_000, 1_122_363, 9_144_000, 2_387_600]),
                    LayoutText::Title {
                        size: 6000,
                        centred: true,
                    },
                ),
                "layout-title",
                Prompt::Title,
            ),
            ph(
                styled(
                    "type=\"subTitle\" idx=\"1\"",
                    Some([1_524_000, 3_602_038, 9_144_000, 1_655_762]),
                    LayoutText::Levels {
                        sizes: [2400, 2000, 1800, 1600],
                        unbulleted: true,
                        centred: true,
                        bold: false,
                        bottom: false,
                        muted: false,
                    },
                ),
                "placeholder-subtitle",
                Prompt::Subtitle,
            ),
            DATE,
            FOOTER,
            NUMBER,
        ],
    },
    DefaultLayout {
        kind: "obj",
        name: "layout-name-title-content",
        placeholders: &[TITLE, CONTENT, DATE, FOOTER, NUMBER],
    },
    DefaultLayout {
        kind: "secHead",
        name: "layout-name-section-header",
        placeholders: &[
            ph(
                styled(
                    "type=\"title\"",
                    Some([831_850, 1_709_738, 10_515_600, 2_852_737]),
                    LayoutText::Title {
                        size: 6000,
                        centred: false,
                    },
                ),
                "layout-title",
                Prompt::Title,
            ),
            ph(
                styled(
                    "type=\"body\" idx=\"1\"",
                    Some([831_850, 4_589_463, 10_515_600, 1_500_187]),
                    LayoutText::Levels {
                        sizes: [2400, 2000, 1800, 1600],
                        unbulleted: true,
                        centred: false,
                        bold: false,
                        bottom: false,
                        muted: true,
                    },
                ),
                "placeholder-text",
                Prompt::Text,
            ),
            DATE,
            FOOTER,
            NUMBER,
        ],
    },
    DefaultLayout {
        kind: "twoObj",
        name: "layout-name-two-content",
        placeholders: &[
            TITLE,
            ph(
                at(
                    "sz=\"half\" idx=\"1\"",
                    Some([838_200, 1_825_625, 5_181_600, 4_351_338]),
                ),
                "placeholder-content",
                Prompt::Levels,
            ),
            ph(
                at(
                    "sz=\"half\" idx=\"2\"",
                    Some([6_172_200, 1_825_625, 5_181_600, 4_351_338]),
                ),
                "placeholder-content",
                Prompt::Levels,
            ),
            DATE,
            FOOTER,
            NUMBER,
        ],
    },
    DefaultLayout {
        kind: "twoTxTwoObj",
        name: "layout-name-comparison",
        placeholders: &[
            ph(
                at(
                    "type=\"title\"",
                    Some([839_788, 365_125, 10_515_600, 1_325_563]),
                ),
                "layout-title",
                Prompt::Title,
            ),
            ph(
                styled(
                    "type=\"body\" idx=\"1\"",
                    Some([839_788, 1_681_163, 5_157_787, 823_912]),
                    unbulleted([2400, 2000, 1800, 1600], true, true),
                ),
                "placeholder-text",
                Prompt::Text,
            ),
            ph(
                at(
                    "sz=\"half\" idx=\"2\"",
                    Some([839_788, 2_505_075, 5_157_787, 3_684_588]),
                ),
                "placeholder-content",
                Prompt::Levels,
            ),
            ph(
                styled(
                    "type=\"body\" sz=\"quarter\" idx=\"3\"",
                    Some([6_172_200, 1_681_163, 5_183_188, 823_912]),
                    unbulleted([2400, 2000, 1800, 1600], true, true),
                ),
                "placeholder-text",
                Prompt::Text,
            ),
            ph(
                at(
                    "sz=\"quarter\" idx=\"4\"",
                    Some([6_172_200, 2_505_075, 5_183_188, 3_684_588]),
                ),
                "placeholder-content",
                Prompt::Levels,
            ),
            DATE,
            FOOTER,
            NUMBER,
        ],
    },
    DefaultLayout {
        kind: "titleOnly",
        name: "layout-name-title-only",
        placeholders: &[TITLE, DATE, FOOTER, NUMBER],
    },
    DefaultLayout {
        kind: "blank",
        name: "layout-name-blank",
        placeholders: &[DATE, FOOTER, NUMBER],
    },
    DefaultLayout {
        kind: "objTx",
        name: "layout-name-content-caption",
        placeholders: &[
            CAPTION_TITLE,
            ph(
                styled(
                    "idx=\"1\"",
                    Some([5_183_188, 987_425, 6_172_200, 4_873_625]),
                    LayoutText::Levels {
                        sizes: [3200, 2800, 2400, 2000],
                        unbulleted: false,
                        centred: false,
                        bold: false,
                        bottom: false,
                        muted: false,
                    },
                ),
                "placeholder-content",
                Prompt::Levels,
            ),
            CAPTION_TEXT,
            DATE,
            FOOTER,
            NUMBER,
        ],
    },
    DefaultLayout {
        kind: "picTx",
        name: "layout-name-picture-caption",
        placeholders: &[
            CAPTION_TITLE,
            ph(
                styled(
                    "type=\"pic\" idx=\"1\"",
                    Some([5_183_188, 987_425, 6_172_200, 4_873_625]),
                    unbulleted([3200, 2800, 2400, 2000], false, false),
                ),
                "placeholder-picture",
                Prompt::Empty,
            ),
            CAPTION_TEXT,
            DATE,
            FOOTER,
            NUMBER,
        ],
    },
    DefaultLayout {
        kind: "vertTx",
        name: "layout-name-title-vertical-text",
        placeholders: &[
            TITLE,
            ph(
                styled(
                    "type=\"body\" orient=\"vert\" idx=\"1\"",
                    None,
                    LayoutText::Vertical,
                ),
                "placeholder-vertical-text",
                Prompt::Levels,
            ),
            DATE,
            FOOTER,
            NUMBER,
        ],
    },
    DefaultLayout {
        kind: "vertTitleAndTx",
        name: "layout-name-vertical-title-text",
        placeholders: &[
            ph(
                styled(
                    "type=\"title\" orient=\"vert\"",
                    Some([8_724_900, 365_125, 2_628_900, 5_811_838]),
                    LayoutText::Vertical,
                ),
                "placeholder-vertical-title",
                Prompt::Title,
            ),
            ph(
                styled(
                    "type=\"body\" orient=\"vert\" idx=\"1\"",
                    Some([838_200, 365_125, 7_734_300, 5_811_838]),
                    LayoutText::Vertical,
                ),
                "placeholder-vertical-text",
                Prompt::Levels,
            ),
            DATE,
            FOOTER,
            NUMBER,
        ],
    },
];

/// The paragraphs of `prompt` in `form`'s language.
fn paragraphs(form: &MasterForm<'_>, prompt: Prompt, field: usize) -> String {
    let language = form.language;
    let run = language.text(form.run);
    let end = language.text("end-attributes");
    let one = |text: &str| {
        format!("<a:p><a:r><a:rPr {run}/><a:t>{text}</a:t></a:r><a:endParaRPr {end}/></a:p>")
    };
    match prompt {
        Prompt::Title => one(language.text("title-prompt")),
        Prompt::Subtitle => one(language.text("subtitle-prompt")),
        Prompt::Text => format!(
            "<a:p><a:pPr lvl=\"0\"/><a:r><a:rPr {run}/><a:t>{}</a:t></a:r></a:p>",
            language.text("text-prompt")
        ),
        Prompt::Levels => {
            let levels = body_levels(language);
            let last = levels.len();
            levels
                .iter()
                .enumerate()
                .map(|(i, (level, text))| {
                    let mark = match form.marked && i + 1 == last {
                        true => format!("<a:endParaRPr {end}/>"),
                        false => String::new(),
                    };
                    format!(
                        "<a:p><a:pPr lvl=\"{level}\"/><a:r><a:rPr {run}/><a:t>{text}</a:t></a:r>{mark}</a:p>"
                    )
                })
                .collect()
        }
        Prompt::Empty => format!("<a:p><a:endParaRPr {end}/></a:p>"),
        Prompt::Date => {
            let date = form
                .today
                .map(|d| language.date_text(d))
                .unwrap_or_default();
            format!(
                "<a:p><a:fld id=\"{{3E8B5E10-0000-4000-8000-000000000{field:03}}}\" type=\"datetimeFigureOut\"><a:rPr {run} smtClean=\"0\"/><a:t>{date}</a:t></a:fld><a:endParaRPr {end}/></a:p>"
            )
        }
        Prompt::Number => format!(
            "<a:p><a:fld id=\"{{3E8B5E10-0000-4000-8000-000000000{field:03}}}\" type=\"slidenum\"><a:rPr {run} smtClean=\"0\"/><a:t>‹#›</a:t></a:fld><a:endParaRPr {end}/></a:p>"
        ),
    }
}

/// The default master's slide layout at `index` among the eleven, in `form`.
fn layout_xml(form: &MasterForm<'_>, layout: &DefaultLayout) -> String {
    let language = form.language;
    let mut shapes = String::new();
    for (
        n,
        DefaultPlaceholder {
            placeholder,
            name,
            prompt,
        },
    ) in layout.placeholders.iter().enumerate()
    {
        let id = n + 2;
        let sp_pr = match placeholder.rect {
            Some(rect) => {
                let [x, y, w, h] = form.rect(rect);
                format!(
                    "<p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm></p:spPr>"
                )
            }
            None => "<p:spPr/>".into(),
        };
        // A picture placeholder keeps its picture's proportions.
        let locks = if placeholder.attributes.contains("type=\"pic\"") {
            "<a:spLocks noGrp=\"1\" noChangeAspect=\"1\"/>"
        } else {
            "<a:spLocks noGrp=\"1\"/>"
        };
        let _ = write!(
            shapes,
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{} {}\"/><p:cNvSpPr>{locks}</p:cNvSpPr><p:nvPr><p:ph {}/></p:nvPr></p:nvSpPr>{sp_pr}<p:txBody>{}{}</p:txBody></p:sp>",
            language.text(name),
            id - 1,
            placeholder.attributes,
            placeholder.text.xml(),
            paragraphs(form, *prompt, id - 2),
        );
    }
    format!(
        "{DECLARATION}<p:sldLayout {NAMESPACES} type=\"{}\"{}><p:cSld name=\"{}\"><p:spTree>{GROUP}{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>",
        layout.kind,
        form.preserved(),
        language.text(layout.name),
    )
}

/// The default master: the title, text, date, footer and slide number placeholders in their
/// places and the default text styles, listing the layouts in `layouts` (`(id, relationship
/// id)`).
pub(crate) fn master_xml(form: &MasterForm<'_>, layouts: &[(u64, String)]) -> String {
    let language = form.language;
    let list: String = layouts
        .iter()
        .map(|(id, rid)| {
            let rid = escape(rid);
            format!("<p:sldLayoutId id=\"{id}\" r:id=\"{rid}\"/>")
        })
        .collect();
    let run = language.text(form.run);
    let shape = |id: usize,
                 name: &str,
                 ph: &str,
                 rect: [i64; 4],
                 body: &str,
                 list: &str,
                 text: &str| {
        let [x, y, w, h] = form.rect(rect);
        format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name} {n}\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph {ph}/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr vert=\"horz\" lIns=\"91440\" tIns=\"45720\" rIns=\"91440\" bIns=\"45720\" rtlCol=\"0\"{body}{list}{text}</p:txBody></p:sp>",
            n = id - 1,
        )
    };
    // A footer placeholder and the two that hold a field: the date and the slide number.
    let small = |id: usize,
                 key: &str,
                 kind: &str,
                 size: &str,
                 x: i64,
                 w: i64,
                 algn: &str,
                 prompt: Prompt| {
        let style = format!(
            "<a:lstStyle><a:lvl1pPr algn=\"{algn}\"><a:defRPr sz=\"1200\"><a:solidFill><a:schemeClr val=\"tx1\"><a:tint val=\"82000\"/></a:schemeClr></a:solidFill></a:defRPr></a:lvl1pPr></a:lstStyle>"
        );
        shape(
            id,
            language.text(key),
            &format!("type=\"{kind}\" sz=\"{size}\" idx=\"{}\"", id - 2),
            [x, 6_356_350, w, 365_125],
            " anchor=\"ctr\"/>",
            &style,
            &paragraphs(form, prompt, id - 2),
        )
    };
    let title = shape(
        2,
        language.text("placeholder-title"),
        "type=\"title\"",
        [838_200, 365_125, 10_515_600, 1_325_563],
        " anchor=\"ctr\"><a:normAutofit/></a:bodyPr>",
        "<a:lstStyle/>",
        &match form.marked {
            true => paragraphs(form, Prompt::Title, 0),
            false => format!(
                "<a:p><a:r><a:rPr {run}/><a:t>{}</a:t></a:r></a:p>",
                language.text("title-prompt")
            ),
        },
    );
    let text = shape(
        3,
        language.text("placeholder-text"),
        "type=\"body\" idx=\"1\"",
        [838_200, 1_825_625, 10_515_600, 4_351_338],
        "><a:normAutofit/></a:bodyPr>",
        "<a:lstStyle/>",
        &paragraphs(form, Prompt::Levels, 1),
    );
    format!(
        "{DECLARATION}<p:sldMaster {NAMESPACES}{preserve}><p:cSld>{BACKGROUND}<p:spTree>{GROUP}{title}{text}{date}{footer}{number}</p:spTree></p:cSld>{CLR_MAP}<p:sldLayoutIdLst>{list}</p:sldLayoutIdLst>{styles}</p:sldMaster>",
        preserve = form.preserved(),
        date = small(
            4,
            "placeholder-date",
            "dt",
            "half",
            838_200,
            2_743_200,
            "l",
            Prompt::Date
        ),
        footer = small(
            5,
            "placeholder-footer",
            "ftr",
            "quarter",
            4_038_600,
            4_114_800,
            "ctr",
            Prompt::Empty
        ),
        number = small(
            6,
            "placeholder-number",
            "sldNum",
            "quarter",
            8_610_600,
            2_743_200,
            "r",
            Prompt::Number
        ),
        styles = text_styles(),
    )
}

/// The base of the name 「슬라이드 마스터 삽입」 gives the theme of the master it adds, in
/// `language` (「디자인 사용자 지정」); a deck whose master's theme takes it already numbers the
/// next one 「<n>_<name>」 as a duplicate does.
#[must_use]
pub fn inserted_theme_name(language: RepairLanguage) -> &'static str {
    language.text("inserted-theme-name")
}

/// The name 「레이아웃 삽입」 gives the layout it adds, in `language` (「사용자 지정 레이아웃」,
/// PowerPoint 16.114, measured; English 「Custom Layout」 as shapecrawler/032.pptx holds it).
#[must_use]
pub fn inserted_layout_name(language: RepairLanguage) -> &'static str {
    language.text("inserted-layout-name")
}

/// What the notes master and the handout master their views write say: the names of their
/// placeholders and the prompts of the notes body in `language`. Their header, date, footer and
/// number are in American English in every language of the application, the date field showing
/// `today` as that language writes a date (PowerPoint 16.114, measured in Korean).
pub fn page_master_words(language: RepairLanguage, today: Option<RepairDate>) -> PageMasterWords {
    let [first, second, third, fourth, fifth] =
        ["text-prompt", "level-2", "level-3", "level-4", "level-5"].map(|key| language.text(key));
    PageMasterWords {
        header: language.text("placeholder-header"),
        date: language.text("placeholder-date"),
        slide_image: language.text("placeholder-slide-image"),
        notes: language.text("placeholder-notes"),
        footer: language.text("placeholder-footer"),
        slide_number: language.text("placeholder-number"),
        levels: Some((
            [first, second, third, fourth, fifth],
            language.text("end-attributes"),
        )),
        today: today.map_or_else(String::new, |date| RepairLanguage::English.date_text(date)),
        language: Some("en-US"),
        theme: Some(language),
    }
}

/// A presentation package holding no slide and one master: the master 「슬라이드 마스터 삽입」
/// adds, with its eleven layouts and the default theme named `theme_name`, fitted to a slide of
/// `size` (width and height in EMU), its prompts and names in `language`, its date placeholder
/// showing `today`. Reading it the way a deck is read gives the master as a deck holds it.
///
/// # Errors
///
/// [`PptxError::Zip`] when the package cannot be written.
pub fn default_master_package(
    language: RepairLanguage,
    today: Option<RepairDate>,
    size: (i64, i64),
    theme_name: &str,
) -> Result<Vec<u8>, PptxError> {
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
    const CT: &str = "application/vnd.openxmlformats-officedocument.";
    let form = MasterForm {
        language,
        today,
        size,
        preserve: true,
        run: "end-attributes",
        marked: true,
    };
    let rels = |items: &[(String, String)]| -> String {
        let list: String = items
            .iter()
            .enumerate()
            .map(|(i, (kind, target))| {
                format!(
                    "<Relationship Id=\"rId{}\" Type=\"{REL}{kind}\" Target=\"{target}\"/>",
                    i + 1
                )
            })
            .collect();
        format!(
            "{DECLARATION}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{list}</Relationships>"
        )
    };
    let mut parts: Vec<(String, String)> = Vec::new();
    let mut overrides = vec![
        (
            "/ppt/presentation.xml".to_string(),
            "presentationml.presentation.main+xml",
        ),
        (
            "/ppt/slideMasters/slideMaster1.xml".to_string(),
            "presentationml.slideMaster+xml",
        ),
        ("/ppt/theme/theme1.xml".to_string(), "theme+xml"),
    ];
    let mut master_rels = Vec::new();
    let mut listed = Vec::new();
    for (i, layout) in DEFAULT_LAYOUTS.iter().enumerate() {
        let n = i + 1;
        let name = format!("ppt/slideLayouts/slideLayout{n}.xml");
        parts.push((name.clone(), layout_xml(&form, layout)));
        parts.push((
            format!("ppt/slideLayouts/_rels/slideLayout{n}.xml.rels"),
            rels(&[(
                "slideMaster".into(),
                "../slideMasters/slideMaster1.xml".into(),
            )]),
        ));
        overrides.push((format!("/{name}"), "presentationml.slideLayout+xml"));
        master_rels.push((
            "slideLayout".to_string(),
            format!("../slideLayouts/slideLayout{n}.xml"),
        ));
        listed.push((2_147_483_649 + i as u64, format!("rId{n}")));
    }
    master_rels.push(("theme".into(), "../theme/theme1.xml".into()));
    parts.push((
        "ppt/slideMasters/slideMaster1.xml".into(),
        master_xml(&form, &listed),
    ));
    parts.push((
        "ppt/slideMasters/_rels/slideMaster1.xml.rels".into(),
        rels(&master_rels),
    ));
    parts.push((
        "ppt/theme/theme1.xml".into(),
        language.theme_named(theme_name),
    ));
    let (width, height) = size;
    parts.push((
        "ppt/presentation.xml".into(),
        format!(
            "{DECLARATION}<p:presentation {NAMESPACES}><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst><p:sldSz cx=\"{width}\" cy=\"{height}\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>"
        ),
    ));
    parts.push((
        "ppt/_rels/presentation.xml.rels".into(),
        rels(&[
            ("slideMaster".into(), "slideMasters/slideMaster1.xml".into()),
            ("theme".into(), "theme/theme1.xml".into()),
        ]),
    ));
    parts.push((
        "_rels/.rels".into(),
        rels(&[("officeDocument".into(), "ppt/presentation.xml".into())]),
    ));
    let types: String = overrides
        .iter()
        .map(|(part, kind)| format!("<Override PartName=\"{part}\" ContentType=\"{CT}{kind}\"/>"))
        .collect();
    let content_types = format!(
        "{DECLARATION}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>{types}</Types>"
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    let zipped = |e: zip::result::ZipError| PptxError::Zip(e.to_string());
    zip.start_file("[Content_Types].xml", options)
        .map_err(zipped)?;
    zip.write_all(content_types.as_bytes())
        .map_err(PptxError::Io)?;
    for (name, xml) in &parts {
        zip.start_file(name.as_str(), options).map_err(zipped)?;
        zip.write_all(xml.as_bytes()).map_err(PptxError::Io)?;
    }
    Ok(zip.finish().map_err(zipped)?.into_inner())
}

#[cfg(test)]
mod tests;
