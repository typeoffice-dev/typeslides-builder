//! A part's XML without the references that name nothing, and without the elements that are
//! nothing without them.
//!
//! The schema says which elements those are: one it requires the reference of, and one it requires
//! an element of that goes. So a chart takes the graphic frame it is shown in along, and a sound
//! the time node that plays it. An element left without anything it held goes too, unless it says
//! something itself or the element around it has to hold one, and a few are named here
//! ([`CARRIERS`]) that the schema lets stand empty and that do nothing then.

use std::borrow::Cow;
use std::collections::HashSet;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use typecore_ooxml::{FieldBinding, FieldKind, TypeBinding, attribute_value};
use typeslides_model::schema::PRESENTATION_EXTENSIONS;

use super::super::reading::Reference;

/// What becomes of a reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Verdict {
    /// It stays as written.
    Stays,
    /// The attribute goes; what it names, where a line is to tell it.
    Goes(Option<String>),
    /// The element goes, for what the reference names.
    Takes(String),
}

/// What stays of a part.
#[derive(Debug, Default)]
pub(super) struct Kept {
    pub(super) xml: String,
    /// One line for each element that went, by the name of the innermost one that has a name, and
    /// for each attribute told of.
    pub(super) lines: Vec<String>,
    /// The references that went alone, out of elements that stay, as written.
    pub(super) alone: Vec<String>,
    /// The numbers of the shapes that stay without their sound or video.
    pub(super) silent: Vec<String>,
}

/// The fields of an element without which it does nothing, though the schema lets it stand: the
/// shapes of a group, what a time node plays, the files of a font.
const CARRIERS: &[(&str, &[&str])] = &[
    ("p:grpSp", &["choice"]),
    ("p:cTn", &["child_tn_lst"]),
    (
        "p:embeddedFont",
        &["regular", "bold", "italic", "bold_italic"],
    ),
];

/// The elements that give a shape the file it plays.
const FILES: [&str; 4] = [
    "a:audioFile",
    "a:videoFile",
    "a:wavAudioFile",
    "a:quickTimeFile",
];

/// The element that names the same file beside one of [`FILES`], for applications that embed it.
pub(super) const MEDIA: &str = "p14:media";

/// The most characters of a name a line shows.
const NAMED: usize = 40;

/// `text` as a line shows it.
pub(super) fn shown(text: &str) -> String {
    text.chars().take(NAMED).collect()
}

