//! Kit lists (`docs/design/component-model.md`, 「키트 목록」): what a folder on a web server says
//! of the kits an app gets from it.
//!
//! ```text
//! <address>/
//!   kits.json                         the list: its form, and each kit with its files
//!   <kit>/<path>                      the files of a kit, as its folder holds them
//! ```
//!
//! The list states the size and the SHA-256 of every file, so an app judges a kit against the
//! bounds below before it asks for one of its files, and each file after it came. A list is
//! data: nothing of a kit is evaluated to show it. A field this module does not name is passed
//! over, and a list of another form ([`LIST_FORM`]) is refused.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::kits::{KIT_FILE, Kit, KitEntry, is_kit_file, is_kit_name, is_publisher, kit_entry};
use crate::print::hex_sha256;

/// The list's file, at the folder's root.
pub const LIST_FILE: &str = "kits.json";

/// The form of the lists this module reads.
pub const LIST_FORM: u32 = 1;

/// The most bytes of a list.
pub const LIST_BYTES: u64 = 4 * 1024 * 1024;

/// The most kits of a list.
pub const LIST_KITS: usize = 100;

/// The most files of a kit.
pub const KIT_FILES: usize = 2_000;

/// The most bytes of one file of a kit.
pub const KIT_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// The most bytes of a kit's files together.
pub const KIT_BYTES: u64 = 64 * 1024 * 1024;

/// The most bytes of the picture of a kit's cover.
pub const COVER_BYTES: u64 = 2 * 1024 * 1024;

/// `kits.json`, the kits a folder of a web server holds: each kit's files stand in the folder
/// of its name beside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct KitListFile {
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    /// The form of the list: 1. A reader refuses a form it does not know.
    #[schemars(range(min = 1))]
    pub schema_version: u32,
    /// The kits, at most 100.
    pub kits: Vec<ListedKit>,
}

/// One kit of a list. Its files stand in the folder of its name beside the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListedKit {
    /// The kit's name, as its record (`kit.json`) states it.
    pub name: String,
    /// The kit's version, as its record states it.
    #[schemars(range(min = 1))]
    pub version: u32,
    /// Who made the kit, in the list's own words; an app shows it as stated and verifies nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    /// The picture (PNG) of the kit's cover, at most 2 MiB: it is shown before the kit is
    /// fetched and is none of the kit's files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<ListedFile>,
    /// Every file of the kit, `kit.json` among them: at most 2000, each at most 16 MiB and
    /// together at most 64 MiB.
    pub files: Vec<ListedFile>,
}

/// One file of a listed kit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListedFile {
    /// Where it stands in the kit's folder: names of ASCII letters, digits, `.`, `_` and `-`
    /// that start with a letter or a digit, divided by `/`.
    pub path: String,
    pub bytes: u64,
    /// The SHA-256 of its bytes, in 64 lowercase hexadecimal digits.
    pub sha256: String,
}

/// Why no kit of a list can be shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListRefusal {
    /// It is above [`LIST_BYTES`].
    TooLarge,
    /// It reads as no list, with what the reader says.
    Unreadable(String),
    /// It is of another form than [`LIST_FORM`].
    Form(u64),
    /// It lists more kits than [`LIST_KITS`]: this many.
    TooMany(usize),
}

/// Why one kit of a list is not fetched, judged by the list alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListedRefusal {
    /// Its name is no kit name, or its version is 0.
    Name,
    /// A kit before it in the list has the same name.
    Twice,
    /// Its publisher is none a kit may state.
    Publisher,
    /// `kit.json` is not among its files.
    NoRecord,
    /// The path of a file leads out of the kit's folder, or is of no file a kit has.
    Path(String),
    /// Two of its files stand at one path, letter case aside.
    PathTwice(String),
    /// What stands for the SHA-256 of this file is none.
    Hash(String),
    /// It has more files than [`KIT_FILES`]: this many.
    TooMany(usize),
    /// A file is above [`KIT_FILE_BYTES`], or all of them are above [`KIT_BYTES`].
    TooLarge,
}

/// The form alone, which is read before the rest is taken for a list of that form.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Form {
    schema_version: u64,
}

