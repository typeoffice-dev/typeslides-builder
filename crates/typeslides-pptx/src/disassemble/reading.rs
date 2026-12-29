//! The reader over a package: relationships, parts and their roots.

use std::mem::take;

use typecore_package::{DrawingRoot, unread};

use typecore_model::assets::AssetSource;
use typecore_model::relationship::ProductTarget;
use typeslides_model::deck::{
    INK_ACTION_RELATIONSHIP, INK_ACTION_RELATIONSHIP_TYPE, PUBLISHED_PAGE_RELATIONSHIP,
    PUBLISHED_PAGE_RELATIONSHIP_TYPE, SLIDE_RELATIONSHIP, SMART_TAGS_RELATIONSHIP,
    TAGS_RELATIONSHIP,
};

use super::ink::is_ink;
use super::types::PartTypes;
use super::*;

impl<'p> Reading<'p> {
    /// The relationships of `part` in the order its XML names them, those it does not name
    /// after them in the relationships part's order. The deck numbers the charts, tags and
    /// diagrams it reads in that order, as the deck builder does from the component tree,
    /// so the order of the relationships part, which the package writer does not keep,
    /// numbers nothing. Those that went with what named them are not among them, and what
    /// went is told at the first call.
    pub(super) fn rels(&mut self, part: &str) -> Result<Vec<RawRel>, DisassembleError> {
        let gone = self.gone.get_mut(part);
        for line in gone.map(|g| take(&mut g.lines)).unwrap_or_default() {
            self.dropped.push(format!("{part}: {line}"));
        }
        let name = rels_name(part);
        let Some(Content::Xml(bytes)) = self.parts.get(name.as_str()).copied() else {
            return Ok(Vec::new());
        };
        let again = !self.related.insert(part.to_string());
        if again {
            self.within(part)?;
        }
        let xml = match self.parts.get(part) {
            Some(Content::Xml(b)) => String::from_utf8_lossy(b).into_owned(),
            Some(Content::Typed { root, .. }) => root.write(),
            _ => String::new(),
        };
        if again {
            self.count_again(part, bytes.len() + xml.len())?;
        }
        let mut rels = parse_rels(part, bytes)?;
        // The folder of the part stands before each target the list holds.
        let names: usize = rels.iter().map(RawRel::names).sum();
        self.count(part, names.saturating_sub(bytes.len()))?;
        if in_reference_order(&xml, &mut rels) > LOOKUP_STEPS {
            return Err(DisassembleError::Relationships {
                part: part.to_string(),
                failure: ReadFailure::TooLarge,
                message: format!(
                    "{} relationships are named so often that finding them takes more than \
                     {LOOKUP_STEPS} steps",
                    rels.len()
                ),
            });
        }
        for r in rels.iter().filter(|r| !r.external) {
            if self.holds(&r.target) && !self.led.contains(&r.target) {
                self.led.insert(r.target.clone());
            }
        }
        if let Some(gone) = self.gone.get(part) {
            rels.retain(|r| !gone.ids.contains(&r.id));
        }
        Ok(rels)
    }

    /// Lists the parts of the package no relationship that was read leads to.
    pub(super) fn list_unled(&mut self) {
        let deferred = self.deferred.iter().flat_map(|parts| parts.names());
        let names = self.parts.keys().copied().chain(deferred);
        // The content types and the relationships of a part are no parts of the document, and no
        // part has a name in brackets.
        let is_part = |name: &&str| !name.starts_with('[') && !name.ends_with(".rels");
        let unled = names
            .filter(is_part)
            .filter(|name| !self.led.contains(*name));
        for name in unled {
            self.dropped
                .push(format!("{name}: nothing that is read leads to it"));
        }
    }

