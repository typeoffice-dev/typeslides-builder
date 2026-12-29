//! An element of a slide as it looks apart from the slide's layout, master and presentation:
//! what a placeholder takes from the placeholders it pairs with, and what a text body takes
//! from the text styles above it, stated by the element itself.
//!
//! PowerPoint 16.114 writes a shape it copies this way (`testing/powerpoint-probes/clipboard`):
//! a placeholder without its `p:ph`, at the position and size it inherits, and every text body
//! with its effective list style written out, levels no style states left unstated.

use std::collections::BTreeSet;

use typecore_model::relationship::Relationship;
use typecore_model::resolve::{Source, Stage};
use typecore_model::schema::a;
use typecore_ooxml::{Element, ReadError, write_fragment};

use super::shape::names_none;
use super::{MasterTextStyle, Placed, Scope};
use crate::read_part;
use crate::schema::p;

/// The relationships elements take along from the layout, the master and the presentation:
/// those of the pictures, links and sounds that the values written into them name.
#[derive(Debug, Default)]
pub struct Taken {
    /// The relationships, each under an id no element's own part uses.
    pub rels: Vec<Relationship>,
    used: BTreeSet<String>,
}

impl Taken {
    /// Nothing taken yet, for elements of a part whose relationships are `own`.
    pub fn beside(own: &[Relationship]) -> Self {
        Taken {
            rels: Vec::new(),
            used: own.iter().map(|rel| rel.id.clone()).collect(),
        }
    }

    /// The id `rel` is taken along under.
    fn take(&mut self, rel: &Relationship) -> String {
        if let Some(held) = self
            .rels
            .iter()
            .find(|held| held.kind == rel.kind && held.target == rel.target)
        {
            return held.id.clone();
        }
        let id = (1..)
            .map(|n| format!("rIdTaken{n}"))
            .find(|id| !self.used.contains(id))
            .unwrap_or_default();
        self.used.insert(id.clone());
        self.rels.push(Relationship {
            id: id.clone(),
            ..rel.clone()
        });
        id
    }
}

/// Sets each named field of `$top` that states nothing to what `$below` states.
macro_rules! under {
    ($top:expr, $below:expr; $($field:ident),+ $(,)?) => {
        $(if $top.$field.is_none() {
            $top.$field = $below.$field;
        })+
    };
}

/// Clears each named field of `$below` that `$nearer` states.
macro_rules! hidden {
    ($below:expr, $nearer:expr; $($field:ident),+ $(,)?) => {
        $(if $nearer.$field.is_some() {
            $below.$field = None;
        })+
    };
}

/// An element's shape properties and its style, as it holds them.
type Apart = (Option<Box<a::ShapeProperties>>, Option<Box<a::ShapeStyle>>);

impl<'a> Scope<'a> {
    /// `element` of this scope's part as it looks apart from it, the members of a group
    /// likewise. The relationships its new values name are put into `taken`.
    ///
    /// Fails when a value taken from another part does not read back after its relationships
    /// are renamed.
    pub fn apart(
        &self,
        element: &'a p::GroupShapeChoiceChoice,
        taken: &mut Taken,
    ) -> Result<p::GroupShapeChoiceChoice, ReadError> {
        type Choice = p::GroupShapeChoiceChoice;
        Ok(match element {
            Choice::Sp(shape) => Choice::Sp(Box::new(self.shape_apart(shape, taken)?)),
            Choice::Pic(picture) => {
                let node = Placed::Picture(picture);
                let mut out = p::Picture::clone(picture);
                if node.placeholder().is_some() {
                    (out.sp_pr, out.style) = self.properties_apart(node, taken)?;
                }
                if let Some(nv) = out.nv_pic_pr.as_deref_mut() {
                    nv.nv_pr = Some(Box::default());
                }
                Choice::Pic(Box::new(out))
            }
            Choice::CxnSp(connector) => {
                let node = Placed::Connector(connector);
                let mut out = p::Connector::clone(connector);
                if node.placeholder().is_some() {
                    (out.sp_pr, out.style) = self.properties_apart(node, taken)?;
                }
                if let Some(nv) = out.nv_cxn_sp_pr.as_deref_mut() {
                    nv.nv_pr = Some(Box::default());
                }
                Choice::CxnSp(Box::new(out))
            }
            Choice::GraphicFrame(frame) => {
                let mut out = p::GraphicalObjectFrame::clone(frame);
                out.xfrm = self
                    .transform(Placed::Frame(frame))
                    .map(|at| Box::new(at.value.clone()));
                if let Some(nv) = out.nv_graphic_frame_pr.as_deref_mut() {
                    nv.nv_pr = Some(Box::default());
                }
                Choice::GraphicFrame(Box::new(out))
            }
            Choice::GrpSp(group) => {
                let mut out = p::GroupShape {
                    choice: Vec::with_capacity(group.choice.len()),
                    nv_grp_sp_pr: group.nv_grp_sp_pr.clone(),
                    grp_sp_pr: group.grp_sp_pr.clone(),
                    ..p::GroupShape::default()
                };
                if let Some(nv) = out.nv_grp_sp_pr.as_deref_mut() {
                    nv.nv_pr = Some(Box::default());
                }
                for member in &group.choice {
                    out.choice.push(self.apart(member, taken)?);
                }
                Choice::GrpSp(Box::new(out))
            }
            Choice::ContentPart(_) | Choice::ContentPart14(_) => element.clone(),
        })
    }

