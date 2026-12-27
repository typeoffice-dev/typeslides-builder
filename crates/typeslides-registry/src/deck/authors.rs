//! The comment authors a deck lists as written (an imported deck's authors part), found by the ID
//! and by the name a comment gives. The list is gone through once however many comments ask.

use std::collections::HashMap;
use std::sync::OnceLock;

use typeslides_model::schema::p188;

/// The deck's listed authors, with the index of them made when a comment first asks.
#[derive(Debug, Clone, Default)]
pub(super) struct ListedAuthors {
    pub(super) list: Vec<p188::Author>,
    index: OnceLock<AuthorIndex>,
}

impl ListedAuthors {
    pub(super) fn of(list: Vec<p188::Author>) -> Self {
        Self {
            list,
            index: OnceLock::new(),
        }
    }

    /// The ID of the one author named `name`, as [`AuthorIndex::id_of`] answers it.
    pub(super) fn id_of(&self, name: &str, initials: Option<&str>) -> Option<&str> {
        self.index
            .get_or_init(|| AuthorIndex::of(&self.list))
            .id_of(&self.list, name, initials)
    }
}

/// Where a list of authors holds each ID and each name.
#[derive(Debug, Clone)]
pub(crate) struct AuthorIndex {
    /// The first author of each ID.
    by_id: HashMap<String, usize>,
    by_name: HashMap<String, Named>,
}

/// The authors of one name.
#[derive(Debug, Clone)]
struct Named {
    all: Found,
    by_initials: HashMap<String, Found>,
}

/// The authors something names: the place of the only one, or more than one.
#[derive(Debug, Clone, Copy)]
enum Found {
    One(usize),
    Several,
}

impl AuthorIndex {
    pub(crate) fn of(authors: &[p188::Author]) -> Self {
        let mut index = Self {
            by_id: HashMap::with_capacity(authors.len()),
            by_name: HashMap::with_capacity(authors.len()),
        };
        for (at, author) in authors.iter().enumerate() {
            if let Some(id) = &author.id {
                index.by_id.entry(id.clone()).or_insert(at);
            }
            let Some(name) = &author.name else { continue };
            let named = index
                .by_name
                .entry(name.clone())
                .and_modify(|named| named.all = Found::Several)
                .or_insert_with(|| Named {
                    all: Found::One(at),
                    by_initials: HashMap::new(),
                });
            if let Some(initials) = &author.initials {
                named
                    .by_initials
                    .entry(initials.clone())
                    .and_modify(|found| *found = Found::Several)
                    .or_insert(Found::One(at));
            }
        }
        index
    }

    /// The first of `authors`, the list the index was made of, with the ID `id`.
    pub(crate) fn author<'a>(
        &self,
        authors: &'a [p188::Author],
        id: &str,
    ) -> Option<&'a p188::Author> {
        authors.get(*self.by_id.get(id)?)
    }

    /// The ID of the one of `authors`, the list the index was made of, named `name`, with
    /// `initials` when given; none when no author or more than one is. Names and initials are
    /// compared as written, case and spaces included.
    pub(crate) fn id_of<'a>(
        &self,
        authors: &'a [p188::Author],
        name: &str,
        initials: Option<&str>,
    ) -> Option<&'a str> {
        let named = self.by_name.get(name)?;
        let found = match initials {
            Some(initials) => named.by_initials.get(initials)?,
            None => &named.all,
        };
        match found {
            Found::One(at) => authors.get(*at)?.id.as_deref(),
            Found::Several => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ptr;

    use super::*;

    fn author(id: Option<&str>, name: Option<&str>, initials: Option<&str>) -> p188::Author {
        p188::Author {
            id: id.map(str::to_owned),
            name: name.map(str::to_owned),
            initials: initials.map(str::to_owned),
            ..Default::default()
        }
    }

    /// The rule the index answers by, read from the list itself.
    fn read_through<'a>(
        authors: &'a [p188::Author],
        name: &str,
        initials: Option<&str>,
    ) -> Option<&'a str> {
        let named: Vec<&p188::Author> = authors
            .iter()
            .filter(|a| a.name.as_deref() == Some(name))
            .filter(|a| initials.is_none() || a.initials.as_deref() == initials)
            .collect();
        match named[..] {
            [one] => one.id.as_deref(),
            _ => None,
        }
    }

    #[test]
    fn the_index_answers_what_going_through_the_list_does() {
        let authors = [
            author(Some("1"), Some("Kim"), Some("K")),
            // The ID twice: the first counts.
            author(Some("1"), Some("Lee"), Some("L")),
            // The name twice, told apart by the initials.
            author(Some("2"), Some("Park"), Some("P")),
            author(Some("3"), Some("Park"), Some("PP")),
            author(Some("4"), Some("Park"), None),
            // The name and the initials twice.
            author(Some("5"), Some("Choi"), Some("C")),
            author(Some("6"), Some("Choi"), Some("C")),
            // Names that differ in case or spaces are different names.
            author(Some("7"), Some("kim"), Some("k")),
            author(Some("8"), Some("Kim "), Some("K")),
            // Nothing stated, and nothing in what is.
            author(Some(""), Some(""), Some("")),
            author(None, Some("Jung"), Some("J")),
            author(Some("9"), None, Some("N")),
            author(None, None, None),
        ];
        let index = AuthorIndex::of(&authors);
        for id in ["1", "2", "4", "9", "", "none", "K"] {
            assert_eq!(
                index.author(&authors, id).map(ptr::from_ref),
                authors
                    .iter()
                    .find(|a| a.id.as_deref() == Some(id))
                    .map(ptr::from_ref),
                "the ID {id:?}"
            );
        }
        let names = [
            "Kim", "Lee", "Park", "Choi", "kim", "Kim ", " Kim", "KIM", "", " ", "Jung", "Nobody",
        ];
        let initials = [
            None,
            Some("K"),
            Some("k"),
            Some("L"),
            Some("P"),
            Some("PP"),
            Some("C"),
            Some("J"),
            Some(""),
            Some("none"),
        ];
        for name in names {
            for initials in initials {
                assert_eq!(
                    index.id_of(&authors, name, initials),
                    read_through(&authors, name, initials),
                    "{name:?} with {initials:?}"
                );
            }
        }
        assert_eq!(index.id_of(&authors, "Park", None), None);
        assert_eq!(index.id_of(&authors, "Park", Some("PP")), Some("3"));
        assert_eq!(index.id_of(&authors, "", Some("")), Some(""));
        assert!(AuthorIndex::of(&[]).id_of(&[], "Kim", None).is_none());
    }
}
