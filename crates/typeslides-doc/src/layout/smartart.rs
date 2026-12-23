//! The drawing of every SmartArt: a diagram holding no drawing, or one whose drawing no
//! longer shows its data model's text, gets the one `typecore_layout::smartart` makes
//! of it from its definitions at its frame's laid-out size, its node text measured with
//! the deck's fonts (`docs/design/model.md`, SmartArt). A diagram read with a drawing that
//! shows its data keeps it.

use std::collections::BTreeSet;
use std::sync::Arc;

use typecore_font::text_model::{BodyProperties, TextBody};
use typecore_font::{FontReport, FontStyle, FontSubstitution};
use typecore_font::{Kinsoku, is_cjk_codepoint, is_hangul_codepoint};
use typecore_layout::smartart::{Anchor, Note, Paragraph, TextFit, TextNeed, lay_out, words};
use typecore_model::parts::Diagram;
use typecore_model::relationship::{RelKind, RelTarget};
use typecore_model::schema::{a, dgm, dsp};
use typecore_registry::steps::yield_now;
use typecore_registry::{smartart_drawing, smartart_text_body};
use typecore_text::EquationFace;
use typecore_text::applied::script_fonts;
use typecore_text::body::{MeasureContext, TextRequest};
use typecore_text::text_block::text_block_height;
use typecore_text::text_wrap::WrapColumn;
use typeslides_model::deck::Deck;
use typeslides_model::read_part;
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;
use typeslides_text::applied::cell_text_body;

use super::memo::{DrawingInputs, Kept, KeptDrawing, substitutions};
use super::{
    DiagramNote, EMU_PER_PX, Faces, InstalledUses, LayoutFailure, equation_face_source, measurer,
};

const DIAGRAM_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";

/// Makes the drawing of every diagram a slide shows that needs one, adding to `installed`
/// the installed faces each drawing's text was measured in.
pub(super) fn draw(
    deck: &mut Deck,
    faces: &Faces,
    kinsoku: &Kinsoku,
    report: &FontReport,
    installed: &mut InstalledUses,
    notes: &mut Vec<DiagramNote>,
) -> Result<(), LayoutFailure> {
    for s in 0..deck.slides.len() {
        let mut frames = Vec::new();
        if let Some(tree) = deck.slides[s]
            .slide
            .c_sld
            .as_deref()
            .and_then(|c| c.sp_tree.as_deref())
        {
            diagram_frames(tree, &mut frames);
        }
        for (rel_id, width, height) in frames {
            let index = deck.slides[s]
                .rels
                .iter()
                .find_map(|r| match (&r.target, r.kind) {
                    (RelTarget::Diagram(i), RelKind::DiagramData) if r.id == rel_id => Some(*i),
                    _ => None,
                });
            let Some(index) = index else { continue };
            let drawing = {
                let Some(diagram) = deck.diagrams.get(index) else {
                    continue;
                };
                if !needs_drawing(diagram) {
                    continue;
                }
                // A face of its own, as `draw_reusing` gives each drawing.
                let equations = EquationFace::new(|| equation_face_source(faces));
                let scope = Scope::slide(deck, s).map_err(LayoutFailure::Resolve)?;
                drawing_of(&scope, faces, &equations, kinsoku, diagram, width, height)
            };
            installed.add(s, &report.take_installed());
            notes.extend(drawing.1.iter().map(|note| DiagramNote {
                slide: s,
                rel: rel_id.clone(),
                note: *note,
            }));
            if let (Some(drawing), Some(diagram)) = (drawing.0, deck.diagrams.get_mut(index)) {
                diagram.drawing = Some(drawing);
            }
        }
    }
    Ok(())
}

/// The drawings [`draw_reusing`] made and took.
#[derive(Default)]
pub(super) struct Drawn {
    pub(super) drawn: u64,
    pub(super) reused: u64,
}

