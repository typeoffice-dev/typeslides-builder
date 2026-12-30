//! The default name of an element of a shape tree: the name PowerPoint gives an element that has
//! none, and the names of the 「도형」 gallery's shapes.
//!
//! PowerPoint names every element of a slide, layout or master by the word of its kind and a
//! number, the element's own `p:cNvPr@id` less one (「직사각형 3」 for the rectangle of id 4,
//! 「Title 1」 for the title of id 2), in its interface language; it gives one to an element that
//! has none when it opens or saves a deck (PowerPoint 16.114 in Korean, measured). The kind is
//! read from the element alone: a placeholder by its type (and a vertical title or text by its
//! orientation), a text box, a shape by its preset geometry, a connector by its form and its
//! arrow ends, a picture, a group, a table, chart, SmartArt diagram or object by the graphic its
//! frame holds, ink.
//!
//! The words are resources under `strings/<tag>/names.ftl`, keyed by stable identifiers
//! (`name-placeholder-<type>`, `name-<kind>`, `shape-<preset>`). The writer names an element in
//! the language the deck declares for its text ([`deck_language`]); an application shows the
//! name of an unnamed element in its own interface language. The number never depends on
//! another element, so naming one element names nothing else.

use std::sync::Arc;

use crate::deck::Deck;
use crate::resolve::default_text;
use crate::schema::p;
use typecore_model::language::{Catalog, Language};
use typecore_model::schema::a;

static CATALOG: Catalog = Catalog::new(
    &[include_str!("../strings/en/names.ftl")],
    &[include_str!("../strings/ko/names.ftl")],
);

/// The words of the preset geometries named in the resources, by `ST_ShapeType` token.
const PRESET_PREFIX: &str = "shape-";

const TABLE_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/table";
const CHART_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const CHARTEX_URI: &str = "http://schemas.microsoft.com/office/drawing/2014/chartex";
const DIAGRAM_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";

/// The key of the word of a text placeholder.
const BODY: &str = "name-placeholder-body";

/// The keys of the words of a straight connector, without an arrow and with one.
const STRAIGHT: &str = "name-connector-straight";
const STRAIGHT_ARROW: &str = "name-connector-straight-arrow";

/// The word of an element's kind, by its resource key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Word {
    /// A `name-` key.
    Kind(&'static str),
    /// A preset geometry with a word of its own, by its `ST_ShapeType` token.
    Preset(&'static str),
}

/// The default name of an element: the word of its kind and its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DefaultName {
    word: Word,
    number: i64,
}

impl DefaultName {
    /// The default name of `child`, or `None` for an element without `p:cNvPr@id`.
    pub fn of(child: &p::GroupShapeChoiceChoice) -> Option<Self> {
        let id = c_nv_pr(child)?.id?;
        Some(DefaultName {
            word: word(child),
            number: id.saturating_sub(1),
        })
    }

    /// The default name of `child` standing on the notes master, whose body holds the notes and is
    /// named by them (「Notes Placeholder 4」, measured in PowerPoint 16.114); every other element
    /// is named as anywhere else.
    pub fn of_notes_master(child: &p::GroupShapeChoiceChoice) -> Option<Self> {
        let name = DefaultName::of(child)?;
        Some(match name.word {
            Word::Kind(BODY) => DefaultName {
                word: Word::Kind("name-placeholder-notes"),
                ..name
            },
            _ => name,
        })
    }

    /// The resource key of the word.
    pub fn key(&self) -> String {
        match self.word {
            Word::Kind(key) => key.to_string(),
            Word::Preset(token) => format!("{PRESET_PREFIX}{token}"),
        }
    }

    /// The word in `language`: what kind of element it is.
    pub fn kind(&self, language: Language) -> &'static str {
        CATALOG.text(language, &self.key()).unwrap_or_default()
    }

    /// The name in `language`: the word, a space and the number.
    pub fn text(&self, language: Language) -> String {
        format!("{} {}", self.kind(language), self.number)
    }
}

/// The name of the preset geometry `preset` (an `ST_ShapeType` token) in `language`, as the
/// 「도형」 gallery names its tile, or `None` for a preset without a word.
pub fn preset_name(preset: &str, language: Language) -> Option<&'static str> {
    CATALOG.text(language, &format!("{PRESET_PREFIX}{preset}"))
}

