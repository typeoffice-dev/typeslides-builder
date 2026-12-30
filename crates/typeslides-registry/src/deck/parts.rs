//! Themes, masters, layouts and slides.

use std::collections::BTreeSet;

use typeslides_model::placeholders::LayoutSlots;
use typeslides_model::timing::{lost_bookmark, repaired_by_powerpoint};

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

    /// The theme override of the part `owner` and what it refers to: pictures in its fill
    /// styles.
    pub(super) fn theme_override(&mut self, node: &Node, owner: &str) -> ThemeOverride {
        let key = format!("themeOverride:{owner}");
        let (styles, rels) = self.part("a:CT_BaseStylesOverride", "a:themeOverride", node, &key);
        ThemeOverride { styles, rels }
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
                    theme_override = Some(self.theme_override(n, &format!("layout:{key}")));
                }
                (_, other) => children.push(other.clone()),
            }
        }
        let id = layout_id(master_key, &key);
        let shapes = self.laid_out(part, &id, node, &root, children);
        if self.layouts.contains_key(&key) {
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
        let tree = self.with_shape_tree("p:CT_SlideLayout", node, props, shapes);
        let (layout, rels): (p::SlideLayout, _) = self.part(
            "p:CT_SlideLayout",
            "p:sldLayout",
            &tree,
            &format!("layout:{key}"),
        );
        let slots = Arc::new(LayoutSlots::of(&layout));
        self.layouts
            .insert(key.clone(), LayoutGives { root, slots });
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
        let mut comment_rels = Vec::new();
        let mut legacy_comments = Vec::new();
        let mut comment_sites = Vec::new();
        let mut legacy_sites = Vec::new();
        let mut timing = None;
        let mut narration = None;
        let mut sounds = Vec::new();
        let mut sound_calls = 0;
        let mut theme_override = None;
        let mut shapes = Vec::new();
        let timing_component = self.registry.component_name("p:CT_SlideTiming");
        for (slot, child) in self.slotted("Slide", node) {
            match (slot, child) {
                ("notes", Child::Node(n)) => notes = Some(self.notes(n, &key)),
                ("themeOverride", Child::Node(n)) => {
                    theme_override = Some(self.theme_override(n, &format!("slide:{key}")));
                }
                ("timing", Child::Node(n)) => timing = Some(Node::clone(n)),
                // Its picture stands among the slide's shapes where the call does.
                ("narration", Child::Node(n)) => narration = Some((Node::clone(n), shapes.len())),
                ("sounds", Child::Node(n)) => {
                    sounds.extend(self.sound(n, &key, sound_calls, &mut shapes));
                    sound_calls += 1;
                }
                ("comments", Child::Node(n)) => {
                    let index = comments.len();
                    comments.push(self.comment(n, &key, index, &mut comment_rels));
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
                    let part = format!("comments:{key}");
                    let list: p188::CommentList = self.piece(
                        "p188:CT_CommentList",
                        "p188:cmLst",
                        n,
                        &part,
                        &mut comment_rels,
                    );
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
            .and_then(|(n, at)| self.narration(n, &key, &mut props, &mut shapes, *at));
        // A slide that writes its timing as its schema prop (an imported slide) has the nodes of
        // its narration and its sounds added to that timing, which is otherwise written as it
        // stands.
        let mut timing_prop = false;
        if (narrated.is_some() || !sounds.is_empty())
            && timing.is_none()
            && let Some(Prop::Object(t)) = props.remove("timing")
        {
            let mut written = Node::new(timing_component.clone());
            written.props = t;
            written.source = node.source.clone();
            written.path = node.path.clone();
            timing = Some(written);
            timing_prop = true;
        }
        let LayoutGives { mut root, slots } =
            self.layouts.get(&layout).cloned().unwrap_or_default();
        root.extend(take_root_props(&mut props));
        self.pair_with_layout(node, &slots, &mut shapes);
        let id = PartId::new(SLIDE, &key);
        let shapes = self.laid_out(PartRef::Slide(index), &id, node, &root, shapes);
        let mut tree = self.with_shape_tree("p:CT_Slide", node, props, shapes.clone());
        if let Some(t) = timing.as_mut().filter(|_| !timing_prop) {
            let built = builds::Shapes::of(self.registry, &shapes, self.language.as_deref());
            let problems = builds::add_build_list(t, &built);
            if built.language_read() {
                self.deck_reads.language = Some(StatedLanguage(self.language.clone()));
            }
            for problem in problems {
                self.writer.report(problem.at(&*t));
            }
        }
        let (timing, errors) = add_media_timing(self.registry, timing, &shapes, &timing_component);
        for mut e in errors {
            e.message = format!("slide {key:?}: {}", e.message);
            self.writer.report(e);
        }
        let recorded = narration.as_ref().map(|(n, _)| n).zip(narrated.as_ref());
        let component = &timing_component;
        let timing =
            self.timing_with_media(&sounds, recorded, &key, timing, component, timing_prop);
        if let Some(timing) = timing {
            tree.children.push(Child::from(self.saved_timing(timing)));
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
        if let Some(name) = lost_bookmark(&slide) {
            self.writer.report(
                Problem::new(
                    Code::PartInvalid,
                    format!(
                        "slide {key:?}: its timing plays a sound or a video from the bookmark \
                         {name:?}, which it does not have; PowerPoint offers to repair such a deck"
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
                comment_rels,
                legacy_comments,
            },
            comment_sites.into(),
        )
    }
}
