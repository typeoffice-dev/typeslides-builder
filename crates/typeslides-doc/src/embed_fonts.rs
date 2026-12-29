//! Embedding the faces a deck uses into the package it exports (`p:embeddedFontLst`,
//! `ppt/fonts/fontN.fntdata`), as PowerPoint 16.114 for Mac does when its 「파일에 글꼴 포함」
//! setting is on: [`EmbedFonts::Used`] for 「사용된 문자만 포함」, [`EmbedFonts::All`] for
//! 「모든 문자 포함」.
//!
//! What is embedded follows PowerPoint (measured in PowerPoint 16.114,
//! `testing/powerpoint-probes/embedded-fonts`):
//!
//! - for each family the text names, the face of every style slot (regular, bold, italic,
//!   bold italic) the family has a face for, whichever slots the runs take: PowerPoint embedded
//!   Verdana's four faces for text in its regular and bold; a family with no regular face of
//!   its own is not embedded;
//! - `p:font` states the face's PANOSE, pitch and family, and character set as PowerPoint
//!   does;
//! - a run takes its Latin face for its Latin text, its East Asian face where it holds East
//!   Asian text and its complex-script face where it holds complex-script text;
//! - under [`EmbedFonts::Used`] every face is subset to one character set, every character of
//!   the deck's text, as PowerPoint gives one set to every face it subsets;
//! - the presentation states `embedTrueTypeFonts`, and `saveSubsetFonts` under
//!   [`EmbedFonts::Used`].
//!
//! The faces come from the chain text is measured through, in its order: the deck's embedded
//! faces, its `fonts/`, the installed fonts where the host reads them, and the app font set.
//! The app set answers only for a family it holds by that name: a face drawn in place of
//! another family (Carlito for Calibri) is never embedded under the family it stands in for.
//! A face whose licence (OS/2 `fsType`) allows no embedding is reported and left out.
//!
//! The text read is the slides', and the text of the layouts and masters outside their
//! placeholders, which every slide using them draws. Chart and diagram text are not read.
//!
//! Embedding runs only when a deck is exported: a build, and so an edit, does none of it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Deserialize;
use typecore_font::embedding::{EmbedRefusal, WholeReason, embed_face, font_attributes, is_italic};
use typecore_font::text_measure::{Script, classify_script};
use typecore_font::{AppFonts, FontFace, FontStyle, ParsedSetFont};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::resolve::Applied;
use typecore_model::resolve::TextChain;
use typecore_model::resolve::Typeface;
use typecore_model::schema::a;
use typeslides_model::deck::Deck;
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;

use crate::DocumentFiles;
use crate::layout::{embedded_faces, table_of};
use typecore_doc::DocumentFaces;

/// Which characters of each face an export embeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum EmbedFonts {
    /// Only the characters the deck's text uses (PowerPoint's 「사용된 문자만 포함」).
    Used,
    /// Every character of each face (PowerPoint's 「모든 문자 포함」).
    All,
}

impl EmbedFonts {
    /// The mode `text` names: `used` or `all`.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "used" => Some(Self::Used),
            "all" => Some(Self::All),
            _ => None,
        }
    }
}

/// One style slot of an embedded family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot {
    Regular,
    Bold,
    Italic,
    BoldItalic,
}

impl Slot {
    /// The four slots in the order `p:embeddedFont` lists them.
    pub const ALL: [Slot; 4] = [Slot::Regular, Slot::Bold, Slot::Italic, Slot::BoldItalic];

    fn style(self) -> FontStyle {
        FontStyle {
            bold: matches!(self, Self::Bold | Self::BoldItalic),
            italic: matches!(self, Self::Italic | Self::BoldItalic),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::Bold => "bold",
            Self::Italic => "italic",
            Self::BoldItalic => "bold italic",
        }
    }
}

/// Where an embedded face was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceSource {
    /// The deck's own fonts: its embedded faces or its `fonts/`.
    Deck,
    /// A font installed on the machine.
    Installed,
    /// The app font set.
    App,
}

/// A face the export embedded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedFace {
    pub family: String,
    pub slot: Slot,
    pub source: FaceSource,
    /// The part written, a path under `ppt/`.
    pub part: String,
    pub subset: bool,
    /// Why a face asked to be subset was embedded whole.
    pub whole_because: Option<WholeReason>,
}

