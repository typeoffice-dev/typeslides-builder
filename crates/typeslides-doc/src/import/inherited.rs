//! R10 (`docs/design/import-restructuring.md`, tier C, P3): the paragraph and run values a
//! slide's shape states that its text applies the same without. Each stated value is taken
//! out of a copy of the shape in the literal deck's model, and it is a candidate when the
//! shape's applied text (the text the layout measures and the paint the drawing fills it
//! with, every inherited value resolved) stays the same; the candidates of one shape are
//! kept when the shape applies the same text without all of them, and the deck-wide verdict
//! at tier C judges the deck once every rewrite has run.
//!
//! Only slides are read: a slide layout's and a master's paragraphs are sample text, and
//! what other parts inherit from them is their list styles, which R10 leaves alone.

use std::collections::{BTreeMap, BTreeSet};

use typecore_doc::Built;
use typecore_model::schema::a;
use typecore_registry::{Child, Node, Prop};
use typeslides_model::resolve::Scope;
use typeslides_registry::Registry;
use typeslides_registry::layout::PartRef;
use typeslides_registry::restructure::Rewrite;

use super::report::ImportReport;
use super::verdict::{find_key, find_part, node_mut};
use crate::DeckModel;
use crate::layout::tree::tree_of;
use crate::same::{applied_text, canonical_runs, shape_at};

/// A run's stated values R10 may take out: the attribute, and the convenience prop the
/// restructured tree may hold it as. Proofing state (`dirty`, `err`, `smtClean`,
/// `noProof`) and bookmarks are no applied values; taking them out is a normalisation.
const RUN: &[(&str, Option<&str>)] = &[
    ("sz", Some("size")),
    ("b", Some("bold")),
    ("i", Some("italic")),
    ("u", Some("underline")),
    ("strike", Some("strike")),
    ("lang", Some("lang")),
    ("altLang", None),
    ("kumimoji", None),
    ("kern", None),
    ("cap", None),
    ("spc", None),
    ("baseline", None),
    ("normalizeH", None),
];

/// A paragraph's stated values R10 may take out, as [`RUN`] lists a run's.
const PARAGRAPH: &[(&str, Option<&str>)] = &[
    ("lvl", Some("level")),
    ("algn", Some("align")),
    ("indent", Some("indent")),
    ("marL", Some("marginLeft")),
    ("marR", None),
    ("defTabSz", None),
    ("rtl", None),
    ("eaLnBrk", None),
    ("fontAlgn", None),
    ("latinLnBrk", None),
    ("hangingPunct", None),
];

/// What of a paragraph a stated value belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Holder {
    /// The paragraph's own properties (`a:pPr`).
    Paragraph,
    /// The paragraph's end mark (`a:endParaRPr`).
    End,
    /// The run, field or break at this index of the paragraph's content.
    Content(usize),
    /// The paragraph properties a field states (`a:fld/a:pPr`).
    FieldParagraph(usize),
}

/// One stated value of a shape's text: the paragraph, its holder, and the attribute, or
/// `None` for the holder's element when it states nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stated {
    paragraph: usize,
    holder: Holder,
    attribute: Option<&'static str>,
}

/// `root` with the stated values each slide's shapes apply the same without taken out of
/// their paragraphs and runs, read from `base`, the literal deck built.
pub(super) fn omit(
    registry: &Registry,
    root: Node,
    base: &Built,
    report: &mut ImportReport,
) -> Node {
    omit_in(registry, root, base, None, report)
}

