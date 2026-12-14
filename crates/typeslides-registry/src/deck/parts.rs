//! Themes, masters, layouts and slides.

use std::collections::BTreeSet;

use typeslides_model::timing::repaired_by_powerpoint;

use super::narration::Narrated;
use super::*;
use crate::kinds::{MASTER, SLIDE, layout_id};
use crate::narration::mark_narration;

impl Builder<'_> {
    /// A theme part and what it refers to: pictures in its fill styles.
    pub(super) fn theme(
        &mut self,
        node: &Node,
        key: &str,
    ) -> (a::OfficeStyleSheet, Vec<Relationship>) {
        self.part("a:CT_OfficeStyleSheet", "a:theme", node, key)
    }

    pub(super) fn theme_override(&mut self, node: &Node) -> a::BaseStylesOverride {
        self.settings(node, "a:CT_BaseStylesOverride", "a:themeOverride")
    }

    /// Records where the master `master`, built of `node`, and each of its layouts are written:
    /// the master's element and its `Layout` children, in order.
    pub(super) fn record_roots(&mut self, node: &Node, master: &Master) {
        self.sites
            .roots
            .insert(PartId::new(MASTER, &master.key), Site::from(node));
        let layouts = node.children.iter().filter_map(|child| match child {
            Child::Node(n) if n.component == "Layout" => Some(n),
            _ => None,
        });
        for (layout, n) in master.layouts.iter().zip(layouts) {
            self.sites
                .roots
                .insert(layout_id(&master.key, &layout.key), Site::from(&**n));
        }
    }

    pub(super) fn master(&mut self, node: &Node, index: usize) -> Master {
        let key = match node.props.get("id") {
            Some(Prop::String(s)) => s.clone(),
            _ => {
                self.finding(Code::RequiredMissing, node, "a Master needs an id".into());
                format!("master{index}")
            }
        };
        let mut props = node.props.clone();
        props.remove("id");
        let root = take_root_props(&mut props);
        props
            .entry("clrMap".into())
            .or_insert_with(default_color_map);
        let mut theme = None;
        let mut layouts = Vec::new();
        let mut layout_keys = BTreeSet::new();
        let mut shapes = Vec::new();
        for (slot, child) in self.slotted("Master", node) {
            match (slot, child) {
                ("theme", Child::Node(n)) => {
                    self.sites
                        .themes
                        .insert(PartId::new(MASTER, &key), Site::from(n));
                    theme = Some(self.theme(n, &format!("theme:{key}")));
                }
                ("layouts", Child::Node(n)) => {
                    self.check_layout_key(n, &mut layout_keys);
                    let layout = self.layout(n, index, &key, layouts.len(), &root);
                    layouts.push(layout)
                }
                (_, other) => shapes.push(other.clone()),
            }
        }
        let (theme, theme_rels) = theme.unwrap_or_else(|| {
            self.finding(
                Code::RequiredMissing,
                node,
                format!("Master {key:?} has no Theme"),
            );
            Default::default()
        });
        let id = PartId::new(MASTER, &key);
        let shapes = self.laid_out(PartRef::Master(index), &id, node, &root, shapes);
        let tree = self.with_shape_tree("p:CT_SlideMaster", node, props, shapes);
        let (master, rels) = self.part(
            "p:CT_SlideMaster",
            "p:sldMaster",
            &tree,
            &format!("master:{key}"),
        );
        Master {
            key,
            master,
            rels,
            theme,
            theme_rels,
            layouts,
        }
    }

    /// `key-duplicate` for a layout whose JSX `key` an earlier layout of its master states:
    /// the two stand at one element path, so an edit cannot tell them apart. Each layout is a
    /// part of its own, which the writer's check of one part never sees together; a layout's
    /// `id` is checked over the whole deck in [`layout`](Self::layout), a `key` only among
    /// the layouts of one master, whose element paths it names.
    fn check_layout_key(&mut self, node: &Node, seen: &mut BTreeSet<String>) {
        self.check_sibling_key(node, seen, "layouts of one master");
    }

    /// `key-duplicate` for a master whose JSX `key` an earlier master of the deck states, for
    /// the same reason as two layouts of one master: the two stand at one element path.
    /// The masters of a deck are the Presentation's own children, so `seen` holds the keys of
    /// every master built before this one. This runs before each master is built or taken
    /// from the memo, never inside the master's build: a master taken from the memo replays
    /// the findings recorded when it was built, and whether its key repeats an earlier
    /// master's is not an input of that master.
    pub(super) fn check_master_key(&mut self, node: &Node, seen: &mut BTreeSet<String>) {
        self.check_sibling_key(node, seen, "masters");
    }

    /// `key-duplicate` at `node` when `seen`, the keys of the siblings before it in one
    /// scope, already holds its JSX `key`. `siblings` names the scope in the message.
    fn check_sibling_key(&mut self, node: &Node, seen: &mut BTreeSet<String>, siblings: &str) {
        let Some(key) = &node.key else {
            return;
        };
        if seen.insert(key.clone()) {
            return;
        }
        self.writer.report(
            Diagnostic::new(
                Code::KeyDuplicate,
                format!("two {siblings} have the key {key:?}"),
            )
            .actual(key.as_str())
            .at(node),
        );
    }

    fn layout(
        &mut self,
        node: &Node,
        master: usize,
        master_key: &str,
        index: usize,
        master_root: &BTreeMap<String, Prop>,
    ) -> Layout {
        let key = match node.props.get("id") {
            Some(Prop::String(s)) => s.clone(),
            _ => {
                self.finding(Code::RequiredMissing, node, "a Layout needs an id".into());
                format!("layout{index}")
            }
        };
        let mut props = node.props.clone();
        props.remove("id");
        let mut root = master_root.clone();
        root.extend(take_root_props(&mut props));
        let part = PartRef::Layout {
            master,
            layout: index,
        };
        let mut theme_override = None;
        let mut children = Vec::new();
        for (slot, child) in self.slotted("Layout", node) {
            match (slot, child) {
                ("themeOverride", Child::Node(n)) => {
                    theme_override = Some(self.theme_override(n));
                }
                (_, other) => children.push(other.clone()),
            }
        }
        let id = layout_id(master_key, &key);
        let shapes = self.laid_out(part, &id, node, &root, children);
        if self.layout_roots.contains_key(&key) {
            self.writer.report(
                Diagnostic::new(
                    Code::KeyDuplicate,
                    format!("two layouts have the id {key:?}"),
                )
                .prop("id")
                .actual(key.as_str())
                .at(node),
            );
        }
        self.layout_roots.insert(key.clone(), root);
        let tree = self.with_shape_tree("p:CT_SlideLayout", node, props, shapes);
        let (layout, rels) = self.part(
            "p:CT_SlideLayout",
            "p:sldLayout",
            &tree,
            &format!("layout:{key}"),
        );
        Layout {
            key,
            layout,
            rels,
            theme_override,
        }
    }

    /// The slide `node` builds at `index`, and where its comments were written
    /// ([`CommentSites`]).
    pub(super) fn slide(&mut self, node: &Node, index: usize) -> (Slide, CommentSites) {
        let key = node
            .key
            .clone()
            .unwrap_or_else(|| format!("slide{}", index + 1));
        let mut props = node.props.clone();
        let layout = match props.remove("layout") {
            Some(Prop::String(s)) => s,
            _ => {
                self.finding(
                    Code::RequiredMissing,
                    node,
                    format!("Slide {key:?} names no layout"),
                );
                String::new()
            }
        };
        let mut notes = None;
        let mut comments = Vec::new();
        let mut legacy_comments = Vec::new();
        let mut comment_sites = Vec::new();
        let mut legacy_sites = Vec::new();
        let mut timing = None;
        let mut narration = None;
        let mut theme_override = None;
        let mut shapes = Vec::new();
        let timing_component = self.registry.component_name("p:CT_SlideTiming");
        for (slot, child) in self.slotted("Slide", node) {
            match (slot, child) {
                ("notes", Child::Node(n)) => notes = Some(self.notes(n, &key)),
                ("themeOverride", Child::Node(n)) => {
                    theme_override = Some(self.theme_override(n));
                }
                ("timing", Child::Node(n)) => timing = Some(Node::clone(n)),
                ("narration", Child::Node(n)) => narration = Some(Node::clone(n)),
                ("comments", Child::Node(n)) => {
                    let index = comments.len();
                    comments.push(self.comment(n, &key, index));
                    comment_sites.push(Some(Site::from(&**n)));
                }
                ("legacyComments", Child::Node(n)) => {
                    let at = legacy_comments.len();
                    legacy_comments.push(self.legacy_comment(n, &key, at));
                    legacy_sites.push(Some(Site::from(&**n)));
                }
                // Comments written as the comments part, as an imported deck writes them: each
                // comment's site is the list's, and its place in the list is its place among
                // the comments the list's site gives.
                ("commentList", Child::Node(n)) => {
                    let list: p188::CommentList =
                        self.settings(n, "p188:CT_CommentList", "p188:cmLst");
                    comment_sites.extend(list.cm.iter().map(|_| Some(Site::from(&**n))));
                    comments.extend(list.cm);
                }
                ("legacyCommentList", Child::Node(n)) => {
                    let list: p::CommentList = self.settings(n, "p:CT_CommentList", "p:cmLst");
                    legacy_sites.extend(list.cm.iter().map(|_| Some(Site::from(&**n))));
                    legacy_comments.extend(list.cm);
                }
                (_, other) => shapes.push(other.clone()),
            }
        }
        let narrated = narration
            .as_ref()
            .and_then(|n| self.narration(n, &key, &mut props, &mut shapes));
        // A slide that writes its timing as its schema prop (an imported slide) has its
        // narration's nodes added to that timing, which is otherwise written as it stands.
        let mut timing_prop = false;
        if narrated.is_some()
            && timing.is_none()
            && let Some(Prop::Object(mut t)) = props.remove("timing")
        {
            // The timing is read on its own, before the slide's shapes are written: the shapes
            // it names by key are named by the IDs they declare.
            let mut ids = BTreeMap::new();
            declared_ids(&shapes, &mut ids);
            for value in t.values_mut() {
                with_shape_ids(value, &ids);
            }
            let mut written = Node::new(timing_component.clone());
            written.props = t;
            written.source = node.source.clone();
            written.path = node.path.clone();
            timing = Some(written);
            timing_prop = true;
        }
        let mut root = self.layout_roots.get(&layout).cloned().unwrap_or_default();
        root.extend(take_root_props(&mut props));
        let id = PartId::new(SLIDE, &key);
        let shapes = self.laid_out(PartRef::Slide(index), &id, node, &root, shapes);
        let mut tree = self.with_shape_tree("p:CT_Slide", node, props, shapes.clone());
        if let Some(t) = timing.as_mut().filter(|_| !timing_prop) {
            builds::add_build_list(self.registry, t, &shapes);
        }
        let (timing, errors) =
            builds::add_media_timing(self.registry, timing, &shapes, &timing_component);
        for mut e in errors {
            e.message = format!("slide {key:?}: {}", e.message);
            self.writer.report(e);
        }
        let timing = match (&narration, &narrated) {
            (Some(n), Some(narrated)) => {
                self.narration_timing(n, timing, narrated, &timing_component)
            }
            _ => timing,
        };
        if let Some(timing) = timing {
            tree.children.push(Child::from(timing));
        }
        let (mut slide, rels): (p::Slide, _) =
            self.part("p:CT_Slide", "p:sld", &tree, &format!("slide:{key}"));
        // A narration's strokes are marked as narration, as PowerPoint saves them.
        if narrated.as_ref().is_some_and(Narrated::has_ink) {
            mark_narration(&mut slide, &rels);
        }
        if let Some(why) = slide.timing.as_deref().and_then(repaired_by_powerpoint) {
            self.writer.report(
                Problem::new(
                    Code::PartInvalid,
                    format!(
                        "slide {key:?}: its timing holds {why}, which PowerPoint repairs by \
                         dropping the slide's timing"
                    ),
                )
                .at(node),
            );
        }
        comment_sites.extend(legacy_sites);
        (
            Slide {
                key,
                layout,
                slide,
                rels,
                theme_override,
                notes,
                comments,
                legacy_comments,
            },
            comment_sites.into(),
        )
    }
}