/// A face the deck uses that the export did not embed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotEmbedded {
    pub family: String,
    pub slot: Slot,
    pub reason: NotEmbeddedReason,
}

/// Why a face was not embedded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotEmbeddedReason {
    /// No font the chain reads holds the family by that name.
    NotFound,
    /// The face's licence or file refuses it.
    Refused(EmbedRefusal),
}

impl fmt::Display for NotEmbedded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let slot = self.slot.name();
        match &self.reason {
            NotEmbeddedReason::NotFound => write!(
                f,
                "{} ({slot}) is not embedded: no font of the deck, the installed fonts or the \
                 app set holds it",
                self.family
            ),
            NotEmbeddedReason::Refused(why) => {
                write!(f, "{} ({slot}) is not embedded: {why}", self.family)
            }
        }
    }
}

/// What embedding gave.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontEmbedding {
    pub embedded: Vec<EmbeddedFace>,
    pub not_embedded: Vec<NotEmbedded>,
}

/// What the deck's text uses: the families its runs take, and every character.
#[derive(Debug, Default)]
struct Uses {
    families: BTreeSet<String>,
    characters: BTreeSet<char>,
}

/// `deck` with the faces its text uses embedded by `mode`, read from the deck's own fonts
/// (`files`), the installed fonts `fonts` reads and the app set, and what was embedded and
/// what was not. Any list of embedded faces the deck held is replaced.
pub fn embed_fonts(
    deck: &Deck,
    files: &dyn DocumentFiles,
    fonts: Option<&Arc<AppFonts>>,
    mode: EmbedFonts,
) -> (Deck, FontEmbedding) {
    let uses = uses(deck);
    let mut deck_faces = DocumentFaces::default();
    let mut own: Vec<Arc<ParsedSetFont>> = embedded_faces(&mut deck_faces, deck).faces;
    own.extend(deck_faces.faces(files).0);

    let mut out = deck.clone();
    let old: BTreeSet<String> = out
        .presentation_rels
        .iter()
        .filter(|r| r.kind == RelKind::Font)
        .filter_map(|r| match &r.target {
            RelTarget::Asset(path) => Some(path.clone()),
            _ => None,
        })
        .collect();
    out.presentation_rels.retain(|r| r.kind != RelKind::Font);
    for path in &old {
        out.assets.remove(path);
    }

    let characters = (mode == EmbedFonts::Used).then_some(&uses.characters);
    let mut report = FontEmbedding::default();
    let mut entries = Vec::new();
    let mut number = 0;
    for family in &uses.families {
        let mut any = false;
        // Every style slot of the family that has a face of its own, whichever slots the
        // runs take, as PowerPoint embeds Verdana's four faces for text in two of them.
        let found: BTreeMap<Slot, (Arc<FontFace>, FaceSource)> = Slot::ALL
            .into_iter()
            .filter_map(|slot| face_for(family, slot, &own, fonts).map(|face| (slot, face)))
            .collect();
        // PowerPoint writes nothing for the regular slot when the face it resolves there is
        // bold or italic, and then nothing for the family:
        // DIN Alternate, whose only face is bold, was not embedded.
        if !found.contains_key(&Slot::Regular) {
            report.not_embedded.push(NotEmbedded {
                family: family.clone(),
                slot: Slot::Regular,
                reason: NotEmbeddedReason::NotFound,
            });
            continue;
        }
        let mut entry = a_entry(family, found.values().next().map(|(face, _)| face.as_ref()));
        for (slot, (face, source)) in found {
            match embed_face(face.data(), face.face_index(), characters) {
                Ok(part) => {
                    number += 1;
                    let path = format!("fonts/font{number}.fntdata");
                    let r_id = format!("rIdFont{number}");
                    out.assets.insert(path.clone(), part.bytes);
                    out.presentation_rels.push(Relationship {
                        id: r_id.clone(),
                        kind: RelKind::Font,
                        target: RelTarget::Asset(path.clone()),
                    });
                    let id = Some(Box::new(p::EmbeddedFontDataId {
                        r_id: Some(r_id),
                        ..Default::default()
                    }));
                    match slot {
                        Slot::Regular => entry.regular = id,
                        Slot::Bold => entry.bold = id,
                        Slot::Italic => entry.italic = id,
                        Slot::BoldItalic => entry.bold_italic = id,
                    }
                    any = true;
                    report.embedded.push(EmbeddedFace {
                        family: family.clone(),
                        slot,
                        source,
                        part: format!("ppt/{path}"),
                        subset: part.subset,
                        whole_because: part.whole_because,
                    });
                }
                Err(refusal) => report.not_embedded.push(NotEmbedded {
                    family: family.clone(),
                    slot,
                    reason: NotEmbeddedReason::Refused(refusal),
                }),
            }
        }
        if any {
            entries.push(entry);
        }
    }

    if entries.is_empty() {
        out.presentation.embedded_font_lst = None;
    } else {
        out.presentation.embedded_font_lst = Some(Box::new(p::EmbeddedFontList {
            embedded_font: entries,
            ..Default::default()
        }));
        out.presentation.embed_true_type_fonts = Some(true);
        out.presentation.save_subset_fonts = (mode == EmbedFonts::Used).then_some(true);
    }
    (out, report)
}