/// [`omit`] on the slides among `only` (every slide where none), by their indexes in `base`.
pub(crate) fn omit_in(
    registry: &Registry,
    root: Node,
    base: &Built,
    only: Option<&BTreeSet<usize>>,
    report: &mut ImportReport,
) -> Node {
    let mut out = root;
    // The slides' sites in slide order, each slide's in the order its build wrote them.
    let slides = base.sites.parts.units.iter().enumerate();
    let base_model = DeckModel::of(base);
    for (s, site) in slides.flat_map(|(s, run)| run.iter().map(move |site| (s, site))) {
        if only.is_some_and(|o| !o.contains(&s)) {
            continue;
        }
        let Some(key) = site.site.element.as_ref().and_then(|e| e.key.clone()) else {
            continue;
        };
        let Some(shape) =
            tree_of(&base_model.deck, PartRef::Slide(s)).and_then(|t| shape_at(t, &site.location))
        else {
            continue;
        };
        let Ok(scope) = Scope::slide(&base_model.deck, s) else {
            continue;
        };
        // The runs as the restructured tree holds them, joined where they state the same
        // properties, so a run's place is its place among the tree's children.
        let shape = &canonical_runs(shape);
        let Some(original) = applied_text(&scope, shape) else {
            continue;
        };
        let Some(body) = shape.tx_body.as_deref() else {
            continue;
        };
        let mut found = Vec::new();
        for (pi, paragraph) in body.p.iter().enumerate() {
            for stated in stated_values(pi, paragraph) {
                let mut copy = shape.clone();
                if let Some(body) = copy.tx_body.as_deref_mut()
                    && take(&mut body.p[pi], stated)
                    && applied_text(&scope, &copy).as_ref() == Some(&original)
                {
                    found.push(stated);
                }
            }
        }
        if found.is_empty() {
            continue;
        }
        // Each value applies the same alone; all of them together must as well.
        let mut copy = shape.clone();
        if let Some(body) = copy.tx_body.as_deref_mut() {
            for stated in &found {
                take(&mut body.p[stated.paragraph], *stated);
            }
        }
        if applied_text(&scope, &copy).as_ref() != Some(&original) {
            report.count(Rewrite::Inherited).keep("P3");
            continue;
        }
        let slide_key = &base_model.deck.slides[s].key;
        let Some(at) = find_part(&out, "Slide", slide_key, &mut Vec::new()) else {
            continue;
        };
        let Some(part) = node_mut(&mut out, &at) else {
            continue;
        };
        let Some(within) = find_key(part, &key, &mut Vec::new()) else {
            continue;
        };
        let Some(element) = node_mut(part, &within) else {
            continue;
        };
        let taken = omit_from(element, body.p.len(), &found);
        if taken == 0 {
            report.count(Rewrite::Inherited).keep("element form");
            continue;
        }
        report.count(Rewrite::Inherited).applied += 1;
        // R6 again: a body placeholder whose paragraphs now state only their level takes
        // them as `items`, kept when it expands to what its paragraphs do (P1).
        if let Some(items) = registry.placeholder_items(element) {
            let expanded = |n: &Node| registry.expand(n).ok().map(|e| registry.normalized(&e));
            if expanded(&items).is_some() && expanded(&items) == expanded(element) {
                *element = items;
                report.count(Rewrite::BulletList).applied += 1;
            } else {
                report.count(Rewrite::BulletList).keep("P1");
            }
        }
    }
    out
}

/// The values a paragraph states that R10 may take out.
fn stated_values(pi: usize, paragraph: &a::TextParagraph) -> Vec<Stated> {
    let mut out = Vec::new();
    let mut push = |holder: Holder, attribute: Option<&'static str>| {
        out.push(Stated {
            paragraph: pi,
            holder,
            attribute,
        })
    };
    if let Some(p_pr) = paragraph.p_pr.as_deref() {
        if *p_pr == a::TextParagraphProperties::default() {
            push(Holder::Paragraph, None);
        }
        for (attribute, _) in PARAGRAPH {
            if paragraph_attribute(&mut p_pr.clone(), attribute) {
                push(Holder::Paragraph, Some(attribute));
            }
        }
    }
    if let Some(r_pr) = paragraph.end_para_r_pr.as_deref() {
        for (attribute, _) in RUN {
            if run_attribute(&mut r_pr.clone(), attribute) {
                push(Holder::End, Some(attribute));
            }
        }
    }
    for (ci, content) in paragraph.choice.iter().enumerate() {
        let (r_pr, p_pr) = match content {
            a::TextParagraphChoiceChoice::R(r) => (r.r_pr.as_deref(), None),
            a::TextParagraphChoiceChoice::Fld(f) => (f.r_pr.as_deref(), f.p_pr.as_deref()),
            _ => (None, None),
        };
        if let Some(r_pr) = r_pr {
            for (attribute, _) in RUN {
                if run_attribute(&mut r_pr.clone(), attribute) {
                    push(Holder::Content(ci), Some(attribute));
                }
            }
        }
        if p_pr.is_some_and(|p| *p == a::TextParagraphProperties::default()) {
            push(Holder::FieldParagraph(ci), None);
        }
    }
    out
}

/// Takes `stated` out of `paragraph`; whether it was there.
fn take(paragraph: &mut a::TextParagraph, stated: Stated) -> bool {
    match (stated.holder, stated.attribute) {
        (Holder::Paragraph, None) => paragraph.p_pr.take().is_some(),
        (Holder::Paragraph, Some(attribute)) => paragraph
            .p_pr
            .as_deref_mut()
            .is_some_and(|p| paragraph_attribute(p, attribute)),
        (Holder::End, Some(attribute)) => paragraph
            .end_para_r_pr
            .as_deref_mut()
            .is_some_and(|r| run_attribute(r, attribute)),
        (Holder::Content(ci), Some(attribute)) => match paragraph.choice.get_mut(ci) {
            Some(a::TextParagraphChoiceChoice::R(r)) => r
                .r_pr
                .as_deref_mut()
                .is_some_and(|r| run_attribute(r, attribute)),
            Some(a::TextParagraphChoiceChoice::Fld(f)) => f
                .r_pr
                .as_deref_mut()
                .is_some_and(|r| run_attribute(r, attribute)),
            _ => false,
        },
        (Holder::FieldParagraph(ci), None) => match paragraph.choice.get_mut(ci) {
            Some(a::TextParagraphChoiceChoice::Fld(f)) => f.p_pr.take().is_some(),
            _ => false,
        },
        _ => false,
    }
}

