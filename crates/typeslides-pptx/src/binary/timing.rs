//! The animations of a page ([MS-PPT] 2.8), which PowerPoint 2002 keeps in its tag on the page,
//! written as the timing of a slide: a time node becomes the node of the same kind, a behaviour
//! the animation of the same kind.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::record::{Record, kind};
use super::sheet::{Shape, program_tag};
use super::unread::Left;
use super::xml::{Context, Rels, esc};

/// How deep time nodes may stand in one another; those deeper are left out and counted.
const MAX_DEPTH: usize = 64;

/// The element an animation acts on is a sound of the presentation rather than a shape.
const SOUND: u32 = 2;

/// The types of time node ([MS-PPT] 2.13.32).
mod node_type {
    pub const PARALLEL: u32 = 0;
    pub const SEQUENTIAL: u32 = 1;
    pub const BEHAVIOR: u32 = 3;
    pub const MEDIA: u32 = 4;
}

/// A value of a property list or a behaviour ([MS-PPT] 2.8.78).
enum Variant {
    Bool(bool),
    Int(i32),
    Float(f32),
    Text(String),
}

impl Variant {
    fn read(r: &Record<'_>) -> Option<Variant> {
        Some(match r.u8(0)? {
            0 => Variant::Bool(r.u8(1)? != 0),
            1 => Variant::Int(r.i32(1)?),
            2 => Variant::Float(finite(r.u32(1)?)),
            3 => Variant::Text(utf16(r.data.get(1..)?)),
            _ => return None,
        })
    }
}

/// The number `bits` states, 0 when it states none.
fn finite(bits: u32) -> f32 {
    let number = f32::from_bits(bits);
    if number.is_finite() { number } else { 0.0 }
}

/// UTF-16 text up to its terminator.
fn utf16(data: &[u8]) -> String {
    let units: Vec<u16> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .take_while(|u| *u != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

/// The `p:timing` of the page `page`, whose shapes are `shapes`; empty when the page animates
/// nothing. What is left out of it is counted.
pub(crate) fn page_timing(
    page: &Record<'_>,
    shapes: &[Shape],
    cx: &Context<'_>,
    rels: &mut Rels,
) -> String {
    // A page without a timeline may state animations the way older versions do.
    let Some((tag, root)) = program_tag(page, "___PPT10").and_then(|tag| {
        let root = tag.held().find(|r| r.kind == kind::EXT_TIME_NODE)?;
        Some((tag, root))
    }) else {
        for _ in 0..animated(shapes) {
            cx.leave(Left::Animation);
        }
        return String::new();
    };
    let builds = tag.held().find(|r| r.kind == kind::BUILD_LIST);
    Timing::new(shapes, cx, rels)
        .xml(&root, builds.as_ref())
        .unwrap_or_default()
}

/// How many of `shapes` and of those in their groups state an animation the way older versions do.
fn animated(shapes: &[Shape]) -> usize {
    let mut pending: Vec<&Shape> = shapes.iter().collect();
    let mut count = 0;
    while let Some(s) = pending.pop() {
        count += usize::from(s.animated);
        pending.extend(&s.children);
    }
    count
}

/// What a timing is written with.
struct Timing<'a> {
    /// The shapes of the page by their numbers.
    shapes: BTreeMap<u32, &'a Shape>,
    /// Where the paragraphs of a shape's text start, by the shape's number, once one is named.
    starts: BTreeMap<u32, Vec<usize>>,
    cx: &'a Context<'a>,
    rels: &'a mut Rels,
    /// The number the next node gets.
    next: u32,
    /// The bytes the names of sounds took: every node may repeat one.
    named: usize,
}

impl<'a> Timing<'a> {
    fn new(shapes: &'a [Shape], cx: &'a Context<'a>, rels: &'a mut Rels) -> Timing<'a> {
        let mut found = BTreeMap::new();
        let mut pending: Vec<&Shape> = shapes.iter().rev().collect();
        while let Some(s) = pending.pop() {
            found.entry(s.spid).or_insert(s);
            pending.extend(s.children.iter().rev());
        }
        Timing {
            shapes: found,
            starts: BTreeMap::new(),
            cx,
            rels,
            next: 1,
            named: 0,
        }
    }

    fn leave(&self) {
        self.cx.leave(Left::Animation);
    }

    /// The `p:timing` of the root time node `root` and the builds `builds`; none when the node
    /// animates nothing.
    fn xml(&mut self, root: &Record<'_>, builds: Option<&Record<'_>>) -> Option<String> {
        let mut nodes = String::new();
        self.node(&mut nodes, root, 0, None);
        if nodes.is_empty() {
            return None;
        }
        let mut list = String::new();
        for build in builds.into_iter().flat_map(|b| b.children()) {
            self.build(&mut list, &build);
        }
        if !list.is_empty() {
            list = format!("<p:bldLst>{list}</p:bldLst>");
        }
        Some(format!(
            "<p:timing><p:tnLst>{nodes}</p:tnLst>{list}</p:timing>"
        ))
    }
}

/// The records of one time node by what they say of it.
struct Node<'a> {
    kind: u32,
    atom: Record<'a>,
    properties: BTreeMap<u16, Variant>,
    behavior: Option<Record<'a>>,
    target: Option<Record<'a>>,
    iterate: Option<Record<'a>>,
    sequence: Option<Record<'a>>,
    conditions: Vec<Record<'a>>,
    modifiers: Vec<(u32, u32)>,
    under: Vec<Record<'a>>,
    children: Vec<Record<'a>>,
    /// Its place in the order the effects of a page appear in.
    role: Option<&'static str>,
}