/// `xml`, whose root element is of `root`'s type, without what `judge` says goes of its
/// `references` and without what is nothing then. `judge` is told whether the schema requires the
/// reference. `None` for XML that does not parse.
pub(super) fn cut(
    xml: &str,
    root: TypeBinding,
    references: &[Reference<'_>],
    judge: &dyn Fn(&Reference<'_>, bool) -> Verdict,
) -> Option<Kept> {
    let mut walk = Walk {
        xml,
        root,
        references,
        judge,
        next: 0,
        stack: Vec::new(),
        cuts: Vec::new(),
        lines: Vec::new(),
        silent: Vec::new(),
    };
    let mut reader = Reader::from_str(xml);
    loop {
        let start = usize::try_from(reader.buffer_position()).ok()?;
        let event = reader.read_event().ok()?;
        let end = usize::try_from(reader.buffer_position()).ok()?;
        match event {
            Event::Start(tag) => walk.open(&tag, start, end),
            Event::Empty(tag) => {
                walk.open(&tag, start, end);
                walk.close(end, end);
            }
            Event::End(_) => walk.close(start, end),
            Event::Eof => break,
            _ => {}
        }
    }
    let Walk {
        cuts,
        lines,
        silent,
        ..
    } = walk;
    // An element is cut from its `<` on, and a reference from the white space before it.
    let from: HashSet<usize> = cuts.iter().map(|cut| cut.from).collect();
    let alone = references.iter().filter(|r| from.contains(&r.start));
    let alone = alone.map(|r| r.value.to_string()).collect();
    let mut out = String::with_capacity(xml.len());
    let mut at = 0;
    for cut in cuts {
        out.push_str(&xml[at..cut.from]);
        out.push_str(&cut.with);
        at = cut.to;
    }
    out.push_str(&xml[at..]);
    Some(Kept {
        xml: out,
        lines,
        alone,
        silent,
    })
}

/// A piece of the XML that goes, and what stands in its place.
struct Cut {
    from: usize,
    to: usize,
    with: String,
}

impl Cut {
    fn out(from: usize, to: usize) -> Self {
        Cut {
            from,
            to,
            with: String::new(),
        }
    }
}

/// Why an element goes: the element that names what is lost, and what that is.
struct Cause {
    element: String,
    names: String,
    /// A line tells of it by a name.
    told: bool,
}

/// What an element is known by in a line: a shape's name, a font's.
struct Called {
    name: String,
    /// The number of a shape.
    number: Option<String>,
    /// The shape lost the file it plays.
    silent: bool,
}

enum What {
    Typed(TypeBinding),
    /// `mc:AlternateContent` in an element of the type.
    Alternate(TypeBinding, Branches),
    /// A branch of one.
    Branch(TypeBinding),
    /// An element the model does not type, kept as written.
    Unbound,
}

/// What an `mc:AlternateContent` is left with.
#[derive(Default)]
struct Branches {
    choices: usize,
    fallback: Option<Fallback>,
    /// A branch went.
    fewer: bool,
}

/// What an `mc:Fallback` holds: from where to where, and where the name of each element ends.
struct Fallback {
    from: usize,
    to: usize,
    names: Vec<usize>,
    /// The namespaces it declares.
    declared: String,
}

/// An element whose end is not read yet.
struct Frame<'x> {
    name: &'x str,
    /// Where its start tag begins, and where that ends.
    start: usize,
    inner: usize,
    what: What,
    /// The field that holds it of the element around it.
    field: Option<&'static FieldBinding>,
    /// It states nothing but namespaces.
    bare: bool,
    /// It names by a `uri` what it holds.
    holder: bool,
    /// The namespaces it declares, as written.
    declared: String,
    /// Where the names of the elements it holds end, for those that stay.
    names: Vec<usize>,
    /// The fields an element of which stays, and those an element of which went. An element the
    /// type does not declare counts as one of a field without a name.
    stays: Vec<&'static str>,
    went: Vec<&'static str>,
    /// Why it goes, or the first of what went.
    cause: Option<Cause>,
    /// It names what is lost itself.
    lost: bool,
    called: Option<Called>,
    /// How many cuts and lines there were before it.
    cuts: usize,
    lines: usize,
}

impl Frame<'_> {
    /// Whether an element of `field` went and none stays.
    fn is_without(&self, field: &str) -> bool {
        self.went.contains(&field) && !self.stays.contains(&field)
    }

    /// Whether it is nothing any more.
    fn goes(&self) -> bool {
        let binding = match &self.what {
            _ if self.lost => return true,
            _ if self.went.is_empty() => return false,
            What::Typed(binding) => binding,
            What::Branch(_) => return self.stays.is_empty(),
            What::Alternate(..) | What::Unbound => return false,
        };
        let held = |f: &&FieldBinding| matches!(f.kind, FieldKind::Child | FieldKind::Choice);
        let mut fields = binding.fields.iter().filter(held);
        if fields.any(|f| f.required && self.is_without(f.field)) {
            return true;
        }
        let carried = CARRIERS.iter().find(|(name, _)| *name == self.name);
        if let Some((_, fields)) = carried
            && fields.iter().any(|f| self.went.contains(f))
            && !fields.iter().any(|f| self.stays.contains(f))
        {
            return true;
        }
        if !self.stays.is_empty() {
            return false;
        }
        let needed = self.field.is_some_and(|f| f.required && !f.many);
        let is_list = || binding.fields.iter().filter(held).all(|f| f.many);
        self.holder || self.bare && (!needed || is_list())
    }
}

struct Walk<'x, 'j> {
    xml: &'x str,
    root: TypeBinding,
    references: &'j [Reference<'x>],
    judge: &'j dyn Fn(&Reference<'_>, bool) -> Verdict,
    /// The first reference no tag was read of.
    next: usize,
    stack: Vec<Frame<'x>>,
    cuts: Vec<Cut>,
    lines: Vec<String>,
    silent: Vec<String>,
}