    fn shape_apart(&self, shape: &'a p::Shape, taken: &mut Taken) -> Result<p::Shape, ReadError> {
        let node = Placed::Shape(shape);
        let placeholder = node.placeholder().is_some();
        let mut out = p::Shape::clone(shape);
        if placeholder {
            (out.sp_pr, out.style) = self.properties_apart(node, taken)?;
        }
        if let Some(nv) = out.nv_sp_pr.as_deref_mut() {
            nv.nv_pr = Some(Box::default());
        }
        if let Some(body) = out.tx_body.as_deref_mut() {
            if placeholder {
                let mut props = a::TextBodyProperties::default();
                for (_, below) in self.body_stages(shape) {
                    body_under(&mut props, below.clone());
                }
                body.body_pr = Some(Box::new(props));
            }
            body.lst_style = Some(Box::new(self.list_style_apart(shape, taken)?));
        }
        Ok(out)
    }

    /// The shape properties and the style that give `node` what it states and what it takes
    /// from the placeholders it pairs with.
    ///
    /// An element holds one style, below its shape properties. It is the nearest one of the
    /// chain: what that style says of the fill, the line and the effects hides what the stages
    /// above it state of them, so of those only the rest is written into the properties.
    fn properties_apart(&self, node: Placed<'a>, taken: &mut Taken) -> Result<Apart, ReadError> {
        let mut out = a::ShapeProperties::default();
        let mut style: Option<&'a a::ShapeStyle> = None;
        for at in self.properties_chain(node) {
            if let Some(below) = at.props {
                let mut below = self.taking(below, "p:spPr", at.source, taken)?;
                if let Some(style) = style {
                    self.hide_under(style, &mut below);
                }
                // The line is taken one property at a time.
                match (out.ln.as_deref_mut(), below.ln.take()) {
                    (Some(line), Some(under)) => line_under(line, *under),
                    (None, under) => out.ln = under,
                    (Some(_), None) => {}
                }
                under!(out, below; bw_mode, choice, choice_2, choice_3, scene3d, sp3d, ext_lst);
                if at.source == Source::Own {
                    out.unknown = below.unknown;
                }
            }
            style = style.or(at.style);
        }
        out.xfrm = self.transform(node).map(|at| Box::new(at.value.clone()));
        Ok((Some(Box::new(out)), style.cloned().map(Box::new)))
    }

    /// Takes out of `below` what `style`, standing nearer, hides of it.
    fn hide_under(&self, style: &'a a::ShapeStyle, below: &mut a::ShapeProperties) {
        if style.fill_ref.is_some() {
            below.choice_2 = None;
        }
        if style.effect_ref.is_some() {
            below.choice_3 = None;
        }
        let (Some(line), Some(reference)) = (below.ln.as_deref_mut(), style.ln_ref.as_deref())
        else {
            return;
        };
        if names_none(reference) {
            line.choice = None;
        } else if let Some(theme) = self.theme_line(reference) {
            line_hidden(line, theme);
        }
    }