    pub(super) fn root(&self, name: &str) -> Option<&'p Root> {
        match self.parts.get(name) {
            Some(Content::Typed { root, .. }) => Some(root),
            _ => None,
        }
    }

    /// What keeps the part `name`, which the package holds as XML, from being read as a part of a
    /// presentation; `None` for one that is read, and for one that is no such part.
    pub(super) fn unread(&self, name: &str) -> Option<ReadError> {
        match self.parts.get(name)? {
            Content::Xml(xml) => unread::<Root>(xml),
            Content::Typed { .. } | Content::Binary(_) => None,
        }
    }

    /// Why the part `name` does not give the root the deck needs of it.
    pub(super) fn refused(&self, name: &str) -> DisassembleError {
        let part = name.to_string();
        if !self.holds(name) {
            return DisassembleError::MissingPart(part);
        }
        let error = self.unread(name).unwrap_or_else(|| ReadError {
            failure: ReadFailure::Malformed,
            message: "its root element is not the one its place in the presentation needs".into(),
        });
        DisassembleError::UnreadPart { part, error }
    }

    /// The root of the part `name`, to copy into the deck.
    pub(super) fn copied(&mut self, name: &str) -> Result<Option<&'p Root>, DisassembleError> {
        let root = self.root(name);
        if let Some(root) = root
            && !self.copied.insert(name.to_string())
        {
            self.within(name)?;
            self.count_again(name, root.write().len())?;
        }
        Ok(root)
    }

    /// The root of the part `name`, to copy into a field of the deck that holds nothing the part
    /// relates: each of its relationships is listed.
    pub(super) fn copied_alone(
        &mut self,
        name: &str,
    ) -> Result<Option<&'p Root>, DisassembleError> {
        let root = self.copied(name)?;
        if root.is_some() {
            for r in self.read_rels(name) {
                self.leave_out(name, &r);
            }
        }
        Ok(root)
    }

    /// The root of the part the relationship `r` of `from` leads to, to copy into a field of the
    /// deck of its own; a part the package lacks is listed.
    pub(super) fn related(
        &mut self,
        from: &str,
        r: &RawRel,
    ) -> Result<Option<&'p Root>, DisassembleError> {
        self.list_lacking(from, r);
        self.copied(&r.target)
    }

    /// [`Self::related`] for a field that holds nothing the part relates.
    pub(super) fn related_alone(
        &mut self,
        from: &str,
        r: &RawRel,
    ) -> Result<Option<&'p Root>, DisassembleError> {
        self.list_lacking(from, r);
        self.copied_alone(&r.target)
    }

    /// Lists the relationship `r` of `from` when it leads to no part of the package.
    fn list_lacking(&mut self, from: &str, r: &RawRel) {
        if !self.holds(&r.target) {
            self.dropped.push(format!(
                "{from}: a relationship to {}, which the package lacks",
                r.target
            ));
        }
    }

    /// Lists the relationship `r` of the part `from`, which the deck does not hold.
    pub(super) fn leave_out(&mut self, from: &str, r: &RawRel) {
        self.dropped.push(format!(
            "{from}: a relationship of type {} to {}",
            r.kind, r.target
        ));
    }

    /// Counts `bytes` of the part `name` read again.
    fn count_again(&mut self, name: &str, bytes: usize) -> Result<(), DisassembleError> {
        self.count(name, bytes + AGAIN_LEAST)
    }

    /// Counts `bytes` the deck holds for the part `name` beyond what the package itself does.
    fn count(&mut self, name: &str, bytes: usize) -> Result<(), DisassembleError> {
        self.again = self.again.saturating_add(bytes);
        self.within(name)
    }

    /// Whether the deck holds as much beyond the package as it may.
    fn is_past(&self) -> bool {
        self.again > AGAIN_BYTES
    }

    /// Refuses the package once what the deck holds beyond it, for `name` the last, is past its
    /// bound.
    pub(super) fn within(&self, name: &str) -> Result<(), DisassembleError> {
        match self.is_past() {
            true => Err(past_bound(name)),
            false => Ok(()),
        }
    }

    /// The bytes of the part `name`: as held, written from its root, or inflated from where
    /// the package lives for a binary part left there.
    pub(super) fn bytes(&self, name: &str) -> Option<Vec<u8>> {
        match self.parts.get(name) {
            Some(Content::Binary(b) | Content::Xml(b)) => Some(b.clone()),
            Some(Content::Typed { root, .. }) => Some(root.write().into_bytes()),
            None => self.deferred?.inflate(name).ok(),
        }
    }

    /// Whether the package holds the part `name`, held or left where the package lives.
    pub(super) fn holds(&self, name: &str) -> bool {
        self.parts.contains_key(name) || self.deferred.is_some_and(|d| d.get(name).is_some())
    }

    /// Puts the part `name` into the deck's files at `path`: a binary part left where the
    /// package lives unread, to be inflated when it is first loaded, any other part as its
    /// bytes. A file put there before is left as it is. False when the package lacks the part.
    pub(super) fn put_file(&mut self, path: String, name: &str) -> bool {
        let file = (path, name.to_string());
        if self.files.contains(&file) {
            return true;
        }
        let path = file.0.clone();
        if let Some(deferred) = self.deferred
            && let Some(part) = deferred.get(name)
        {
            let source: Arc<dyn AssetSource> = deferred.clone();
            let len = usize::try_from(part.len).unwrap_or(usize::MAX);
            self.deck
                .assets
                .insert_released(path, part.id, len, source, name.to_owned());
            self.files.insert(file);
            return true;
        }
        match self.bytes(name) {
            Some(bytes) => {
                self.deck.assets.insert(path, bytes);
                self.files.insert(file);
                true
            }
            None => false,
        }
    }

    /// A file part as a deck path, its bytes taken into the deck.
    fn asset(&mut self, from: &str, name: &str) -> Option<RelTarget> {
        let path = deck_path(name);
        if self.files.contains(&(path.clone(), name.to_string())) {
            return Some(RelTarget::Asset(path));
        }
        match self.put_file(path.clone(), name) {
            true => {
                for r in self.rels(name).unwrap_or_default() {
                    self.leave_out(name, &r);
                }
                Some(RelTarget::Asset(path))
            }
            false => {
                self.dropped.push(format!(
                    "{from}: a relationship to {name}, which the package lacks"
                ));
                None
            }
        }
    }

    /// The deck's own relationship for `r` of part `from`, or `None` when the deck does not
    /// carry it (and it is listed as dropped).
    pub(super) fn own(&mut self, from: &str, r: &RawRel) -> Option<Relationship> {
        let relationship = |kind: RelKind, target: RelTarget| Relationship {
            id: r.id.clone(),
            kind,
            target,
        };
        if r.kind == rel::HYPERLINK {
            if r.external {
                return Some(relationship(
                    RelKind::Hyperlink,
                    RelTarget::External(r.target.clone()),
                ));
            }
            // A link to a place in the part itself.
            if r.raw.starts_with('#') {
                return Some(relationship(
                    RelKind::Hyperlink,
                    RelTarget::Internal(r.raw.clone()),
                ));
            }
            return match self.slides.get(&r.target) {
                Some(key) => Some(relationship(
                    SLIDE_RELATIONSHIP,
                    RelTarget::Product(ProductTarget::Unit(key.clone())),
                )),
                None => {
                    let target = self.asset(from, &r.target)?;
                    Some(relationship(RelKind::Hyperlink, target))
                }
            };
        }
        if let Some(kind) = file_kind(&self.types, r) {
            if r.external {
                return Some(relationship(kind, RelTarget::External(r.target.clone())));
            }
            let target = self.asset(from, &r.target)?;
            return Some(relationship(kind, target));
        }
        match r.kind.as_str() {
            k if k == rel::SLIDE => match self.slides.get(&r.target) {
                Some(key) => Some(relationship(
                    SLIDE_RELATIONSHIP,
                    RelTarget::Product(ProductTarget::Unit(key.clone())),
                )),
                None => {
                    self.dropped
                        .push(format!("{from}: a link to {}, which is no slide", r.target));
                    None
                }
            },
            k if k == rel::CHART => {
                let index = self.chart(&r.target)?;
                Some(relationship(RelKind::Chart, RelTarget::Chart(index)))
            }
            k if k == rel::CHART_EX => {
                let index = self.extended_chart(&r.target)?;
                Some(relationship(
                    RelKind::ExtendedChart,
                    RelTarget::ExtendedChart(index),
                ))
            }
            k if k == rel::TAGS => {
                let index = self.tag_list(&r.target)?;
                Some(relationship(
                    TAGS_RELATIONSHIP,
                    RelTarget::Product(ProductTarget::Part(index)),
                ))
            }
            k if [
                rel::DIAGRAM_DATA,
                rel::DIAGRAM_LAYOUT,
                rel::DIAGRAM_STYLE,
                rel::DIAGRAM_COLORS,
            ]
            .contains(&k) =>
            {
                // Diagrams are read from the frames that show them, by their data part.
                None
            }
            DIAGRAM_DRAWING => None,
            _ => {
                if !r.external && self.preserve(from, r) {
                    return None;
                }
                self.leave_out(from, r);
                None
            }
        }
    }

    /// Reads the theme variant manager part `name` into the deck: its list, and each
    /// variant's theme manager file. `false` when the part holds more than its list, which
    /// is then kept as read.
    pub(super) fn theme_variants(&mut self, name: &str) -> Result<bool, DisassembleError> {
        let rels = self.rels(name)?;
        let Some(bytes) = self.bytes(name) else {
            return Ok(false);
        };
        let Ok(manager) = typeslides_model::read_part::<ThemeVariantManager>(&bytes) else {
            return Ok(false);
        };
        let Some(mut list) = manager.theme_variant_lst else {
            return Ok(false);
        };
        if manager.ext_lst.is_some() || manager.unknown != Unknown::default() {
            return Ok(false);
        }
        let own: Vec<Relationship> = rels.iter().filter_map(|r| self.own(name, r)).collect();
        // A variant is nothing without its theme.
        let held = |id: &String| own.iter().any(|r| r.id == *id);
        let (held, lost): (Vec<_>, Vec<_>) = take(&mut list.theme_variant)
            .into_iter()
            .partition(|variant| variant.r_id.as_ref().is_some_and(held));
        if !lost.is_empty() {
            self.dropped.push(format!(
                "{name}: {} theme variants whose theme the package lacks",
                lost.len()
            ));
        }
        if held.is_empty() && !lost.is_empty() {
            return Ok(true);
        }
        list.theme_variant = held;
        self.deck.theme_variants = Some(*list);
        self.deck.theme_variant_rels = own;
        Ok(true)
    }

    /// Keeps a part the model does not know as a preserved part related from `from`, with
    /// its own relationships. False when the part, or the part relating it, cannot be, and once
    /// the deck holds as much beyond the package as it may: every relationship to one part is a
    /// preserved part of its own, all but its file held anew.
    pub(super) fn preserve(&mut self, from: &str, r: &RawRel) -> bool {
        if self.is_past() {
            return false;
        }
        let Some(key) = self.keys.get(from).cloned() else {
            return false;
        };
        let Some(content_type) = self.types.of(&r.target).map(str::to_string) else {
            return false;
        };
        if !self.holds(&r.target) {
            return false;
        }
        self.put_file(r.target.clone(), &r.target);
        let mut rels = Vec::new();
        for inner in self.rels(&r.target).unwrap_or_default() {
            let target = if inner.external {
                Some(RelTarget::External(inner.target.clone()))
            } else if inner.raw.starts_with('#') {
                Some(RelTarget::Internal(inner.raw.clone()))
            } else {
                // A file the preserved part refers to; one the package lacks is listed.
                self.asset(&r.target, &inner.target)
            };
            if let Some(target) = target {
                rels.push(PreservedRel {
                    id: inner.id.clone(),
                    rel_type: inner.kind.clone(),
                    target,
                });
            }
        }
        let count = self.preserved.entry(key.clone()).or_default();
        *count += 1;
        let id = format!("rIdX{count}");
        let part = PreservedPart {
            from: key,
            id,
            rel_type: r.kind.clone(),
            name: r.target.clone(),
            content_type,
            rels,
        };
        if self.count_again(&r.target, names_of(&part)).is_err() {
            return false;
        }
        self.deck.preserved_parts.push(part);
        true
    }

    fn tag_list(&mut self, name: &str) -> Option<usize> {
        if let Some(i) = self.tags.get(name) {
            return Some(*i);
        }
        let tags = self.copied_alone(name).ok().flatten();
        let Some(Root::UserDefinedTags(tags)) = tags else {
            self.dropped
                .push(format!("{name}: a tags part the model does not type"));
            return None;
        };
        let index = self.deck.tags.len();
        self.deck.tags.push((**tags).clone());
        self.tags.insert(name.to_string(), index);
        Some(index)
    }

    /// The diagrams a part shows, each from the parts its frame names, as the relationships the
    /// part keeps to them. A diagram whose definition the package lacks is held without it: the
    /// data model names it, and the drawing shows it.
    fn diagrams(&mut self, from: &str, xml: &str, rels: &[RawRel]) -> Vec<Relationship> {
        let by_id: BTreeMap<&str, &RawRel> = rels.iter().map(|r| (r.id.as_str(), r)).collect();
        let mut out = Vec::new();
        for frame in xml.split("<dgm:relIds ").skip(1) {
            let tag = frame.split('>').next().unwrap_or_default();
            let attr = |name: &str| {
                tag.split(&format!("{name}=\""))
                    .nth(1)?
                    .split('"')
                    .next()
                    .map(str::to_string)
            };
            let ids = ["r:dm", "r:lo", "r:qs", "r:cs"].map(attr);
            let [Some(dm), Some(lo), Some(qs), Some(cs)] = ids else {
                self.dropped.push(format!(
                    "{from}: a diagram frame that names fewer than four parts"
                ));
                continue;
            };
            let target = |id: &String| by_id.get(id.as_str()).map(|r| r.target.clone());
            let Some(data) = target(&dm) else {
                self.dropped.push(format!(
                    "{from}: a diagram frame whose data model has no relationship"
                ));
                continue;
            };
            let index = match self.diagrams.get(&data) {
                Some(i) => *i,
                None => {
                    let Ok(Some(Root::Drawing(DrawingRoot::DiagramData(d)))) = self.copied(&data)
                    else {
                        self.dropped.push(format!(
                            "{from}: a diagram whose data model the model does not type"
                        ));
                        continue;
                    };
                    let layout = self.definition(&data, "layout", target(&lo), |root| match root {
                        DrawingRoot::DiagramLayoutDefinition(l) => Some((**l).clone()),
                        _ => None,
                    });
                    let style =
                        self.definition(&data, "quick style", target(&qs), |root| match root {
                            DrawingRoot::DiagramStyle(s) => Some((**s).clone()),
                            _ => None,
                        });
                    let colors = self.definition(&data, "colors", target(&cs), |root| match root {
                        DrawingRoot::DiagramColors(c) => Some((**c).clone()),
                        _ => None,
                    });
                    // The drawing the data model names through the slide's
                    // relationship, kept as the diagram's cache.
                    let mut data_model = (**d).clone();
                    let drawing = diagram_drawing::take_reference(&mut data_model)
                        .and_then(|id| by_id.get(id.as_str()).copied())
                        .filter(|r| r.kind == DIAGRAM_DRAWING)
                        .and_then(|r| match self.copied(&r.target).ok()? {
                            Some(Root::Drawing(DrawingRoot::DiagramPersistLayout(drawing))) => {
                                Some((r.target.clone(), (**drawing).clone()))
                            }
                            _ => None,
                        });
                    let data_rels = self.part_rels(&data, &[DIAGRAM_DRAWING]);
                    let (drawing, drawing_rels) = match drawing {
                        Some((name, drawing)) => (Some(drawing), self.part_rels(&name, &[])),
                        None => (None, Vec::new()),
                    };
                    let diagram = Diagram {
                        data: data_model,
                        layout,
                        style,
                        colors,
                        data_rels,
                        drawing,
                        drawing_rels,
                    };
                    let index = self.deck.diagrams.len();
                    self.deck.diagrams.push(diagram.into());
                    self.diagrams.insert(data.clone(), index);
                    index
                }
            };
            for (id, kind) in [
                (dm, RelKind::DiagramData),
                (lo, RelKind::DiagramLayout),
                (qs, RelKind::DiagramStyle),
                (cs, RelKind::DiagramColors),
            ] {
                out.push(Relationship {
                    id,
                    kind,
                    target: RelTarget::Diagram(index),
                });
            }
        }
        out
    }

    /// The definition of the diagram with the data model `data` that stands in the part `name`, as
    /// `of` takes it from the part's root; `None`, which is told by `what` it is, when the package
    /// lacks the part or it does not read.
    fn definition<T>(
        &mut self,
        data: &str,
        what: &str,
        name: Option<String>,
        of: impl Fn(&DrawingRoot) -> Option<T>,
    ) -> Option<T> {
        let root = name.as_ref().and_then(|name| self.copied_alone(name).ok()?);
        let definition = match root {
            Some(Root::Drawing(root)) => of(root),
            _ => None,
        };
        if definition.is_none() {
            let why = match name {
                Some(name) if self.holds(&name) => format!("{name}, which cannot be read"),
                Some(name) => format!("{name}, which the package lacks"),
                None => "to which no relationship leads".to_string(),
            };
            self.dropped.push(format!(
                "{data}: its {what} definition, {why}; PowerPoint takes the one the data model names"
            ));
        }
        definition
    }

    /// A part's own relationships: every one but those of `structural` types.
    pub(super) fn own_rels(
        &mut self,
        part: &str,
        rels: &[RawRel],
        structural: &[&str],
    ) -> Vec<Relationship> {
        let mut out: Vec<Relationship> = rels
            .iter()
            .filter(|r| !structural.contains(&r.kind.as_str()))
            .filter_map(|r| self.own(part, r))
            .collect();
        if rels.iter().any(|r| r.kind == rel::DIAGRAM_DATA) {
            let xml = self.root(part).map(Root::write).unwrap_or_default();
            out.extend(self.diagrams(part, &xml, rels));
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }

    /// The theme override among the relationships `rels` of a part, with what the override
    /// relates, if the part relates one.
    pub(super) fn theme_override(&mut self, rels: &[RawRel]) -> Option<ThemeOverride> {
        let r = rels.iter().find(|r| r.kind == rel::THEME_OVERRIDE)?;
        let Some(Root::Drawing(DrawingRoot::ThemeOverride(styles))) =
            self.copied(&r.target).ok().flatten()
        else {
            self.dropped
                .push(format!("{}: no typed theme override", r.target));
            return None;
        };
        Some(ThemeOverride {
            styles: (**styles).clone(),
            rels: self.part_rels(&r.target, &[]),
        })
    }

    /// The relationships of part `name`: none for a part with no relationships part, and for one
    /// whose relationships part does not read, which is listed.
    fn read_rels(&mut self, name: &str) -> Vec<RawRel> {
        match self.rels(name) {
            Ok(rels) => rels,
            Err(e) => {
                self.dropped.push(format!("{name}: its relationships: {e}"));
                Vec::new()
            }
        }
    }

    /// The relationships of part `name` the deck carries, but those of `structural` types,
    /// in ID order.
    fn part_rels(&mut self, name: &str, structural: &[&str]) -> Vec<Relationship> {
        let rels = self.read_rels(name);
        let mut own: Vec<Relationship> = rels
            .iter()
            .filter(|r| !structural.contains(&r.kind.as_str()))
            .filter_map(|r| self.own(name, r))
            .collect();
        own.sort_by(|a, b| a.id.cmp(&b.id));
        own
    }

    /// The theme `part` relates, with the theme part's own relationships.
    pub(super) fn theme(
        &mut self,
        part: &str,
        rels: &[RawRel],
    ) -> (a::OfficeStyleSheet, Vec<Relationship>) {
        let name = rels
            .iter()
            .find(|r| r.kind == rel::THEME)
            .map(|r| r.target.clone());
        let Some((name, theme)) = name.and_then(|n| match self.copied(&n).ok()? {
            Some(Root::Drawing(DrawingRoot::Theme(t))) => Some((n, (**t).clone())),
            _ => None,
        }) else {
            self.dropped.push(format!("{part}: no typed theme"));
            return (a::OfficeStyleSheet::default(), Vec::new());
        };
        let rels = self.part_rels(&name, &[]);
        (theme, rels)
    }
}

