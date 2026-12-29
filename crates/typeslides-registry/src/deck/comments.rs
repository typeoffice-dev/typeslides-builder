//! Comments and the text properties they read.

use super::*;

impl Builder<'_> {
    /// A text prop, reporting a value of another kind.
    fn text_prop(&mut self, node: &Node, key: &str, name: &str) -> Option<String> {
        match node.props.get(name) {
            Some(Prop::String(s)) => Some(s.clone()),
            None => None,
            Some(other) => {
                self.finding(
                    Code::ValueInvalid,
                    node,
                    format!("{key}: {name} is text, not {other:?}"),
                );
                None
            }
        }
    }

    /// A required text prop.
    pub(super) fn required_text(
        &mut self,
        node: &Node,
        key: &str,
        name: &str,
        what: &str,
    ) -> String {
        self.text_prop(node, key, name).unwrap_or_else(|| {
            self.finding(
                Code::RequiredMissing,
                node,
                format!("{key}: a {what} needs {name}"),
            );
            String::new()
        })
    }

    /// `{ x, y }` as a point in EMU.
    fn point(&mut self, node: &Node, key: &str, value: &Prop) -> a::Point2D {
        let coordinate = |axis: &str| {
            let Prop::Object(o) = value else {
                return None;
            };
            let v = o.get(axis)?;
            units::lexical("units::Emu", v).ok()?.parse::<i64>().ok()
        };
        let (x, y) = (coordinate("x"), coordinate("y"));
        if x.is_none() || y.is_none() {
            self.finding(
                Code::ValueInvalid,
                node,
                format!("{key}: pos is {{ x, y }} with lengths"),
            );
        }
        a::Point2D {
            x: x.map(Emu),
            y: y.map(Emu),
            ..Default::default()
        }
    }

    /// The ID of the comment author `name`: the one author of the deck's authors list named so
    /// (with `initials`, when given), or else the author made from the name, added when first
    /// met.
    pub(super) fn author(&mut self, name: &str, initials: Option<String>) -> String {
        let call = match self.imported_authors.id_of(name, initials.as_deref()) {
            Some(id) => AuthorCall {
                name: Arc::from(name),
                initials: initials.map(Arc::from),
                id: Arc::from(id),
                listed: true,
            },
            None => AuthorCall {
                name: Arc::from(name),
                initials: initials.map(Arc::from),
                id: Arc::from(guid(&format!("author:{name}"))),
                listed: false,
            },
        };
        let id = call.id.to_string();
        self.list_author(&call);
        self.author_calls.push(call);
        id
    }

    /// Lists the author `call` resolved to among the deck's comment authors when first met and
    /// not one of the deck's listed authors: what a fresh build does for each author it
    /// resolves and a kept slide, whose listed authors stand as they were, does again for the
    /// authors it resolved.
    pub(super) fn list_author(&mut self, call: &AuthorCall) {
        if !call.listed
            && !self
                .authors
                .iter()
                .any(|a| a.id.as_deref() == Some(&*call.id))
        {
            self.authors.push(p188::Author {
                id: Some(call.id.to_string()),
                name: Some(call.name.to_string()),
                initials: call.initials.as_deref().map(str::to_string),
                user_id: Some(call.name.to_string()),
                provider_id: Some("None".into()),
                ..Default::default()
            });
        }
    }

    /// The ID of the legacy comment author `author`, added when first met with `initials`,
    /// and the index the author's next comment takes.
    pub(super) fn legacy_author(&mut self, author: &str, initials: &str) -> (Option<i64>, i64) {
        let at = match self
            .legacy_authors
            .iter()
            .position(|(a, _)| a.name.as_deref() == Some(author))
        {
            Some(i) => i,
            None => {
                let id = self.legacy_authors.len() as i64;
                self.legacy_authors.push((
                    p::CommentAuthor {
                        id: Some(id),
                        name: Some(author.to_string()),
                        initials: Some(initials.to_string()),
                        last_idx: Some(0),
                        clr_idx: Some(id),
                        ..Default::default()
                    },
                    1,
                ));
                self.legacy_authors.len() - 1
            }
        };
        let (entry, next) = &mut self.legacy_authors[at];
        let idx = *next;
        *next += 1;
        (entry.id, idx)
    }

    /// A comment's text: its child paragraphs, or its text children as one paragraph. What its
    /// words refer to joins `rels`, the relationships of the slide's comments.
    fn comment_body(
        &mut self,
        node: &Node,
        key: &str,
        children: &[Child],
        rels: &mut Vec<Relationship>,
    ) -> a::TextBody {
        let registry = self.registry;
        let has_paragraphs = children
            .iter()
            .any(|c| matches!(c, Child::Node(n) if n.component == "P"));
        let mut body = Node::new(registry.component_name("a:CT_TextBody"));
        body.source = node.source.clone();
        // An empty list style, as PowerPoint 16.114 writes every comment and reply it saves.
        body.props.insert("bodyPr".into(), Prop::Bool(true));
        body.props.insert("lstStyle".into(), Prop::Bool(true));
        if has_paragraphs {
            body.children = children.to_vec().into();
        } else {
            let mut paragraph = Node::new("P");
            paragraph.children = children.to_vec().into();
            body.children.push(Child::from(paragraph));
        }
        self.piece("a:CT_TextBody", "p188:txBody", &body, key, rels)
    }

    /// The GUID of a comment or a reply: the `id` it states, which keeps the GUID PowerPoint
    /// or the editor gave it, or else one made from `key`. An `id` that is not a braced GUID is
    /// a finding, which refuses the deck.
    fn comment_id(&mut self, node: &Node, key: &str) -> String {
        match self.text_prop(node, key, "id") {
            Some(id) if is_braced_guid(&id) => id,
            Some(id) => {
                self.finding(
                    Code::ValueInvalid,
                    node,
                    format!("{key}: id is a braced GUID like {{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}}, not {id:?}"),
                );
                guid(key)
            }
            None => guid(key),
        }
    }

    /// A comment: its author, when it was made, where it sits, its text and its replies,
    /// whose list is written whenever `replies` is, empty or not. The package writer anchors it
    /// to the slide. `rels` holds what the slide's comments refer to.
    pub(super) fn comment(
        &mut self,
        node: &Node,
        slide: &str,
        index: usize,
        rels: &mut Vec<Relationship>,
    ) -> p188::Comment {
        let name = node.key.clone().unwrap_or_else(|| index.to_string());
        let key = format!("comment:{slide}:{name}");
        for prop in node.props.keys() {
            if ![
                "id", "author", "initials", "created", "status", "pos", "replies",
            ]
            .contains(&prop.as_str())
            {
                self.unknown_prop(node, &key, "Comment", prop);
            }
        }
        let author = self.required_text(node, &key, "author", "Comment");
        let initials = self.text_prop(node, &key, "initials");
        let author_id = self.author(&author, initials);
        let created = self.required_text(node, &key, "created", "Comment");
        let status = match self.text_prop(node, &key, "status").as_deref() {
            None => None,
            Some("active") => Some(p188::CommentStatus::Active),
            Some("resolved") => Some(p188::CommentStatus::Resolved),
            Some("closed") => Some(p188::CommentStatus::Closed),
            Some(other) => {
                self.finding(
                    Code::EnumInvalid,
                    node,
                    format!("{key}: status is active, resolved or closed, not {other:?}"),
                );
                None
            }
        };
        let pos = node
            .props
            .get("pos")
            .map(|v| Box::new(self.point(node, &key, v)));
        let body = self.comment_body(node, &key, &node.children, rels);
        let tx_body = Some(Box::new(body));
        let mut replies = Vec::new();
        // A reply list written, even an empty one, is written as the comment's reply list:
        // PowerPoint keeps an empty `p188:replyLst` once a comment's last reply is deleted.
        let listed = matches!(node.props.get("replies"), Some(Prop::List(_)));
        match node.props.get("replies") {
            None => {}
            Some(Prop::List(list)) => {
                for (i, reply) in list.iter().enumerate() {
                    let reply_key = format!("{key}:reply:{i}");
                    let Prop::Object(o) = reply else {
                        self.finding(
                            Code::ValueInvalid,
                            node,
                            format!("{reply_key}: a reply is {{ author, created, text }}"),
                        );
                        continue;
                    };
                    let mut r = Node::new("Reply");
                    r.props = o.clone();
                    r.source = node.source.clone();
                    let author = self.required_text(&r, &reply_key, "author", "reply");
                    let initials = self.text_prop(&r, &reply_key, "initials");
                    let author_id = self.author(&author, initials);
                    let created = self.required_text(&r, &reply_key, "created", "reply");
                    let text = self.required_text(&r, &reply_key, "text", "reply");
                    let id = self.comment_id(&r, &reply_key);
                    let body = self.comment_body(&r, &reply_key, &[Child::Text(text)], rels);
                    let tx_body = Some(Box::new(body));
                    replies.push(p188::CommentReply {
                        id: Some(id),
                        author_id: Some(author_id),
                        created: Some(created),
                        tx_body,
                        ..Default::default()
                    });
                }
            }
            Some(_) => self.finding(
                Code::ValueInvalid,
                node,
                format!("{key}: replies is a list"),
            ),
        }
        let id = self.comment_id(node, &key);
        // A resolved thread is written complete, as PowerPoint writes it.
        let complete = matches!(status, Some(p188::CommentStatus::Resolved)).then_some(COMPLETE);
        p188::Comment {
            id: Some(id),
            author_id: Some(author_id),
            status,
            complete,
            created: Some(created),
            pos,
            reply_lst: listed.then(|| {
                Box::new(p188::CommentReplyList {
                    reply: replies,
                    ..Default::default()
                })
            }),
            tx_body,
            ..Default::default()
        }
    }

    /// A legacy comment: its author, when it was made, where it sits in the file's own
    /// units, and its text.
    /// A legacy comment, the `at`th of its slide's legacy comments.
    pub(super) fn legacy_comment(&mut self, node: &Node, slide: &str, at: usize) -> p::Comment {
        let key = format!("legacy-comment:{slide}");
        for prop in node.props.keys() {
            if !["author", "initials", "created", "pos"].contains(&prop.as_str()) {
                self.unknown_prop(node, &key, "LegacyComment", prop);
            }
        }
        let author = self.required_text(node, &key, "author", "LegacyComment");
        let initials = self.text_prop(node, &key, "initials").unwrap_or_else(|| {
            author
                .split_whitespace()
                .filter_map(|w| w.chars().next())
                .collect()
        });
        let created = self.text_prop(node, &key, "created");
        self.legacy_calls
            .push((at, author.clone(), initials.clone()));
        let (author_id, idx) = self.legacy_author(&author, &initials);
        let pos = match node.props.get("pos") {
            Some(Prop::Object(o)) => {
                let coordinate = |axis: &str| match o.get(axis) {
                    Some(Prop::Number(n)) if n.fract() == 0.0 => Some(*n as i64),
                    _ => None,
                };
                match (coordinate("x"), coordinate("y")) {
                    (Some(x), Some(y)) => Some((x, y)),
                    _ => None,
                }
            }
            None => Some((0, 0)),
            _ => None,
        };
        let pos = pos.unwrap_or_else(|| {
            self.finding(
                Code::ValueInvalid,
                node,
                format!("{key}: pos is {{ x, y }} with whole numbers in the file's units"),
            );
            (0, 0)
        });
        let text: String = node
            .children
            .iter()
            .filter_map(|c| match c {
                Child::Text(t) => Some(t.as_str()),
                Child::Node(n) => {
                    self.writer.finding(
                        Code::ChildNotAllowed,
                        n,
                        format!("{key}: a LegacyComment holds plain text"),
                    );
                    None
                }
            })
            .collect();
        p::Comment {
            author_id,
            dt: created,
            idx: Some(idx),
            pos: Some(Box::new(a::Point2D {
                x: Some(Emu(pos.0)),
                y: Some(Emu(pos.1)),
                ..Default::default()
            })),
            text: Some(text),
            ..Default::default()
        }
    }
}