/// [`draw`] taking the drawing of each diagram on a slide `reuse` maps to a slide of the
/// last layout from what `previous` kept of that slide, by the relationship its frame names, and keeping each
/// slide's drawings in `kept`. The substitutions each drawing's text recorded are added to
/// `rows` in slide order, taken or made, and the installed faces it was measured in to
/// `installed`. Run in steps (`typecore_registry::steps`): it yields after each drawing it
/// makes.
#[allow(clippy::too_many_arguments)]
pub(super) async fn draw_reusing(
    deck: &mut Deck,
    faces: &Faces,
    kinsoku: &Kinsoku,
    report: &FontReport,
    reuse: &[Option<usize>],
    context: &[Option<usize>],
    previous: &[Kept],
    kept: &mut [Kept],
    rows: &mut Vec<FontSubstitution>,
    installed: &mut InstalledUses,
    notes: &mut Vec<DiagramNote>,
    drawn: &mut Drawn,
) -> Result<(), LayoutFailure> {
    for s in 0..deck.slides.len() {
        let mut frames = Vec::new();
        if let Some(tree) = deck.slides[s]
            .slide
            .c_sld
            .as_deref()
            .and_then(|c| c.sp_tree.as_deref())
        {
            diagram_frames(tree, &mut frames);
        }
        let taken = reuse
            .get(s)
            .copied()
            .flatten()
            .and_then(|from| previous.get(from));
        for (rel_id, width, height) in frames {
            let index = deck.slides[s]
                .rels
                .iter()
                .find_map(|r| match (&r.target, r.kind) {
                    (RelTarget::Diagram(i), RelKind::DiagramData) if r.id == rel_id => Some(*i),
                    _ => None,
                });
            let Some(index) = index else { continue };
            let Some(diagram) = deck.diagrams.get(index) else {
                continue;
            };
            if !needs_drawing(diagram) {
                continue;
            }
            let inputs = Arc::new(DrawingInputs {
                data: diagram.data.clone(),
                layout: diagram.layout.clone(),
                style: diagram.style.clone(),
                colors: diagram.colors.clone(),
                held: diagram.drawing.clone(),
                size: (width.to_bits(), height.to_bits()),
            });
            // A slide taken whole takes its drawings; a slide built again takes those of its
            // diagrams whose inputs are unchanged.
            let before = taken
                .and_then(|k| k.drawings.iter().find(|d| d.rel == rel_id))
                .or_else(|| {
                    context
                        .get(s)
                        .copied()
                        .flatten()
                        .and_then(|from| previous.get(from))
                        .and_then(|k| k.drawings.iter().find(|d| d.rel == rel_id))
                        .filter(|d| *d.inputs == *inputs)
                });
            let made = before.is_none();
            let (drawing, drawing_notes, drawing_rows, record, asked) = match before {
                Some(d) => {
                    drawn.reused += 1;
                    (
                        d.drawing.clone(),
                        d.notes.clone(),
                        d.rows.clone(),
                        d.installed.clone(),
                        d.asked.clone(),
                    )
                }
                None => {
                    // A face of its own, so the families finding it asks for are the
                    // drawing's.
                    let equations = EquationFace::new(|| equation_face_source(faces));
                    let scope = Scope::slide(deck, s).map_err(LayoutFailure::Resolve)?;
                    let (drawing, drawing_notes) =
                        drawing_of(&scope, faces, &equations, kinsoku, diagram, width, height);
                    drawn.drawn += 1;
                    let asked = report.take_asked();
                    (
                        drawing,
                        drawing_notes,
                        substitutions(report),
                        report.take_installed(),
                        asked,
                    )
                }
            };
            rows.extend(drawing_rows.iter().cloned());
            notes.extend(drawing_notes.iter().map(|note| DiagramNote {
                slide: s,
                rel: rel_id.clone(),
                note: *note,
            }));
            installed.add(s, &record);
            if let Some(k) = kept.get_mut(s) {
                k.drawings.push(KeptDrawing {
                    rel: rel_id,
                    drawing: drawing.clone(),
                    notes: drawing_notes,
                    rows: drawing_rows,
                    installed: record,
                    asked,
                    inputs,
                });
            }
            if let (Some(drawing), Some(diagram)) = (drawing, deck.diagrams.get_mut(index)) {
                diagram.drawing = Some(drawing);
            }
            if made {
                yield_now().await;
            }
        }
    }
    Ok(())
}