/// Takes a paragraph attribute out; whether it was stated.
fn paragraph_attribute(p: &mut a::TextParagraphProperties, attribute: &str) -> bool {
    fn clear<T>(v: &mut Option<T>) -> bool {
        v.take().is_some()
    }
    match attribute {
        "lvl" => clear(&mut p.lvl),
        "algn" => clear(&mut p.algn),
        "indent" => clear(&mut p.indent),
        "marL" => clear(&mut p.mar_l),
        "marR" => clear(&mut p.mar_r),
        "defTabSz" => clear(&mut p.def_tab_sz),
        "rtl" => clear(&mut p.rtl),
        "eaLnBrk" => clear(&mut p.ea_ln_brk),
        "fontAlgn" => clear(&mut p.font_algn),
        "latinLnBrk" => clear(&mut p.latin_ln_brk),
        "hangingPunct" => clear(&mut p.hanging_punct),
        _ => false,
    }
}

/// Takes a run attribute out; whether it was stated.
fn run_attribute(r: &mut a::TextCharacterProperties, attribute: &str) -> bool {
    fn clear<T>(v: &mut Option<T>) -> bool {
        v.take().is_some()
    }
    match attribute {
        "sz" => clear(&mut r.sz),
        "b" => clear(&mut r.b),
        "i" => clear(&mut r.i),
        "u" => clear(&mut r.u),
        "strike" => clear(&mut r.strike),
        "lang" => clear(&mut r.lang),
        "altLang" => clear(&mut r.alt_lang),
        "kumimoji" => clear(&mut r.kumimoji),
        "kern" => clear(&mut r.kern),
        "cap" => clear(&mut r.cap),
        "spc" => clear(&mut r.spc),
        "baseline" => clear(&mut r.baseline),
        "normalizeH" => clear(&mut r.normalize_h),
        _ => false,
    }
}

/// Takes the values `found` names out of the element's paragraph children, which stand
/// for the model's `paragraphs` paragraphs in order; how many it took. An element whose
/// children are not one paragraph node per paragraph (a library call that writes its
/// paragraphs from props) is left as it is.
fn omit_from(element: &mut Node, paragraphs: usize, found: &[Stated]) -> usize {
    let is_paragraph = |c: &Child| matches!(c, Child::Node(n) if n.component == "P");
    if element.children.len() != paragraphs || !element.children.iter().all(is_paragraph) {
        return 0;
    }
    let mut by_paragraph: BTreeMap<usize, Vec<Stated>> = BTreeMap::new();
    for s in found {
        by_paragraph.entry(s.paragraph).or_default().push(*s);
    }
    let mut taken = 0;
    for (pi, values) in by_paragraph {
        let Some(Child::Node(p)) = element.children.get_mut(pi) else {
            continue;
        };
        for stated in values {
            taken += usize::from(omit_value(p, stated));
        }
        // A run left stating nothing is its text, as a paragraph wraps its text in a run.
        for child in &mut p.children {
            if let Child::Node(run) = child
                && run.component == "R"
                && run.props.is_empty()
                && let [Child::Text(t)] = run.children.as_slice()
            {
                *child = Child::Text(t.clone());
            }
        }
    }
    taken
}

/// Takes one stated value out of a paragraph node, whose children stand for the
/// paragraph's runs, fields and breaks in order (a text child is a run of its own);
/// whether it was there.
fn omit_value(p: &mut Node, stated: Stated) -> bool {
    match (stated.holder, stated.attribute) {
        (Holder::Paragraph, None) => p.props.remove("pPr") == Some(Prop::Bool(true)),
        (Holder::Paragraph, Some(attribute)) => {
            let convenience = PARAGRAPH
                .iter()
                .find(|(a, _)| *a == attribute)
                .and_then(|(_, c)| *c);
            take_prop(&mut p.props, "pPr", attribute, convenience)
        }
        (Holder::End, Some(attribute)) => take_prop(&mut p.props, "endParaRPr", attribute, None),
        (Holder::Content(ci), Some(attribute)) => {
            let Some(Child::Node(run)) = p.children.get_mut(ci) else {
                return false;
            };
            let convenience = RUN
                .iter()
                .find(|(a, _)| *a == attribute)
                .and_then(|(_, c)| *c);
            take_prop(&mut run.props, "rPr", attribute, convenience)
        }
        (Holder::FieldParagraph(ci), None) => {
            let Some(Child::Node(field)) = p.children.get_mut(ci) else {
                return false;
            };
            field.component == "Field" && field.props.remove("pPr") == Some(Prop::Bool(true))
        }
        _ => false,
    }
}

/// Takes `attribute` out of the schema residue object `residue` of `props`, or the
/// convenience prop that writes it; whether either held it.
fn take_prop(
    props: &mut BTreeMap<String, Prop>,
    residue: &str,
    attribute: &str,
    convenience: Option<&str>,
) -> bool {
    if let Some(Prop::Object(o)) = props.get_mut(residue)
        && o.remove(attribute).is_some()
    {
        if o.is_empty() {
            props.remove(residue);
        }
        return true;
    }
    convenience.is_some_and(|c| props.remove(c).is_some())
}
