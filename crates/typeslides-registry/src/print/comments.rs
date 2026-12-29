//! A slide's modern comments as `Comment` elements: each one whose every field the component
//! carries, the others kept in the slide's comments list in their places.

use typeslides_model::deck::Slide;
use typeslides_model::slide_ids::{FIRST_SLIDE_ID, slide_anchor, written_creation_id};

use super::*;
use crate::deck::{AuthorIndex, COMPLETE, is_braced_guid};
use crate::restructure::units::length;
use crate::restructure::{Colors, fold_paragraphs};

impl Printer<'_> {
    /// The children the comments of the slide at `index` print as, in order: a `Comment` for
    /// each comment the component carries whole, and a comments list for each run of the
    /// others.
    pub(super) fn slide_comments(&mut self, index: usize, slide: &Slide) -> Vec<Child> {
        let anchor = slide_anchor(
            written_creation_id(&slide.slide, &slide.key),
            FIRST_SLIDE_ID + index as i64,
        );
        let rels = &slide.comment_rels;
        if !rels.is_empty() {
            let list = p188::CommentList {
                cm: slide.comments.clone(),
                ..Default::default()
            };
            let xml = typecore_ooxml::write_fragment(&list, "p188:cmLst");
            self.unnamed("a slide's comments", &xml, rels);
        }
        let mut out = Vec::new();
        let mut raw: Vec<p188::Comment> = Vec::new();
        for c in &slide.comments {
            match self.comment(c, &anchor, rels) {
                Some(node) => {
                    self.raw_comments(&mut raw, &mut out, rels);
                    out.push(Child::from(node));
                }
                None => raw.push(c.clone()),
            }
        }
        self.raw_comments(&mut raw, &mut out, rels);
        out
    }

    /// The comments of `raw`, which refer to files and addresses through `rels`, as one comments
    /// list, which leaves `raw` empty.
    fn raw_comments(
        &mut self,
        raw: &mut Vec<p188::Comment>,
        out: &mut Vec<Child>,
        rels: &[Relationship],
    ) {
        if raw.is_empty() {
            return;
        }
        let list = p188::CommentList {
            cm: std::mem::take(raw),
            ..Default::default()
        };
        out.push(Child::from(self.node(&list, "p188:cmLst", rels)));
    }

    /// `c` as a `Comment`, when building the element gives `c` back field for field: its GUID,
    /// an author the deck's authors list names once, its time, status, place, text and
    /// replies, and the slide's own anchor or none. `rels` is what the slide's comments refer
    /// to.
    fn comment(
        &mut self,
        c: &p188::Comment,
        anchor: &p188::CommentChoiceChoice,
        rels: &[Relationship],
    ) -> Option<Node> {
        let id = c.id.as_deref().filter(|id| is_braced_guid(id))?;
        let (author, initials) = self.listed(c.author_id.as_deref()?)?;
        let created = c.created.as_deref()?;
        let resolved = matches!(c.status, Some(p188::CommentStatus::Resolved));
        let mut replies = Vec::new();
        for r in c.reply_lst.iter().flat_map(|l| &l.reply) {
            replies.push(Prop::Object(self.reply(r, rels)?));
        }
        let expected = p188::Comment {
            id: c.id.clone(),
            author_id: c.author_id.clone(),
            status: c.status.clone(),
            complete: resolved.then_some(COMPLETE),
            created: c.created.clone(),
            pos: c.pos.as_ref().map(|p| {
                Box::new(a::Point2D {
                    x: p.x,
                    y: p.y,
                    ..Default::default()
                })
            }),
            reply_lst: c.reply_lst.as_ref().map(|l| {
                Box::new(p188::CommentReplyList {
                    reply: l.reply.clone(),
                    ..Default::default()
                })
            }),
            tx_body: c.tx_body.clone(),
            choice: c.choice.clone(),
            ..Default::default()
        };
        if expected != *c || c.choice.as_ref().is_some_and(|choice| choice != anchor) {
            return None;
        }
        let body = self.comment_body(c.tx_body.as_deref()?, rels)?;
        if !body
            .iter()
            .all(|child| matches!(child, Child::Node(n) if n.component == "P"))
        {
            return None;
        }
        let mut node = Node::new("Comment")
            .prop("id", Prop::String(id.into()))
            .prop("author", Prop::String(author));
        if let Some(i) = initials {
            node = node.prop("initials", Prop::String(i));
        }
        node = node.prop("created", Prop::String(created.into()));
        if let Some(status) = &c.status {
            let status = match status {
                p188::CommentStatus::Active => "active",
                p188::CommentStatus::Resolved => "resolved",
                p188::CommentStatus::Closed => "closed",
                p188::CommentStatus::Unknown(_) => return None,
            };
            node = node.prop("status", Prop::String(status.into()));
        }
        if let Some(pos) = c.pos.as_deref() {
            let (x, y) = (pos.x?, pos.y?);
            let point = [
                ("x".to_string(), Prop::String(length(x.0))),
                ("y".to_string(), Prop::String(length(y.0))),
            ];
            node = node.prop("pos", Prop::Object(point.into_iter().collect()));
        }
        if c.reply_lst.is_some() {
            node = node.prop("replies", Prop::List(replies));
        }
        node.children = body.into();
        Some(node)
    }

    /// A reply as the object a `Comment`'s `replies` lists, when building it gives the reply
    /// back: its GUID, a listed author, its time and its text as one plain paragraph.
    fn reply(
        &mut self,
        r: &p188::CommentReply,
        rels: &[Relationship],
    ) -> Option<BTreeMap<String, Prop>> {
        let id = r.id.as_deref().filter(|id| is_braced_guid(id))?;
        let (author, initials) = self.listed(r.author_id.as_deref()?)?;
        let created = r.created.as_deref()?;
        let expected = p188::CommentReply {
            id: r.id.clone(),
            author_id: r.author_id.clone(),
            created: r.created.clone(),
            tx_body: r.tx_body.clone(),
            ..Default::default()
        };
        if expected != *r {
            return None;
        }
        let text = match &self.comment_body(r.tx_body.as_deref()?, rels)?[..] {
            [Child::Node(p)] if p.component == "P" && p.props.is_empty() => match &p.children[..] {
                [Child::Text(t)] => t.clone(),
                _ => return None,
            },
            _ => return None,
        };
        let mut o = BTreeMap::new();
        o.insert("id".to_string(), Prop::String(id.into()));
        o.insert("author".to_string(), Prop::String(author));
        if let Some(i) = initials {
            o.insert("initials".to_string(), Prop::String(i));
        }
        o.insert("created".to_string(), Prop::String(created.into()));
        o.insert("text".to_string(), Prop::String(text));
        Some(o)
    }

    /// The name and initials of the author `author_id` of the deck's authors list, when a
    /// `Comment` naming them resolves to that author again.
    fn listed(&self, author_id: &str) -> Option<(String, Option<String>)> {
        let authors = &self.deck.authors;
        let index = self.authors.get_or_init(|| AuthorIndex::of(authors));
        let a = index.author(authors, author_id)?;
        let name = a.name.clone()?;
        (index.id_of(authors, &name, a.initials.as_deref()) == Some(author_id))
            .then(|| (name, a.initials.clone()))
    }

    /// The paragraphs of a comment's text as `P` children, when its body is the one a
    /// `Comment` writes: empty body properties and list style, and paragraphs the conveniences
    /// write.
    fn comment_body(&mut self, body: &a::TextBody, rels: &[Relationship]) -> Option<Vec<Child>> {
        let mut node = self.node(body, "p188:txBody", rels);
        let p = node.props.remove("p")?;
        let written: BTreeMap<String, Prop> = [
            ("bodyPr".to_string(), Prop::Bool(true)),
            ("lstStyle".to_string(), Prop::Bool(true)),
        ]
        .into_iter()
        .collect();
        if node.props != written || !node.children.is_empty() {
            return None;
        }
        fold_paragraphs(&p, Colors { scheme: false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PRESENTATION_COMPONENTS;
    use crate::growth::{grows_with_its_size, time_of};

    #[test]
    fn comments_do_not_each_go_through_the_authors() {
        grows_with_its_size("comments by authors of their own", |count| {
            let authors = (0..count)
                .map(|n| p188::Author {
                    id: Some(format!("{{{n}}}")),
                    name: Some(format!("Author {n:06}")),
                    initials: Some("A".into()),
                    ..Default::default()
                })
                .collect();
            let deck = Deck {
                authors,
                ..Default::default()
            };
            let registry = Registry::new(&PRESENTATION_COMPONENTS);
            let rules = KeyRules::default();
            time_of(|| {
                let printer = Printer::new(&registry, &deck, &rules);
                for n in 0..count {
                    let (name, _) = printer
                        .listed(&format!("{{{n}}}"))
                        .expect("an author listed once");
                    assert_eq!(name, format!("Author {n:06}"));
                }
            })
        });
    }
}
