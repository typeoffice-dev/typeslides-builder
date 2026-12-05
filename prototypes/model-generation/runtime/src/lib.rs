//! The runtime the schema-bound model types read and write themselves with.
//!
//! A type declares the XSD row each field holds (`#[ooxml(...)]`), and the derive in
//! `ooxml-derive` turns those declarations into an [`Element`] implementation and a
//! [`TypeBinding`] table. Content no field declares is kept as an [`Opaque`] fragment
//! at its position, so reading and writing loses nothing.

use std::fmt;

use quick_xml::events::{BytesStart, Event};

pub mod value;
pub use value::{Angle, Emu, FontSize, Percent, Value};

/// The namespaces the writer declares on a fragment root, with the prefix it uses.
pub const NAMESPACES: &[(&str, &str)] = &[
    ("a", "http://schemas.openxmlformats.org/drawingml/2006/main"),
    ("p", "http://schemas.openxmlformats.org/presentationml/2006/main"),
    ("r", "http://schemas.openxmlformats.org/officeDocument/2006/relationships"),
    ("c", "http://schemas.openxmlformats.org/drawingml/2006/chart"),
    ("mc", "http://schemas.openxmlformats.org/markup-compatibility/2006"),
];

/// The namespace URI of a prefix in [`NAMESPACES`].
pub fn uri_of(prefix: &str) -> Option<&'static str> {
    NAMESPACES.iter().find(|(p, _)| *p == prefix).map(|(_, u)| *u)
}

/// A failure to read a fragment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError(pub String);

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ReadError {}

fn err(m: impl Into<String>) -> ReadError {
    ReadError(m.into())
}

/// An attribute as read: namespace URI (empty for none), local name, the source's
/// qualified name and the unescaped value.
#[derive(Debug, Clone, PartialEq)]
pub struct Attr {
    pub uri: String,
    pub local: String,
    pub qname: String,
    pub value: String,
}

/// A start tag as read.
#[derive(Debug, Clone)]
pub struct Start {
    pub uri: String,
    pub local: String,
    pub attrs: Vec<Attr>,
    pub empty: bool,
    pos: usize,
    scope: Vec<(String, String)>,
}

/// One item of an element's content.
pub enum Item {
    Start(Start),
    Text(String),
    End,
}

/// A namespace-resolving pull reader over a fragment's bytes.
pub struct Reader<'a> {
    input: &'a [u8],
    inner: quick_xml::Reader<&'a [u8]>,
    scopes: Vec<Vec<(String, String)>>,
}

impl<'a> Reader<'a> {
    pub fn new(input: &'a [u8]) -> Self {
        let mut inner = quick_xml::Reader::from_reader(input);
        inner.config_mut().trim_text(false);
        Reader { input, inner, scopes: Vec::new() }
    }

    fn lookup(&self, prefix: &str) -> Option<String> {
        self.scopes.iter().rev().flat_map(|s| s.iter().rev()).find(|(p, _)| p == prefix).map(|(_, u)| u.clone())
    }

    fn in_scope(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for (p, u) in self.scopes.iter().flatten() {
            out.retain(|(q, _)| q != p);
            out.push((p.clone(), u.clone()));
        }
        out
    }

    fn start(&mut self, s: &BytesStart<'_>, empty: bool, pos: usize) -> Result<Start, ReadError> {
        let mut decls = Vec::new();
        let mut raw = Vec::new();
        for a in s.attributes().with_checks(false) {
            let a = a.map_err(|e| err(e.to_string()))?;
            let key = a.key.as_ref().to_owned();
            let value = quick_xml::escape::unescape(&a.value).map_err(|e| err(e.to_string()))?.into_owned();
            if key == "xmlns" {
                decls.push((String::new(), value));
            } else if let Some(p) = key.strip_prefix("xmlns:") {
                decls.push((p.to_string(), value));
            } else {
                raw.push((key, value));
            }
        }
        let scope = {
            self.scopes.push(decls);
            self.in_scope()
        };
        let name = s.name().as_ref().to_owned();
        let (prefix, local) = name.split_once(':').map(|(p, l)| (p.to_string(), l.to_string())).unwrap_or((String::new(), name.clone()));
        let uri = self.lookup(&prefix).ok_or_else(|| err(format!("undeclared prefix in <{name}>")))?;
        let mut attrs = Vec::new();
        for (qname, value) in raw {
            let (uri, local) = match qname.split_once(':') {
                Some(("xml", l)) => ("http://www.w3.org/XML/1998/namespace".to_string(), l.to_string()),
                Some((p, l)) => (self.lookup(p).ok_or_else(|| err(format!("undeclared prefix in @{qname}")))?, l.to_string()),
                None => (String::new(), qname.clone()),
            };
            attrs.push(Attr { uri, local, qname, value });
        }
        if empty {
            self.scopes.pop();
        }
        Ok(Start { uri, local, attrs, empty, pos, scope })
    }