/// The language the deck declares for its text, the one its written names are in:
/// `p:defaultTextStyle/a:defPPr/a:defRPr@lang`, or English when it declares none the builder
/// holds words in.
pub fn deck_language(deck: &Deck) -> Language {
    deck.presentation
        .default_text_style
        .as_deref()
        .and_then(|s| s.def_p_pr.as_deref())
        .and_then(|p| p.def_r_pr.as_deref())
        .and_then(|r| r.lang.as_deref())
        .and_then(Language::from_tag)
        .unwrap_or_default()
}

/// Declares `tag` (a BCP 47 tag) as the language of `deck`'s text when the deck declares none,
/// as PowerPoint writes its own language into a presentation it saves that declares none;
/// whether it was declared.
///
/// A default text style that states a language and nothing else would set the deck's plain text
/// in black Arial, so a deck without the style gets PowerPoint's built-in one with the language
/// in it, as PowerPoint writes it.
pub fn declare_language(deck: &mut Deck, tag: &str) -> bool {
    let def_r_pr = deck
        .presentation
        .default_text_style
        .get_or_insert_with(|| Box::new(default_text().clone()))
        .def_p_pr
        .get_or_insert_with(Default::default)
        .def_r_pr
        .get_or_insert_with(Default::default);
    if def_r_pr.lang.as_deref().is_some_and(|l| !l.is_empty()) {
        return false;
    }
    def_r_pr.lang = Some(tag.to_string());
    true
}

/// Gives every element of `tree` that has no name (`p:cNvPr@name` missing or empty) its default
/// name in `language`, the members of its groups included. The tree's own `p:nvGrpSpPr` is
/// left as it is: PowerPoint writes it unnamed.
pub fn name_unnamed(tree: &mut p::GroupShape, language: Language) {
    name_by(tree, language, DefaultName::of);
}

/// [`name_unnamed`] on the tree of the notes master ([`DefaultName::of_notes_master`]).
pub fn name_unnamed_on_notes_master(tree: &mut p::GroupShape, language: Language) {
    name_by(tree, language, DefaultName::of_notes_master);
}

/// Gives every element of `tree` that has no name the name `default` answers for it.
fn name_by(
    tree: &mut p::GroupShape,
    language: Language,
    default: fn(&p::GroupShapeChoiceChoice) -> Option<DefaultName>,
) {
    for child in &mut tree.choice {
        if let Some(name) = default(child)
            && let Some(nv) = c_nv_pr_mut(child)
            && nv.name.as_deref().is_none_or(str::is_empty)
        {
            nv.name = Some(name.text(language));
        }
        if let p::GroupShapeChoiceChoice::GrpSp(group) = child {
            name_by(group, language, default);
        }
    }
}

/// Takes out the name of every element of `tree` whose name is its default name, as a reader
/// takes a name nobody gave: the writer gives the same one back ([`name_unnamed`]). A name is
/// its default when it is the word of its kind and its number in `language` (the deck's) or in
/// English, the words PowerPoint writes for elements other tools made; any other name is kept,
/// the members of its groups read the same way.
pub fn unname_defaults(tree: &mut p::GroupShape, language: Language) {
    unname_by(tree, &|default, name| {
        [language, Language::English]
            .iter()
            .any(|language| default.text(*language) == name)
    });
}

/// Takes out the names PowerPoint gave the elements of `tree`, which were copied out of a
/// presentation, in whichever language it did: where they are pasted each is named by its number
/// there. A straight connector keeps the name it was drawn with when its arrow ends change, so
/// that either of its words is one PowerPoint gave (PowerPoint 16.114 renumbers 「직선 화살표 연결선
/// 7」 of a connector without arrow ends).
pub fn unname_copied(tree: &mut p::GroupShape) {
    unname_by(tree, &|default, name| {
        let words = match default.word {
            Word::Kind(STRAIGHT | STRAIGHT_ARROW) => {
                [Word::Kind(STRAIGHT), Word::Kind(STRAIGHT_ARROW)]
            }
            word => [word; 2],
        };
        words
            .map(|word| DefaultName { word, ..default })
            .iter()
            .any(|given| Language::ALL.iter().any(|l| given.text(*l) == name))
    });
}

/// Takes out the name of every element of `tree` that `given` answers for its default name and
/// the name it has.
fn unname_by(tree: &mut p::GroupShape, given: &impl Fn(DefaultName, &str) -> bool) {
    for child in &mut tree.choice {
        if let Some(default) = DefaultName::of(child)
            && let Some(nv) = c_nv_pr_mut(child)
            && nv.name.as_deref().is_some_and(|name| given(default, name))
        {
            nv.name = None;
        }
        if let p::GroupShapeChoiceChoice::GrpSp(group) = child {
            unname_by(group, given);
        }
    }
}