/// The bytes of the names `part` holds: all it holds, for its file stands in the deck's files
/// once.
fn names_of(part: &PreservedPart) -> usize {
    let PreservedPart {
        from,
        id,
        rel_type,
        name,
        content_type,
        rels,
    } = part;
    let own = from.len() + id.len() + rel_type.len() + name.len() + content_type.len();
    let related = rels.iter().map(|rel| {
        let PreservedRel {
            id,
            rel_type,
            target,
        } = rel;
        let target = match target {
            RelTarget::Asset(name) | RelTarget::External(name) | RelTarget::Internal(name) => {
                name.len()
            }
            RelTarget::Chart(_)
            | RelTarget::ExtendedChart(_)
            | RelTarget::Workbook
            | RelTarget::Diagram(_)
            | RelTarget::Product(_) => 0,
        };
        id.len() + rel_type.len() + target
    });
    own + related.sum::<usize>()
}

/// The most bytes the part names one part's relationships lead to hold together: each is made of
/// the folder of the part and the target written, so a long folder counts once for each.
const TARGET_BYTES: usize = 16 << 20;

/// The most bytes a deck holds beyond its package: the XML of the parts read into it again, a part
/// once for each time after its first, the names each preserved part holds, what the folder of a
/// part adds to the targets of its relationships, and the namespaces declared again on what takes
/// the place of lost content. As much as [`ReadLimits::total_xml_bytes`] allows the whole package,
/// so a deck holds at most twice the XML of its package.
///
/// [`ReadLimits::total_xml_bytes`]: typecore_package::limits::ReadLimits::total_xml_bytes
pub(super) const AGAIN_BYTES: usize = 32 << 20;