impl<'a> Node<'a> {
    fn read(r: &Record<'a>) -> Option<Node<'a>> {
        let atom = r.child(kind::TIME_NODE_ATOM)?;
        let used = atom.u32(28).unwrap_or(0);
        let mut node = Node {
            kind: if used & 1 << 3 != 0 {
                atom.u32(8)?
            } else {
                node_type::PARALLEL
            },
            atom,
            properties: BTreeMap::new(),
            behavior: None,
            target: None,
            iterate: None,
            sequence: None,
            conditions: Vec::new(),
            modifiers: Vec::new(),
            under: Vec::new(),
            children: Vec::new(),
            role: None,
        };
        for child in r.children() {
            match child.kind {
                kind::TIME_PROPERTY_LIST => {
                    for p in child.children() {
                        if let Some(value) = Variant::read(&p) {
                            node.properties.entry(p.instance).or_insert(value);
                        }
                    }
                }
                kind::TIME_ANIMATE_BEHAVIOR..=kind::TIME_COMMAND_BEHAVIOR => {
                    node.behavior.get_or_insert(child);
                }
                kind::TIME_CLIENT_VISUAL_ELEMENT => {
                    node.target.get_or_insert(child);
                }
                kind::TIME_ITERATE_DATA => {
                    node.iterate.get_or_insert(child);
                }
                kind::TIME_SEQUENCE_DATA => {
                    node.sequence.get_or_insert(child);
                }
                kind::TIME_CONDITION => node.conditions.push(child),
                kind::TIME_MODIFIER => {
                    if let (Some(what), Some(value)) = (child.u32(0), child.u32(4)) {
                        node.modifiers.push((what, value));
                    }
                }
                kind::TIME_SUB_EFFECT => node.under.push(child),
                kind::EXT_TIME_NODE => node.children.push(child),
                _ => {}
            }
        }
        Some(node)
    }

    /// The role of a node that states none in one of the role `over`: a step of a sequence, and in
    /// a step the effects that begin with it or after what is before them. PowerPoint 16.114 names
    /// these when it opens a file that does not.
    fn group(&self, over: Option<&str>) -> Option<&'static str> {
        if self.kind != node_type::PARALLEL {
            return None;
        }
        match over? {
            "mainSeq" | "interactiveSeq" => Some("clickPar"),
            "clickPar" => {
                let first = self.children.first().and_then(Node::read);
                let effect = first.and_then(|n| named(&NODE_TYPES, n.int(0x14)));
                Some(if effect == Some("afterEffect") {
                    "afterGroup"
                } else {
                    "withGroup"
                })
            }
            _ => None,
        }
    }

    fn int(&self, property: u16) -> Option<i32> {
        match self.properties.get(&property)? {
            Variant::Int(v) => Some(*v),
            _ => None,
        }
    }

    fn truth(&self, property: u16) -> Option<bool> {
        match self.properties.get(&property)? {
            Variant::Bool(v) => Some(*v),
            _ => None,
        }
    }

    fn text(&self, property: u16) -> Option<&str> {
        match self.properties.get(&property)? {
            Variant::Text(v) => Some(v),
            _ => None,
        }
    }
}

/// A time in milliseconds, of which a negative one has no end.
fn time(ms: i32) -> String {
    if ms < 0 {
        "indefinite".into()
    } else {
        ms.to_string()
    }
}

impl Timing<'_> {
    /// Writes the node `r` that stands in one of the role `over`.
    fn node(&mut self, out: &mut String, r: &Record<'_>, depth: usize, over: Option<&'static str>) {
        if depth >= MAX_DEPTH {
            self.leave();
            return;
        }
        let Some(mut node) = Node::read(r) else {
            return;
        };
        node.role = named(&NODE_TYPES, node.int(0x14)).or_else(|| node.group(over));
        let id = self.next;
        self.next += 1;
        match node.kind {
            node_type::PARALLEL => {
                if let Some(common) = self.common(&node, id, depth) {
                    let _ = write!(out, "<p:par>{common}</p:par>");
                }
            }
            node_type::SEQUENTIAL => {
                let Some(common) = self.common(&node, id, depth) else {
                    return;
                };
                let mut attributes = String::new();
                if let Some(s) = &node.sequence {
                    let used = s.u32(16).unwrap_or(0);
                    let said = |bit: u32, at: usize| {
                        (used & 1 << bit != 0).then(|| s.u32(at).unwrap_or(0) != 0)
                    };
                    if let Some(on) = said(0, 0) {
                        let _ = write!(attributes, " concurrent=\"{}\"", u8::from(on));
                    }
                    if let Some(on) = said(2, 8) {
                        let to = if on { "skipTimed" } else { "none" };
                        let _ = write!(attributes, " prevAc=\"{to}\"");
                    }
                    if let Some(on) = said(1, 4) {
                        let to = if on { "seek" } else { "none" };
                        let _ = write!(attributes, " nextAc=\"{to}\"");
                    }
                }
                let back = self.conditions(&node, condition::PREVIOUS, "prevCondLst");
                let on = self.conditions(&node, condition::NEXT, "nextCondLst");
                let _ = write!(out, "<p:seq{attributes}>{common}{back}{on}</p:seq>");
            }
            node_type::BEHAVIOR => {
                if let Some(behavior) = node.behavior {
                    self.behavior(out, &node, &behavior, id, depth);
                }
            }
            node_type::MEDIA => self.media(out, &node, id, depth),
            _ => self.leave(),
        }
    }

    /// The `p:cTn` of `node`; none when it stood over other nodes and none of them is left.
    fn common(&mut self, node: &Node<'_>, id: u32, depth: usize) -> Option<String> {
        let mut children = String::new();
        for child in &node.children {
            self.node(&mut children, child, depth + 1, node.role);
        }
        if children.is_empty() && matches!(node.kind, node_type::PARALLEL | node_type::SEQUENTIAL) {
            return None;
        }
        let mut under = String::new();
        for child in &node.under {
            self.node(&mut under, child, depth + 1, None);
        }
        let mut out = String::new();
        out.push_str(&self.conditions(node, condition::BEGIN, "stCondLst"));
        out.push_str(&self.conditions(node, condition::END, "endCondLst"));
        if let Some(sync) = (node.conditions.iter()).find(|c| c.instance == condition::END_SYNC)
            && let Some(c) = self.condition(sync, "endSync")
        {
            out.push_str(&c);
        }
        if let Some(it) = &node.iterate {
            out.push_str(&iterate(it));
        }
        if !children.is_empty() {
            let _ = write!(out, "<p:childTnLst>{children}</p:childTnLst>");
        }
        if !under.is_empty() {
            let _ = write!(out, "<p:subTnLst>{under}</p:subTnLst>");
        }
        let attributes = attributes(node);
        Some(if out.is_empty() {
            format!("<p:cTn id=\"{id}\"{attributes}/>")
        } else {
            format!("<p:cTn id=\"{id}\"{attributes}>{out}</p:cTn>")
        })
    }
}