/// [`unname_defaults`] on every tree the writer names: each master's, its layouts', each
/// slide's and its notes', in the language the deck declares.
pub fn unname_deck_defaults(deck: &mut Deck) {
    let language = deck_language(deck);
    let tree = |c_sld: &mut Option<Box<p::CommonSlideData>>| {
        if let Some(tree) = c_sld.as_deref_mut().and_then(|c| c.sp_tree.as_deref_mut()) {
            unname_defaults(tree, language);
        }
    };
    for master in &mut deck.masters {
        tree(&mut master.master.c_sld);
        for layout in &mut master.layouts {
            tree(&mut layout.layout.c_sld);
        }
    }
    for slide in &mut deck.slides {
        let slide = Arc::make_mut(slide);
        tree(&mut slide.slide.c_sld);
        if let Some(notes) = &mut slide.notes {
            tree(&mut notes.notes.c_sld);
        }
    }
}

/// The `p:cNvPr` of `child`.
pub fn c_nv_pr(child: &p::GroupShapeChoiceChoice) -> Option<&a::NonVisualDrawingProps> {
    use p::GroupShapeChoiceChoice as C;
    match child {
        C::Sp(s) => s.nv_sp_pr.as_deref()?.c_nv_pr.as_deref(),
        C::GrpSp(g) => g.nv_grp_sp_pr.as_deref()?.c_nv_pr.as_deref(),
        C::GraphicFrame(f) => f.nv_graphic_frame_pr.as_deref()?.c_nv_pr.as_deref(),
        C::CxnSp(c) => c.nv_cxn_sp_pr.as_deref()?.c_nv_pr.as_deref(),
        C::Pic(pic) => pic.nv_pic_pr.as_deref()?.c_nv_pr.as_deref(),
        C::ContentPart(part) | C::ContentPart14(part) => {
            part.nv_content_part_pr.as_deref()?.c_nv_pr.as_deref()
        }
    }
}

/// The `p:cNvPr` of `child`, to change.
pub fn c_nv_pr_mut(child: &mut p::GroupShapeChoiceChoice) -> Option<&mut a::NonVisualDrawingProps> {
    use p::GroupShapeChoiceChoice as C;
    match child {
        C::Sp(s) => s.nv_sp_pr.as_deref_mut()?.c_nv_pr.as_deref_mut(),
        C::GrpSp(g) => g.nv_grp_sp_pr.as_deref_mut()?.c_nv_pr.as_deref_mut(),
        C::GraphicFrame(f) => f.nv_graphic_frame_pr.as_deref_mut()?.c_nv_pr.as_deref_mut(),
        C::CxnSp(c) => c.nv_cxn_sp_pr.as_deref_mut()?.c_nv_pr.as_deref_mut(),
        C::Pic(pic) => pic.nv_pic_pr.as_deref_mut()?.c_nv_pr.as_deref_mut(),
        C::ContentPart(part) | C::ContentPart14(part) => part
            .nv_content_part_pr
            .as_deref_mut()?
            .c_nv_pr
            .as_deref_mut(),
    }
}

fn word(child: &p::GroupShapeChoiceChoice) -> Word {
    use p::GroupShapeChoiceChoice as C;
    match child {
        C::Sp(s) => {
            let nv = s.nv_sp_pr.as_deref();
            if let Some(ph) = nv.and_then(|nv| placeholder(nv.nv_pr.as_deref())) {
                return ph;
            }
            if nv
                .and_then(|nv| nv.c_nv_sp_pr.as_deref())
                .is_some_and(|c| c.tx_box == Some(true))
            {
                return Word::Kind("name-text-box");
            }
            geometry_word(s.sp_pr.as_deref(), false)
        }
        C::CxnSp(c) => geometry_word(c.sp_pr.as_deref(), true),
        C::Pic(pic) => pic
            .nv_pic_pr
            .as_deref()
            .and_then(|nv| placeholder(nv.nv_pr.as_deref()))
            .unwrap_or(Word::Kind("name-picture")),
        C::GrpSp(_) => Word::Kind("name-group"),
        C::GraphicFrame(f) => {
            if let Some(ph) = f
                .nv_graphic_frame_pr
                .as_deref()
                .and_then(|nv| placeholder(nv.nv_pr.as_deref()))
            {
                return ph;
            }
            let uri = f
                .graphic
                .as_deref()
                .and_then(|g| g.graphic_data.as_deref())
                .and_then(|d| d.uri.as_deref());
            Word::Kind(match uri {
                Some(TABLE_URI) => "name-table",
                Some(CHART_URI | CHARTEX_URI) => "name-chart",
                Some(DIAGRAM_URI) => "name-diagram",
                _ => "name-object",
            })
        }
        C::ContentPart(_) | C::ContentPart14(_) => Word::Kind("name-ink"),
    }
}