impl<'x> Walk<'x, '_> {
    /// Takes in the start tag `tag`, which stands from `start` to `end`.
    fn open(&mut self, tag: &BytesStart<'_>, start: usize, end: usize) {
        let name_end = start + 1 + tag.name().as_ref().len();
        let name = &self.xml[start + 1..name_end];
        let (what, field) = self.what(name);
        if let Some(around) = self.stack.last_mut() {
            around.names.push(name_end);
        }
        let mut frame = Frame {
            name,
            start,
            inner: end,
            what,
            field,
            bare: true,
            holder: false,
            declared: String::new(),
            names: Vec::new(),
            stays: Vec::new(),
            went: Vec::new(),
            cause: None,
            lost: false,
            called: None,
            cuts: self.cuts.len(),
            lines: self.lines.len(),
        };
        for attribute in tag.attributes().with_checks(false).flatten() {
            let key = attribute.key.as_ref();
            if key == "xmlns" || key.starts_with("xmlns:") {
                let value: &str = &attribute.value;
                frame.declared.push_str(&format!(" {key}=\"{value}\""));
                continue;
            }
            frame.bare = false;
            frame.holder |= key == "uri";
        }
        self.name(tag, name);
        if name == "p:custShow" {
            frame.called = attribute(tag, "name").map(|name| Called {
                name,
                number: None,
                silent: false,
            });
        }
        self.judged(&mut frame, end);
        self.stack.push(frame);
    }

    /// What the element `name` opening here is, and the field that holds it.
    fn what(&self, name: &str) -> (What, Option<&'static FieldBinding>) {
        let Some(around) = self.stack.last() else {
            return (What::Typed(self.root), None);
        };
        let holder = match around.what {
            What::Typed(binding) | What::Branch(binding) => binding,
            What::Alternate(binding, _) => return (What::Branch(binding), None),
            What::Unbound => return (What::Unbound, None),
        };
        if name == "mc:AlternateContent" {
            return (What::Alternate(holder, Branches::default()), None);
        }
        match holder.child(name, Some(&PRESENTATION_EXTENSIONS)) {
            Some(child) => {
                let what = child.element.map_or(What::Unbound, |of| What::Typed(of()));
                (what, Some(child.field))
            }
            None => (What::Unbound, None),
        }
    }

    /// Gives the name that `tag`, the start of an element `name`, holds to what is called by it.
    fn name(&mut self, tag: &BytesStart<'_>, name: &str) {
        let (up, key) = match name.split_once(':') {
            // `p:pic/p:nvPicPr/p:cNvPr`.
            Some((_, "cNvPr")) => (2, "name"),
            Some(("p", "font")) => (1, "typeface"),
            _ => return,
        };
        let number = (up == 2).then(|| attribute(tag, "id")).flatten();
        let at = self.stack.len().checked_sub(up);
        if let Some(named) = at.and_then(|at| self.stack.get_mut(at)) {
            named.called = Some(Called {
                name: attribute(tag, key).unwrap_or_default(),
                number,
                silent: false,
            });
        }
    }

    /// Judges the references of the start tag of `frame`, which ends at `end`.
    fn judged(&mut self, frame: &mut Frame<'x>, end: usize) {
        // The file a shape plays is named twice, and goes as one.
        let with_file = frame.name == MEDIA
            && self
                .shape()
                .and_then(|at| self.stack[at].called.as_ref())
                .is_some_and(|shape| shape.silent);
        while let Some(reference) = self.references.get(self.next).filter(|r| r.start < end) {
            self.next += 1;
            let required = frame.name == MEDIA
                || matches!(&frame.what, What::Typed(t) if t.fields.iter().any(|f| {
                    f.required && f.kind == FieldKind::Attribute && f.xml == reference.name
                }));
            match (self.judge)(reference, required) {
                Verdict::Stays => {}
                Verdict::Goes(names) => {
                    self.cuts.push(Cut::out(reference.start, reference.end));
                    if let Some(names) = names {
                        let of = self.of();
                        self.lines.push(format!(
                            "{} of {}{of}: it names {names}",
                            reference.name, frame.name
                        ));
                    }
                }
                Verdict::Takes(names) => {
                    frame.lost = true;
                    frame.cause.get_or_insert_with(|| Cause {
                        element: frame.name.to_owned(),
                        names,
                        told: with_file,
                    });
                }
            }
        }
        if with_file && !frame.lost {
            frame.lost = true;
            frame.cause = Some(Cause {
                element: frame.name.to_owned(),
                names: String::new(),
                told: true,
            });
        }
    }

    /// The innermost element being read that is a shape.
    fn shape(&self) -> Option<usize> {
        self.stack
            .iter()
            .rposition(|f| f.called.as_ref().is_some_and(|c| c.number.is_some()))
    }

    /// ` of "Video 4"`, for the innermost element being read that has a name.
    fn of(&self) -> String {
        let named = |f: &Frame<'_>| {
            let name = &f.called.as_ref()?.name;
            (!name.is_empty()).then(|| format!(" of {:?}", shown(name)))
        };
        self.stack.iter().rev().find_map(named).unwrap_or_default()
    }

    /// Takes in the end of the innermost element: its end tag stands from `inner_end` to `end`.
    fn close(&mut self, inner_end: usize, end: usize) {
        let Some(mut frame) = self.stack.pop() else {
            return;
        };
        // The root stays, whatever it holds.
        if self.stack.is_empty() {
            return;
        }
        if let What::Alternate(..) = frame.what {
            self.close_alternate(frame, end);
            return;
        }
        let goes = frame.goes();
        let is_branch = matches!(frame.what, What::Branch(_));
        if goes {
            self.cuts.truncate(frame.cuts);
            self.cuts.push(Cut::out(frame.start, end));
            self.tell(&mut frame);
            if FILES.contains(&frame.name)
                && let Some(at) = self.shape()
                && let Some(shape) = self.stack[at].called.as_mut()
            {
                shape.silent = true;
                self.silent.extend(shape.number.clone());
            }
        }
        let Some(around) = self.stack.last_mut() else {
            return;
        };
        if let Some(cause) = frame.cause.take() {
            around.cause.get_or_insert(cause);
        }
        if is_branch {
            if !goes {
                around.stays.append(&mut frame.stays);
            }
            around.went.append(&mut frame.went);
            if let What::Alternate(_, branches) = &mut around.what {
                branches.fewer |= goes;
                match (goes, frame.name) {
                    (true, _) => {}
                    (false, "mc:Fallback") => {
                        branches.fallback = Some(Fallback {
                            from: frame.inner,
                            to: inner_end,
                            names: frame.names,
                            declared: frame.declared,
                        });
                    }
                    (false, _) => branches.choices += 1,
                }
            }
            return;
        }
        let field = frame.field.map_or("", |f| f.field);
        match goes {
            true => {
                around.names.pop();
                around.went.push(field);
            }
            false => around.stays.push(field),
        }
    }

    /// Takes in the end, at `end`, of the `mc:AlternateContent` `frame`. One left without a choice
    /// gives its place to what its fallback holds, and goes when that went too.
    fn close_alternate(&mut self, frame: Frame<'x>, end: usize) {
        let What::Alternate(_, branches) = frame.what else {
            return;
        };
        let mut names = None;
        if branches.fewer && branches.choices == 0 {
            let inner = self.cuts.split_off(frame.cuts);
            match branches.fallback {
                Some(fallback) => {
                    self.cuts.push(Cut::out(frame.start, fallback.from));
                    let mut held: Vec<Cut> = inner
                        .into_iter()
                        .filter(|cut| cut.from >= fallback.from && cut.to <= fallback.to)
                        .collect();
                    let declared = format!("{}{}", frame.declared, fallback.declared);
                    if !declared.is_empty() {
                        held.extend(fallback.names.iter().map(|at| Cut {
                            from: *at,
                            to: *at,
                            with: declared.clone(),
                        }));
                        held.sort_by_key(|cut| cut.from);
                    }
                    self.cuts.extend(held);
                    self.cuts.push(Cut::out(fallback.to, end));
                    names = Some(fallback.names);
                }
                None => {
                    self.cuts.push(Cut::out(frame.start, end));
                    names = Some(Vec::new());
                }
            }
        }
        let Some(around) = self.stack.last_mut() else {
            return;
        };
        if let Some(cause) = frame.cause {
            around.cause.get_or_insert(cause);
        }
        if let Some(names) = names {
            around.names.pop();
            around.names.extend(names);
        }
        around.stays.extend(frame.stays);
        around.went.extend(frame.went);
    }

    /// Tells that `frame` goes, where it has a name, in place of what was told of what it holds, or
    /// names what is lost itself. What goes along with one told of by its name is not told.
    fn tell(&mut self, frame: &mut Frame<'_>) {
        let Some(cause) = frame.cause.as_mut().filter(|cause| !cause.told) else {
            return;
        };
        let Cause { element, names, .. } = &*cause;
        let line = match frame.called.as_ref().filter(|c| !c.name.is_empty()) {
            Some(called) => {
                let name = shown(&called.name);
                let namer = match frame.lost {
                    true => "it".to_owned(),
                    false => format!("its {element}"),
                };
                let line = format!("{} {name:?}: {namer} names {names}", frame.name);
                cause.told = true;
                line
            }
            None if frame.lost => format!("{element}{}: it names {names}", self.of()),
            None => return,
        };
        self.lines.truncate(frame.lines);
        self.lines.push(line);
    }
}

/// The value of the attribute `key` of `tag`.
fn attribute(tag: &BytesStart<'_>, key: &str) -> Option<String> {
    tag.attributes()
        .with_checks(false)
        .flatten()
        .find(|a| a.key.as_ref() == key)
        .and_then(|a| attribute_value(&a).ok().map(Cow::into_owned))
}
