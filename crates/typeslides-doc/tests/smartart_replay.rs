//! SmartArt layout definitions laid out with the app fonts and replayed against the drawing
//! PowerPoint for macOS saved for them (`testing/powerpoint-probes/smartart-algorithms`):
//! every shape's preset, box, rotation, flips, text rectangle, insets, anchor, paragraph
//! sizes, margins and alignment, and the colors its fill and line take.
//!
//! The probe's own definitions are in the repository. The readings of PowerPoint's
//! built-in layouts carry Microsoft's definitions, so they stay outside it: the second
//! test replays them from `TYPESLIDES_SMARTART_BUILTIN` when that names their folder.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use common::{app_fonts, n, theme};
use serde_json::Value;
use typecore_font::AppFonts;
use typecore_model::schema::{a, dsp};
use typecore_registry::{Node, Prop, object};
use typeslides_doc::{DeckModel, lay_out};
use typeslides_model::read_part;
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};

/// PowerPoint truncates to whole EMU; a length whole in exact arithmetic can come back one
/// under.
const TRUNCATION: i64 = 1;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The text of a point that shows none.
const EMPTY: &str =
    r#"<dgm:t><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="en-US"/></a:p></dgm:t>"#;

/// The data model the probe writes for `items` (`rewrite.py`): a doc point, a point per
/// item (`asst` typed as an assistant), and per link a connection with its transitions.
fn data_model(items: &Value) -> String {
    let mut pts = Vec::new();
    let mut cxns = Vec::new();
    let mut counter = 0;
    let mut nid = |prefix: &str| {
        counter += 1;
        format!("{{{prefix}-0000-4000-8000-{counter:012}}}")
    };
    let text = |t: &str| {
        format!(
            r#"<dgm:t><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>{}</a:t></a:r></a:p></dgm:t>"#,
            esc(t)
        )
    };
    let doc = nid("00000000");
    pts.push(format!(
        r#"<dgm:pt modelId="{doc}" type="doc"><dgm:prSet/><dgm:spPr/>{EMPTY}</dgm:pt>"#
    ));
    fn add(
        parent: &str,
        item: &Value,
        order: usize,
        nid: &mut dyn FnMut(&str) -> String,
        text: &dyn Fn(&str) -> String,
        pts: &mut Vec<String>,
        cxns: &mut Vec<String>,
    ) {
        let me = nid("11111111");
        let kind = if item["asst"].as_bool().unwrap_or(false) {
            r#" type="asst""#
        } else {
            ""
        };
        pts.push(format!(
            r#"<dgm:pt modelId="{me}"{kind}><dgm:prSet/><dgm:spPr/>{}</dgm:pt>"#,
            text(item["text"].as_str().unwrap_or_default())
        ));
        let (cx, par, sib) = (nid("22222222"), nid("33333333"), nid("44444444"));
        pts.push(format!(r#"<dgm:pt modelId="{par}" type="parTrans" cxnId="{cx}"><dgm:prSet/><dgm:spPr/>{EMPTY}</dgm:pt>"#));
        pts.push(format!(r#"<dgm:pt modelId="{sib}" type="sibTrans" cxnId="{cx}"><dgm:prSet/><dgm:spPr/>{EMPTY}</dgm:pt>"#));
        cxns.push(format!(
            r#"<dgm:cxn modelId="{cx}" srcId="{parent}" destId="{me}" srcOrd="{order}" destOrd="0" parTransId="{par}" sibTransId="{sib}"/>"#
        ));
        for (k, child) in item["items"].as_array().into_iter().flatten().enumerate() {
            add(&me, child, k, nid, text, pts, cxns);
        }
    }
    for (k, item) in items.as_array().into_iter().flatten().enumerate() {
        add(&doc, item, k, &mut nid, &text, &mut pts, &mut cxns);
    }
    format!(
        r#"<dgm:dataModel xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram"><dgm:ptLst>{}</dgm:ptLst><dgm:cxnLst>{}</dgm:cxnLst><dgm:bg/><dgm:whole/></dgm:dataModel>"#,
        pts.concat(),
        cxns.concat()
    )
}

/// The probe's wrapper around a case's root layout node (`cases.py` `layout_def`).
fn layout_def(key: &str, root: &str) -> String {
    format!(
        r#"<dgm:layoutDef xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" uniqueId="urn:typeslides.dev/smartart-probe/{key}"><dgm:title val=""/><dgm:desc val=""/><dgm:catLst><dgm:cat type="list" pri="100"/></dgm:catLst>{root}</dgm:layoutDef>"#
    )
}

/// The probe's color definition of a case's `[meth, colours, hueDir]` (`cases.py`
/// `colors_def`).
fn colors_def(key: &str, spec: &Value) -> String {
    let meth = spec[0].as_str().unwrap();
    let hue = spec[2].as_str().unwrap_or("cw");
    let fills: String = spec[1]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| format!(r#"<a:schemeClr val="{}"/>"#, c.as_str().unwrap()))
        .collect();
    format!(
        r#"<dgm:colorsDef xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" uniqueId="urn:typeslides.dev/smartart-probe/colors/{key}"><dgm:title val=""/><dgm:desc val=""/><dgm:catLst><dgm:cat type="accent1" pri="11200"/></dgm:catLst><dgm:styleLbl name="node1"><dgm:fillClrLst meth="{meth}" hueDir="{hue}">{fills}</dgm:fillClrLst><dgm:linClrLst meth="repeat"><a:schemeClr val="lt1"/></dgm:linClrLst><dgm:effectClrLst/><dgm:txLinClrLst/><dgm:txFillClrLst meth="repeat"><a:schemeClr val="lt1"/></dgm:txFillClrLst><dgm:txEffectClrLst/></dgm:styleLbl><dgm:styleLbl name="sibTrans2D1"><dgm:fillClrLst meth="repeat"><a:schemeClr val="accent1"><a:tint val="60000"/></a:schemeClr></dgm:fillClrLst><dgm:linClrLst meth="repeat"><a:schemeClr val="accent1"><a:tint val="60000"/></a:schemeClr></dgm:linClrLst><dgm:effectClrLst/><dgm:txLinClrLst/><dgm:txFillClrLst meth="repeat"><a:schemeClr val="lt1"/></dgm:txFillClrLst><dgm:txEffectClrLst/></dgm:styleLbl></dgm:colorsDef>"#
    )
}

/// The drawing the layout pass makes of a reading's case.
fn drawing(reading: &Value) -> Option<dsp::Drawing> {
    let frame = &reading["frame"];
    let f = object([
        ("x", n(762_000.0)),
        ("y", n(762_000.0)),
        ("width", n(frame[0].as_f64().unwrap())),
        ("height", n(frame[1].as_f64().unwrap())),
    ]);
    let smartart = Node::new("SmartArt")
        .keyed("d")
        .prop("frame", f)
        .prop("layout", "list".into())
        .prop("items", Prop::List(vec!["x".into()]));
    let root = Node::new("Presentation")
        .child(
            Node::new("Master")
                .prop("id", "m".into())
                .child(theme())
                .child(Node::new("Layout").prop("id", "l".into())),
        )
        .child(
            Node::new("Slide")
                .prop("layout", "l".into())
                .child(smartart),
        );
    let files = BTreeMap::new();
    let mut built = build_deck(&Registry::new(&PRESENTATION_COMPONENTS), &root, &files)
        .unwrap_or_else(|f| panic!("{f:?}"));
    let key = reading["key"].as_str().unwrap();
    let layout = match reading["uid"].as_str() {
        Some(_) => reading["layout"].as_str().unwrap().to_string(),
        None => layout_def(key, reading["layout"].as_str().unwrap()),
    };
    let diagram = &mut built.deck.diagrams[0];
    diagram.layout = Some(read_part(layout.as_bytes()).ok()?);
    diagram.data = read_part(data_model(&reading["data"]).as_bytes()).unwrap();
    if !reading["colors"].is_null() {
        let colors = colors_def(key, &reading["colors"]);
        diagram.colors = Some(read_part(colors.as_bytes()).unwrap());
    }
    diagram.drawing = None;
    static FONTS: OnceLock<Arc<AppFonts>> = OnceLock::new();
    let fonts = FONTS.get_or_init(app_fonts);
    let laid = lay_out(built, &files, Some(fonts)).unwrap_or_else(|e| panic!("{e}"));
    let laid_model = DeckModel::of(&laid);
    laid_model.deck.diagrams[0].drawing.clone()
}

/// The value of an adjust guide's formula `val <n>`.
fn guide_value(fmla: &str) -> Option<i64> {
    fmla.strip_prefix("val ")?.trim().parse().ok()
}

/// One shape as compared.
#[derive(Debug, Clone, PartialEq)]
struct Seen {
    preset: Option<String>,
    frame: [i64; 4],
    rot: i64,
    flips: (bool, bool),
    text: Option<[i64; 4]>,
    insets: Vec<i64>,
    anchor: Option<String>,
    paragraphs: Vec<(i64, i64, String)>,
    fill: Option<String>,
    line: Option<String>,
    /// The preset's adjust values, in their order.
    adj: Vec<i64>,
}

fn solid(c: &a::SolidColorFillProperties) -> Option<String> {
    let xml = typecore_ooxml::write_fragment(c, "a:solidFill");
    // The value and the modifiers that move it; PowerPoint writes zero offsets on every
    // color it computes.
    let mut out = String::new();
    for part in xml.split('<').skip(1) {
        let name = part.split([' ', '/', '>']).next().unwrap_or("");
        if name == "a:solidFill" || name.is_empty() || name.starts_with('/') {
            continue;
        }
        let val = part
            .split("val=\"")
            .nth(1)
            .and_then(|v| v.split('"').next())
            .unwrap_or("");
        if matches!(name, "a:hueOff" | "a:satOff" | "a:lumOff" | "a:alphaOff") && val == "0" {
            continue;
        }
        out.push_str(&format!("{}={val};", name.trim_start_matches("a:")));
    }
    Some(out)
}

fn ours(drawing: &dsp::Drawing) -> Vec<Seen> {
    let tree = drawing.sp_tree.as_deref().unwrap();
    tree.choice
        .iter()
        .filter_map(|c| match c {
            dsp::GroupShapeChoiceChoice::Sp(sp) => Some(sp),
            _ => None,
        })
        .map(|sp| {
            let pr = sp.sp_pr.as_deref().unwrap();
            let x = pr.xfrm.as_deref().unwrap();
            let off = x.off.as_deref().unwrap();
            let ext = x.ext.as_deref().unwrap();
            let preset = pr.choice.as_ref().and_then(|g| match g {
                a::ShapePropertiesChoiceChoice::PrstGeom(p) => {
                    p.prst.as_ref().map(typecore_ooxml::Value::format)
                }
                _ => None,
            });
            let adj = match pr.choice.as_ref() {
                Some(a::ShapePropertiesChoiceChoice::PrstGeom(p)) => p
                    .av_lst
                    .as_deref()
                    .map(|l| {
                        l.gd.iter()
                            .filter_map(|g| guide_value(g.fmla.as_deref()?))
                            .collect()
                    })
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            let fill = pr.choice_2.as_ref().and_then(|f| match f {
                a::ShapePropertiesChoice2Choice::SolidFill(s) => solid(s),
                a::ShapePropertiesChoice2Choice::NoFill(_) => Some("none".into()),
                _ => None,
            });
            let line = pr.ln.as_deref().and_then(|l| match &l.choice {
                Some(a::LinePropertiesChoiceChoice::SolidFill(s)) => solid(s),
                Some(a::LinePropertiesChoiceChoice::NoFill(_)) => Some("none".into()),
                _ => None,
            });
            let (text, insets, anchor, paragraphs) =
                match (sp.tx_body.as_deref(), sp.tx_xfrm.as_deref()) {
                    (Some(body), Some(t)) => {
                        let o = t.off.as_deref().unwrap();
                        let e = t.ext.as_deref().unwrap();
                        let b = body.body_pr.as_deref().unwrap();
                        let insets = [b.l_ins, b.t_ins, b.r_ins, b.b_ins]
                            .iter()
                            .map(|v| v.map_or(-1, |v| v.0))
                            .collect();
                        let anchor = b.anchor.as_ref().map(typecore_ooxml::Value::format);
                        let paragraphs = body
                            .p
                            .iter()
                            .map(|p| {
                                let size = p
                                    .choice
                                    .iter()
                                    .find_map(|c| match c {
                                        a::TextParagraphChoiceChoice::R(r) => r.r_pr.as_deref()?.sz,
                                        _ => None,
                                    })
                                    .or_else(|| p.end_para_r_pr.as_deref().and_then(|r| r.sz))
                                    .map_or(0, |s| s.0);
                                let pp = p.p_pr.as_deref();
                                let margin = pp.and_then(|p| p.mar_l).map_or(0, |m| m.0);
                                let align = pp
                                    .and_then(|p| p.algn.as_ref())
                                    .map(typecore_ooxml::Value::format)
                                    .unwrap_or_default();
                                (size, margin, align)
                            })
                            .collect();
                        (
                            Some([
                                o.x.map_or(0, |v| v.0),
                                o.y.map_or(0, |v| v.0),
                                e.cx.map_or(0, |v| v.0),
                                e.cy.map_or(0, |v| v.0),
                            ]),
                            insets,
                            anchor,
                            paragraphs,
                        )
                    }
                    _ => (None, Vec::new(), None, Vec::new()),
                };
            Seen {
                preset,
                frame: [
                    off.x.map_or(0, |v| v.0),
                    off.y.map_or(0, |v| v.0),
                    ext.cx.map_or(0, |v| v.0),
                    ext.cy.map_or(0, |v| v.0),
                ],
                rot: x.rot.map_or(0, |r| r.0),
                flips: (x.flip_h.unwrap_or(false), x.flip_v.unwrap_or(false)),
                text,
                insets,
                anchor,
                paragraphs,
                fill,
                line,
                adj,
            }
        })
        .collect()
}

fn read_colour(v: &Value) -> Option<String> {
    if v.is_null() {
        return None;
    }
    let mut out = String::new();
    for (k, val) in v.as_object()? {
        if k == "mods" {
            continue;
        }
        if val.is_null() {
            out.push_str(&format!("{k}=;"));
        } else {
            out.push_str(&format!("{k}={};", val.as_str().unwrap_or_default()));
        }
    }
    for m in v["mods"].as_array().into_iter().flatten() {
        let (name, val) = (m[0].as_str().unwrap(), m[1].as_str().unwrap());
        if matches!(name, "hueOff" | "satOff" | "lumOff" | "alphaOff") && val == "0" {
            continue;
        }
        out.push_str(&format!("{name}={val};"));
    }
    Some(out)
}

fn theirs(reading: &Value) -> Vec<Seen> {
    reading["shapes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            let i = |k: &str| s[k].as_i64().unwrap_or(0);
            let text = s["text"].as_object().map(|t| {
                let g = |k: &str| t[k].as_i64().unwrap_or(0);
                [g("x"), g("y"), g("cx"), g("cy")]
            });
            Seen {
                preset: s["preset"].as_str().map(str::to_string),
                frame: [i("x"), i("y"), i("cx"), i("cy")],
                rot: s["rot"].as_i64().unwrap_or(0),
                flips: (
                    s["flipH"].as_bool().unwrap_or(false),
                    s["flipV"].as_bool().unwrap_or(false),
                ),
                text,
                insets: s["insets"]
                    .as_array()
                    .map(|a| a.iter().map(|v| v.as_i64().unwrap_or(-1)).collect())
                    .unwrap_or_default(),
                anchor: s["anchor"].as_str().map(str::to_string),
                paragraphs: s["paragraphs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|p| {
                        (
                            p["size"].as_i64().unwrap_or(0),
                            p["marL"].as_i64().unwrap_or(0),
                            p["align"].as_str().unwrap_or_default().to_string(),
                        )
                    })
                    .collect(),
                fill: read_colour(&s["fill"]),
                line: s["line"].as_object().and_then(|l| read_colour(&l["fill"])),
                adj: s["adj"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|g| guide_value(g[1].as_str()?))
                    .collect(),
            }
        })
        .collect()
}

/// PowerPoint's hue steps between two colors land within this many 60000ths of a degree
/// (0.001°) of the hue difference worked out from their RGB: its own RGB to HSL arithmetic
/// is not reproduced (`colors-*`: 30 off from accent1 to accent4, 44 from accent2 to accent3).
const HUE_STEP: i64 = 60;

/// Whether two colors as `ours` and `theirs` write them agree, the hue offset within
/// [`HUE_STEP`].
fn same_colour(a: &Option<String>, b: &Option<String>) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return a == b;
    };
    let parts = |s: &str| -> Vec<(String, String)> {
        s.split(';')
            .filter(|p| !p.is_empty())
            .map(|p| {
                let (k, v) = p.split_once('=').unwrap_or((p, ""));
                (k.to_string(), v.to_string())
            })
            .collect()
    };
    let (pa, pb) = (parts(a), parts(b));
    pa.len() == pb.len()
        && pa.iter().zip(&pb).all(|((ka, va), (kb, vb))| {
            ka == kb
                && (va == vb
                    || (ka == "hueOff"
                        && matches!(
                            (va.parse::<i64>(), vb.parse::<i64>()),
                            (Ok(x), Ok(y)) if (x - y).abs() <= HUE_STEP
                        )))
        })
}

fn close(a: &[i64; 4], b: &[i64; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= TRUNCATION)
}

/// What differs between our shape and PowerPoint's, or `None` when they agree.
fn differ(o: &Seen, t: &Seen) -> Option<String> {
    let mut out = Vec::new();
    if o.preset != t.preset {
        out.push(format!("preset {:?} vs {:?}", o.preset, t.preset));
    }
    if !close(&o.frame, &t.frame) {
        out.push(format!("box {:?} vs {:?}", o.frame, t.frame));
    }
    if (o.rot - t.rot).abs() > 60 {
        out.push(format!("rot {} vs {}", o.rot, t.rot));
    }
    if o.flips != t.flips {
        out.push(format!("flips {:?} vs {:?}", o.flips, t.flips));
    }
    match (o.text, t.text) {
        (Some(a), Some(b)) if !close(&a, &b) => out.push(format!("text {a:?} vs {b:?}")),
        (None, Some(_)) => out.push("no text".into()),
        _ => {}
    }
    if t.text.is_some() {
        if o.insets != t.insets {
            out.push(format!("insets {:?} vs {:?}", o.insets, t.insets));
        }
        if o.anchor != t.anchor {
            out.push(format!("anchor {:?} vs {:?}", o.anchor, t.anchor));
        }
        if o.paragraphs != t.paragraphs {
            out.push(format!(
                "paragraphs {:?} vs {:?}",
                o.paragraphs, t.paragraphs
            ));
        }
    }
    if t.fill.is_some() && !same_colour(&o.fill, &t.fill) {
        out.push(format!("fill {:?} vs {:?}", o.fill, t.fill));
    }
    if t.line.is_some() && !same_colour(&o.line, &t.line) {
        out.push(format!("line {:?} vs {:?}", o.line, t.line));
    }
    (!out.is_empty()).then(|| out.join("; "))
}

/// Replays every reading in `dir`; answers per family the cases that match and the misses.
fn replay(dir: &Path) -> (BTreeMap<String, (usize, usize)>, Vec<String>) {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    let only: Option<BTreeSet<String>> = std::env::var("TYPESLIDES_SMARTART_ONLY")
        .ok()
        .map(|s| s.split(',').map(str::to_string).collect());
    let mut tally: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut misses = Vec::new();
    for path in files {
        let reading: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let key = reading["key"].as_str().unwrap().to_string();
        if only
            .as_ref()
            .is_some_and(|o| !o.iter().any(|k| key.starts_with(k.as_str())))
        {
            continue;
        }
        let family = key.split('-').next().unwrap().to_string();
        let entry = tally.entry(family).or_default();
        entry.1 += 1;
        let Some(d) = drawing(&reading) else {
            misses.push(format!("{key}: no drawing"));
            continue;
        };
        let (o, t) = (ours(&d), theirs(&reading));
        let mut first = None;
        if o.len() != t.len() {
            first = Some(format!("{} shapes vs {}", o.len(), t.len()));
        } else {
            for (i, (a, b)) in o.iter().zip(&t).enumerate() {
                if let Some(d) = differ(a, b) {
                    let name = reading["shapes"][i]["presName"].as_str().unwrap_or("");
                    first = Some(format!("#{i} {name}: {d}"));
                    break;
                }
            }
        }
        match first {
            None => entry.0 += 1,
            Some(m) => {
                let mut line = format!("{key}: {m}");
                if std::env::var("TYPESLIDES_SMARTART_VERBOSE").is_ok() {
                    for (i, a) in o.iter().enumerate() {
                        let b = t.get(i);
                        line.push_str(&format!(
                            "\n    {i} ours {:?} {:?} rot {} text {:?} sizes {:?} | theirs {:?} {:?} rot {:?} text {:?} sizes {:?}",
                            a.preset,
                            a.frame,
                            a.rot,
                            a.text,
                            a.paragraphs.iter().map(|p| p.0).collect::<Vec<_>>(),
                            b.map(|b| &b.preset),
                            b.map(|b| b.frame),
                            b.map(|b| b.rot),
                            b.and_then(|b| b.text),
                            b.map(|b| b.paragraphs.iter().map(|p| p.0).collect::<Vec<_>>())
                        ));
                    }
                }
                misses.push(line);
            }
        }
    }
    (tally, misses)
}

fn report(tally: &BTreeMap<String, (usize, usize)>, misses: &[String]) -> String {
    let rows: Vec<String> = tally
        .iter()
        .map(|(f, (m, t))| format!("{f}: {m}/{t}"))
        .collect();
    format!("{}\n{}", rows.join("\n"), misses.join("\n"))
}

/// The probe cases whose rule is still open: each must still miss, so a case that comes to
/// match leaves the list.
const OPEN: &[(&str, &str)] = &[
    ("composite-overflow-base", COMPOSITE_NEED),
    ("composite-overflow-wide", COMPOSITE_NEED),
    ("composite-plain-wide", COMPOSITE_NEED),
    ("conn-cycle-1D-curve-3", CYCLE_CONNECTOR),
    ("conn-cycle-1D-curve-4", CYCLE_CONNECTOR),
    ("conn-cycle-2D-3", CYCLE_CONNECTOR),
    ("conn-cycle-2D-4", CYCLE_CONNECTOR),
    ("conn-cycle-2D-6", CYCLE_CONNECTOR),
];
const COMPOSITE_NEED: &str = "the room a composite measures for children whose relative \
    constraints pass its box: 3/4 and 5/12 where their extent gives 5/6 and 10/17";
const CYCLE_CONNECTOR: &str = "where the cycle's connector algorithm puts a connector between \
    two nodes of a ring";

#[test]
fn every_probe_definition_lays_out_as_powerpoint_drew_it() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/smartart-algorithms/readings");
    let (tally, misses) = replay(&dir);
    let report = report(&tally, &misses);
    if let Ok(out) = std::env::var("TYPESLIDES_SMARTART_REPORT") {
        fs::write(out, &report).unwrap();
    }
    let open = |m: &String| OPEN.iter().any(|(k, _)| m.starts_with(&format!("{k}:")));
    let unexpected: Vec<&String> = misses.iter().filter(|m| !open(m)).collect();
    assert!(unexpected.is_empty(), "{report}");
    // A run narrowed by `TYPESLIDES_SMARTART_ONLY` leaves the open cases out.
    let narrowed = std::env::var("TYPESLIDES_SMARTART_ONLY").is_ok();
    for (key, why) in OPEN.iter().filter(|_| !narrowed) {
        assert!(
            misses.iter().any(|m| m.starts_with(&format!("{key}:"))),
            "{key} now matches; remove it from OPEN ({why})"
        );
    }
}

/// Text nodes that grow to their text, at the start height a constraint gives them and at the
/// 100 mm they start at without one: PowerPoint tries the text at the start height, then at
/// twice, four times and so on until it fits, and bisects the last interval five times.
#[test]
fn text_that_grows_is_as_tall_as_powerpoint_drew_it() {
    for set in ["readings-grow", "readings-grow2"] {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/powerpoint-probes/smartart-algorithms")
            .join(set);
        let (tally, misses) = replay(&dir);
        assert!(misses.is_empty(), "{set}: {}", report(&tally, &misses));
    }
}

/// The font a text node steps down to in a box of a given height from 65 pt to the rule's 5 pt,
/// for one to eight paragraphs of two to three levels, bulleted from the first level shown or
/// from the second (`readings-fit`). A text that fits at no size down to that 5 pt leaves its
/// node 1023/1024 as tall.
#[test]
fn a_text_node_steps_its_font_down_to_the_size_that_fits_as_powerpoint_does() {
    replays_except("readings-fit", &[]);
}

/// The fit cases with margins that follow the font size (`readings-fitm`): the right margin
/// each node is saved with shows the size the fit ended at before it was rounded.
#[test]
fn a_text_node_ends_its_font_fit_at_the_size_powerpoint_did_before_rounding() {
    replays_except("readings-fitm", &[]);
}

/// Replays the readings of the probe set `set` and fails on any shape that differs, except in
/// the cases of `open`, each with the rule it waits for, which must still differ.
fn replays_except(set: &str, open: &[(&str, &str)]) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/smartart-algorithms")
        .join(set);
    let (tally, misses) = replay(&dir);
    if let Ok(out) = std::env::var("TYPESLIDES_SMARTART_REPORT") {
        fs::write(out, report(&tally, &misses)).unwrap();
    }
    let is_open = |m: &String| open.iter().any(|(k, _)| m.starts_with(&format!("{k}:")));
    let unexpected: Vec<&String> = misses.iter().filter(|m| !is_open(m)).collect();
    assert!(unexpected.is_empty(), "{}", report(&tally, &misses));
    // A run narrowed by `TYPESLIDES_SMARTART_ONLY` leaves the open cases out.
    let narrowed = std::env::var("TYPESLIDES_SMARTART_ONLY").is_ok();
    for (key, why) in open.iter().filter(|_| !narrowed) {
        assert!(
            misses.iter().any(|m| m.starts_with(&format!("{key}:"))),
            "{key} now matches; remove it from the open cases ({why})"
        );
    }
}