/// A comment author asked for by name and initials, and the ID the ask resolved to: one of
/// the deck's listed authors (`listed`) or the author made from the name.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct AuthorCall {
    pub(super) name: Arc<str>,
    pub(super) initials: Option<Arc<str>>,
    pub(super) id: Arc<str>,
    pub(super) listed: bool,
}

/// The `complete` of a resolved comment: 100% in thousandths of a percent.
pub(crate) const COMPLETE: i64 = 100_000;

/// Whether `id` is a braced GUID: `{`, then hexadecimal groups of 8, 4, 4, 4 and 12 digits
/// joined by hyphens, then `}`.
pub(crate) fn is_braced_guid(id: &str) -> bool {
    let Some(inner) = id.strip_prefix('{').and_then(|s| s.strip_suffix('}')) else {
        return false;
    };
    let groups: Vec<&str> = inner.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(g, n)| g.len() == n && g.chars().all(|c| c.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PRESENTATION_COMPONENTS;
    use crate::growth::{grows_with_its_size, time_of};

    #[test]
    fn comments_do_not_each_go_through_the_listed_authors() {
        let registry = Registry::new(&PRESENTATION_COMPONENTS);
        grows_with_its_size("comments by listed authors of their own", |count| {
            let listed: Vec<p188::Author> = (0..count)
                .map(|n| p188::Author {
                    id: Some(format!("{{{n}}}")),
                    name: Some(format!("Author {n:06}")),
                    ..Default::default()
                })
                .collect();
            time_of(|| {
                let writer = Writer::new(&registry, &registry);
                let mut builder = Builder::new(&registry, writer, (1, 1), None);
                builder.imported_authors = Arc::new(ListedAuthors::of(listed.clone()));
                for n in 0..count {
                    assert_eq!(
                        builder.author(&format!("Author {n:06}"), None),
                        format!("{{{n}}}")
                    );
                }
            })
        });
    }
}
