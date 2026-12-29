//! What a slide's timing gains from the slide's shapes: the effects its text builds play as, and
//! the build list of the shapes its effects target.
//!
//! PowerPoint gives an effect a build group (`grpId`) and lists the group in `p:bldLst`
//! only when the effect's target is built: a shape that has a text body (`p:bldP`, with
//! `animBg` when the shape has a fill, a line or a style of its own) or a graphic frame
//! (`p:bldGraphic`, built as one). A text body is built whatever it holds: runs, a field,
//! a break, an empty run or only an empty paragraph (testing/powerpoint-probes/build-text).
//! A shape without a text body, a picture and a group take neither. The effects on the parts of
//! one shape's text (its background, then its paragraphs in order) are one build, which says
//! whether they start apart or all at once; a change of a fill's or a line's colour is on no
//! build, and one of the text's own colour or size leaves the background out
//! (testing/powerpoint-probes/effect-options). The list runs in shape tree order, each shape's
//! groups in order (testing/powerpoint-probes/effects).

use std::cell::Cell;
use std::collections::BTreeMap;

use typecore_model::schema::a;
use typecore_text::editing::each_char_a_word;
use typecore_text::units::{TextUnit, units};
use typeslides_model::read_part;
use typeslides_model::schema::p;

use crate::Registry;
use crate::library::{
    Listed, ParagraphText, ShapeText, TOGETHER, WAITING, bookmarks_of, divided, started, target,
};
use crate::restructure::LIFTED_COMPONENTS;
use typecore_registry::diagnostic::Problem;
use typecore_registry::node::{Child, Node, Prop, object};
use typecore_registry::write::Writer;

/// The language the deck states for text that states none
/// (`p:defaultTextStyle/a:defPPr/a:defRPr@lang`), read from its `Presentation` node: what
/// decides how the words of such a text are told apart.
pub fn text_language(presentation: &Node) -> Option<&str> {
    let style = presentation.props.get("defaultTextStyle")?;
    let run = ["defPPr", "defRPr", "lang"]
        .iter()
        .try_fold(style, |value, name| match value {
            Prop::Object(o) => o.get(*name),
            _ => None,
        })?;
    match run {
        Prop::String(tag) => Some(tag),
        _ => None,
    }
}

/// The keyed shapes of a slide, inside its groups too, each with its place in the shape tree.
pub(crate) struct Shapes<'a> {
    registry: &'a Registry,
    /// The language of text that states none.
    language: Option<&'a str>,
    /// Whether a text asked for it.
    language_read: Cell<bool>,
    by_key: BTreeMap<&'a str, (usize, &'a Node)>,
}

/// How a shape is built.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Build {
    Text { background: bool },
    Graphic,
}

/// Whether a shape writes a text body: children, which it writes as paragraphs, or a schema
/// text body (`txBody`, as an imported shape states it), whatever its paragraphs hold.
fn has_text(node: &Node) -> bool {
    !node.children.is_empty() || matches!(node.props.get("txBody"), Some(Prop::Object(_)))
}

/// Whether a shape draws a background of its own: a fill, a line or a shape style.
fn has_background(node: &Node) -> bool {
    if ["fill", "line", "style"]
        .iter()
        .any(|k| node.props.contains_key(*k))
    {
        return true;
    }
    match node.props.get("spPr") {
        Some(Prop::Object(sp)) => [
            "solidFill",
            "gradFill",
            "blipFill",
            "pattFill",
            "grpFill",
            "ln",
        ]
        .iter()
        .any(|k| sp.contains_key(*k)),
        _ => false,
    }
}

impl<'a> Shapes<'a> {
    pub(crate) fn of(
        registry: &'a Registry,
        shapes: &'a [Child],
        language: Option<&'a str>,
    ) -> Self {
        let mut out = Shapes {
            registry,
            language,
            language_read: Cell::new(false),
            by_key: BTreeMap::new(),
        };
        let group = registry.component_name("p:CT_GroupShape");
        out.gather(shapes, &group);
        out
    }