/// Bulleted paragraphs in boxes of a given width and height with margins that follow the font
/// size (`readings-fitw`): the font each box ends at where a word fits beside the bullet's indent
/// or not.
#[test]
fn bulleted_paragraphs_end_their_font_fit_at_the_size_powerpoint_did_in_narrow_boxes() {
    replays_except("readings-fitw", &[]);
}

/// Two bulleted paragraphs of a long word and a digit in boxes so tall that only the width
/// binds, the width stepped by a fifth of a millimetre (`readings-fitv`).
#[test]
fn a_word_beside_the_bullets_indent_fits_a_box_as_wide_as_powerpoint_fitted_it() {
    replays_except("readings-fitv", &[]);
}

/// The same boxes with a secondary font size constraint that refers to the primary one
/// (`readings-fitu`).
#[test]
fn a_word_beside_the_bullets_indent_fits_a_box_as_wide_as_powerpoint_fitted_it_at_one_size() {
    replays_except("readings-fitu", &[]);
}

/// A text node that starts narrower than its text needs, with its own rules on its width in
/// different orders and factors (`readings-ruw`). A node whose text fits at no size and whose
/// rule on its width ends short of it stands (1023/1024)^2 as tall.
#[test]
fn rules_on_a_text_nodes_width_end_where_powerpoint_left_it() {
    replays_except("readings-ruw", &[]);
}