    /// Reads the root start tag.
    pub fn root(&mut self) -> Result<Start, ReadError> {
        loop {
            let pos = self.inner.buffer_position() as usize;
            match self.inner.read_event().map_err(|e| err(e.to_string()))? {
                Event::Start(s) => return self.start(&s, false, pos),
                Event::Empty(s) => return self.start(&s, true, pos),
                Event::Eof => return Err(err("no root element")),
                _ => {}
            }
        }
    }

    /// The next item inside the element whose start tag was read last at this level.
    pub fn next(&mut self) -> Result<Item, ReadError> {
        loop {
            let pos = self.inner.buffer_position() as usize;
            match self.inner.read_event().map_err(|e| err(e.to_string()))? {
                Event::Start(s) => return Ok(Item::Start(self.start(&s, false, pos)?)),
                Event::Empty(s) => return Ok(Item::Start(self.start(&s, true, pos)?)),
                Event::End(_) => {
                    self.scopes.pop();
                    return Ok(Item::End);
                }
                Event::Text(t) => return Ok(Item::Text(t.into_inner().into_owned())),
                // A reference is its own event; the readers of an item append the pieces.
                Event::GeneralRef(r) => {
                    let text = match r.resolve_char_ref().map_err(|e| err(e.to_string()))? {
                        Some(ch) => ch.to_string(),
                        None => quick_xml::escape::resolve_predefined_entity(&r)
                            .ok_or_else(|| err(format!("unknown entity reference &{};", &*r)))?
                            .to_owned(),
                    };
                    return Ok(Item::Text(text));
                }
                Event::CData(c) => return Ok(Item::Text(c.into_inner().into_owned())),
                Event::Eof => return Err(err("unexpected end of input")),
                _ => {}
            }
        }
    }

    /// Reads the text content of a simple-content element up to its end tag.
    pub fn text(&mut self, start: &Start) -> Result<String, ReadError> {
        if start.empty {
            return Ok(String::new());
        }
        let mut out = String::new();
        loop {
            match self.next()? {
                Item::Text(t) => out.push_str(&t),
                Item::End => return Ok(out),
                Item::Start(s) => return Err(err(format!("element <{}> inside simple content", s.local))),
            }
        }
    }

    /// Skips the rest of the element `start` opened and returns it as an opaque fragment.
    pub fn capture(&mut self, start: &Start) -> Result<Opaque, ReadError> {
        let end = if start.empty {
            self.inner.buffer_position() as usize
        } else {
            let mut depth = 0usize;
            loop {
                match self.inner.read_event().map_err(|e| err(e.to_string()))? {
                    Event::Start(_) => depth += 1,
                    Event::End(_) if depth == 0 => break,
                    Event::End(_) => depth -= 1,
                    Event::Eof => return Err(err("unexpected end of input")),
                    _ => {}
                }
            }
            self.scopes.pop();
            self.inner.buffer_position() as usize
        };
        let raw = String::from_utf8_lossy(&self.input[start.pos..end]).into_owned();
        Ok(Opaque::with_scope(&raw, &start.scope))
    }
}

/// XML the model does not type, kept byte for byte with the namespace declarations
/// in scope where it was read, so it means the same wherever it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opaque {
    pub xml: String,
}

impl Opaque {
    fn with_scope(raw: &str, scope: &[(String, String)]) -> Self {
        let name_end = raw[1..].find(|c: char| c.is_whitespace() || c == '>' || c == '/').map_or(raw.len(), |i| i + 1);
        let mut decls = String::new();
        for (p, u) in scope {
            let attr = if p.is_empty() { "xmlns".to_string() } else { format!("xmlns:{p}") };
            if !raw[..raw.find('>').unwrap_or(raw.len())].contains(&format!("{attr}=")) {
                decls.push_str(&format!(" {attr}=\"{}\"", escape_attr(u)));
            }
        }
        Opaque { xml: format!("{}{}{}", &raw[..name_end], decls, &raw[name_end..]) }
    }
}

/// What a type did not declare: attributes, and child elements with the number of
/// declared children written before each.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Unknown {
    pub attrs: Vec<Attr>,
    pub children: Vec<(usize, Opaque)>,
}

/// The writer every element writes itself into.
pub struct Writer {
    pub out: String,
    pub root: bool,
}

impl Default for Writer {
    fn default() -> Self {
        Writer { out: String::new(), root: true }
    }
}

impl Writer {
    pub fn open(&mut self, name: &str) {
        self.out.push('<');
        self.out.push_str(name);
        if std::mem::take(&mut self.root) {
            for (p, u) in NAMESPACES {
                self.out.push_str(&format!(" xmlns:{p}=\"{u}\""));
            }
        }
    }

    pub fn attr(&mut self, name: &str, value: &str) {
        self.out.push_str(&format!(" {name}=\"{}\"", escape_attr(value)));
    }

    pub fn unknown_attr(&mut self, a: &Attr) {
        if !a.uri.is_empty() && !a.qname.starts_with("xml:") {
            if let Some((p, _)) = a.qname.split_once(':') {
                if uri_of(p) != Some(a.uri.as_str()) {
                    self.out.push_str(&format!(" xmlns:{p}=\"{}\"", escape_attr(&a.uri)));
                }
            }
        }
        self.attr(&a.qname, &a.value);
    }

