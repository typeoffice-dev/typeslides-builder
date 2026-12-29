//! What the walk of [`super::cut`] knows of an element whose end it has not read, and whether the
//! element is nothing any more.

use typecore_ooxml::{FieldBinding, FieldKind, TypeBinding};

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

/// A piece of the XML that goes, and what stands in its place.
pub(super) struct Cut {
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) with: String,
}

impl Cut {
    pub(super) fn out(from: usize, to: usize) -> Self {
        Cut {
            from,
            to,
            with: String::new(),
        }
    }
}

/// Why an element goes: the element that names what is lost, and what that is.
pub(super) struct Cause {
    pub(super) element: String,
    pub(super) names: String,
    /// A line tells of it by a name.
    pub(super) told: bool,
}

/// What an element is known by in a line: a shape's name, a font's.
pub(super) struct Called {
    pub(super) name: String,
    /// The number of a shape.
    pub(super) number: Option<String>,
    /// The shape lost the file it plays.
    pub(super) silent: bool,
}

pub(super) enum What {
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
pub(super) struct Branches {
    pub(super) choices: usize,
    pub(super) fallback: Option<Fallback>,
    /// A branch went.
    pub(super) fewer: bool,
}

/// What an `mc:Fallback` holds: from where to where, and its elements.
pub(super) struct Fallback {
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) held: Vec<Opened>,
    pub(super) declared: Vec<Declaration>,
}

/// An attribute that declares a namespace, its value as written.
pub(super) struct Declaration {
    pub(super) name: String,
    pub(super) value: String,
}

/// An element that stays, as far as it can take over the declarations of the elements around it.
pub(super) struct Opened {
    pub(super) name_end: usize,
    /// The attributes that declare a namespace on it.
    pub(super) declares: Vec<String>,
}

impl Opened {
    /// The cut that writes on it those of `declared`, the nearest first, that it does not declare
    /// itself; `None` when it declares each.
    pub(super) fn take_over<'d>(
        &mut self,
        declared: impl IntoIterator<Item = &'d Declaration>,
    ) -> Option<Cut> {
        let mut with = String::new();
        for Declaration { name, value } in declared {
            if !self.declares.contains(name) {
                with.push_str(&format!(" {name}=\"{value}\""));
                self.declares.push(name.clone());
            }
        }
        let (from, to) = (self.name_end, self.name_end);
        (!with.is_empty()).then_some(Cut { from, to, with })
    }
}

/// An element whose end is not read yet.
pub(super) struct Frame<'x> {
    pub(super) name: &'x str,
    /// Where its start tag begins, and where that ends.
    pub(super) start: usize,
    pub(super) inner: usize,
    pub(super) what: What,
    /// The field that holds it of the element around it.
    pub(super) field: Option<&'static FieldBinding>,
    /// It states nothing but namespaces.
    pub(super) bare: bool,
    /// It names by a `uri` what it holds.
    pub(super) holder: bool,
    pub(super) declared: Vec<Declaration>,
    /// The elements it holds, those that stay.
    pub(super) held: Vec<Opened>,
    /// The fields an element of which stays, and those an element of which went. An element the
    /// type does not declare counts as one of a field without a name.
    pub(super) stays: Vec<&'static str>,
    pub(super) went: Vec<&'static str>,
    /// Why it goes, or the first of what went.
    pub(super) cause: Option<Cause>,
    /// It names what is lost itself.
    pub(super) lost: bool,
    pub(super) called: Option<Called>,
    /// How many cuts and lines there were before it.
    pub(super) cuts: usize,
    pub(super) lines: usize,
}

impl Frame<'_> {
    /// Whether an element of `field` went and none stays.
    fn is_without(&self, field: &str) -> bool {
        self.went.contains(&field) && !self.stays.contains(&field)
    }

    /// Whether it is nothing any more.
    pub(super) fn goes(&self) -> bool {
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
