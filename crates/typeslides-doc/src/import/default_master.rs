//! PowerPoint's default masters as a deck holds them: the slide master 「슬라이드 마스터 삽입」
//! adds with its eleven layouts and the default theme
//! ([`typeslides_pptx::default_master_package`]), and the notes master and the handout master
//! their views write into a deck that has none ([`default_page_master`]), read the way a deck's
//! template is read. An editor writes the tree as a module of its own and lists it; nothing here
//! touches an open deck.

use crate::DeckError;
use typecore_doc::DocError;
use typecore_model::language::Language;
use typecore_model::relationship::{RelTarget, Relationship};
use typecore_ooxml::ReadError;
use typecore_package::RepairDate;
use typecore_registry::{Child, Node};
use typeslides_model::deck::Deck;
use typeslides_model::page_master::{written_handout_master, written_notes_master};
use typeslides_model::resolve::Placed;
use typeslides_model::schema::p;
use typeslides_pptx::{
    Disassembled, Package, PptxError, default_master_package, disassemble, page_master_words,
    read_unlocked,
};
pub use typeslides_pptx::{inserted_layout_name, inserted_theme_name};
use typeslides_registry::kinds::PageMaster;
use typeslides_registry::{PRESENTATION_COMPONENTS, Registry};

use super::{ImportOptions, import_read};

/// The default master fitted to a slide of `size` (width and height in EMU), its prompts and
/// names in `language`, its theme named `theme_name` and its date placeholder showing `today`:
/// the `Master` element with its `Theme` and its eleven `Layout`s, every value written where it
/// stands (no value shared with another module). Its `id` and its layouts' `id`s are the ones the
/// package gives them; an inserting editor gives each a free one.
///
/// # Errors
///
/// [`DocError`] when the package cannot be written or read back, which the default master's
/// own parts never cause.
pub fn default_master(
    language: Language,
    today: Option<RepairDate>,
    size: (i64, i64),
    theme_name: &str,
) -> Result<Node, DocError> {
    let options = written_where_they_stand();
    let (package, back) = default_deck(&options, language, today, size, theme_name)?;
    child_of(&package, back, &options, "Master")
}

/// The master of `deck`'s notes pages or handouts that PowerPoint writes when its view is entered
/// in a deck that has none: the `NotesMaster` or `HandoutMaster` element with its `Theme`,
/// PowerPoint's default one whatever theme the slide masters have, laid out for `deck`'s notes
/// size. The notes master of a deck whose build made one for its notes keeps that one's theme,
/// so the notes pages look as they did. Its placeholders' names, the prompts of the notes body
/// and the theme's name and faces are in `language`, and its date shows `today`. Every value is
/// written where it stands; a picture of the theme is named by its path in `deck`.
///
/// # Errors
///
/// [`DocError`] when the master cannot be written or read back, which its own parts never cause.
pub fn default_page_master(
    deck: &Deck,
    page: PageMaster,
    language: Language,
    today: Option<RepairDate>,
) -> Result<Node, DocError> {
    let options = written_where_they_stand();
    let (package, back) = page_master_deck(&options, deck, page, language, today)?;
    child_of(&package, back, &options, page.component())
}

/// The placeholder of type `kind` that [`default_master`] writes on a master fitted to a slide of
/// `size`: what an editor puts on a slide master that lost its own. Its box, its body and its
/// prompt are the default master's; it states no name, since the name says which number the
/// element has where it stands. None for a type the default master has no placeholder of.
///
/// # Errors
///
/// What [`default_master`] refuses.
pub fn default_placeholder(
    kind: &p::PlaceholderType,
    language: Language,
    today: Option<RepairDate>,
    size: (i64, i64),
) -> Result<Option<Node>, DocError> {
    let options = written_where_they_stand();
    let (package, back) = default_deck(&options, language, today, size, "")?;
    let master = back.deck.masters.first();
    let tree = master.and_then(|m| m.master.c_sld.as_deref()?.sp_tree.as_deref());
    let Some(place) = tree.and_then(|tree| place_of(tree, kind)) else {
        return Ok(None);
    };
    let master = child_of(&package, back, &options, "Master")?;
    Ok(unnamed_at(&master, place))
}