impl KitListFile {
    /// The list `bytes` holds.
    ///
    /// # Errors
    ///
    /// The bytes are no list this module reads.
    pub fn read(bytes: &[u8]) -> Result<KitListFile, ListRefusal> {
        if bytes.len() as u64 > LIST_BYTES {
            return Err(ListRefusal::TooLarge);
        }
        let unreadable = |e: serde_json::Error| ListRefusal::Unreadable(e.to_string());
        let form: Form = serde_json::from_slice(bytes).map_err(unreadable)?;
        if form.schema_version != u64::from(LIST_FORM) {
            return Err(ListRefusal::Form(form.schema_version));
        }
        let list: KitListFile = serde_json::from_slice(bytes).map_err(unreadable)?;
        match list.kits.len() {
            count if count > LIST_KITS => Err(ListRefusal::TooMany(count)),
            _ => Ok(list),
        }
    }

    /// Why the kit at `at` of the list is not fetched; none where it may be.
    #[must_use]
    pub fn refusal(&self, at: usize) -> Option<ListedRefusal> {
        let kit = self.kits.get(at)?;
        let before = &self.kits[..at];
        if before.iter().any(|k| k.name == kit.name) {
            return Some(ListedRefusal::Twice);
        }
        kit.refusal()
    }
}

impl ListedKit {
    /// The kit whose files are `files`, by path from its folder, as a list states it; none where
    /// its record does not read.
    #[must_use]
    pub fn of<'p>(files: impl IntoIterator<Item = (&'p str, &'p [u8])>) -> Option<ListedKit> {
        let mut listed = Vec::new();
        let mut held = Vec::new();
        for (path, bytes) in files {
            if is_kit_file(path) {
                listed.push(ListedFile::of(path, bytes));
                held.push((path, bytes));
            }
        }
        let record = Kit::of_paths(held).record?;
        Some(ListedKit {
            name: record.name,
            version: record.version,
            publisher: record.publisher,
            cover: None,
            files: listed,
        })
    }

    /// What its files take together; none above what a number holds.
    #[must_use]
    pub fn bytes(&self) -> Option<u64> {
        let mut files = self.files.iter();
        files.try_fold(0_u64, |sum, file| sum.checked_add(file.bytes))
    }

    /// The file at `path` of the kit's folder.
    #[must_use]
    pub fn file(&self, path: &str) -> Option<&ListedFile> {
        self.files.iter().find(|f| f.path == path)
    }

    /// The design records the kit has in its folder `folder` (`components`, `patterns`), as the
    /// paths of its files say.
    #[must_use]
    pub fn designs(&self, folder: &str) -> usize {
        let of_folder = |path: &str| matches!(kit_entry(path), Some(KitEntry::Design { folder: f, module: false, .. }) if f == folder);
        self.files.iter().filter(|f| of_folder(&f.path)).count()
    }

    fn refusal(&self) -> Option<ListedRefusal> {
        if !is_kit_name(&self.name) || self.version == 0 {
            return Some(ListedRefusal::Name);
        }
        if self.publisher.as_deref().is_some_and(|p| !is_publisher(p)) {
            return Some(ListedRefusal::Publisher);
        }
        if self.files.len() > KIT_FILES {
            return Some(ListedRefusal::TooMany(self.files.len()));
        }
        let mut paths = BTreeSet::new();
        for file in &self.files {
            if !is_kit_file(&file.path) {
                return Some(ListedRefusal::Path(file.path.clone()));
            }
            if !paths.insert(file.path.to_ascii_lowercase()) {
                return Some(ListedRefusal::PathTwice(file.path.clone()));
            }
        }
        // The cover is a picture beside the kit's files, not one of them.
        if let Some(cover) = &self.cover {
            if !is_picture_path(&cover.path) || paths.contains(&cover.path.to_ascii_lowercase()) {
                return Some(ListedRefusal::Path(cover.path.clone()));
            }
        }
        let all = || self.files.iter().chain(&self.cover);
        if let Some(file) = all().find(|f| !f.is_hashed()) {
            return Some(ListedRefusal::Hash(file.path.clone()));
        }
        let cover = self.cover.as_ref().map_or(0, |c| c.bytes);
        if cover > COVER_BYTES
            || self.files.iter().any(|f| f.bytes > KIT_FILE_BYTES)
            || self.bytes().is_none_or(|sum| sum > KIT_BYTES)
        {
            return Some(ListedRefusal::TooLarge);
        }
        self.file(KIT_FILE)
            .is_none()
            .then_some(ListedRefusal::NoRecord)
    }
}