/// The list entry of `family`, its `p:font` stating what PowerPoint states of `face`: the
/// PANOSE, the pitch and family and the character set.
fn a_entry(family: &str, face: Option<&FontFace>) -> p::EmbeddedFontListEntry {
    let attributes = face.and_then(|f| font_attributes(f.data(), f.face_index()));
    p::EmbeddedFontListEntry {
        font: Some(Box::new(a::TextFont {
            typeface: Some(family.to_owned()),
            // A face stating no PANOSE (every digit 0) has none written, as PowerPoint wrote
            // none for STIX Two Text.
            panose: attributes
                .as_ref()
                .map(|a| a.panose.clone())
                .filter(|p| p.bytes().any(|b| b != b'0')),
            pitch_family: attributes
                .as_ref()
                .and_then(|a| a::PitchFamily::from_token(&format!("{:02}", a.pitch_family))),
            // `xsd:byte`: 129 (Hangul) is written -127, as PowerPoint writes it.
            charset: attributes.as_ref().map(|a| i64::from(a.charset as i8)),
            ..Default::default()
        })),
        ..Default::default()
    }
}

/// The face of `family` in `slot` in the chain's order: the deck's own fonts, the installed
/// fonts, the app set. `None` when none holds a face of exactly that slot.
fn face_for(
    family: &str,
    slot: Slot,
    own: &[Arc<ParsedSetFont>],
    fonts: Option<&Arc<AppFonts>>,
) -> Option<(Arc<FontFace>, FaceSource)> {
    let style = slot.style();
    for file in own {
        for (face, italic) in file.faces() {
            let named = match file.family() {
                Some(registered) => registered.eq_ignore_ascii_case(family),
                None => face
                    .registered_names()
                    .iter()
                    .any(|n| n.eq_ignore_ascii_case(family)),
            };
            let bold = face.weight() >= 600;
            if named && bold == style.bold && italic == style.italic {
                return Some((Arc::new(face.clone()), FaceSource::Deck));
            }
        }
    }
    let fonts = fonts?;
    if let Some(face) = installed_face(fonts, family, style) {
        return Some((face, FaceSource::Installed));
    }
    fonts
        .face(family, style)
        .filter(|face| face_is(face, style))
        .map(|face| (face, FaceSource::App))
}

/// The installed face of `family` in exactly `style`, where the host reads installed fonts.
#[cfg(not(target_arch = "wasm32"))]
fn installed_face(fonts: &AppFonts, family: &str, style: FontStyle) -> Option<Arc<FontFace>> {
    fonts
        .installed()?
        .index()
        .styled_face(family, style)
        .filter(|face| face_is(face, style))
}

/// A wasm build reads no installed font.
#[cfg(target_arch = "wasm32")]
fn installed_face(_: &AppFonts, _: &str, _: FontStyle) -> Option<Arc<FontFace>> {
    None
}

/// Whether `face` is drawn for `style` itself rather than standing in for it.
fn face_is(face: &FontFace, style: FontStyle) -> bool {
    (face.weight() >= 600) == style.bold
        && is_italic(face.data(), face.face_index()) == style.italic
}