/// Every diagram frame in `tree`, groups included: its data model relationship and its
/// size in EMU.
fn diagram_frames(tree: &p::GroupShape, out: &mut Vec<(String, f64, f64)>) {
    for entry in &tree.choice {
        match entry {
            p::GroupShapeChoiceChoice::GrpSp(g) => diagram_frames(g, out),
            p::GroupShapeChoiceChoice::GraphicFrame(f) => {
                let Some(data) = f.graphic.as_deref().and_then(|g| g.graphic_data.as_deref())
                else {
                    continue;
                };
                if data.uri.as_deref() != Some(DIAGRAM_URI) {
                    continue;
                }
                let rel = data.content.iter().find_map(|c| match c {
                    a::GraphicalObjectDataContentChoice::RelIds(ids) => ids.r_dm.clone(),
                    _ => None,
                });
                let ext = f.xfrm.as_deref().and_then(|x| x.ext.as_deref());
                if let (Some(rel), Some(cx), Some(cy)) =
                    (rel, ext.and_then(|e| e.cx), ext.and_then(|e| e.cy))
                {
                    out.push((rel, cx.0 as f64, cy.0 as f64));
                }
            }
            _ => {}
        }
    }
}

/// Whether `diagram` needs a drawing made: it holds none, or the one it holds no longer
/// shows its data model's text. PowerPoint keeps the drawing in step with the data model,
/// so a drawing that leaves out a paragraph some node holds, or shows one no point holds,
/// was made before the data was edited.
pub(crate) fn needs_drawing(diagram: &Diagram) -> bool {
    let Some(drawing) = &diagram.drawing else {
        return true;
    };
    let shown = drawn_text(drawing);
    let held: BTreeSet<String> = diagram
        .data
        .pt_lst
        .as_deref()
        .map(|l| l.pt.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|p| matches!(p.type_, None | Some(dgm::PtType::Node | dgm::PtType::Asst)))
        .flat_map(|p| words(p.t.as_deref()))
        .map(|w| w.text)
        .filter(|t| !t.is_empty())
        .collect();
    let all: BTreeSet<String> = diagram
        .data
        .pt_lst
        .as_deref()
        .map(|l| l.pt.as_slice())
        .unwrap_or_default()
        .iter()
        .flat_map(|p| words(p.t.as_deref()))
        .map(|w| w.text)
        .filter(|t| !t.is_empty())
        .collect();
    !held.is_subset(&shown) || !shown.is_subset(&all)
}

/// The paragraphs a drawing's shapes show, groups included.
fn drawn_text(drawing: &dsp::Drawing) -> BTreeSet<String> {
    fn walk(g: &dsp::GroupShape, out: &mut BTreeSet<String>) {
        for c in &g.choice {
            match c {
                dsp::GroupShapeChoiceChoice::Sp(sp) => {
                    for w in words(sp.tx_body.as_deref()) {
                        if !w.text.is_empty() {
                            out.insert(w.text);
                        }
                    }
                }
                dsp::GroupShapeChoiceChoice::GrpSp(g) => walk(g, out),
            }
        }
    }
    let mut out = BTreeSet::new();
    if let Some(tree) = drawing.sp_tree.as_deref() {
        walk(tree, &mut out);
    }
    out
}

/// The drawing of `diagram` in a frame `width` by `height`, laid out from its definitions,
/// and what its layout noted.
fn drawing_of(
    scope: &Scope<'_>,
    faces: &Faces,
    equations: &EquationFace<'_>,
    kinsoku: &Kinsoku,
    diagram: &Diagram,
    width: f64,
    height: f64,
) -> (Option<dsp::Drawing>, Vec<Note>) {
    let script = script_fonts(&scope.theme());
    let mut ctx = MeasureContext::new(measurer(faces, equations, &script), kinsoku.clone());
    let mut fit_text = |fit: &TextFit<'_>| fits(scope, &mut ctx, kinsoku, fit);
    let Some(laid) = lay_out(&diagram.data, &diagram.layout, width, height, &mut fit_text) else {
        return (None, Vec::new());
    };
    let palette = scope.palette().ok();
    let color_of = |c: &dgm::ColorsChoiceChoice| Some(palette.as_ref()?.resolve(c).ok()?.rgb);
    let xml = smartart_drawing(&laid.shapes, &diagram.style, &diagram.colors, &color_of);
    (read_part(xml.as_bytes()).ok(), laid.notes)
}