impl ListedFile {
    /// The file at `path` of a kit's folder whose bytes are `bytes`.
    #[must_use]
    pub fn of(path: &str, bytes: &[u8]) -> ListedFile {
        ListedFile {
            path: path.to_owned(),
            bytes: bytes.len() as u64,
            sha256: hex_sha256(bytes),
        }
    }

    /// Whether `bytes` are those the list states.
    #[must_use]
    pub fn holds(&self, bytes: &[u8]) -> bool {
        bytes.len() as u64 == self.bytes && hex_sha256(bytes) == self.sha256
    }

    fn is_hashed(&self) -> bool {
        let digits = self.sha256.bytes();
        self.sha256.len() == 64
            && digits
                .into_iter()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    }
}

/// Whether `path` is one a list states for the picture of a cover: every step of it is a name of ASCII letters, digits, `.`, `_` and `-` that starts
/// with a letter or a digit, so that no system reads one as a drive, a folder above or a hidden
/// file, and an address holds it as it is.
fn is_picture_path(path: &str) -> bool {
    path.split('/').all(|step| {
        let mut letters = step.bytes();
        letters.next().is_some_and(|b| b.is_ascii_alphanumeric())
            && letters.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECORD: &[u8] = br#"{ "name": "harbor", "publisher": "Team", "version": 2, "sourceLocale": "ko", "locales": ["ko"] }"#;

    fn harbor() -> ListedKit {
        let files: [(&str, &[u8]); 5] = [
            ("kit.json", RECORD),
            ("kit.1.json", RECORD),
            ("master.tsx", b"master"),
            ("components/Card/designs/flat.json", b"{}"),
            ("patterns/Cover/designs/plain.tsx", b"cover"),
        ];
        ListedKit::of(files).expect("a record")
    }

    fn list(kits: Vec<ListedKit>) -> KitListFile {
        KitListFile {
            schema: None,
            schema_version: LIST_FORM,
            kits,
        }
    }

    #[test]
    fn a_kit_is_listed_by_its_record_with_the_size_and_the_hash_of_each_file() {
        let kit = harbor();
        assert_eq!(
            (kit.name.as_str(), kit.version, kit.publisher.as_deref()),
            ("harbor", 2, Some("Team"))
        );
        assert_eq!(kit.files.len(), 5);
        assert_eq!(kit.bytes(), Some(2 * RECORD.len() as u64 + 13));
        assert_eq!((kit.designs("components"), kit.designs("patterns")), (1, 0));
        let record = kit.file(KIT_FILE).expect("listed");
        assert!(record.holds(RECORD));
        assert!(!record.holds(b"{}"));
        assert_eq!(list(vec![kit]).refusal(0), None);
        // What the format does not name is not listed.
        let more: [(&str, &[u8]); 2] = [("kit.json", RECORD), ("readme.md", b"about")];
        assert_eq!(ListedKit::of(more).expect("a record").files.len(), 1);
    }

    #[test]
    fn a_list_of_another_form_is_refused_and_a_field_it_does_not_name_is_passed_over() {
        let read = |text: &str| KitListFile::read(text.as_bytes());
        // Another form is told before what else the list holds is read.
        assert_eq!(
            read(r#"{ "schemaVersion": 2, "kits": { "harbor": {} } }"#),
            Err(ListRefusal::Form(2))
        );
        let kits = r#"{ "schemaVersion": 1, "made": "today", "kits": [
            { "name": "harbor", "version": 1, "stars": 5, "files": [] } ] }"#;
        assert_eq!(read(kits).expect("a list").kits[0].name, "harbor");
        assert!(matches!(read("{}"), Err(ListRefusal::Unreadable(_))));
        assert!(matches!(read("kits"), Err(ListRefusal::Unreadable(_))));
        let many = list(vec![harbor(); LIST_KITS + 1]);
        let many = serde_json::to_vec(&many).expect("written");
        assert_eq!(
            KitListFile::read(&many),
            Err(ListRefusal::TooMany(LIST_KITS + 1))
        );
        let large = vec![b' '; LIST_BYTES as usize + 1];
        assert_eq!(KitListFile::read(&large), Err(ListRefusal::TooLarge));
    }

    #[test]
    fn a_kit_that_breaks_a_bound_or_leads_out_of_its_folder_is_not_fetched() {
        let refused = |change: &dyn Fn(&mut ListedKit)| {
            let mut kit = harbor();
            change(&mut kit);
            list(vec![kit]).refusal(0)
        };
        for path in [
            "../kit.json",
            "..%2Fkit.json",
            "..%5Ckit.json",
            "/kit.json",
            "C:/kit.json",
            "components\\Card\\designs\\flat.json",
            "components/../designs/flat.json",
            "components/.hidden/designs/flat.json",
            "strings/k o.ftl",
            "strings/nul.ftl",
            "fonts/Own.ttf",
            "",
        ] {
            assert_eq!(
                refused(&|kit| kit.files[2].path = path.into()),
                Some(ListedRefusal::Path(path.into())),
                "{path}"
            );
        }
        assert_eq!(
            refused(&|kit| kit.files[3].path = "components/card/designs/flat.json".into()),
            None
        );
        assert_eq!(
            refused(&|kit| {
                let mut again = kit.files[3].clone();
                again.path = "components/card/designs/flat.json".into();
                kit.files.push(again);
            }),
            Some(ListedRefusal::PathTwice(
                "components/card/designs/flat.json".into()
            ))
        );
        assert_eq!(
            refused(&|kit| kit.name = "../x".into()),
            Some(ListedRefusal::Name)
        );
        assert_eq!(refused(&|kit| kit.version = 0), Some(ListedRefusal::Name));
        assert_eq!(
            refused(&|kit| kit.publisher = Some("Team\nVerified".into())),
            Some(ListedRefusal::Publisher)
        );
        assert_eq!(
            refused(&|kit| kit.files[0].sha256 = "A".repeat(64)),
            Some(ListedRefusal::Hash("kit.json".into()))
        );
        assert_eq!(
            refused(&|kit| drop(kit.files.remove(0))),
            Some(ListedRefusal::NoRecord)
        );
        for bytes in [KIT_FILE_BYTES + 1, u64::MAX] {
            assert_eq!(
                refused(&|kit| kit.files[1].bytes = bytes),
                Some(ListedRefusal::TooLarge)
            );
        }
        // Every file within its bound, and all of them above the kit's.
        assert_eq!(
            refused(&|kit| kit.files.iter_mut().for_each(|f| f.bytes = KIT_FILE_BYTES)),
            Some(ListedRefusal::TooLarge)
        );
        assert_eq!(
            refused(&|kit| kit.files = vec![kit.files[0].clone(); KIT_FILES + 1]),
            Some(ListedRefusal::TooMany(KIT_FILES + 1))
        );
        let two = list(vec![harbor(), harbor()]);
        assert_eq!(
            (two.refusal(0), two.refusal(1)),
            (None, Some(ListedRefusal::Twice))
        );
    }

    #[test]
    fn a_cover_is_a_bounded_picture_beside_the_files_of_the_kit() {
        let covered = |path: &str, bytes: u64| {
            let mut kit = harbor();
            kit.cover = Some(ListedFile {
                bytes,
                ..ListedFile::of(path, b"picture")
            });
            list(vec![kit]).refusal(0)
        };
        assert_eq!(covered("cover.png", COVER_BYTES), None);
        assert_eq!(
            covered("cover.png", COVER_BYTES + 1),
            Some(ListedRefusal::TooLarge)
        );
        for path in ["../cover.png", "kit.json"] {
            assert_eq!(covered(path, 1), Some(ListedRefusal::Path(path.into())));
        }
    }
}