/// The word of a placeholder, by its type (`obj` when it states none) and, for a title or a
/// text placeholder, its orientation.
fn placeholder(nv_pr: Option<&p::ApplicationNonVisualDrawingProps>) -> Option<Word> {
    use p::PlaceholderType as T;
    let ph = nv_pr?.ph.as_deref()?;
    let vertical = ph.orient == Some(p::Direction::Vert);
    Some(Word::Kind(match ph.type_.as_ref().unwrap_or(&T::Obj) {
        T::Title | T::CtrTitle if vertical => "name-placeholder-vertical-title",
        T::Body if vertical => "name-placeholder-vertical-body",
        T::Title => "name-placeholder-title",
        T::CtrTitle => "name-placeholder-ctrTitle",
        T::SubTitle => "name-placeholder-subTitle",
        T::Body => BODY,
        T::Dt => "name-placeholder-dt",
        T::SldNum => "name-placeholder-sldNum",
        T::Ftr => "name-placeholder-ftr",
        T::Hdr => "name-placeholder-hdr",
        T::Chart => "name-placeholder-chart",
        T::Tbl => "name-placeholder-tbl",
        T::ClipArt => "name-placeholder-clipArt",
        T::Dgm => "name-placeholder-dgm",
        T::Media => "name-placeholder-media",
        T::SldImg => "name-placeholder-sldImg",
        T::Pic => "name-placeholder-pic",
        T::Obj | T::Unknown(_) => "name-placeholder-obj",
    }))
}

/// The word of a shape or a connector (`connector`) by its geometry: a freeform, a connector's
/// form, a preset with a word of its own, or a shape.
fn geometry_word(sp_pr: Option<&a::ShapeProperties>, connector: bool) -> Word {
    use a::ShapeType as S;
    let preset = match sp_pr.and_then(|s| s.choice.as_ref()) {
        Some(a::ShapePropertiesChoiceChoice::CustGeom(_)) if !connector => {
            return Word::Kind("name-freeform");
        }
        Some(a::ShapePropertiesChoiceChoice::PrstGeom(g)) => g.prst.as_ref(),
        _ => None,
    };
    match preset {
        Some(S::BentConnector2 | S::BentConnector3 | S::BentConnector4 | S::BentConnector5) => {
            Word::Kind("name-connector-elbow")
        }
        Some(
            S::CurvedConnector2 | S::CurvedConnector3 | S::CurvedConnector4 | S::CurvedConnector5,
        ) => Word::Kind("name-connector-curved"),
        Some(S::Line | S::LineInv | S::StraightConnector1) => straight(sp_pr),
        _ if connector => straight(sp_pr),
        Some(shape) => preset_word(shape).unwrap_or(Word::Kind("name-shape")),
        None => Word::Kind("name-shape"),
    }
}

/// A straight connector, with an arrow when either end of its line has one.
fn straight(sp_pr: Option<&a::ShapeProperties>) -> Word {
    let ln = sp_pr.and_then(|s| s.ln.as_deref());
    let arrow = |end: Option<&a::LineEndProperties>| {
        end.and_then(|e| e.type_.as_ref())
            .is_some_and(|t| *t != a::LineEndType::None)
    };
    match ln.is_some_and(|ln| arrow(ln.head_end.as_deref()) || arrow(ln.tail_end.as_deref())) {
        true => Word::Kind(STRAIGHT_ARROW),
        false => Word::Kind(STRAIGHT),
    }
}

/// The word of a preset geometry, when the resources name it.
fn preset_word(shape: &a::ShapeType) -> Option<Word> {
    let token = a::ShapeType::BINDING
        .tokens
        .iter()
        .find(|t| a::ShapeType::from_token(t).as_ref() == Some(shape))?;
    CATALOG
        .text(Language::English, &format!("{PRESET_PREFIX}{token}"))
        .map(|_| Word::Preset(token))
}

#[cfg(test)]
mod tests;
