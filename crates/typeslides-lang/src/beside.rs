//! A deck's files with some of a caller's own in front of them: what a call that is not in the
//! deck is evaluated and built from, a sample's module beside the deck's or a config with the
//! versions an edit would pin. The deck's files are read, not copied.

use std::iter;

use typecore_doc::Files;
use typecore_model::assets::{AssetError, AssetId, Assets, DocumentFiles, FileBytes};

/// The files of `base` with those of `own` at their paths, in place of its own there.
pub struct Beside<'f> {
    base: &'f dyn DocumentFiles,
    own: Files,
}

impl<'f> Beside<'f> {
    pub(crate) fn new(base: &'f dyn DocumentFiles, own: Files) -> Self {
        Beside { base, own }
    }

    /// The files that stand in front, by their paths: what an edit that keeps them writes.
    #[must_use]
    pub fn own(&self) -> &Files {
        &self.own
    }
}

/// The paths of `a` and `b`, each in order, in order, a path of both once.
fn merged<'a>(
    a: impl Iterator<Item = &'a str>,
    b: impl Iterator<Item = &'a str>,
) -> impl Iterator<Item = &'a str> {
    let (mut a, mut b) = (a.peekable(), b.peekable());
    iter::from_fn(move || match (a.peek(), b.peek()) {
        (Some(x), Some(y)) if x == y => {
            a.next();
            b.next()
        }
        (Some(x), Some(y)) if y < x => b.next(),
        (Some(_), _) => a.next(),
        (None, _) => b.next(),
    })
}

impl DocumentFiles for Beside<'_> {
    fn paths(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        Box::new(merged(self.base.paths(), self.own.paths()))
    }

    fn paths_under<'a>(&'a self, prefix: &'a str) -> Box<dyn Iterator<Item = &'a str> + 'a> {
        Box::new(merged(
            self.base.paths_under(prefix),
            self.own.paths_under(prefix),
        ))
    }

    fn contains(&self, path: &str) -> bool {
        self.own.contains_key(path) || self.base.contains(path)
    }

    fn read(&self, path: &str) -> Result<FileBytes<'_>, AssetError> {
        match self.own.get(path) {
            Some(bytes) => Ok(FileBytes::Borrowed(bytes)),
            None => self.base.read(path),
        }
    }

    fn id(&self, path: &str) -> Result<AssetId, AssetError> {
        match self.own.get(path) {
            Some(bytes) => Ok(AssetId::of(bytes)),
            None => self.base.id(path),
        }
    }

    fn assets(&self) -> Assets {
        self.base.assets()
    }

    fn put(&self, path: &str, assets: &mut Assets) -> Result<AssetId, AssetError> {
        match self.own.get(path) {
            Some(bytes) => Ok(assets.insert(path.to_owned(), bytes.clone())),
            None => self.base.put(path, assets),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(of: &[(&str, &str)]) -> Files {
        of.iter()
            .map(|(path, text)| ((*path).to_string(), text.as_bytes().to_vec()))
            .collect()
    }

    #[test]
    fn the_own_files_stand_in_order_among_the_decks_and_in_place_of_them() {
        let deck = files(&[("a.tsx", "deck"), ("c.tsx", "deck"), ("d/e.tsx", "deck")]);
        let beside = Beside::new(&deck, files(&[("b.tsx", "own"), ("c.tsx", "own")]));
        assert_eq!(
            beside.paths().collect::<Vec<_>>(),
            ["a.tsx", "b.tsx", "c.tsx", "d/e.tsx"]
        );
        assert_eq!(beside.paths_under("d/").collect::<Vec<_>>(), ["d/e.tsx"]);
        let text = |path: &str| {
            String::from_utf8(beside.read(path).expect("the file reads").to_vec()).expect("UTF-8")
        };
        assert_eq!(text("a.tsx"), "deck");
        assert_eq!(text("b.tsx"), "own");
        assert_eq!(text("c.tsx"), "own");
        assert_eq!(
            beside.id("c.tsx").expect("an identity"),
            AssetId::of(b"own")
        );
        assert!(beside.contains("b.tsx") && beside.contains("a.tsx"));
        assert!(!beside.contains("f.tsx"));
    }
}