/// What reading a part again counts beside its XML: the names and the lists it is held by.
const AGAIN_LEAST: usize = 256;

/// The refusal of a package that makes the deck hold more than [`AGAIN_BYTES`] beyond it, by the
/// part `name` the last.
pub(super) fn past_bound(name: &str) -> DisassembleError {
    DisassembleError::Relationships {
        part: name.to_string(),
        failure: ReadFailure::TooLarge,
        message: format!(
            "relationships make the deck hold more than {AGAIN_BYTES} bytes beyond the package"
        ),
    }
}

/// The relationships of `part`, read from its relationships part's bytes, with each internal
/// target resolved to a part name.
pub(crate) fn parse_rels(part: &str, bytes: &[u8]) -> Result<Vec<RawRel>, DisassembleError> {
    let refused = |failure, message| DisassembleError::Relationships {
        part: part.to_string(),
        failure,
        message,
    };
    let error = |message| refused(ReadFailure::Malformed, message);
    let mut reader = Reader::from_reader(bytes);
    let mut buf = Vec::new();
    let mut out = Vec::new();
    let mut targets = 0;
    loop {
        match reader
            .read_event_into(&mut buf)
            .map_err(|e| error(e.to_string()))?
        {
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == "Relationship" => {
                let mut get = BTreeMap::new();
                for a in e.attributes() {
                    let a = a.map_err(|e| error(e.to_string()))?;
                    let value = attribute_value(&a).map_err(|e| error(e.to_string()))?;
                    get.insert(a.key.local_name().as_ref().to_owned(), value.into_owned());
                }
                let field = |k: &str| get.get(k).cloned().unwrap_or_default();
                let external = field("TargetMode") == "External";
                let raw = field("Target");
                let target = if external {
                    raw.clone()
                } else {
                    resolve(part, &raw)
                };
                targets += target.len();
                if targets > TARGET_BYTES {
                    return Err(refused(
                        ReadFailure::TooLarge,
                        format!(
                            "the names its targets lead to hold more than {TARGET_BYTES} bytes"
                        ),
                    ));
                }
                out.push(RawRel {
                    id: field("Id"),
                    kind: field("Type"),
                    target,
                    raw,
                    external,
                });
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
}

/// The kind of file the deck keeps the part `r` leads to as; `None` for a relationship to what is
/// no file of the deck's. `types` are the content types of the package's parts.
pub(super) fn file_kind(types: &PartTypes<'_>, r: &RawRel) -> Option<RelKind> {
    Some(match r.kind.as_str() {
        _ if is_ink(types, r) => RelKind::Ink,
        _ if is_theme_variant(types, r) => RelKind::ThemeVariant,
        rel::INK_XML => RelKind::InkXml,
        rel::IMAGE => RelKind::Image,
        rel::HD_PHOTO => RelKind::HdPhoto,
        rel::VIDEO => RelKind::Video,
        rel::AUDIO => RelKind::Audio,
        rel::MEDIA => RelKind::Media,
        rel::OLE_OBJECT => RelKind::OleObject,
        rel::PACKAGE => RelKind::Package,
        rel::FONT => RelKind::Font,
        rel::MODEL_3D => RelKind::Model3D,
        rel::CUSTOM_XML => RelKind::CustomXml,
        rel::CONTROL => RelKind::Control,
        rel::PRINTER_SETTINGS => RelKind::PrinterSettings,
        rel::TRACK => RelKind::Track,
        rel::SMART_TAGS => SMART_TAGS_RELATIONSHIP,
        INK_ACTION_RELATIONSHIP_TYPE => INK_ACTION_RELATIONSHIP,
        PUBLISHED_PAGE_RELATIONSHIP_TYPE => PUBLISHED_PAGE_RELATIONSHIP,
        _ => return None,
    })
}

/// Whether `r` relates a theme variant's theme manager: an office document relationship to a part
/// of the theme manager content type. The package's own office document relationship names the
/// presentation and is not read here.
fn is_theme_variant(types: &PartTypes<'_>, r: &RawRel) -> bool {
    !r.external
        && r.kind == rel::OFFICE_DOCUMENT
        && types.of(&r.target) == Some(content_type::THEME_MANAGER)
}

/// The most relationships passed over to find every one a part names, one after the other from
/// the head of its list, as whatever draws or compares the part finds them: 32,768 pictures on
/// one slide, each named once.
const LOOKUP_STEPS: u64 = 1 << 29;

/// Puts `rels` in the order `xml` first names them, those it does not name after them in
/// their own order. Returns the relationships passed over to find every one `xml` names from the
/// head of the list.
fn in_reference_order(xml: &str, rels: &mut [RawRel]) -> u64 {
    // Where the XML first names each relationship and how often, in one pass over it.
    let mut named: HashMap<&str, (usize, u64)> = HashMap::new();
    for a in references(xml) {
        named.entry(a.value).or_insert((a.start, 0)).1 += 1;
    }
    // A stable sort: the relationships the XML does not name keep the part's order.
    rels.sort_by_key(|r| named.get(r.id.as_str()).map_or(usize::MAX, |(at, _)| *at));
    let mut steps = 0_u64;
    for (passed, rel) in (1_u64..).zip(rels.iter()) {
        if let Some((_, times)) = named.remove(rel.id.as_str()) {
            steps = steps.saturating_add(passed.saturating_mul(times));
        }
    }
    // A name no relationship has is looked for through the whole list.
    let whole = rels.len() as u64;
    named.values().fold(steps, |steps, (_, times)| {
        steps.saturating_add(whole.saturating_mul(*times))
    })
}

/// An `r:` attribute of a start tag: where it starts (the white space before its name) and
/// ends (after its closing quote), the element it stands in, its name and its value.
pub(super) struct Reference<'x> {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) element: &'x str,
    pub(super) name: &'x str,
    pub(super) value: &'x str,
}

/// What begins with `<` and holds no tag, and how each ends: comments, character data and
/// processing instructions.
const TAGLESS: [(&str, &str); 3] = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")];

/// The `r:` attributes of the start tags of `xml`, in document order, found in one pass: what
/// stands between tags and the values of other attributes are skipped, never searched again.
pub(super) fn references(xml: &str) -> Vec<Reference<'_>> {
    let bytes = xml.as_bytes();
    // Where what stands before `at` ends, white space left out.
    let ends = |at: usize| {
        let last = bytes[..at].iter().rposition(|b| !b.is_ascii_whitespace());
        last.map_or(0, |last| last + 1)
    };
    let mut out = Vec::new();
    let mut in_tag = false;
    let mut tag = 0;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'<' => {
                let tagless = TAGLESS.iter().find(|(open, _)| xml[i..].starts_with(open));
                if let Some((open, close)) = tagless {
                    let from = i + open.len();
                    let Some(len) = xml[from..].find(close) else {
                        break;
                    };
                    i = from + len + close.len();
                    continue;
                }
                in_tag = true;
                tag = i + 1;
            }
            b'>' if in_tag => in_tag = false,
            quote @ (b'"' | b'\'') if in_tag => {
                // An attribute value: its name stands before the `=`.
                let Some(len) = bytes[i + 1..].iter().position(|b| *b == quote) else {
                    break;
                };
                let end = i + 1 + len;
                let eq = ends(i).checked_sub(1).filter(|e| bytes[*e] == b'=');
                if let Some(eq) = eq {
                    let name = ends(eq);
                    // The name runs back to the white space before it; the scan stops at a
                    // quote or `<` too, so it never walks into an earlier value.
                    let before = bytes[..name]
                        .iter()
                        .rposition(|b| b.is_ascii_whitespace() || matches!(b, b'"' | b'\'' | b'<'));
                    if let Some(w) = before
                        && bytes[w].is_ascii_whitespace()
                        && bytes[w + 1..name].starts_with(b"r:")
                    {
                        let element = xml[tag..].split(|c: char| c.is_ascii_whitespace()).next();
                        out.push(Reference {
                            start: w,
                            end: end + 1,
                            element: element.unwrap_or_default(),
                            name: &xml[w + 1..name],
                            value: &xml[i + 1..end],
                        });
                    }
                }
                i = end;
            }
            _ => {}
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn rel(id: &str) -> RawRel {
        RawRel {
            id: id.to_string(),
            kind: String::new(),
            target: String::new(),
            raw: String::new(),
            external: false,
        }
    }

    /// A part naming `n` relationships, last first, each in an element of its own.
    fn many(n: usize) -> String {
        let mut xml = String::from(r#"<p:sld xmlns:p="urn:p" xmlns:r="urn:r">"#);
        for i in (0..n).rev() {
            xml.push_str(&format!(r#"<p:x name="rId{i}" r:id="rId{i}"/>"#));
        }
        xml.push_str("</p:sld>");
        xml
    }

    #[test]
    fn a_reference_stands_in_a_start_tag_white_space_around_its_equals_sign_or_not() {
        let xml = "<?m <a r:id=\"1\"?><!-- <a r:id=\"2\"> ' --><p:a b='>' r:id\n=\t\"3\"><![CDATA[<a r:id=\"4\">]]> r:id=\"5\"</p:a><p:c d = 'r:id=\"6\"' r:e='7'/><!-- <a r:id=\"8\">";
        let named: Vec<(&str, &str, &str, &str)> = references(xml)
            .iter()
            .map(|r| (r.element, r.name, r.value, &xml[r.start..r.end]))
            .collect();
        assert_eq!(
            named,
            [
                ("p:a", "r:id", "3", " r:id\n=\t\"3\""),
                ("p:c", "r:e", "7", " r:e='7'"),
            ]
        );
    }

    #[test]
    fn relationships_take_the_order_the_xml_names_them() {
        let xml = r#"<p:sld x="rId1"><a:t> r:id="rId1" </a:t><p:t r:id='rId2'/><p:t r:embed="rId1"/></p:sld>"#;
        let mut rels = vec![rel("rId1"), rel("rId3"), rel("rId2")];
        in_reference_order(xml, &mut rels);
        let ids: Vec<&str> = rels.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["rId2", "rId1", "rId3"]);
        let named: Vec<(&str, &str, &str)> = references(xml)
            .iter()
            .map(|r| (r.element, r.name, &xml[r.start..r.end]))
            .collect();
        assert_eq!(
            named,
            [
                ("p:t", "r:id", " r:id='rId2'"),
                ("p:t", "r:embed", " r:embed=\"rId1\"")
            ]
        );
    }

    #[test]
    fn the_names_the_relationships_of_a_part_lead_to_hold_a_bounded_number_of_bytes() {
        let part = format!("{}/slide.xml", "f".repeat(4_000));
        let rels = |n: usize| {
            format!(
                "<Relationships>{}</Relationships>",
                r#"<Relationship Id="r" Target="a"/>"#.repeat(n)
            )
        };
        let read = parse_rels(&part, rels(1_000).as_bytes()).unwrap();
        assert_eq!(read.len(), 1_000);
        assert_eq!(read[0].target.len(), 4_002);
        let refused = parse_rels(&part, rels(5_000).as_bytes()).unwrap_err();
        assert!(refused.to_string().contains("bytes"), "{refused}");
    }

    #[test]
    fn what_finding_a_part_s_relationships_takes_is_counted() {
        let list = |n: usize| -> Vec<RawRel> { (0..n).map(|i| rel(&format!("rId{i}"))).collect() };
        // Each named once: the first passes over one, the last over all of them.
        assert_eq!(in_reference_order(&many(100), &mut list(100)), 5_050);
        // One no relationship has passes over the whole list each time it is named.
        let unknown = format!("<p:sld>{}</p:sld>", r#"<p:x r:id="none"/>"#.repeat(7));
        assert_eq!(in_reference_order(&unknown, &mut list(100)), 700);
        // 1,000 pictures of their own on a slide are far below the bound, 40,000 past it.
        assert!(in_reference_order(&many(1_000), &mut list(1_000)) < LOOKUP_STEPS / 1_000);
        assert!(in_reference_order(&many(40_000), &mut list(40_000)) > LOOKUP_STEPS);
    }

    /// Ordering reads each part once: a part naming many relationships takes time in proportion
    /// to its size.
    #[test]
    fn a_part_naming_many_relationships_is_read_in_one_pass() {
        let n = 40_000;
        let xml = many(n);
        let ids: Vec<String> = (0..n).map(|i| format!("rId{i}")).collect();
        let mut rels: Vec<RawRel> = ids.iter().map(|id| rel(id)).collect();
        let started = Instant::now();
        in_reference_order(&xml, &mut rels);
        let took = started.elapsed();
        assert_eq!(rels[0].id, format!("rId{}", n - 1));
        assert!(took < Duration::from_secs(2), "{took:?}");
    }
}