    /// The list style that gives the text of `shape` what its text styles and its own list
    /// style give it.
    fn list_style_apart(
        &self,
        shape: &'a p::Shape,
        taken: &mut Taken,
    ) -> Result<a::TextListStyle, ReadError> {
        let mut out = a::TextListStyle::default();
        for stage in self.shape_text_stages(shape) {
            match stage {
                Stage::List(source, list) => {
                    let mut list = self.taking(list, "a:lstStyle", source, taken)?;
                    // The master's other style does not say whether a word may break
                    // (`TextChain::new`).
                    let other = matches!(source, Source::Inherited(at)
                        if MasterTextStyle::of_stage(at.stage) == Some(MasterTextStyle::Other));
                    if other {
                        for level in levels(&mut list).into_iter().flatten() {
                            level.latin_ln_brk = None;
                        }
                    }
                    list_under(&mut out, list);
                }
                Stage::FontRef(_, reference) => {
                    if let Some(run) = reference_run(reference) {
                        let level = || {
                            Some(Box::new(a::TextParagraphProperties {
                                def_r_pr: Some(Box::new(run.clone())),
                                ..a::TextParagraphProperties::default()
                            }))
                        };
                        list_under(
                            &mut out,
                            a::TextListStyle {
                                lvl1p_pr: level(),
                                lvl2p_pr: level(),
                                lvl3p_pr: level(),
                                lvl4p_pr: level(),
                                lvl5p_pr: level(),
                                lvl6p_pr: level(),
                                lvl7p_pr: level(),
                                lvl8p_pr: level(),
                                lvl9p_pr: level(),
                                ..a::TextListStyle::default()
                            },
                        );
                    }
                }
                Stage::Cell(_) => {}
            }
        }
        Ok(out)
    }

    /// `value`, a piece of the theme this scope takes, with the relationships it names taken
    /// along.
    ///
    /// Fails when it does not read back after its relationships are renamed.
    pub fn taking_theme<T: Element + Clone>(
        &self,
        value: &T,
        name: &str,
        taken: &mut Taken,
    ) -> Result<T, ReadError> {
        with_taken(value, name, self.theme().format_rels, taken)
    }

    /// `value`, stated at `source`, with the relationships it names taken along: the element's
    /// own part keeps its ids.
    fn taking<T: Element + Clone>(
        &self,
        value: &T,
        name: &str,
        source: Source<'a>,
        taken: &mut Taken,
    ) -> Result<T, ReadError> {
        if matches!(source, Source::Own | Source::ListStyle) {
            return Ok(value.clone());
        }
        with_taken(value, name, self.rels(source), taken)
    }
}

/// `value`, whose ids are those of `rels`, with the relationships it names taken along.
fn with_taken<T: Element + Clone>(
    value: &T,
    name: &str,
    rels: &[Relationship],
    taken: &mut Taken,
) -> Result<T, ReadError> {
    if rels.is_empty() {
        return Ok(value.clone());
    }
    let xml = write_fragment(value, name);
    let renamed = renamed(&xml, |id| {
        let rel = rels.iter().find(|rel| rel.id == id)?;
        Some(taken.take(rel))
    });
    match renamed {
        Some(xml) => read_part(xml.as_bytes()),
        None => Ok(value.clone()),
    }
}