/// The kinds of the conditions of a node, by the instance of their record in the files of
/// PowerPoint: one less than [MS-PPT] 2.13.6 gives.
mod condition {
    pub const BEGIN: u16 = 1;
    pub const END: u16 = 2;
    pub const NEXT: u16 = 3;
    pub const PREVIOUS: u16 = 4;
    pub const END_SYNC: u16 = 5;
}

/// The preset class, the node type and the events by the numbers the file states.
const CLASSES: [&str; 6] = ["entr", "exit", "emph", "path", "verb", "mediacall"];
const NODE_TYPES: [&str; 9] = [
    "clickEffect",
    "withEffect",
    "afterEffect",
    "mainSeq",
    "interactiveSeq",
    "clickPar",
    "withGroup",
    "afterGroup",
    "tmRoot",
];
const EVENTS: [&str; 11] = [
    "onBegin",
    "onEnd",
    "begin",
    "end",
    "onClick",
    "onDblClick",
    "onMouseOver",
    "onMouseOut",
    "onNext",
    "onPrev",
    "onStopAudio",
];

/// The word a one-based number names.
fn named(words: &[&'static str], number: Option<i32>) -> Option<&'static str> {
    words
        .get(usize::try_from(number?).ok()?.checked_sub(1)?)
        .copied()
}

/// The attributes of the `p:cTn` of `node`, without its identifier.
fn attributes(node: &Node<'_>) -> String {
    let mut out = String::new();
    let mut say = |name: &str, value: &str| {
        let _ = write!(out, " {name}=\"{}\"", esc(value));
    };
    // 0x9 the effect, 0xB its class, 0xA its direction.
    if let Some(id) = node.int(0x9) {
        say("presetID", &id.to_string());
    }
    if let Some(class) = named(&CLASSES, node.int(0xB)) {
        say("presetClass", class);
    }
    if let Some(direction) = node.int(0xA) {
        say("presetSubtype", &direction.to_string());
    }
    let atom = &node.atom;
    let used = atom.u32(28).unwrap_or(0);
    if used & 1 << 4 != 0
        && let Some(ms) = atom.i32(24)
    {
        say("dur", &time(ms));
    }
    for (what, value) in &node.modifiers {
        let number = f32::from_bits(*value);
        let thousandths = || {
            if number >= f32::MAX {
                "indefinite".to_string()
            } else {
                scaled(number, 1000.0)
            }
        };
        match what {
            0 => say("repeatCount", &thousandths()),
            1 => say("repeatDur", &thousandths()),
            2 => say("spd", &percent(number)),
            3 => say("accel", &percent(number)),
            4 => say("decel", &percent(number)),
            5 if *value != 0 => say("autoRev", "1"),
            _ => {}
        }
    }
    if used & 1 << 1 != 0 {
        match atom.u32(4) {
            Some(1) => say("restart", "always"),
            Some(2) => say("restart", "whenNotActive"),
            Some(3) => say("restart", "never"),
            _ => {}
        }
    }
    if used & 1 != 0 {
        match atom.u32(12) {
            Some(1) => say("fill", "remove"),
            Some(2) => say("fill", "freeze"),
            Some(3) => say("fill", "hold"),
            Some(4) => say("fill", "transition"),
            _ => {}
        }
    }
    if let Some(filter) = node.text(0x10) {
        say("tmFilter", filter);
    }
    if let Some(filter) = node.text(0x11) {
        say("evtFilter", filter);
    }
    if node.int(0x2) == Some(1) {
        say("display", "0");
    }
    match node.int(0x5) {
        Some(0) => say("masterRel", "sameClick"),
        Some(1) => say("masterRel", "lastClick"),
        Some(2) => say("masterRel", "nextClick"),
        _ => {}
    }
    if let Some(group) = node.int(0x13) {
        say("grpId", &group.to_string());
    }
    if let Some(on) = node.truth(0xD) {
        say("afterEffect", if on { "1" } else { "0" });
    }
    if let Some(role) = node.role {
        say("nodeType", role);
    }
    if node.truth(0x15) == Some(true) {
        say("nodePh", "1");
    }
    out
}

/// `number` times `by` as the whole number an attribute holds.
fn scaled(number: f32, by: f64) -> String {
    let whole = (f64::from(number) * by).round() as i32;
    whole.to_string()
}

/// A share of one as the thousandths of a percent a percentage is written in.
fn percent(share: f32) -> String {
    scaled(share, 100_000.0)
}

/// A number with no more digits than it needs.
fn number(v: f32) -> String {
    format!("{v}")
}

fn iterate(r: &Record<'_>) -> String {
    let used = r.u32(16).unwrap_or(0);
    let ty = match r.u32(4).filter(|_| used & 2 != 0) {
        Some(1) => "wd",
        Some(2) => "lt",
        _ => "el",
    };
    let back = if used & 1 != 0 && r.u32(8) == Some(0) {
        " backwards=\"1\""
    } else {
        ""
    };
    // In seconds, or in percent of the time the effect takes.
    let interval = r.u32(0).filter(|_| used & 4 != 0).map_or(0.0, finite);
    let interval = scaled(interval.max(0.0), 1000.0);
    let step = if used & 8 != 0 && r.u32(12) == Some(1) {
        format!("<p:tmPct val=\"{interval}\"/>")
    } else {
        format!("<p:tmAbs val=\"{interval}\"/>")
    };
    format!("<p:iterate type=\"{ty}\"{back}>{step}</p:iterate>")
}

impl Timing<'_> {
    /// The conditions of `node` of the kind `instance` as the list `tag`.
    fn conditions(&mut self, node: &Node<'_>, instance: u16, tag: &str) -> String {
        let list: String = node
            .conditions
            .iter()
            .filter(|c| c.instance == instance)
            .filter_map(|c| self.condition(c, "cond"))
            .collect();
        if list.is_empty() {
            return list;
        }
        format!("<p:{tag}>{list}</p:{tag}>")
    }

    fn condition(&mut self, r: &Record<'_>, tag: &str) -> Option<String> {
        let atom = r.child(kind::TIME_CONDITION_ATOM)?;
        let event = named(&EVENTS, atom.i32(4))
            .map(|e| format!(" evt=\"{e}\""))
            .unwrap_or_default();
        let inner = match atom.u32(0)? {
            1 => {
                let target = self.target(&r.child(kind::TIME_CLIENT_VISUAL_ELEMENT)?)?;
                format!("<p:tgtEl>{target}</p:tgtEl>")
            }
            2 => format!("<p:tn val=\"{}\"/>", atom.u32(8)?),
            3 => {
                let which = match atom.u32(8)? {
                    0 => "first",
                    1 => "last",
                    _ => "all",
                };
                format!("<p:rtn val=\"{which}\"/>")
            }
            _ => String::new(),
        };
        let delay = time(atom.i32(12)?);
        Some(if inner.is_empty() {
            format!("<p:{tag}{event} delay=\"{delay}\"/>")
        } else {
            format!("<p:{tag}{event} delay=\"{delay}\">{inner}</p:{tag}>")
        })
    }

    /// What the element `r` names; none when it names a shape the page does not hold or a sound the
    /// presentation does not.
    fn target(&mut self, r: &Record<'_>) -> Option<String> {
        if r.child(kind::VISUAL_PAGE_ATOM).is_some() {
            return Some("<p:sldTgt/>".into());
        }
        let atom = r.child(kind::VISUAL_SHAPE_ATOM)?;
        let (ty, element, shape) = (atom.u32(0)?, atom.u32(4)?, atom.u32(8)?);
        if element == SOUND {
            let named = self.cx.sounds.attributes(shape, self.rels)?;
            self.named += named.len();
            if self.cx.over(self.named) {
                return None;
            }
            return Some(format!("<p:sndTgt {named}/>"));
        }
        let shape = *self.shapes.get(&shape)?;
        let (from, to) = (atom.i32(12)?, atom.i32(16)?);
        let inner = match ty {
            2 => self.text_range(shape, from, to)?,
            5 => {
                let ty = match from {
                    0 => "gridLegend",
                    1 => "series",
                    2 => "category",
                    3 => "ptInSeries",
                    4 => "ptInCategory",
                    _ => return None,
                };
                format!("<p:oleChartEl type=\"{ty}\" lvl=\"{}\"/>", to.max(0))
            }
            6 => "<p:bg/>".into(),
            8 => "<p:txEl/>".into(),
            _ => String::new(),
        };
        let spid = shape.spid;
        Some(if inner.is_empty() {
            format!("<p:spTgt spid=\"{spid}\"/>")
        } else {
            format!("<p:spTgt spid=\"{spid}\">{inner}</p:spTgt>")
        })
    }

    /// The paragraphs of the text of `shape` between two characters, or the characters themselves
    /// when the range begins or ends within a paragraph.
    fn text_range(&mut self, shape: &Shape, from: i32, to: i32) -> Option<String> {
        let text = shape.text.as_ref()?;
        let (from, to) = (usize::try_from(from).ok()?, usize::try_from(to).ok()?);
        let starts = self.starts.entry(shape.spid).or_insert_with(|| {
            let after_marks = text
                .chars
                .iter()
                .enumerate()
                .filter(|(_, c)| **c == 0x0D)
                .map(|(i, _)| i + 1);
            [0].into_iter().chain(after_marks).collect()
        });
        let first = starts.binary_search(&from).ok();
        let last = match starts.binary_search(&to) {
            Ok(next) => next.checked_sub(1),
            Err(_) if to >= text.chars.len() => starts.len().checked_sub(1),
            Err(_) => None,
        };
        Some(match (first, last) {
            (Some(first), Some(last)) if first <= last => {
                format!("<p:txEl><p:pRg st=\"{first}\" end=\"{last}\"/></p:txEl>")
            }
            _ => format!("<p:txEl><p:charRg st=\"{from}\" end=\"{to}\"/></p:txEl>"),
        })
    }
}

/// How the parts of a diagram appear, by the number of the way ([MS-PPT] 2.13.7), the first of
/// which is what a build that states none does.
const DIAGRAM_BUILDS: [&str; 17] = [
    "whole",
    "depthByNode",
    "depthByBranch",
    "breadthByNode",
    "breadthByLvl",
    "cw",
    "cwIn",
    "cwOut",
    "ccw",
    "ccwIn",
    "ccwOut",
    "inByRing",
    "outByRing",
    "up",
    "down",
    "allAtOnce",
    "cust",
];

/// The names of a colour scheme's places in the order the file counts them.
const SCHEME: [&str; 8] = [
    "bg1", "tx1", "bg2", "tx2", "accent1", "accent2", "hlink", "folHlink",
];

impl Timing<'_> {
    /// Writes the behaviour `r` of `node` as the animation of its kind.
    fn behavior(
        &mut self,
        out: &mut String,
        node: &Node<'_>,
        r: &Record<'_>,
        id: u32,
        depth: usize,
    ) {
        let written = self.common(node, id, depth).and_then(|common| {
            let shared = r.child(kind::TIME_BEHAVIOR)?;
            let bhvr = self.shared(&shared, &common)?;
            self.animation(r, &shared, &bhvr)
        });
        match written {
            Some(animation) => out.push_str(&animation),
            None => self.leave(),
        }
    }

    /// The `p:cBhvr` every animation begins with.
    fn shared(&mut self, r: &Record<'_>, common: &str) -> Option<String> {
        let target = self.target(&r.child(kind::TIME_CLIENT_VISUAL_ELEMENT)?)?;
        let atom = r.child(kind::TIME_BEHAVIOR_ATOM)?;
        let used = atom.u32(0).unwrap_or(0);
        let mut attributes = String::new();
        if used & 1 != 0 {
            let how = if atom.u32(4) == Some(1) {
                "sum"
            } else {
                "base"
            };
            let _ = write!(attributes, " additive=\"{how}\"");
        }
        // What a repeated animation reached is where its next round begins.
        if atom.u32(8) == Some(1) {
            attributes.push_str(" accumulate=\"always\"");
        }
        let properties = behavior_properties(r);
        if let Some(Variant::Text(context)) = properties.get(&2) {
            let _ = write!(attributes, " rctx=\"{}\"", esc(context));
        }
        if let Some(Variant::Int(1)) = properties.get(&6) {
            attributes.push_str(" override=\"childStyle\"");
        }
        let names: String = behavior_names(r)
            .iter()
            .filter(|_| used & 4 != 0)
            .map(|name| format!("<p:attrName>{}</p:attrName>", esc(name)))
            .collect();
        let names = if names.is_empty() {
            names
        } else {
            format!("<p:attrNameLst>{names}</p:attrNameLst>")
        };
        Some(format!(
            "<p:cBhvr{attributes}>{common}<p:tgtEl>{target}</p:tgtEl>{names}</p:cBhvr>"
        ))
    }

    fn animation(&self, r: &Record<'_>, shared: &Record<'_>, bhvr: &str) -> Option<String> {
        let atom = r.children().next()?;
        let said = |instance: u16| {
            r.children()
                .filter(|c| c.kind == kind::TIME_VARIANT && c.instance == instance)
                .find_map(|c| Variant::read(&c))
        };
        let text = |instance: u16| match said(instance)? {
            Variant::Text(t) => Some(t),
            _ => None,
        };
        let properties = behavior_properties(shared);
        let float = |at: usize| atom.u32(at).map_or(0.0, finite);
        Some(match r.kind {
            kind::TIME_ANIMATE_BEHAVIOR => {
                let used = atom.u32(4)?;
                let mut attributes = String::new();
                for (bit, instance, name) in [(0, 1, "by"), (1, 2, "from"), (2, 3, "to")] {
                    if used & 1 << bit != 0
                        && let Some(value) = text(instance)
                    {
                        let _ = write!(attributes, " {name}=\"{}\"", esc(&value));
                    }
                }
                if used & 1 << 3 != 0 {
                    let mode = match atom.u32(0)? {
                        0 => "discrete",
                        2 => "fmla",
                        _ => "lin",
                    };
                    let _ = write!(attributes, " calcmode=\"{mode}\"");
                }
                if used & 1 << 5 != 0 {
                    let _ = write!(attributes, " valueType=\"{}\"", value_type(atom.u32(8)?));
                }
                let points = r
                    .child(kind::TIME_ANIMATION_VALUE_LIST)
                    .filter(|_| used & 1 << 4 != 0)
                    .map(|list| key_points(&list, animates_color(shared)))
                    .unwrap_or_default();
                format!("<p:anim{attributes}>{bhvr}{points}</p:anim>")
            }
            kind::TIME_COLOR_BEHAVIOR => {
                let used = atom.u32(0)?;
                let mut attributes = String::new();
                // PowerPoint 16.114 reads both as they stand, whatever the atom says of their use.
                if let Some(Variant::Int(space)) = properties.get(&4) {
                    let space = if *space == 1 { "hsl" } else { "rgb" };
                    let _ = write!(attributes, " clrSpc=\"{space}\"");
                }
                if let Some(Variant::Int(way)) = properties.get(&5) {
                    let way = if *way == 1 { "ccw" } else { "cw" };
                    let _ = write!(attributes, " dir=\"{way}\"");
                }
                let by = (used & 1 != 0).then(|| color_offset(&atom, 4)).flatten();
                let from = (used & 2 != 0).then(|| color(&atom, 20)).flatten();
                let to = (used & 4 != 0).then(|| color(&atom, 36)).flatten();
                let put = |tag: &str, c: Option<String>| {
                    c.map(|c| format!("<p:{tag}>{c}</p:{tag}>"))
                        .unwrap_or_default()
                };
                format!(
                    "<p:animClr{attributes}>{bhvr}{}{}{}</p:animClr>",
                    put("by", by),
                    put("from", from),
                    put("to", to)
                )
            }
            kind::TIME_EFFECT_BEHAVIOR => {
                let used = atom.u32(0)?;
                let mut attributes = String::new();
                if used & 1 != 0 {
                    let way = if atom.u32(4)? == 1 { "out" } else { "in" };
                    let _ = write!(attributes, " transition=\"{way}\"");
                }
                if used & 2 != 0
                    && let Some(filter) = text(1)
                {
                    let _ = write!(attributes, " filter=\"{}\"", esc(&filter));
                }
                // What the filter is told beside its name.
                if let Some(Variant::Text(told)) = properties.get(&1) {
                    let _ = write!(attributes, " prLst=\"{}\"", esc(told));
                }
                let progress = match said(2) {
                    Some(Variant::Float(v)) if used & 4 != 0 => {
                        format!("<p:progress><p:fltVal val=\"{}\"/></p:progress>", number(v))
                    }
                    _ => String::new(),
                };
                format!("<p:animEffect{attributes}>{bhvr}{progress}</p:animEffect>")
            }
            kind::TIME_MOTION_BEHAVIOR => {
                let used = atom.u32(0)?;
                let mut attributes = String::new();
                if used & 1 << 3 != 0 {
                    let origin = if atom.u32(28)? == 2 {
                        "layout"
                    } else {
                        "parent"
                    };
                    let _ = write!(attributes, " origin=\"{origin}\"");
                }
                if used & 1 << 4 != 0
                    && let Some(path) = text(1)
                {
                    let _ = write!(attributes, " path=\"{}\"", esc(&path));
                }
                if let Some(Variant::Bool(relative)) = properties.get(&3) {
                    let mode = if *relative { "relative" } else { "fixed" };
                    let _ = write!(attributes, " pathEditMode=\"{mode}\"");
                }
                let mut centre = String::new();
                if used & 1 << 6 != 0 {
                    if let Some(Variant::Float(angle)) = properties.get(&7) {
                        let _ = write!(attributes, " rAng=\"{:.0}\"", f64::from(*angle) * 60_000.0);
                    }
                    if let (Some(Variant::Float(x)), Some(Variant::Float(y))) =
                        (properties.get(&8), properties.get(&9))
                    {
                        centre = format!("<p:rCtr x=\"{}\" y=\"{}\"/>", percent(*x), percent(*y));
                    }
                }
                if used & 1 << 7 != 0
                    && let Some(Variant::Text(points)) = properties.get(&0xA)
                {
                    let _ = write!(attributes, " ptsTypes=\"{}\"", esc(points));
                }
                let put = |bit: u32, tag: &str, at: usize| {
                    if used & 1 << bit == 0 {
                        return String::new();
                    }
                    // In percent of the slide.
                    let share = |at: usize| scaled(float(at), 1000.0);
                    format!("<p:{tag} x=\"{}\" y=\"{}\"/>", share(at), share(at + 4))
                };
                format!(
                    "<p:animMotion{attributes}>{bhvr}{}{}{}{centre}</p:animMotion>",
                    put(0, "by", 4),
                    put(1, "from", 12),
                    put(2, "to", 20)
                )
            }
            kind::TIME_ROTATION_BEHAVIOR => {
                let used = atom.u32(0)?;
                let mut attributes = String::new();
                for (bit, at, name) in [(0, 4, "by"), (1, 8, "from"), (2, 12, "to")] {
                    if used & 1 << bit != 0 {
                        let turn = scaled(float(at), 60_000.0);
                        let _ = write!(attributes, " {name}=\"{turn}\"");
                    }
                }
                format!("<p:animRot{attributes}>{bhvr}</p:animRot>")
            }
            kind::TIME_SCALE_BEHAVIOR => {
                let used = atom.u32(0)?;
                let zoom = if used & 1 << 3 != 0 {
                    format!(" zoomContents=\"{}\"", atom.u8(28)?.min(1))
                } else {
                    String::new()
                };
                let put = |bit: u32, tag: &str, at: usize| {
                    if used & 1 << bit == 0 {
                        return String::new();
                    }
                    let share = |at: usize| scaled(float(at), 1000.0);
                    format!("<p:{tag} x=\"{}\" y=\"{}\"/>", share(at), share(at + 4))
                };
                format!(
                    "<p:animScale{zoom}>{bhvr}{}{}{}</p:animScale>",
                    put(0, "by", 4),
                    put(1, "from", 12),
                    put(2, "to", 20)
                )
            }
            kind::TIME_SET_BEHAVIOR => {
                let to = text(1).filter(|_| atom.u32(0).is_some_and(|used| used & 1 != 0));
                let to = to
                    .map(|v| format!("<p:to>{}</p:to>", said_value(&v, animates_color(shared))))
                    .unwrap_or_default();
                format!("<p:set>{bhvr}{to}</p:set>")
            }
            kind::TIME_COMMAND_BEHAVIOR => {
                let used = atom.u32(0)?;
                let ty = match atom.u32(4).filter(|_| used & 1 != 0) {
                    Some(0) => "evt",
                    Some(2) => "verb",
                    _ => "call",
                };
                let command = text(1)
                    .filter(|_| used & 2 != 0)
                    .map(|c| format!(" cmd=\"{}\"", esc(&c)))
                    .unwrap_or_default();
                format!("<p:cmd type=\"{ty}\"{command}>{bhvr}</p:cmd>")
            }
            _ => return None,
        })
    }
}