/// Lengths a row writes for its descendants as a share of a child's width or height, under the
/// search that scales the row (`readings-rdes`).
#[test]
fn lengths_a_row_writes_for_its_descendants_follow_the_search_as_powerpoint_drew_them() {
    replays_except("readings-rdes", &[]);
}

#[test]
fn powerpoints_layouts_lay_out_as_it_drew_them() {
    let Ok(dir) = std::env::var("TYPESLIDES_SMARTART_BUILTIN") else {
        return;
    };
    let (tally, misses) = replay(Path::new(&dir));
    let report = report(&tally, &misses);
    if let Ok(out) = std::env::var("TYPESLIDES_SMARTART_REPORT") {
        fs::write(out, &report).unwrap();
    }
    assert!(misses.is_empty(), "{report}");
}

/// Cases that bracket three constants of the engine (`readings-consts`): a text node whose
/// doublings of its start height fall either side of 3556 mm, which PowerPoint grows past it and
/// scales into the frame; one, two and three nodes on partial cycles, whose arc search starts
/// from a radius that depends on their number; and rings whose curved connectors carry an
/// arrow head at the start, the end, both or neither.
///
/// Still open: every `ring`, whose arc is the rule of `CYCLE_CONNECTOR`.
#[test]
fn the_constants_cases_lay_out_as_powerpoint_drew_them() {
    let mut keys: Vec<(String, &str)> = Vec::new();
    for route in ["curve", "longCurve"] {
        for heads in ["arr-noArr", "noArr-arr", "arr-arr", "noArr-noArr"] {
            for n in [3, 5] {
                keys.push((format!("ring-{route}-{heads}-{n}"), CYCLE_CONNECTOR));
            }
        }
    }
    let open: Vec<(&str, &str)> = keys.iter().map(|(k, why)| (k.as_str(), *why)).collect();
    replays_except("readings-consts", &open);
}

