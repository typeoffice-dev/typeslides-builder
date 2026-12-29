//! The links in the words of a slide's comments, from an imported file into the deck's source and
//! back into a file.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Files;
use typecore_model::relationship::{ProductTarget, RelKind, RelTarget, Relationship};
use typecore_model::schema::a;
use typeslides_doc::{DeckModel, build, import_pptx};
use typeslides_model::deck::{Deck, SLIDE_RELATIONSHIP};
use typeslides_model::schema::p188;
use typeslides_pptx::{assemble, disassemble, read, write};

const DECK: &str = "../../testing/corpus/decks/powerpoint/comments-modern.pptx";
const ADDRESS: &str = "https://example.com/";

/// Where a link leads.
#[derive(Debug, Clone, PartialEq, Eq)]
enum To {
    Address(String),
    Slide(usize),
}

/// The bodies of `comments` and of the replies to them, in order.
fn bodies(comments: &mut [p188::Comment]) -> Vec<&mut a::TextBody> {
    let mut out = Vec::new();
    for comment in comments {
        out.extend(comment.tx_body.as_deref_mut());
        let replies = comment
            .reply_lst
            .iter_mut()
            .flat_map(|list| &mut list.reply);
        out.extend(replies.filter_map(|reply| reply.tx_body.as_deref_mut()));
    }
    out
}

/// The runs of `body`.
fn runs(body: &mut a::TextBody) -> impl Iterator<Item = &mut a::RegularTextRun> {
    let children = body.p.iter_mut().flat_map(|p| &mut p.choice);
    children.filter_map(|child| match child {
        a::TextParagraphChoiceChoice::R(run) => Some(&mut **run),
        _ => None,
    })
}

/// The linked words of the first slide's comments and replies, each with where its link leads.
fn links(deck: &Deck) -> Vec<(String, To)> {
    let mut comments = deck.slides[0].comments.clone();
    let mut out = Vec::new();
    for body in bodies(&mut comments) {
        for run in runs(body) {
            let link = run.r_pr.as_deref().and_then(|r| r.hlink_click.as_deref());
            let Some(id) = link.and_then(|link| link.r_id.as_deref()) else {
                continue;
            };
            let mut rels = deck.slides[0].comment_rels.iter();
            let rel = rels.find(|rel| rel.id == id).expect("a relationship");
            let to = match &rel.target {
                RelTarget::External(address) => To::Address(address.clone()),
                RelTarget::Product(ProductTarget::Unit(key)) => {
                    let at = deck.slides.iter().position(|slide| slide.key == *key);
                    To::Slide(at.expect("a slide of the deck"))
                }
                other => panic!("{other:?}"),
            };
            out.push((run.t.clone().unwrap_or_default(), to));
        }
    }
    out
}

/// [`DECK`] with the words of the first slide's comments and replies linked, in turn to
/// [`ADDRESS`] and to the second slide.
fn linked() -> Deck {
    let bytes = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(DECK)).unwrap();
    let mut deck = disassemble(&read(&bytes).unwrap()).unwrap().deck;
    let second = deck.slides[1].key.clone();
    let slide = Arc::make_mut(&mut deck.slides[0]);
    for (at, body) in bodies(&mut slide.comments).into_iter().enumerate() {
        let run = runs(body).next().expect("words");
        let id = format!("rId{}", at + 1);
        let (kind, target, action) = if at % 2 == 0 {
            (
                RelKind::Hyperlink,
                RelTarget::External(ADDRESS.into()),
                None,
            )
        } else {
            let target = RelTarget::Product(ProductTarget::Unit(second.clone()));
            let action = "ppaction://hlinksldjump".to_owned();
            (SLIDE_RELATIONSHIP, target, Some(action))
        };
        slide.comment_rels.push(Relationship {
            id: id.clone(),
            kind,
            target,
        });
        run.r_pr.get_or_insert_default().hlink_click = Some(Box::new(a::Hyperlink {
            r_id: Some(id),
            action,
            ..a::Hyperlink::default()
        }));
    }
    deck
}

#[test]
fn links_in_comments_go_through_the_source_of_an_imported_deck() {
    let deck = linked();
    let before = links(&deck);
    assert!(before.len() > 2, "comments and replies: {before:?}");

    let imported = import_pptx(&write(&assemble(&deck).unwrap()).unwrap()).unwrap();
    for lines in [&imported.findings, &imported.dropped, &imported.problems] {
        assert_eq!(*lines, [""; 0]);
    }
    let source = |files: &Files| -> String {
        let modules = files.iter().filter(|(path, _)| path.ends_with(".tsx"));
        let text = modules.map(|(_, bytes)| String::from_utf8_lossy(bytes).into_owned());
        text.collect()
    };
    let written = source(&imported.files);
    assert!(written.contains(ADDRESS), "{written}");

    let built = build(&imported.files, "deck.tsx", None).unwrap();
    let deck = &DeckModel::of(&built).deck;
    assert_eq!(links(deck), before);
    let again = write(&assemble(deck).unwrap()).unwrap();
    let again = disassemble(&read(&again).unwrap()).unwrap();
    assert_eq!(again.dropped, [""; 0]);
    assert_eq!(links(&again.deck), before);
}