fn value_type(ty: u32) -> &'static str {
    match ty {
        0 => "str",
        2 => "clr",
        _ => "num",
    }
}

/// The attributes a behaviour animates, from its common part.
fn behavior_names(shared: &Record<'_>) -> Vec<String> {
    shared
        .child(kind::TIME_STRING_LIST)
        .into_iter()
        .flat_map(|list| list.children())
        .filter_map(|name| match Variant::read(&name)? {
            Variant::Text(name) => Some(name),
            _ => None,
        })
        .collect()
}

/// Whether the behaviour of the common part `shared` animates a colour.
fn animates_color(shared: &Record<'_>) -> bool {
    behavior_names(shared)
        .first()
        .is_some_and(|name| name.to_ascii_lowercase().ends_with("color"))
}

/// The value the text `value` states: a colour when it is one of an attribute that takes one.
fn said_value(value: &str, colored: bool) -> String {
    match said_color(value).filter(|_| colored) {
        Some(color) => format!("<p:clrVal>{color}</p:clrVal>"),
        None => format!("<p:strVal val=\"{}\"/>", esc(value)),
    }
}

/// The colour the text `value` states: `#ed7d31`, or `#ed7d31 [5]` for the sixth of the scheme.
fn said_color(value: &str) -> Option<String> {
    let (rgb, place) = match value.strip_prefix('#')?.split_once(' ') {
        Some((rgb, place)) => (rgb, Some(place.strip_prefix('[')?.strip_suffix(']')?)),
        None => (value.strip_prefix('#')?, None),
    };
    if rgb.len() != 6 || !rgb.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(match place {
        Some(place) => {
            let name = SCHEME.get(place.parse::<usize>().ok()?)?;
            format!("<a:schemeClr val=\"{name}\"/>")
        }
        None => format!("<a:srgbClr val=\"{}\"/>", rgb.to_ascii_uppercase()),
    })
}