/// The links of the reading `key` of `readings-consts`, as the engine lays them out and as
/// PowerPoint drew them.
fn ring_links(key: &str) -> (Vec<Seen>, Vec<Seen>) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/smartart-algorithms/readings-consts")
        .join(format!("{key}.json"));
    let reading: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let names: Vec<String> = reading["shapes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["presName"].as_str().unwrap_or_default().to_string())
        .collect();
    let links = |shapes: Vec<Seen>| -> Vec<Seen> {
        shapes
            .into_iter()
            .zip(&names)
            .filter(|(_, n)| n.as_str() == "link")
            .map(|(s, _)| s)
            .collect()
    };
    let drawn = drawing(&reading).unwrap();
    (links(ours(&drawn)), links(theirs(&reading)))
}

/// The angles, in 60000ths of a degree, an arrow on a ring takes for the plain arc of the same
/// ring (`blockArc`, from `arc[0]` to `arc[1]`) with heads `head` long, as PowerPoint 16.114
/// drew them on the short route: the end head's arrow runs back from the arc's end by a head,
/// the start head's turns left and both its angles turn back by 0.06 radian.
fn ring_arrow_angles(arc: &[i64], head: i64, beg: bool, end: bool) -> [i64; 2] {
    const START_TURN: i64 = 206_265;
    match (beg, end) {
        (true, true) => [arc[1] - head, arc[0] + head],
        (true, false) => [arc[0] + head - START_TURN, arc[1] - START_TURN],
        _ => [arc[1] - head, arc[0]],
    }
}