/// The families the deck's text takes and the slots it takes them in, and its characters.
fn uses(deck: &Deck) -> Uses {
    let mut uses = Uses::default();
    let mut read = |scope: &Scope<'_>, c_sld: Option<&p::CommonSlideData>, placeholders| {
        walk(
            scope,
            c_sld.and_then(|c| c.sp_tree.as_deref()),
            placeholders,
            &mut uses,
        );
    };
    for (index, slide) in deck.slides.iter().enumerate() {
        let Ok(scope) = Scope::slide(deck, index) else {
            continue;
        };
        read(&scope, slide.slide.c_sld.as_deref(), true);
        // The slide shows its layout's and its master's words in its own theme.
        if slide.theme_override.is_some()
            && let Some((master, layout)) = deck.masters.iter().find_map(|master| {
                let layout = master.layouts.iter().find(|l| l.key == slide.layout)?;
                Some((master, layout))
            })
        {
            if let Some(scope) = scope.layout_under() {
                read(&scope, layout.layout.c_sld.as_deref(), false);
            }
            read(&scope.master_under(), master.master.c_sld.as_deref(), false);
        }
    }
    for (m, master) in deck.masters.iter().enumerate() {
        let c_sld = master.master.c_sld.as_deref();
        if let Ok(scope) = Scope::master(deck, m) {
            read(&scope, c_sld, false);
        }
        for (l, layout) in master.layouts.iter().enumerate() {
            let Ok(scope) = Scope::layout(deck, m, l) else {
                continue;
            };
            read(&scope, layout.layout.c_sld.as_deref(), false);
            if layout.theme_override.is_some() {
                read(&scope.master_under(), c_sld, false);
            }
        }
    }
    uses
}

/// Reads the text of the shapes under `group`, placeholders among them only where
/// `placeholders`.
fn walk<'a>(
    scope: &Scope<'a>,
    group: Option<&'a p::GroupShape>,
    placeholders: bool,
    uses: &mut Uses,
) {
    let Some(group) = group else { return };
    for child in &group.choice {
        match child {
            p::GroupShapeChoiceChoice::Sp(shape) => {
                let is_placeholder = shape
                    .nv_sp_pr
                    .as_deref()
                    .and_then(|nv| nv.nv_pr.as_deref())
                    .is_some_and(|nv| nv.ph.is_some());
                if (placeholders || !is_placeholder)
                    && let Some(body) = shape.tx_body.as_deref()
                {
                    body_uses(&scope.shape_text(shape), body, uses);
                }
            }
            p::GroupShapeChoiceChoice::GrpSp(inner) => walk(scope, Some(inner), placeholders, uses),
            p::GroupShapeChoiceChoice::GraphicFrame(frame) => {
                let Some(table) = table_of(frame) else {
                    continue;
                };
                for row in &table.tr {
                    for cell in &row.tc {
                        if let Some(body) = cell.tx_body.as_deref() {
                            body_uses(&scope.cell_text(Some(body), &[]), body, uses);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// Reads the runs of `body` through `chain`.
fn body_uses<'a>(chain: &TextChain<'a>, body: &'a a::TextBody, uses: &mut Uses) {
    for para in &body.p {
        let applied = chain.paragraph(para);
        for child in &para.choice {
            let (r_pr, text) = match child {
                a::TextParagraphChoiceChoice::R(r) => (r.r_pr.as_deref(), r.t.as_deref()),
                a::TextParagraphChoiceChoice::Fld(f) => (f.r_pr.as_deref(), f.t.as_deref()),
                _ => continue,
            };
            let Some(text) = text.filter(|t| !t.is_empty()) else {
                continue;
            };
            let run = chain.run_properties(&applied, r_pr);
            let scripts: Vec<Script> = text.chars().map(|c| classify_script(c as u32)).collect();
            let latin = scripts
                .iter()
                .any(|s| !s.is_ea() && !s.is_complex() && *s != Script::Symbol);
            let east_asian = scripts.iter().any(|s| s.is_ea());
            let complex = scripts.iter().any(|s| s.is_complex());
            let symbol = scripts.contains(&Script::Symbol);
            let named = |face: Option<&Applied<'a, Typeface<'a>>>| {
                face.and_then(|f| match f.value {
                    Typeface::Named(name) if !name.is_empty() => Some(name.to_owned()),
                    _ => None,
                })
            };
            let faces = [
                (
                    latin || (symbol && run.sym.is_none()),
                    named(run.latin.as_ref()),
                ),
                (east_asian, named(run.ea.as_ref())),
                (complex, named(run.cs.as_ref())),
                (symbol, named(run.sym.as_ref())),
            ];
            for (used, family) in faces {
                if let (true, Some(family)) = (used, family) {
                    uses.families.insert(family);
                }
            }
            uses.characters.extend(text.chars());
        }
    }
}