/// The property list of a behaviour's common part.
fn behavior_properties(shared: &Record<'_>) -> BTreeMap<u16, Variant> {
    shared
        .child(kind::TIME_PROPERTY_LIST)
        .into_iter()
        .flat_map(|list| list.children())
        .filter_map(|p| Some((p.instance, Variant::read(&p)?)))
        .collect()
}

/// The values a property takes on the way, each at its share of the time.
fn key_points(list: &Record<'_>, colored: bool) -> String {
    let mut out = String::new();
    let mut points: Vec<(i32, Option<Variant>, Option<String>)> = Vec::new();
    for r in list.children() {
        match (r.kind, points.last_mut()) {
            (kind::TIME_ANIMATION_VALUE_ATOM, _) => {
                points.push((r.i32(0).unwrap_or(0), None, None));
            }
            (kind::TIME_VARIANT, Some(point)) => match (r.instance, Variant::read(&r)) {
                (0, value) => point.1 = value,
                (_, Some(Variant::Text(formula))) => point.2 = Some(formula),
                _ => {}
            },
            _ => {}
        }
    }
    let steps = i32::try_from(points.len().saturating_sub(1))
        .unwrap_or(i32::MAX)
        .max(1);
    for (i, (time, value, formula)) in points.into_iter().enumerate() {
        // -1000 spreads the points evenly.
        let time = if time == -1000 {
            i32::try_from(i).unwrap_or(steps).saturating_mul(1000) / steps
        } else {
            time
        };
        let formula = formula
            .filter(|f| !f.is_empty())
            .map(|f| format!(" fmla=\"{}\"", esc(&f)))
            .unwrap_or_default();
        let value = match value {
            Some(Variant::Bool(v)) => format!("<p:boolVal val=\"{}\"/>", u8::from(v)),
            Some(Variant::Int(v)) => format!("<p:intVal val=\"{v}\"/>"),
            Some(Variant::Float(v)) => format!("<p:fltVal val=\"{}\"/>", number(v)),
            Some(Variant::Text(v)) => said_value(&v, colored),
            None => String::new(),
        };
        let value = if value.is_empty() {
            value
        } else {
            format!("<p:val>{value}</p:val>")
        };
        let _ = write!(
            out,
            "<p:tav tm=\"{}\"{formula}>{value}</p:tav>",
            time.clamp(0, 1000) * 100
        );
    }
    if out.is_empty() {
        return out;
    }
    format!("<p:tavLst>{out}</p:tavLst>")
}

