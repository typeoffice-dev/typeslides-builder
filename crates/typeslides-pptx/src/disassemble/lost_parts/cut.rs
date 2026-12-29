//! A part's XML without the references that name nothing, and without the elements that are
//! nothing without them.
//!
//! The schema says which elements those are: one it requires the reference of, and one it requires
//! an element of that goes. So a chart takes the graphic frame it is shown in along, and a sound
//! the time node that plays it. An element left without anything it held goes too, unless it says
//! something itself or the element around it has to hold one, and so do a few that the schema lets
//! stand empty and that do nothing then ([`Frame::goes`]).

mod frame;

use std::borrow::Cow;
use std::collections::HashSet;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use typecore_ooxml::{FieldBinding, FieldKind, ReadFailure, TypeBinding, attribute_value};
use typeslides_model::schema::PRESENTATION_EXTENSIONS;

use self::frame::{Branches, Called, Cause, Cut, Declaration, Frame, Held, What};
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
    /// The bytes of the namespace declarations written again.
    pub(super) again: usize,
}

/// The elements that give a shape the file it plays.
const FILES: [&str; 4] = [
    "a:audioFile",
    "a:videoFile",
    "a:wavAudioFile",
    "a:quickTimeFile",
];

/// The element that names the same file beside one of [`FILES`], for applications that embed it.
pub(super) const MEDIA: &str = "p14:media";

/// The branch of an `mc:AlternateContent` for an application that can take none of its choices. It
/// stands after them.
const FALLBACK: &str = "mc:Fallback";

/// The most characters of a name a line shows.
pub(super) const NAMED: usize = 40;

/// `text` as a line shows it, no longer than `most` characters.
pub(super) fn shown(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

/// `xml`, whose root element is of `root`'s type, without what `judge` says goes of its
/// `references` and without what is nothing then. `judge` is told whether the schema requires the
/// reference. The namespace declarations written again take no more than `room` bytes: refused past
/// that, as XML that does not parse is.
pub(super) fn cut(
    xml: &str,
    root: TypeBinding,
    references: &[Reference<'_>],
    judge: &dyn Fn(&Reference<'_>, bool) -> Verdict,
    room: usize,
) -> Result<Kept, ReadFailure> {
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
        again: 0,
    };
    let mut reader = Reader::from_str(xml);
    let mut end = 0;
    loop {
        let start = end;
        let event = reader.read_event().map_err(|_| ReadFailure::Malformed)?;
        end = usize::try_from(reader.buffer_position()).map_err(|_| ReadFailure::TooLarge)?;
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
        if walk.again > room {
            return Err(ReadFailure::TooLarge);
        }
    }
    let Walk {
        cuts,
        lines,
        silent,
        again,
        ..
    } = walk;
    // An element is cut from its `<` on, a reference from the white space before it, and nothing
    // where a declaration is written.
    let out = cuts.iter().filter(|cut| cut.to > cut.from);
    let from: HashSet<usize> = out.map(|cut| cut.from).collect();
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
    Ok(Kept {
        xml: out,
        lines,
        alone,
        silent,
        again,
    })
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
    /// The bytes of the declarations written again so far.
    again: usize,
}

impl<'x> Walk<'x, '_> {
    /// Takes in the start tag `tag`, which stands from `start` to `end`.
    fn open(&mut self, tag: &BytesStart<'_>, start: usize, end: usize) {
        let name_end = start + 1 + tag.name().as_ref().len();
        let name = &self.xml[start + 1..name_end];
        let (what, field) = self.what(name);
        let mut frame = Frame {
            name,
            start,
            inner: end,
            what,
            field,
            bare: true,
            holder: false,
            declared: Vec::new(),
            gives_place: false,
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
                frame.declared.push(Declaration {
                    name: key.to_owned(),
                    value: attribute.value.replace('"', "&quot;"),
                });
                continue;
            }
            frame.bare = false;
            frame.holder |= key == "uri";
        }
        if !self.gives_place(&mut frame) {
            self.declare(&frame, name_end);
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

    /// Gives the place of the `mc:AlternateContent` around to what the branch `frame` opening here
    /// holds, where it is the fallback and no choice is left. Whether it does.
    fn gives_place(&mut self, frame: &mut Frame<'x>) -> bool {
        let Some(around) = self.stack.last_mut() else {
            return false;
        };
        let What::Alternate(_, branches) = &around.what else {
            return false;
        };
        let stands_in = branches.fewer && branches.choices == 0 && !around.gives_place;
        if frame.name != FALLBACK || !stands_in {
            return false;
        }
        around.gives_place = true;
        frame.gives_place = true;
        self.cuts.truncate(around.cuts);
        self.cuts.push(Cut::out(around.start, frame.inner));
        true
    }

    /// Writes on the element `frame`, whose name ends at `name_end`, the namespaces declared on the
    /// elements whose place it takes: of each name it does not declare itself, the nearest
    /// declaration.
    fn declare(&mut self, frame: &Frame<'x>, name_end: usize) {
        let around = self.stack.iter().rev().take_while(|f| f.gives_place);
        let mut declares: Vec<&str> = frame.declared.iter().map(|d| d.name.as_str()).collect();
        let mut with = String::new();
        for Declaration { name, value } in around.flat_map(|f| &f.declared) {
            if !declares.contains(&name.as_str()) {
                with.push_str(&format!(" {name}=\"{value}\""));
                declares.push(name);
            }
        }
        if !with.is_empty() {
            self.again += with.len();
            self.cuts.push(Cut {
                from: name_end,
                to: name_end,
                with,
            });
        }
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
            (!name.is_empty()).then(|| format!(" of {:?}", shown(name, NAMED)))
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
                match goes {
                    true => {}
                    false if frame.gives_place => {
                        branches.held = Some(Held {
                            to: inner_end,
                            cuts: self.cuts.len(),
                        });
                    }
                    false => branches.choices += usize::from(frame.name != FALLBACK),
                }
            }
            return;
        }
        let field = frame.field.map_or("", |f| f.field);
        match goes {
            true => around.went.push(field),
            false => around.stays.push(field),
        }
    }

    /// Takes in the end, at `end`, of the `mc:AlternateContent` `frame`. One left without a choice
    /// goes, but for what takes its place.
    fn close_alternate(&mut self, frame: Frame<'x>, end: usize) {
        let What::Alternate(_, branches) = frame.what else {
            return;
        };
        match branches.held {
            Some(held) => {
                self.cuts.truncate(held.cuts);
                self.cuts.push(Cut::out(held.to, end));
            }
            None if frame.gives_place || branches.fewer && branches.choices == 0 => {
                self.cuts.truncate(frame.cuts);
                self.cuts.push(Cut::out(frame.start, end));
            }
            None => {}
        }
        let Some(around) = self.stack.last_mut() else {
            return;
        };
        if let Some(cause) = frame.cause {
            around.cause.get_or_insert(cause);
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
                let name = shown(&called.name, NAMED);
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