    /// Whether what was read of the shapes depends on the language of text that states none.
    pub(crate) fn language_read(&self) -> bool {
        self.language_read.get()
    }

    fn gather(&mut self, shapes: &'a [Child], group: &str) {
        for child in shapes {
            let Child::Node(n) = child else { continue };
            if let Some(key) = &n.key {
                let place = self.by_key.len();
                self.by_key.insert(key, (place, n));
            }
            if n.component == group {
                self.gather(&n.children, group);
            }
        }
    }

    /// How the shape `key` is built, with its place; `None` for one that is not.
    fn build(&self, key: &str) -> Option<(usize, Build)> {
        let (place, node) = self.by_key.get(key)?;
        let frame = self.registry.component_name("p:CT_GraphicalObjectFrame");
        let build = if self.holds_text(node) {
            has_text(node).then(|| Build::Text {
                background: has_background(node),
            })
        } else if node.component == frame || LIFTED_COMPONENTS.contains(&node.component.as_str()) {
            Some(Build::Graphic)
        } else {
            None
        };
        build.map(|build| (*place, build))
    }

    /// Whether `node` is a shape that takes text.
    fn holds_text(&self, node: &Node) -> bool {
        node.component == self.registry.component_name("p:CT_Shape")
    }

    /// The bookmarks of each sound and video, by its key.
    fn media(&self) -> BTreeMap<&'a str, Vec<String>> {
        let picture = self.registry.component_name("p:CT_Picture");
        let pictures = self
            .by_key
            .iter()
            .filter(|(_, (_, n))| n.component == picture);
        pictures
            .filter_map(|(key, (_, picture))| Some((*key, bookmarks_of(picture)?)))
            .collect()
    }

    /// The text of the shape `key` as an effect plays it, read from the shape as it is written;
    /// `None` for what takes no text.
    pub(crate) fn text(&self, key: &str) -> Option<ShapeText> {
        let (_, node) = self.by_key.get(key)?;
        if !self.holds_text(node) {
            return None;
        }
        let mut out = ShapeText {
            background: has_background(node),
            paragraphs: Vec::new(),
        };
        // What the shape cannot write is reported where the slide writes it.
        let written = Writer::new(self.registry, self.registry)
            .part("p:CT_Shape", "p:sp", node, "node")
            .and_then(|xml| read_part::<p::Shape>(xml.as_bytes()).ok());
        if let Some(body) = written.as_ref().and_then(|shape| shape.tx_body.as_deref()) {
            let paragraphs = body.p.iter();
            out.paragraphs = paragraphs
                .map(|paragraph| {
                    paragraph_text(paragraph, || {
                        self.language_read.set(true);
                        self.language
                    })
                })
                .collect();
        }
        Some(out)
    }
}

/// A paragraph as an effect plays it, its text in the `language` asked for where a run states none:
/// a break is white space, and each character in Japanese or Chinese is a word.
fn paragraph_text<'l>(
    paragraph: &'l a::TextParagraph,
    language: impl Fn() -> Option<&'l str>,
) -> ParagraphText {
    let mut text: Vec<char> = Vec::new();
    let mut each_a_word: Vec<bool> = Vec::new();
    let mut formula = false;
    for child in &paragraph.choice {
        let (run, properties) = match child {
            a::TextParagraphChoiceChoice::R(r) => (r.t.as_deref(), r.r_pr.as_deref()),
            a::TextParagraphChoiceChoice::Fld(f) => (f.t.as_deref(), f.r_pr.as_deref()),
            a::TextParagraphChoiceChoice::Br(b) => (Some("\n"), b.r_pr.as_deref()),
            a::TextParagraphChoiceChoice::M(_) => {
                formula = true;
                (None, None)
            }
        };
        let each = properties
            .and_then(|r| r.lang.as_deref())
            .or_else(&language)
            .is_some_and(each_char_a_word);
        text.extend(run.unwrap_or("").chars());
        each_a_word.resize(text.len(), each);
    }
    ParagraphText {
        level: paragraph.p_pr.as_deref().and_then(|p| p.lvl).unwrap_or(0),
        words: units(&text, &each_a_word, TextUnit::Word).len(),
        letters: units(&text, &each_a_word, TextUnit::Letter).len(),
        empty: text.is_empty() && !formula,
    }
}