/// The colour `r` states at `at`.
fn color(r: &Record<'_>, at: usize) -> Option<String> {
    let [model, a, b, c] = [0, 4, 8, 12].map(|o| r.u32(at + o));
    match model? {
        0 => {
            let part = |v: Option<u32>| Some(v?.min(255));
            Some(format!(
                "<a:srgbClr val=\"{:02X}{:02X}{:02X}\"/>",
                part(a)?,
                part(b)?,
                part(c)?
            ))
        }
        2 => {
            let name = SCHEME.get(usize::try_from(a?).ok()?)?;
            Some(format!("<a:schemeClr val=\"{name}\"/>"))
        }
        _ => None,
    }
}

/// The step of a colour `r` states at `at`.
fn color_offset(r: &Record<'_>, at: usize) -> Option<String> {
    let [a, b, c] = [4, 8, 12].map(|o| r.i32(at + o));
    let part = |v: Option<i32>, whole: f64| {
        Some((f64::from(v?.clamp(-255, 255)) * whole / 255.0).round() as i64)
    };
    let share = |v: Option<i32>| part(v, 100_000.0);
    match r.u32(at)? {
        0 => Some(format!(
            "<p:rgb r=\"{}\" g=\"{}\" b=\"{}\"/>",
            share(a)?,
            share(b)?,
            share(c)?
        )),
        1 => Some(format!(
            "<p:hsl h=\"{}\" s=\"{}\" l=\"{}\"/>",
            part(a, 21_600_000.0)?,
            share(b)?,
            share(c)?
        )),
        _ => None,
    }
}