    pub fn close_start(&mut self) {
        self.out.push('>');
    }

    pub fn close_empty(&mut self) {
        self.out.push_str("/>");
    }

    pub fn end(&mut self, name: &str) {
        self.out.push_str(&format!("</{name}>"));
    }

    pub fn text(&mut self, t: &str) {
        for c in t.chars() {
            match c {
                '&' => self.out.push_str("&amp;"),
                '<' => self.out.push_str("&lt;"),
                '>' => self.out.push_str("&gt;"),
                c => self.out.push(c),
            }
        }
    }

    pub fn opaque(&mut self, o: &Opaque) {
        self.out.push_str(&o.xml);
    }

    /// Writes a simple-content element.
    pub fn simple(&mut self, name: &str, text: &str) {
        self.open(name);
        if text.is_empty() {
            self.close_empty();
        } else {
            self.close_start();
            self.text(text);
            self.end(name);
        }
    }
}

fn escape_attr(v: &str) -> String {
    v.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;").replace('\n', "&#10;").replace('\t', "&#9;")
}

/// A type that reads itself from an element and writes itself back as one.
pub trait Element: Sized {
    fn read(r: &mut Reader<'_>, start: &Start) -> Result<Self, ReadError>;
    fn write(&self, w: &mut Writer, name: &str);
}

impl<T: Element> Element for Box<T> {
    fn read(r: &mut Reader<'_>, start: &Start) -> Result<Self, ReadError> {
        T::read(r, start).map(Box::new)
    }
    fn write(&self, w: &mut Writer, name: &str) {
        (**self).write(w, name)
    }
}

/// A choice between elements: the variants a `#[ooxml(choice)]` enum declares.
pub trait Choice: Sized {
    fn matches(uri: &str, local: &str) -> bool;
    fn read(r: &mut Reader<'_>, start: &Start) -> Result<Self, ReadError>;
    fn write(&self, w: &mut Writer);
}

/// Reads a fragment whose root element is `T`.
pub fn read_fragment<T: Element>(xml: &[u8]) -> Result<T, ReadError> {
    let mut r = Reader::new(xml);
    let start = r.root()?;
    T::read(&mut r, &start)
}

/// Writes `value` as a fragment root named `name`.
pub fn write_fragment<T: Element>(value: &T, name: &str) -> String {
    let mut w = Writer::default();
    value.write(&mut w, name);
    w.out
}

pub fn missing(what: &str, owner: &str) -> ReadError {
    err(format!("required {what} missing in {owner}"))
}

pub fn bad_value(attr: &str, value: &str, e: &str) -> ReadError {
    err(format!("@{attr}={value:?}: {e}"))
}

pub fn unexpected_text(owner: &str, t: &str) -> ReadError {
    err(format!("text {t:?} inside element-only {owner}"))
}

/// What a declared field holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Attribute,
    Child,
    Choice,
}

/// One field's binding: the Rust field, the row it holds, and for a choice the
/// binding of the choice enum.
#[derive(Debug, Clone, Copy)]
pub struct FieldBinding {
    pub field: &'static str,
    pub kind: FieldKind,
    pub xml: &'static str,
    pub choice: Option<fn() -> ChoiceBinding>,
}

/// A struct's binding to a complex type.
#[derive(Debug, Clone, Copy)]
pub struct TypeBinding {
    pub rust: &'static str,
    pub ct: &'static str,
    pub fields: &'static [FieldBinding],
}

/// A choice enum's variants and the element each reads.
#[derive(Debug, Clone, Copy)]
pub struct ChoiceBinding {
    pub rust: &'static str,
    pub variants: &'static [(&'static str, &'static str)],
}

/// A token enum's binding to a simple type.
#[derive(Debug, Clone, Copy)]
pub struct TokenBinding {
    pub st: &'static str,
    pub tokens: &'static [&'static str],
}

/// A choice enum the derive gave a binding table.
pub trait BoundChoice {
    fn binding() -> ChoiceBinding;
}

/// A type the derive gave a binding table.
pub trait Bound {
    fn binding() -> TypeBinding;
}

/// Declares an enum whose variants are the tokens of one simple type, with an
/// `Unknown` variant that keeps a token the schema does not list.
#[macro_export]
macro_rules! token_enum {
    ($name:ident, $st:literal, { $($variant:ident => $token:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum $name { $($variant,)+ Unknown(String) }

        impl $name {
            pub const BINDING: $crate::TokenBinding = $crate::TokenBinding { st: $st, tokens: &[$($token),+] };
        }

        impl $crate::Value for $name {
            fn parse(s: &str) -> Result<Self, String> {
                Ok(match s { $($token => Self::$variant,)+ other => Self::Unknown(other.to_string()) })
            }
            fn format(&self) -> String {
                match self { $(Self::$variant => $token.to_string(),)+ Self::Unknown(s) => s.clone() }
            }
        }
    };
}
