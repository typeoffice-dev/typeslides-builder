//! The semantic layer of candidate (b), written by hand over the raw layer.
//!
//! Model elements (the text body, its paragraphs and their runs, breaks and fields)
//! carry an identifier; run and paragraph properties use unit types; every deeper
//! value (fills, effects, lines, fonts, bullets) is the raw layer's own type. `from_raw`
//! and `to_raw` convert in both directions and lose nothing.

use ooxml_runtime::value::Measure;
use ooxml_runtime::{Emu, FontSize, Percent, Unknown};

use crate::raw;

/// An identifier made from the element path the node was read at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub u64);

impl NodeId {
    fn of(path: &str) -> Self {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in path.bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        NodeId(h)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextBody {
    pub id: NodeId,
    pub body: raw::TextBodyProperties,
    pub list_style: Option<raw::TextListStyle>,
    pub paragraphs: Vec<Paragraph>,
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Paragraph {
    pub id: NodeId,
    pub properties: Option<ParagraphProperties>,
    pub content: Vec<TextContent>,
    pub end_properties: Option<RunProperties>,
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TextContent {
    Run(TextRun),
    Break(LineBreak),
    Field(Field),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextRun {
    pub id: NodeId,
    pub properties: Option<RunProperties>,
    pub text: String,
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LineBreak {
    pub id: NodeId,
    pub properties: Option<RunProperties>,
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub id: NodeId,
    pub field_id: String,
    pub kind: Option<String>,
    pub properties: Option<RunProperties>,
    pub paragraph_properties: Option<ParagraphProperties>,
    pub text: Option<String>,
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunProperties {
    pub line: Option<raw::LineProperties>,
    pub fill: Option<raw::TextCharacterPropertiesChoice>,
    pub effects: Option<raw::TextCharacterPropertiesChoice2>,
    pub highlight: Option<raw::Color>,
    pub underline_line: Option<raw::TextCharacterPropertiesChoice3>,
    pub underline_fill: Option<raw::TextCharacterPropertiesChoice4>,
    pub latin: Option<raw::TextFont>,
    pub east_asian: Option<raw::TextFont>,
    pub complex_script: Option<raw::TextFont>,
    pub symbol: Option<raw::TextFont>,
    pub hyperlink_click: Option<raw::Hyperlink>,
    pub hyperlink_hover: Option<raw::Hyperlink>,
    pub right_to_left: Option<raw::Boolean>,
    pub extensions: Option<raw::OfficeArtExtensionList>,
    pub kumimoji: Option<bool>,
    pub language: Option<String>,
    pub alternate_language: Option<String>,
    pub size: Option<FontSize>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<raw::TextUnderlineType>,
    pub strike: Option<raw::TextStrikeType>,
    pub kerning: Option<FontSize>,
    pub caps: Option<raw::TextCapsType>,
    pub spacing: Option<FontSize>,
    pub normalize_heights: Option<bool>,
    pub baseline: Option<Percent>,
    pub no_proofing: Option<bool>,
    pub dirty: Option<bool>,
    pub spelling_error: Option<bool>,
    pub smart_tag_clean: Option<bool>,
    pub smart_tag_id: Option<i64>,
    pub bookmark: Option<String>,
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParagraphProperties {
    pub line_spacing: Option<raw::TextSpacing>,
    pub space_before: Option<raw::TextSpacing>,
    pub space_after: Option<raw::TextSpacing>,
    pub bullet_color: Option<raw::TextParagraphPropertiesChoice>,
    pub bullet_size: Option<raw::TextParagraphPropertiesChoice2>,
    pub bullet_font: Option<raw::TextParagraphPropertiesChoice3>,
    pub bullet: Option<raw::TextParagraphPropertiesChoice4>,
    pub tabs: Option<raw::TextTabStopList>,
    pub default_run: Option<RunProperties>,
    pub extensions: Option<raw::OfficeArtExtensionList>,
    pub margin_left: Option<Emu>,
    pub margin_right: Option<Emu>,
    pub level: Option<i64>,
    pub indent: Option<Emu>,
    pub alignment: Option<raw::TextAlignType>,
    pub default_tab_size: Option<Emu>,
    pub right_to_left: Option<bool>,
    pub east_asian_line_break: Option<bool>,
    pub font_alignment: Option<raw::TextFontAlignType>,
    pub latin_line_break: Option<bool>,
    pub hanging_punctuation: Option<bool>,
    pub unknown: Unknown,
}

impl TextBody {
    pub fn from_raw(b: raw::TextBody, path: &str) -> Self {
        TextBody {
            id: NodeId::of(path),
            body: b.body_pr,
            list_style: b.lst_style,
            paragraphs: b.p.into_iter().enumerate().map(|(i, p)| Paragraph::from_raw(p, &format!("{path}/p[{i}]"))).collect(),
            unknown: b.unknown,
        }
    }

    pub fn to_raw(self) -> raw::TextBody {
        raw::TextBody {
            body_pr: self.body,
            lst_style: self.list_style,
            p: self.paragraphs.into_iter().map(Paragraph::to_raw).collect(),
            unknown: self.unknown,
        }
    }
}

impl Paragraph {
    fn from_raw(p: raw::TextParagraph, path: &str) -> Self {
        Paragraph {
            id: NodeId::of(path),
            properties: p.p_pr.map(ParagraphProperties::from_raw),
            content: p
                .text_paragraph
                .into_iter()
                .enumerate()
                .map(|(i, c)| {
                    let at = format!("{path}/[{i}]");
                    match c {
                        raw::TextParagraphChoice::R(r) => TextContent::Run(TextRun {
                            id: NodeId::of(&at),
                            properties: r.r_pr.map(RunProperties::from_raw),
                            text: r.t,
                            unknown: r.unknown,
                        }),
                        raw::TextParagraphChoice::Br(b) => TextContent::Break(LineBreak {
                            id: NodeId::of(&at),
                            properties: b.r_pr.map(RunProperties::from_raw),
                            unknown: b.unknown,
                        }),
                        raw::TextParagraphChoice::Fld(f) => TextContent::Field(Field {
                            id: NodeId::of(&at),
                            field_id: f.id,
                            kind: f.type_,
                            properties: f.r_pr.map(RunProperties::from_raw),
                            paragraph_properties: f.p_pr.map(ParagraphProperties::from_raw),
                            text: f.t,
                            unknown: f.unknown,
                        }),
                    }
                })
                .collect(),
            end_properties: p.end_para_r_pr.map(RunProperties::from_raw),
            unknown: p.unknown,
        }
    }

    fn to_raw(self) -> raw::TextParagraph {
        raw::TextParagraph {
            p_pr: self.properties.map(ParagraphProperties::to_raw),
            text_paragraph: self
                .content
                .into_iter()
                .map(|c| match c {
                    TextContent::Run(r) => raw::TextParagraphChoice::R(Box::new(raw::RegularTextRun {
                        r_pr: r.properties.map(RunProperties::to_raw),
                        t: r.text,
                        unknown: r.unknown,
                    })),
                    TextContent::Break(b) => raw::TextParagraphChoice::Br(Box::new(raw::TextLineBreak {
                        r_pr: b.properties.map(RunProperties::to_raw),
                        unknown: b.unknown,
                    })),
                    TextContent::Field(f) => raw::TextParagraphChoice::Fld(Box::new(raw::TextField {
                        r_pr: f.properties.map(RunProperties::to_raw),
                        p_pr: f.paragraph_properties.map(ParagraphProperties::to_raw),
                        t: f.text,
                        id: f.field_id,
                        type_: f.kind,
                        unknown: f.unknown,
                    })),
                })
                .collect(),
            end_para_r_pr: self.end_properties.map(RunProperties::to_raw),
            unknown: self.unknown,
        }
    }
}

impl RunProperties {
    fn from_raw(r: raw::TextCharacterProperties) -> Self {
        RunProperties {
            line: r.ln,
            fill: r.text_character_properties,
            effects: r.text_character_properties_choice2,
            highlight: r.highlight,
            underline_line: r.text_character_properties_choice3,
            underline_fill: r.text_character_properties_choice4,
            latin: r.latin,
            east_asian: r.ea,
            complex_script: r.cs,
            symbol: r.sym,
            hyperlink_click: r.hlink_click,
            hyperlink_hover: r.hlink_mouse_over,
            right_to_left: r.rtl,
            extensions: r.ext_lst,
            kumimoji: r.kumimoji,
            language: r.lang,
            alternate_language: r.alt_lang,
            size: r.sz.map(FontSize),
            bold: r.b,
            italic: r.i,
            underline: r.u,
            strike: r.strike,
            kerning: r.kern.map(FontSize),
            caps: r.cap,
            spacing: r.spc.map(|m| FontSize(m.0)),
            normalize_heights: r.normalize_h,
            baseline: r.baseline.map(|m| Percent(m.0)),
            no_proofing: r.no_proof,
            dirty: r.dirty,
            spelling_error: r.err,
            smart_tag_clean: r.smt_clean,
            smart_tag_id: r.smt_id,
            bookmark: r.bmk,
            unknown: r.unknown,
        }
    }

    fn to_raw(self) -> raw::TextCharacterProperties {
        raw::TextCharacterProperties {
            ln: self.line,
            text_character_properties: self.fill,
            text_character_properties_choice2: self.effects,
            highlight: self.highlight,
            text_character_properties_choice3: self.underline_line,
            text_character_properties_choice4: self.underline_fill,
            latin: self.latin,
            ea: self.east_asian,
            cs: self.complex_script,
            sym: self.symbol,
            hlink_click: self.hyperlink_click,
            hlink_mouse_over: self.hyperlink_hover,
            rtl: self.right_to_left,
            ext_lst: self.extensions,
            kumimoji: self.kumimoji,
            lang: self.language,
            alt_lang: self.alternate_language,
            sz: self.size.map(|s| s.0),
            b: self.bold,
            i: self.italic,
            u: self.underline,
            strike: self.strike,
            kern: self.kerning.map(|s| s.0),
            cap: self.caps,
            spc: self.spacing.map(|s| Measure(s.0)),
            normalize_h: self.normalize_heights,
            baseline: self.baseline.map(|p| Measure(p.0)),
            no_proof: self.no_proofing,
            dirty: self.dirty,
            err: self.spelling_error,
            smt_clean: self.smart_tag_clean,
            smt_id: self.smart_tag_id,
            bmk: self.bookmark,
            unknown: self.unknown,
        }
    }
}

impl ParagraphProperties {
    fn from_raw(p: raw::TextParagraphProperties) -> Self {
        ParagraphProperties {
            line_spacing: p.ln_spc,
            space_before: p.spc_bef,
            space_after: p.spc_aft,
            bullet_color: p.text_paragraph_properties,
            bullet_size: p.text_paragraph_properties_choice2,
            bullet_font: p.text_paragraph_properties_choice3,
            bullet: p.text_paragraph_properties_choice4,
            tabs: p.tab_lst,
            default_run: p.def_r_pr.map(RunProperties::from_raw),
            extensions: p.ext_lst,
            margin_left: p.mar_l.map(Emu),
            margin_right: p.mar_r.map(Emu),
            level: p.lvl,
            indent: p.indent.map(Emu),
            alignment: p.algn,
            default_tab_size: p.def_tab_sz.map(|m| Emu(m.0)),
            right_to_left: p.rtl,
            east_asian_line_break: p.ea_ln_brk,
            font_alignment: p.font_algn,
            latin_line_break: p.latin_ln_brk,
            hanging_punctuation: p.hanging_punct,
            unknown: p.unknown,
        }
    }

    fn to_raw(self) -> raw::TextParagraphProperties {
        raw::TextParagraphProperties {
            ln_spc: self.line_spacing,
            spc_bef: self.space_before,
            spc_aft: self.space_after,
            text_paragraph_properties: self.bullet_color,
            text_paragraph_properties_choice2: self.bullet_size,
            text_paragraph_properties_choice3: self.bullet_font,
            text_paragraph_properties_choice4: self.bullet,
            tab_lst: self.tabs,
            def_r_pr: self.default_run.map(RunProperties::to_raw),
            ext_lst: self.extensions,
            mar_l: self.margin_left.map(|e| e.0),
            mar_r: self.margin_right.map(|e| e.0),
            lvl: self.level,
            indent: self.indent.map(|e| e.0),
            algn: self.alignment,
            def_tab_sz: self.default_tab_size.map(|e| Measure(e.0)),
            rtl: self.right_to_left,
            ea_ln_brk: self.east_asian_line_break,
            font_algn: self.font_alignment,
            latin_ln_brk: self.latin_line_break,
            hanging_punct: self.hanging_punctuation,
            unknown: self.unknown,
        }
    }
}