/// `paragraphs` as the drawing writes them, set in the theme's minor fonts as the quick
/// style's `fontRef` sets them, each line by its face's own line as the drawing's node text
/// is drawn (`BodyProperties::face_lines`).
fn text_of(scope: &Scope<'_>, paragraphs: &[Paragraph]) -> Option<TextBody> {
    let xml = smartart_text_body("a:txBody", paragraphs, [0; 4], Anchor::Ctr);
    let mut body = read_part::<a::TextBody>(xml.as_bytes()).ok()?;
    for paragraph in &mut body.p {
        for choice in &mut paragraph.choice {
            if let a::TextParagraphChoiceChoice::R(run) = choice {
                let props = run.r_pr.get_or_insert_with(Default::default);
                let face = |typeface: &str| {
                    Some(Box::new(a::TextFont {
                        typeface: Some(typeface.to_string()),
                        ..Default::default()
                    }))
                };
                props.latin = face("+mn-lt");
                props.ea = face("+mn-ea");
                props.cs = face("+mn-cs");
            }
        }
    }
    let properties = BodyProperties {
        face_lines: true,
        ..BodyProperties::default()
    };
    cell_text_body(scope, &body, &[], properties).ok()
}

/// The lines are measured at this many times their size in a room as many times larger, so
/// their advances stand nearer the font's own than the 1/8 pt grid a text box's lines take;
/// 32 keeps 65 pt inside the largest size a run may state (4000 pt). A word's width against
/// its line is compared in [`WIDTH_STEPS_PER_PT`] steps instead.
const FINE: f64 = 32.0;

/// The steps a word's width is compared with its room in, per point: PowerPoint 16.114 rounds
/// each character's advance to the nearest 1/200 pt and the room to the nearest step, and a
/// word fits when the steps of its advances are no more than the room's. "Check" in Calibri
/// fits from 10 to 19 EMU wider than its advances at 17 pt, 70 to 80 EMU narrower at 19 pt, 1
/// to 10 narrower at 23 pt and 60 to 70 narrower at 41 pt, in a box and an ellipse, with
/// margins and without (`readings-fitx`, `readings-fitx2`), and not at 39 pt in a room 0.005 pt
/// short of its advances (`process-wide-5`); no other step from 1/4 to 1/4096 pt fits them.
const WIDTH_STEPS_PER_PT: f64 = 200.0;

/// The size a word's advances are measured at before they are scaled to its own: every
/// advance of a face of 1000, 1024, 2048 or 4096 units to the em lands on the 1/8 pt grid the
/// measurer snaps advances to, so the scaled advance is the font's own.
const ADVANCE_PROBE_PT: f64 = 64_000.0;

/// Points per pixel.
const PT_PER_PX: f64 = 0.75;

/// How far past its room a node's lines may stand and still fit, in pixels: PowerPoint keeps a
/// size whose lines overrun the room by 0.002 px (Bauhaus 93 with MingLiU, `smartart_fit_probe`)
/// or 133 EMU (`readings-fit`, `fit-org-o-38`) and holds back one that overruns it by 0.017 px
/// (Microsoft YaHei, `one267`).
const FIT_SLACK: f64 = 1.0 / 64.0;