/// A ring's curved connector with one arrow head is a left-turning circular arrow when the
/// route is the long kind xor the head sits at the start, and a head at the start turns the
/// arrow's angles by 0.06 radian: the preset of every ring of `readings-consts`, and for the
/// short route the arrow's angles against the plain arc of the same ring, in PowerPoint's
/// readings and in the engine's layout. Where the ring's arc lies is the open rule of
/// `CYCLE_CONNECTOR`, so each side's angles are read against its own arc.
#[test]
fn a_ring_arrow_with_one_head_turns_as_powerpoint_drew_it() {
    let near = |a: i64, b: i64| {
        let d = (a - b).rem_euclid(21_600_000);
        d.min(21_600_000 - d) <= 2
    };
    for n in [3, 5] {
        let (plain_ours, plain_theirs) = ring_links(&format!("ring-curve-noArr-noArr-{n}"));
        for route in ["curve", "longCurve"] {
            for (beg, end) in [("arr", "noArr"), ("noArr", "arr"), ("arr", "arr")] {
                let key = format!("ring-{route}-{beg}-{end}-{n}");
                let (ours, theirs) = ring_links(&key);
                assert_eq!(ours.len(), theirs.len(), "{key}");
                for (i, (o, t)) in ours.iter().zip(&theirs).enumerate() {
                    assert_eq!(o.preset, t.preset, "{key} link {i}");
                    if route != "curve" {
                        continue;
                    }
                    for (side, arrow, plain) in [
                        ("PowerPoint", t, &plain_theirs[i]),
                        ("engine", o, &plain_ours[i]),
                    ] {
                        let want =
                            ring_arrow_angles(&plain.adj, arrow.adj[1], beg == "arr", end == "arr");
                        assert!(
                            near(arrow.adj[2], want[0]) && near(arrow.adj[3], want[1]),
                            "{key} link {i} ({side}): arrow {:?} on the arc {:?}",
                            arrow.adj,
                            plain.adj
                        );
                    }
                }
            }
        }
    }
}