/// The placeholder of type `kind` that [`default_page_master`] writes on `page` of `deck`, as
/// [`default_placeholder`] gives the slide master's.
///
/// # Errors
///
/// What [`default_page_master`] refuses.
pub fn default_page_placeholder(
    deck: &Deck,
    page: PageMaster,
    kind: &p::PlaceholderType,
    language: Language,
    today: Option<RepairDate>,
) -> Result<Option<Node>, DocError> {
    let options = written_where_they_stand();
    let (package, back) = page_master_deck(&options, deck, page, language, today)?;
    let written = &back.deck;
    let c_sld = match page {
        PageMaster::Notes => written.notes_master.as_ref().map(|m| &m.master.c_sld),
        PageMaster::Handout => written.handout_master.as_ref().map(|m| &m.master.c_sld),
    };
    let tree = c_sld.and_then(|c| c.as_deref()?.sp_tree.as_deref());
    let Some(place) = tree.and_then(|tree| place_of(tree, kind)) else {
        return Ok(None);
    };
    let master = child_of(&package, back, &options, page.component())?;
    Ok(unnamed_at(&master, place))
}

/// Which element of `tree` is the placeholder of type `kind`, counted from 0.
fn place_of(tree: &p::GroupShape, kind: &p::PlaceholderType) -> Option<usize> {
    tree.choice.iter().position(|child| {
        Placed::of(child)
            .and_then(Placed::placeholder)
            .is_some_and(|ph| ph.type_.as_ref() == Some(kind))
    })
}

/// The element of `master` standing at `place` among its own, without its name and with the unit
/// of every value stated, so that it reads the same in a module written in the file's units and
/// in one an author writes: the theme and the layouts of `master` are children of the same node
/// and stand in no order with its elements.
fn unnamed_at(master: &Node, place: usize) -> Option<Node> {
    let mut own = master.children.iter().filter_map(|c| match c {
        Child::Node(n) if n.component != "Theme" && n.component != "Layout" => Some(n),
        _ => None,
    });
    let mut node = Node::clone(own.nth(place)?);
    node.props.remove("name");
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    Some(registry.print_units(&node).unwrap_or(node))
}

/// PowerPoint's default deck holding the page master `page` its view writes into `deck`, with the
/// pictures its theme refers to.
fn page_master_deck(
    options: &ImportOptions,
    deck: &Deck,
    page: PageMaster,
    language: Language,
    today: Option<RepairDate>,
) -> Result<(Package, Disassembled), DocError> {
    // Any size will do: the slide master the tree is read beside is left out of what is given.
    const SLIDE: (i64, i64) = (12_192_000, 6_858_000);
    let (package, mut back) = default_deck(options, language, today, SLIDE, "")?;
    let words = page_master_words(language, today);
    let unread = |e: ReadError| {
        DocError::from(DeckError::Read(PptxError::Zip(format!(
            "{}: {}",
            page.component(),
            e.message
        ))))
    };
    let theme_rels: Vec<Relationship> = match page {
        PageMaster::Notes => {
            let master = written_notes_master(deck, &words).map_err(unread)?;
            back.deck.notes_master.insert(master).theme_rels.clone()
        }
        PageMaster::Handout => {
            let master = written_handout_master(deck, &words).map_err(unread)?;
            back.deck.handout_master.insert(master).theme_rels.clone()
        }
    };
    for rel in &theme_rels {
        if let RelTarget::Asset(path) = &rel.target {
            back.deck.assets.share(path.clone(), &deck.assets, path);
        }
    }
    Ok((package, back))
}

/// The options that write every value where it stands: nothing shared between modules.
fn written_where_they_stand() -> ImportOptions {
    ImportOptions {
        template: true,
        repeat: usize::MAX,
        form_repeat: usize::MAX,
        ..ImportOptions::default()
    }
}

/// The default slide master's package ([`default_master_package`]) read into a deck.
fn default_deck(
    options: &ImportOptions,
    language: Language,
    today: Option<RepairDate>,
    size: (i64, i64),
    theme_name: &str,
) -> Result<(Package, Disassembled), DocError> {
    let bytes = default_master_package(language, today, size, theme_name)
        .map_err(|e| DocError::from(DeckError::Read(e)))?;
    let package = read_unlocked(&bytes, &options.limits, &options.unlocking)
        .map_err(|e| DocError::from(DeckError::Read(e)))?;
    let back = disassemble(&package).map_err(|e| DocError::from(DeckError::Disassemble(e)))?;
    Ok((package, back))
}