/// The shape ID each keyed shape of `shapes` and of their groups declares (`cNvPr@id`), by its
/// key, as an imported slide writes both.
fn declared_ids(shapes: &[Child], out: &mut BTreeMap<String, String>) {
    for child in shapes {
        let Child::Node(n) = child else {
            continue;
        };
        if let Some(key) = &n.key
            && let Some(id) = n.props.values().find_map(|v| match v {
                Prop::Object(nv) => match nv.get("cNvPr") {
                    Some(Prop::Object(c)) => match c.get("id") {
                        Some(Prop::Number(id)) => Some(id.to_string()),
                        Some(Prop::String(id)) => Some(id.clone()),
                        _ => None,
                    },
                    _ => None,
                },
                _ => None,
            })
        {
            out.insert(key.clone(), id);
        }
        declared_ids(&n.children, out);
    }
}

/// `value` with each shape it names by key (`spid`) named by the ID in `ids` instead.
fn with_shape_ids(value: &mut Prop, ids: &BTreeMap<String, String>) {
    match value {
        Prop::Object(entries) => {
            for (name, v) in entries.iter_mut() {
                match v {
                    Prop::String(key) if name == "spid" => {
                        if let Some(id) = ids.get(key.as_str()) {
                            *key = id.clone();
                        }
                    }
                    other => with_shape_ids(other, ids),
                }
            }
        }
        Prop::List(items) => {
            for item in items {
                with_shape_ids(item, ids);
            }
        }
        _ => {}
    }
}