/// A text node that must grow past its frame is scaled into the frame with the rest of the flow,
/// its text kept at its size, and the text, which fits the scaled box at no size, sends the flow
/// through the shared search once more: each `growcap` node stands 1023/1024 of the height the
/// search scaled it to, those whose doubling passes 3556 mm included.
#[test]
fn a_node_grown_past_its_frame_is_scaled_into_it() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/smartart-algorithms/readings-consts");
    for start in [885, 890, 1770, 1780] {
        for lines in [200, 320] {
            let key = format!("growcap-{start}-{lines}");
            let reading: Value =
                serde_json::from_slice(&fs::read(dir.join(format!("{key}.json"))).unwrap())
                    .unwrap();
            let drawn = drawing(&reading).unwrap();
            let (o, t) = (ours(&drawn), theirs(&reading));
            assert!(
                close(&o[0].frame, &t[0].frame),
                "{key}: {:?} against PowerPoint's {:?}",
                o[0].frame,
                t[0].frame
            );
            assert_eq!(o[0].paragraphs, t[0].paragraphs, "{key}");
        }
    }
}

/// One word in boxes stepped 10 EMU apart around the width its advances add up to, at three
/// sizes, and texts that fit at no size in flows of several kinds (`readings-fitx`).
#[test]
fn a_word_fits_a_box_where_powerpoint_fitted_it() {
    replays_except("readings-fitx", &[]);
}

/// The second round of `readings-fitx` (`readings-fitx2`): "Check" at 19 pt in boxes and
/// ellipses with and without margins, "Measure" at 17, 23 and 41 pt, a node whose rule on its
/// width ends short of its text beside one that fits, and a growing heading held by its own
/// bound below its text.
#[test]
fn a_word_fits_a_box_where_powerpoint_fitted_it_in_the_second_round() {
    replays_except("readings-fitx2", &[]);
}