/// Visits every object under `value`, outer first, in document order.
fn visit(value: &mut Prop, f: &mut impl FnMut(&mut BTreeMap<String, Prop>)) {
    match value {
        Prop::Object(o) => {
            f(o);
            for v in o.values_mut() {
                visit(v, f);
            }
        }
        Prop::List(items) => {
            for v in items {
                visit(v, f);
            }
        }
        _ => {}
    }
}

/// A build of a shape's text by its parts, open for the part after the last one it took.
struct Open {
    /// Its place in the list of entries.
    entry: usize,
    group: f64,
    /// The preset that plays it: its class and number.
    preset: [Option<Prop>; 2],
    /// When its first part starts.
    delay: f64,
    /// The last paragraph it took, `None` after the background.
    last: Option<usize>,
}

/// How the parts of a build start.
enum Parts {
    /// As the effect they are divided from says.
    Stated(Prop),
    /// As the effects stand: how many, and whether every one starts with the first.
    Standing { count: usize, at_once: bool },
}

impl Parts {
    /// The build list's word for it.
    fn written(self) -> Prop {
        match self {
            Parts::Stated(word) => word,
            Parts::Standing { count, at_once } => match at_once && count > 1 {
                true => "allAtOnce".into(),
                false => "p".into(),
            },
        }
    }
}

/// One entry of the build list.
struct Entry {
    /// Its shape's place in the shape tree, then its group.
    order: (usize, usize),
    key: String,
    group: f64,
    build: Build,
    /// The parts of the shape's text it is on, `None` for a build of the shape as one.
    parts: Option<Parts>,
}

/// The effects of `timing` on the shapes `shapes`: divides the text builds of an `Animate` call
/// into the effects they play as, gives each effect its build group and the timing its build
/// list, unless the timing writes its own. Returns why an effect cannot play as it is stated.
pub(crate) fn add_build_list(timing: &mut Node, shapes: &Shapes<'_>) -> Vec<Problem> {
    let mut problems = Vec::new();
    if let Some(down) = timing.props.remove(WAITING) {
        let whole = timing.props.get("tnLst");
        let (nodes, refused) = divided(down, whole, &mut |key| shapes.text(key), &shapes.media());
        timing.props.insert("tnLst".into(), nodes);
        problems = refused;
    }
    if timing.props.contains_key("bldLst") {
        return problems;
    }
    let Some(mut nodes) = timing.props.remove("tnLst") else {
        return problems;
    };
    let mut lister = Lister {
        shapes,
        groups: BTreeMap::new(),
        open: BTreeMap::new(),
        entries: Vec::new(),
    };
    visit(&mut nodes, &mut |ctn| lister.list(ctn));
    timing.props.insert("tnLst".into(), nodes);
    let mut entries = lister.entries;
    entries.sort_by_key(|entry| entry.order);
    if !entries.is_empty() {
        let entries = entries.into_iter().map(Entry::written).collect();
        timing.props.insert("bldLst".into(), build_list(entries));
    }
    problems
}

/// The build list of a timing while its effects are met in the order they play.
struct Lister<'s> {
    shapes: &'s Shapes<'s>,
    /// How many groups each shape has so far.
    groups: BTreeMap<String, usize>,
    /// The build of each shape's text by its parts that the shape's next effect may go on.
    open: BTreeMap<String, Open>,
    entries: Vec<Entry>,
}