/// The pieces of `text` no line breaks inside: its words, each split where Latin meets
/// Chinese, Japanese or Korean, and each Chinese or Japanese character on its own; a run of
/// Hangul stays whole, as Korean breaks only between words (`is_hangul_codepoint`).
/// PowerPoint 16.114 fits 「Build構築」 and 「Build구축」 by 「Build」, at 45 pt where the whole
/// word would need 34 (`testing/powerpoint-probes/smartart-lines`, `fit-readings.json`,
/// `nosp`).
fn unbroken(text: &str) -> Vec<&str> {
    let class = |c: char| {
        let code = u32::from(c);
        if is_hangul_codepoint(code) {
            1
        } else if is_cjk_codepoint(code) {
            2
        } else {
            0
        }
    };
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let mut start = 0;
        let mut previous: Option<u8> = None;
        for (at, c) in word.char_indices() {
            let now = class(c);
            if previous.is_some_and(|p| p != now || now == 2) {
                out.push(&word[start..at]);
                start = at;
            }
            previous = Some(now);
        }
        out.push(&word[start..]);
    }
    out
}

/// Whether a node's paragraphs fit its text rectangle: every word, after its
/// paragraph's margin, is no wider than the room, and the lines are no taller than it;
/// and the height, in EMU, the lines take in the room's width.
fn fits(
    scope: &Scope<'_>,
    ctx: &mut MeasureContext<'_>,
    kinsoku: &Kinsoku,
    fit: &TextFit<'_>,
) -> TextNeed {
    let column = fit.width / EMU_PER_PX;
    let room = fit.height / EMU_PER_PX;
    let enlarged: Vec<Paragraph> = fit
        .paragraphs
        .iter()
        .map(|p| Paragraph {
            size: (f64::from(p.size) * FINE).round() as u32,
            margin: (p.margin as f64 * FINE).round() as i64,
            ..p.clone()
        })
        .collect();
    let Some(text) = text_of(scope, &enlarged) else {
        return TextNeed::fitting(false);
    };
    if column <= 0.0 || room <= 0.0 {
        return TextNeed::fitting(false);
    }

    for (paragraph, laid) in fit.paragraphs.iter().zip(&text.paragraphs) {
        let Some(run) = laid.runs.first() else {
            continue;
        };
        let size = f64::from(paragraph.size) / 100.0;
        let margin = paragraph.margin as f64 / EMU_PER_PX;
        let steps = |px: f64| (px * PT_PER_PX * WIDTH_STEPS_PER_PT).round();
        let room_steps = steps(column);
        for word in unbroken(&paragraph.text) {
            let width_steps: f64 = ctx
                .fonts()
                .measure_run_advances(
                    word,
                    ADVANCE_PROBE_PT,
                    FontStyle::default(),
                    &run.properties,
                    None,
                )
                .into_iter()
                .map(|advance| steps(advance * size / ADVANCE_PROBE_PT))
                .sum();
            if steps(margin) + width_steps > room_steps {
                // A word no line holds: no height fits it.
                return TextNeed {
                    fits: false,
                    height: f64::INFINITY,
                };
            }
        }
    }
    // A node grown to its text is as tall as its block from the first paragraph's space
    // before to the last one's space after (built-in `hlist1`: the items' box ends a
    // spacing below its last line).
    let mut text = text;
    text.body_properties.spc_first_last_para = fit.grow;
    let request = TextRequest::of_body(&text);
    let height = text_block_height(
        &text,
        request.default_font_size.0,
        true,
        &WrapColumn::new(column * FINE).with_kinsoku(kinsoku),
        request.ln_spc_reduction,
        request.font_scale,
        ctx.fonts(),
    );
    // The lines and the spaces after them are set by the face's own line, as the drawing
    // sets them (`list-wide-1-sub`: 50 pt fits at a text box's 1.2 by 0.5 pt, and PowerPoint
    // sets 49 pt as Calibri's 1.2207 says), and the block ends where the last line's descent
    // does, below a line spaced under single (`sweep-readings.json`: a node of one sub-item
    // in Yu Gothic, Meiryo and Microsoft YaHei keeps a point less wherever the lines leave
    // less room than that descent, 0.025 of the last line at 90 % spacing).
    TextNeed {
        fits: height <= (room + FIT_SLACK) * FINE,
        height: height / FINE * EMU_PER_PX,
    }
}