impl Timing<'_> {
    /// Writes a media node: the sound or the film of a shape, or a sound of the page's own.
    fn media(&mut self, out: &mut String, node: &Node<'_>, id: u32, depth: usize) {
        let written = node.target.and_then(|target| {
            let shape = target.child(kind::VISUAL_SHAPE_ATOM)?;
            let tag = if shape.u32(0) == Some(4) { "video" } else { "audio" };
            let target = self.target(&target)?;
            let common = self.common(node, id, depth)?;
            let mut attributes = String::new();
            if let Some(Variant::Float(volume)) = node.properties.get(&0x16) {
                let _ = write!(attributes, " vol=\"{}\"", percent(*volume));
            }
            if node.truth(0x17) == Some(true) {
                attributes.push_str(" mute=\"1\"");
            }
            if let Some(slides) = node.int(0xF) {
                let _ = write!(attributes, " numSld=\"{}\"", slides.max(0));
            }
            if node.truth(0x12) == Some(true) {
                attributes.push_str(" showWhenStopped=\"0\"");
            }
            let full = if tag == "video" && node.truth(0x1A) == Some(true) {
                " fullScrn=\"1\""
            } else {
                ""
            };
            Some(format!(
                "<p:{tag}{full}><p:cMediaNode{attributes}>{common}<p:tgtEl>{target}</p:tgtEl></p:cMediaNode></p:{tag}>"
            ))
        });
        match written {
            Some(media) => out.push_str(&media),
            None => self.leave(),
        }
    }

    /// Writes the build `r`: how the paragraphs, the chart or the diagram of a shape appear.
    fn build(&self, out: &mut String, r: &Record<'_>) {
        let mut atoms = r.children();
        let (Some(build), Some(how)) = (atoms.next(), atoms.next()) else {
            return;
        };
        let Some(shape) = build.u32(8).and_then(|id| self.shapes.get(&id)) else {
            return;
        };
        let mut attributes = format!(
            " spid=\"{}\" grpId=\"{}\"",
            shape.spid,
            build.u32(4).unwrap_or(0)
        );
        if build.u8(13) == Some(1) {
            attributes.push_str(" uiExpand=\"1\"");
        }
        match r.kind {
            kind::PARA_BUILD => {
                let way = match how.u32(0) {
                    Some(1) => " build=\"p\"",
                    Some(2) => " build=\"cust\"",
                    _ => "",
                };
                attributes.push_str(way);
                if let Some(level) = how.u32(4).filter(|n| *n > 1 && how.u32(0) == Some(1)) {
                    let _ = write!(attributes, " bldLvl=\"{level}\"");
                }
                if how.u8(8) == Some(1) {
                    attributes.push_str(" animBg=\"1\"");
                }
                if how.u8(9) == Some(1) {
                    attributes.push_str(" rev=\"1\"");
                }
                if how.u8(11) == Some(1) {
                    let _ = write!(attributes, " advAuto=\"{}\"", how.u32(12).unwrap_or(0));
                }
                let _ = write!(out, "<p:bldP{attributes}/>");
            }
            kind::CHART_BUILD => {
                let way = match how.u32(0) {
                    Some(1) => " bld=\"series\"",
                    Some(2) => " bld=\"category\"",
                    Some(3) => " bld=\"seriesEl\"",
                    Some(4) => " bld=\"categoryEl\"",
                    _ => "",
                };
                let still = if how.u8(4) == Some(0) {
                    " animBg=\"0\""
                } else {
                    ""
                };
                let _ = write!(out, "<p:bldOleChart{attributes}{way}{still}/>");
            }
            kind::DIAGRAM_BUILD => {
                let way = (how.u32(0))
                    .and_then(|way| DIAGRAM_BUILDS.get(usize::try_from(way).ok()?))
                    .map(|way| format!(" bld=\"{way}\""))
                    .unwrap_or_default();
                let _ = write!(out, "<p:bldDgm{attributes}{way}/>");
            }
            _ => self.leave(),
        }
    }
}

#[cfg(test)]
mod tests;