impl Lister<'_> {
    /// Lists the effect of the time node `ctn` and gives it its group; anything else is left as
    /// it is.
    fn list(&mut self, ctn: &mut BTreeMap<String, Prop>) {
        let stated = ctn.remove(TOGETHER);
        if !ctn.contains_key("presetClass") || ctn.contains_key("grpId") {
            return;
        }
        let listed = Listed::of(ctn);
        let Some(target) = ctn.get("childTnLst").and_then(target) else {
            return;
        };
        let Some((place, build)) = self.shapes.build(&target.shape) else {
            return;
        };
        if listed == Listed::Not {
            return;
        }
        let preset = ["presetClass", "presetId"].map(|name| ctn.get(name).cloned());
        let (with_previous, delay) = started(ctn);
        let part = target.background || target.paragraphs.is_some();
        if part
            && let Some([first, last]) = target.paragraphs
            && let Some(build) = self.open.get_mut(&target.shape)
            && build.preset == preset
            && build.last.is_none_or(|before| before < first)
        {
            build.last = Some(last);
            ctn.insert("grpId".into(), Prop::Number(build.group));
            if let Some(Parts::Standing { count, at_once }) = self
                .entries
                .get_mut(build.entry)
                .and_then(|e| e.parts.as_mut())
            {
                *count += 1;
                *at_once &= with_previous && delay == build.delay;
            }
            return;
        }
        let n = self.groups.entry(target.shape.clone()).or_default();
        let order = (place, *n);
        let group = *n as f64;
        *n += 1;
        ctn.insert("grpId".into(), Prop::Number(group));
        if part {
            self.open.insert(
                target.shape.clone(),
                Open {
                    entry: self.entries.len(),
                    group,
                    preset,
                    delay,
                    last: target.paragraphs.map(|[_, last]| last),
                },
            );
        } else {
            self.open.remove(&target.shape);
        }
        let build = match build {
            Build::Text { background } => Build::Text {
                background: match part {
                    true => target.background,
                    false => background && listed == Listed::Shape,
                },
            },
            Build::Graphic => Build::Graphic,
        };
        let parts = part.then_some(match stated {
            Some(word) => Parts::Stated(word),
            None => Parts::Standing {
                count: 1,
                at_once: true,
            },
        });
        self.entries.push(Entry {
            order,
            key: target.shape,
            group,
            build,
            parts,
        });
    }
}

impl Entry {
    fn written(self) -> Prop {
        let mut entry = BTreeMap::from([
            ("spid".to_string(), Prop::String(self.key)),
            ("grpId".to_string(), Prop::Number(self.group)),
        ]);
        let kind = match self.build {
            Build::Text { background } => {
                if background {
                    entry.insert("animBg".into(), Prop::Bool(true));
                }
                if let Some(parts) = self.parts {
                    entry.insert("build".into(), parts.written());
                }
                "bldP"
            }
            Build::Graphic => {
                entry.insert("bldAsOne".into(), Prop::Bool(true));
                "bldGraphic"
            }
        };
        object([(kind, Prop::Object(entry))])
    }
}

/// A build list of `entries` (each `{ bldP: ... }` or `{ bldGraphic: ... }`) in the form an
/// import reads one in: a list of one kind under that kind's name, a list of both kinds as
/// choices. Both write the same `p:bldLst`.
fn build_list(entries: Vec<Prop>) -> Prop {
    let kind = |e: &Prop| match e {
        Prop::Object(o) if o.len() == 1 => o.keys().next().cloned(),
        _ => None,
    };
    let first = entries.first().and_then(kind);
    if first.is_some() && entries.iter().all(|e| kind(e) == first) {
        let name = first.unwrap_or_default();
        let values = entries
            .into_iter()
            .filter_map(|e| match e {
                Prop::Object(mut o) => o.remove(&name),
                _ => None,
            })
            .collect();
        return object([(name.as_str(), Prop::List(values))]);
    }
    object([("choice", Prop::List(entries))])
}