/// The child `component` of the tree `back` is written as.
fn child_of(
    package: &Package,
    back: Disassembled,
    options: &ImportOptions,
    component: &str,
) -> Result<Node, DocError> {
    let (_, root) = import_read(package, back, Vec::new(), options, false)?;
    root.children
        .iter()
        .find_map(|c| match c {
            Child::Node(n) if n.component == component => Some(Node::clone(n)),
            _ => None,
        })
        .ok_or_else(|| {
            DocError::from(DeckError::Read(PptxError::Zip(format!(
                "the default deck holds no {component}"
            ))))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_registry::Prop;
    use typeslides_model::page_master::default_notes_master_of;
    use typeslides_registry::contract::written_placeholder;

    fn layouts(master: &Node) -> Vec<&Node> {
        master
            .children
            .iter()
            .filter_map(|c| match c {
                Child::Node(n) if n.component == "Layout" => Some(&**n),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_default_master_reads_back_with_its_theme_and_eleven_layouts() {
        let master = default_master(
            Language::Korean,
            None,
            (12_192_000, 6_858_000),
            "디자인 사용자 지정",
        )
        .unwrap();
        let theme = master
            .children
            .iter()
            .find_map(|c| match c {
                Child::Node(n) if n.component == "Theme" => Some(n),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            theme.props.get("name"),
            Some(&Prop::String("디자인 사용자 지정".into()))
        );
        let names: Vec<Option<&Prop>> = layouts(&master)
            .iter()
            .map(|l| l.props.get("name"))
            .collect();
        assert_eq!(names.len(), 11);
        assert_eq!(names[0], Some(&Prop::String("제목 슬라이드".into())));
        assert_eq!(names[10], Some(&Prop::String("세로 제목 및 텍스트".into())));
    }

    /// The children of `node` that are placeholders: each one's type and name.
    fn placeholders(node: &Node) -> Vec<(String, String)> {
        let name = |n: &Node| match n.props.get("name") {
            Some(Prop::String(s)) => s.clone(),
            _ => String::new(),
        };
        node.children
            .iter()
            .filter_map(|c| match c {
                Child::Node(n) if n.component != "Theme" => {
                    Some((written_placeholder(n).unwrap_or_default(), name(n)))
                }
                _ => None,
            })
            .collect()
    }

    /// The name of the theme `master` holds.
    fn theme_of(master: &Node) -> String {
        let theme = master
            .children
            .iter()
            .find_map(|c| match c {
                Child::Node(n) if n.component == "Theme" => Some(n),
                _ => None,
            })
            .expect("a theme");
        match theme.props.get("name") {
            Some(Prop::String(name)) => name.clone(),
            other => panic!("a theme named {other:?}"),
        }
    }

    /// The deck a page master is written for: the default slide master's, its theme named
    /// `Fixture`.
    fn deck() -> Deck {
        let options = written_where_they_stand();
        default_deck(
            &options,
            Language::Korean,
            None,
            (9_144_000, 6_858_000),
            "Fixture",
        )
        .expect("the default deck")
        .1
        .deck
    }

    #[test]
    fn one_default_placeholder_is_the_masters_own_without_its_name() {
        use p::PlaceholderType as T;
        let size = (12_192_000, 6_858_000);
        let master = default_master(Language::Korean, None, size, "").unwrap();
        for (kind, written) in [
            (T::Title, "title"),
            (T::Body, "body"),
            (T::Dt, "dt"),
            (T::Ftr, "ftr"),
            (T::SldNum, "sldNum"),
        ] {
            let one = default_placeholder(&kind, Language::Korean, None, size)
                .unwrap()
                .unwrap_or_else(|| panic!("no {written}"));
            let whole = master
                .children
                .iter()
                .find_map(|c| match c {
                    Child::Node(n) if written_placeholder(n).as_deref() == Some(written) => Some(n),
                    _ => None,
                })
                .expect("the master's own");
            assert_eq!(written_placeholder(&one).as_deref(), Some(written));
            assert!(!one.props.contains_key("name"));
            let Some(Prop::Object(frame)) = one.props.get("frame") else {
                panic!("{one:?}");
            };
            assert!(
                frame.values().all(|v| matches!(v, Prop::String(_))),
                "{one:?}"
            );
            let registry = Registry::new(&PRESENTATION_COMPONENTS);
            // Nothing is answered where every value states its unit already.
            let whole = registry
                .print_units(whole)
                .unwrap_or_else(|| Node::clone(whole));
            assert_eq!(one.children, whole.children);
        }
        assert_eq!(
            default_placeholder(&T::Hdr, Language::Korean, None, size).unwrap(),
            None
        );
    }

    #[test]
    fn one_default_placeholder_of_a_page_master_is_found_by_its_type() {
        use p::PlaceholderType as T;
        let deck = deck();
        let one = |page, kind: T| {
            default_page_placeholder(&deck, page, &kind, Language::Korean, None).unwrap()
        };
        let body = one(PageMaster::Notes, T::Body).expect("the notes");
        assert_eq!(body.props.get("type"), Some(&Prop::String("body".into())));
        assert!(!body.props.contains_key("name"));
        assert!(
            format!("{body:?}").contains("마스터 텍스트 스타일"),
            "{body:?}"
        );
        assert!(one(PageMaster::Notes, T::SldImg).is_some());
        assert!(one(PageMaster::Handout, T::Hdr).is_some());
        assert_eq!(one(PageMaster::Handout, T::Body), None);
    }

    #[test]
    fn a_page_master_is_written_with_its_placeholders_and_the_default_theme() {
        let today = Some(RepairDate {
            year: 2026,
            month: 12,
            day: 3,
        });
        let deck = deck();
        let named = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
            pairs
                .iter()
                .map(|(kind, name)| ((*kind).to_string(), (*name).to_string()))
                .collect()
        };
        let handout =
            default_page_master(&deck, PageMaster::Handout, Language::Korean, today).unwrap();
        assert_eq!(handout.component, "HandoutMaster");
        assert_eq!(
            placeholders(&handout),
            named(&[
                ("hdr", "머리글 개체 틀 1"),
                ("dt", "날짜 개체 틀 2"),
                ("ftr", "바닥글 개체 틀 3"),
                ("sldNum", "슬라이드 번호 개체 틀 4"),
            ])
        );
        let notes =
            default_page_master(&deck, PageMaster::Notes, Language::English, today).unwrap();
        assert_eq!(
            placeholders(&notes),
            named(&[
                ("hdr", "Header Placeholder 1"),
                ("dt", "Date Placeholder 2"),
                ("sldImg", "Slide Image Placeholder 3"),
                ("body", "Notes Placeholder 4"),
                ("ftr", "Footer Placeholder 5"),
                ("sldNum", "Slide Number Placeholder 6"),
            ])
        );
        assert_eq!(theme_of(&handout), "Office 테마");
        assert_eq!(theme_of(&notes), "Office Theme");
        // The date is written the way the field's own language writes it, whatever the language
        // of the application.
        let text = format!("{handout:?}");
        assert!(text.contains("12/3/26"), "{text}");
        let text = format!("{notes:?}");
        assert!(text.contains("Click to edit Master text styles"), "{text}");
        assert!(text.contains("Fifth level"), "{text}");
    }

    /// The notes pages of a deck that holds notes and states no notes master are drawn under the
    /// one its build made: writing the master down leaves them as they are.
    #[test]
    fn the_notes_master_of_a_deck_with_notes_keeps_the_theme_it_was_given() {
        let mut deck = deck();
        deck.notes_master = Some(default_notes_master_of(&deck).unwrap());
        let notes = default_page_master(&deck, PageMaster::Notes, Language::Korean, None).unwrap();
        assert_eq!(theme_of(&notes), "Fixture");
        let handout =
            default_page_master(&deck, PageMaster::Handout, Language::Korean, None).unwrap();
        assert_eq!(theme_of(&handout), "Office 테마");
    }
}