/// `xml` with every relationship id it names as `with` renames it; `None` when it names none
/// that `with` knows.
fn renamed(xml: &str, mut with: impl FnMut(&str) -> Option<String>) -> Option<String> {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    let mut changed = false;
    while let Some(at) = rest.find(" r:") {
        let value = rest[at..].find("=\"").map(|v| at + v + 2);
        let Some((value, end)) =
            value.and_then(|v| rest[v..].find('"').map(|length| (v, v + length)))
        else {
            break;
        };
        out.push_str(&rest[..value]);
        match with(&rest[value..end]) {
            Some(id) => {
                out.push_str(&id);
                changed = true;
            }
            None => out.push_str(&rest[value..end]),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    changed.then_some(out)
}

/// What a style's font reference gives a run: the theme face it names and its color.
fn reference_run(reference: &a::FontReference) -> Option<a::TextCharacterProperties> {
    let faces = match reference.idx {
        Some(a::FontCollectionIndex::Major) => Some(["+mj-lt", "+mj-ea", "+mj-cs"]),
        Some(a::FontCollectionIndex::Minor) => Some(["+mn-lt", "+mn-ea", "+mn-cs"]),
        _ => None,
    };
    let face = |slot: usize| {
        faces.map(|faces| {
            Box::new(a::TextFont {
                typeface: Some(faces[slot].to_owned()),
                ..a::TextFont::default()
            })
        })
    };
    let color = reference.choice.as_ref().map(|color| {
        type Of = a::FontReferenceChoiceChoice;
        type To = a::SolidColorFillPropertiesChoiceChoice;
        let color = match color.clone() {
            Of::ScrgbClr(c) => To::ScrgbClr(c),
            Of::SrgbClr(c) => To::SrgbClr(c),
            Of::HslClr(c) => To::HslClr(c),
            Of::SysClr(c) => To::SysClr(c),
            Of::SchemeClr(c) => To::SchemeClr(c),
            Of::PrstClr(c) => To::PrstClr(c),
        };
        a::TextCharacterPropertiesChoiceChoice::SolidFill(Box::new(a::SolidColorFillProperties {
            choice: Some(color),
            ..a::SolidColorFillProperties::default()
        }))
    });
    (faces.is_some() || color.is_some()).then(|| a::TextCharacterProperties {
        choice: color,
        latin: face(0),
        ea: face(1),
        cs: face(2),
        ..a::TextCharacterProperties::default()
    })
}

/// The levels of a list style, its default paragraph first.
fn levels(list: &mut a::TextListStyle) -> [Option<&mut a::TextParagraphProperties>; 10] {
    [
        list.def_p_pr.as_deref_mut(),
        list.lvl1p_pr.as_deref_mut(),
        list.lvl2p_pr.as_deref_mut(),
        list.lvl3p_pr.as_deref_mut(),
        list.lvl4p_pr.as_deref_mut(),
        list.lvl5p_pr.as_deref_mut(),
        list.lvl6p_pr.as_deref_mut(),
        list.lvl7p_pr.as_deref_mut(),
        list.lvl8p_pr.as_deref_mut(),
        list.lvl9p_pr.as_deref_mut(),
    ]
}

/// Gives `top` what it does not state of `below`, level by level.
fn list_under(top: &mut a::TextListStyle, below: a::TextListStyle) {
    let level = |top: &mut Option<Box<a::TextParagraphProperties>>,
                 below: Option<Box<a::TextParagraphProperties>>| {
        match (top.as_deref_mut(), below) {
            (Some(top), Some(below)) => paragraph_under(top, *below),
            (None, below) => *top = below,
            (Some(_), None) => {}
        }
    };
    level(&mut top.def_p_pr, below.def_p_pr);
    level(&mut top.lvl1p_pr, below.lvl1p_pr);
    level(&mut top.lvl2p_pr, below.lvl2p_pr);
    level(&mut top.lvl3p_pr, below.lvl3p_pr);
    level(&mut top.lvl4p_pr, below.lvl4p_pr);
    level(&mut top.lvl5p_pr, below.lvl5p_pr);
    level(&mut top.lvl6p_pr, below.lvl6p_pr);
    level(&mut top.lvl7p_pr, below.lvl7p_pr);
    level(&mut top.lvl8p_pr, below.lvl8p_pr);
    level(&mut top.lvl9p_pr, below.lvl9p_pr);
}

/// Gives `top` what it does not state of `below`, its run properties one by one.
fn paragraph_under(top: &mut a::TextParagraphProperties, mut below: a::TextParagraphProperties) {
    match (top.def_r_pr.as_deref_mut(), below.def_r_pr.take()) {
        (Some(run), Some(under)) => run_under(run, *under),
        (None, under) => top.def_r_pr = under,
        (Some(_), None) => {}
    }
    under!(top, below;
        mar_l, mar_r, lvl, indent, algn, def_tab_sz, rtl, ea_ln_brk, font_algn, latin_ln_brk,
        hanging_punct, ln_spc, spc_bef, spc_aft, choice, choice_2, choice_3, choice_4, tab_lst);
}

/// Gives `top` what it does not state of `below`.
fn run_under(top: &mut a::TextCharacterProperties, below: a::TextCharacterProperties) {
    under!(top, below;
        kumimoji, lang, alt_lang, sz, b, i, u, strike, kern, cap, spc, normalize_h, baseline,
        no_proof, ln, choice, choice_2, highlight, choice_3, choice_4, latin, ea, cs, sym,
        hlink_click, hlink_mouse_over, rtl);
}

/// Gives `top` what it does not state of `below`.
fn line_under(top: &mut a::LineProperties, below: a::LineProperties) {
    under!(top, below;
        w, cap, cmpd, algn, choice, choice_2, choice_3, head_end, tail_end);
}

/// Takes out of `below` what `nearer` states.
fn line_hidden(below: &mut a::LineProperties, nearer: &a::LineProperties) {
    hidden!(below, nearer;
        w, cap, cmpd, algn, choice, choice_2, choice_3, head_end, tail_end);
}

/// Gives `top` what it does not state of `below`.
fn body_under(top: &mut a::TextBodyProperties, below: a::TextBodyProperties) {
    under!(top, below;
        rot, spc_first_last_para, vert_overflow, horz_overflow, vert, wrap, l_ins, t_ins, r_ins,
        b_ins, num_col, spc_col, rtl_col, from_word_art, anchor, anchor_ctr, force_aa, upright,
        compat_ln_spc, prst_tx_warp, choice, scene3d, choice_2);
}
