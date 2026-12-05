//! The faces PowerPoint drew a deck with, for drawing it the same way.
//!
//! PowerPoint embeds a subset of every face it draws with in the PDF it
//! saves, under the face's PostScript name (`AAAAAC+Calibri`). `pdffonts`
//! lists them, and its output is kept beside the reference renders as
//! `fonts.txt`; each name is looked up in the font folders PowerPoint reads
//! (its own bundle, the user's, the machine's and the system's) by the
//! PostScript name its `name` table records, and every file holding one of
//! them is handed to `typecore_font::deck_resolver` as the deck's own
//! faces. The renderer then reaches the faces through the product's chain:
//! the named faces, the substitution table into the app font set, the glyph
//! links measured for PowerPoint for Mac, and the last-resort faces.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use typecore_font::{
    AppFonts, CjkPlatform, DirectorySource, FontMapping, FontReport, FontResolver, SetFont,
    deck_resolver, default_font_mapping, name_record_text,
};
use typeslides_render::TextFonts;

/// The folders searched when `$TYPESLIDES_POWERPOINT_FONT_DIRS` is not set, in the
/// order a PostScript name found in two of them is taken from: PowerPoint's
/// own bundle first.
const DEFAULT_DIRS: &[&str] = &[
    POWERPOINT_FONTS,
    "~/Library/Fonts",
    "/Library/Fonts",
    "/System/Library/Fonts",
    "/System/Library/Fonts/Supplemental",
];

/// PowerPoint's own font bundle. PowerPoint activates these faces for itself
/// (Calibri, Cambria Math), so the system's list of registered faces does not
/// hold them.
const POWERPOINT_FONTS: &str = "/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts";

/// Where the app font set was fetched: `$TYPECORE_FONTS`, or the
/// repository's `target/fonts`.
pub fn app_fonts(root: &Path) -> PathBuf {
    typecore_font::env::FONTS.get().map_or_else(|| root.join("target/fonts"), PathBuf::from)
}

/// Every face file in the font folders, by the PostScript name of each face
/// it holds.
pub struct FontIndex {
    pub dirs: Vec<PathBuf>,
    by_postscript: BTreeMap<String, PathBuf>,
    /// The PostScript names the system has registered, where it can list
    /// them (macOS); `None` elsewhere.
    registered: Option<BTreeSet<String>>,
    app: Arc<AppFonts>,
    mapping: FontMapping,
}

/// The folders to search: `$TYPESLIDES_POWERPOINT_FONT_DIRS` (separated by `:`), or
/// [`DEFAULT_DIRS`], `~` standing for `$HOME`.
fn font_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let expand = |dir: &str| match (dir.strip_prefix("~/"), &home) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(dir),
    };
    match std::env::var("TYPESLIDES_POWERPOINT_FONT_DIRS") {
        Ok(list) => list
            .split(':')
            .filter(|d| !d.is_empty())
            .map(expand)
            .collect(),
        Err(_) => DEFAULT_DIRS.iter().map(|d| expand(d)).collect(),
    }
}

/// The PostScript name and the `head` table's font revision (16.16 fixed
/// point, as stored) of each face of the font file `bytes`.
fn postscript_names(bytes: &[u8]) -> Vec<(String, u32)> {
    let count = ttf_parser::fonts_in_collection(bytes).unwrap_or(1);
    (0..count)
        .filter_map(|index| ttf_parser::Face::parse(bytes, index).ok())
        .filter_map(|face| {
            let name = face
                .names()
                .into_iter()
                .filter(|name| name.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
                .find_map(|name| name_record_text(&name))?;
            Some((name, font_revision(&face)))
        })
        .collect()
}

/// The `head` table's `fontRevision`, 0 where the table is missing or short.
fn font_revision(face: &ttf_parser::Face<'_>) -> u32 {
    face.raw_face()
        .table(ttf_parser::Tag::from_bytes(b"head"))
        .and_then(|head| head.get(4..8))
        .and_then(|b| <[u8; 4]>::try_from(b).ok())
        .map_or(0, u32::from_be_bytes)
}

/// The file kept for each PostScript name among the faces of one folder:
/// the face of the highest font revision, the first file in name order on a
/// tie. Where two files of a folder hold one name, PowerPoint for Mac draws
/// with the newer face: `~/Library/Fonts` holding `NotoSansCJKkr-Regular`
/// both as version 1.004 (`usWinDescent` 320) and in `NotoSansCJK.ttc` as
/// version 2.004 (288), PowerPoint 16.113.4 set Noto's first baselines where
/// only 2.004's ascent share puts them (`testing/powerpoint-probes/ppt-findings`,
/// `lm-noto`: 17, 23, 35, 46 and 58 pt below the box for 18, 24, 36, 48 and
/// 60 pt).
fn newest_per_name(faces: Vec<(String, u32, PathBuf)>) -> BTreeMap<String, PathBuf> {
    let mut kept: BTreeMap<String, (u32, PathBuf)> = BTreeMap::new();
    for (name, revision, path) in faces {
        match kept.get(&name) {
            Some((held, _)) if *held >= revision => {}
            _ => {
                kept.insert(name, (revision, path));
            }
        }
    }
    kept.into_iter()
        .map(|(name, (_, path))| (name, path))
        .collect()
}

impl FontIndex {
    /// Reads the app font set from `app_dir`, which must read a face (the
    /// error names the first file that did not), and then every `.ttf`,
    /// `.otf` and `.ttc` file directly in the font folders.
    pub fn load(app_dir: &Path) -> Result<Self, Box<dyn Error>> {
        let app = Arc::new(AppFonts::checked(DirectorySource::new(app_dir))?);
        let dirs = font_dirs();
        let mut by_postscript = BTreeMap::new();
        // Later folders first, so the earlier folder's file is the one kept.
        for dir in dirs.iter().rev() {
            let Ok(entries) = fs::read_dir(dir) else {
                continue;
            };
            let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
            files.sort();
            let mut faces = Vec::new();
            for path in files {
                let is_font = path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                    ["ttf", "otf", "ttc"].contains(&e.to_ascii_lowercase().as_str())
                });
                if !is_font {
                    continue;
                }
                let Ok(bytes) = fs::read(&path) else {
                    continue;
                };
                for (name, revision) in postscript_names(&bytes) {
                    faces.push((name, revision, path.clone()));
                }
            }
            by_postscript.extend(newest_per_name(faces));
        }
        Ok(Self {
            dirs,
            by_postscript,
            registered: registered_names()?,
            app,
            mapping: default_font_mapping(),
        })
    }

    /// The faces `pdffonts` listed in `fonts_txt` for the PDF PowerPoint
    /// saved, as files, and the PostScript names no folder holds.
    pub fn faces_of(&self, fonts_txt: &Path) -> Result<DeckFaces, Box<dyn Error>> {
        let text =
            fs::read_to_string(fonts_txt).map_err(|e| format!("{}: {e}", fonts_txt.display()))?;
        self.faces_named(parse_pdffonts(&text))
    }

    /// No face of its own: a deck PowerPoint gave no render of is drawn
    /// through the product's chain from the app font set on.
    pub fn app_faces(&self) -> Result<DeckFaces, Box<dyn Error>> {
        self.faces_named(BTreeSet::new())
    }

    /// The faces of the PostScript names `names`, as files, and the names no
    /// folder holds.
    fn faces_named(&self, names: BTreeSet<String>) -> Result<DeckFaces, Box<dyn Error>> {
        let mut files = BTreeSet::new();
        let mut missing = BTreeSet::new();
        let mut unregistered = BTreeSet::new();
        for name in names {
            match self.by_postscript.get(&name) {
                Some(path) => {
                    let bundled = path.starts_with(POWERPOINT_FONTS);
                    if !bundled && self.registered.as_ref().is_some_and(|r| !r.contains(&name)) {
                        unregistered.insert(name.clone());
                    }
                    files.insert(path.clone());
                }
                None => {
                    missing.insert(name);
                }
            }
        }
        let mut set = Vec::new();
        for path in &files {
            let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            set.push(SetFont {
                bytes: Arc::new(bytes),
                family: None,
            });
        }
        let report = Arc::new(FontReport::default());
        let resolver = deck_resolver(&set, &self.app, &report)?;
        Ok(DeckFaces {
            files: files.into_iter().collect(),
            missing: missing.into_iter().collect(),
            unregistered: unregistered.into_iter().collect(),
            resolver: Box::new(resolver),
        })
    }

    /// What a deck drawn with `faces` renders its text with.
    pub fn text_fonts<'a>(&'a self, faces: &'a DeckFaces) -> TextFonts<'a> {
        TextFonts {
            resolver: faces.resolver.as_ref(),
            mapping: &self.mapping,
            platform: CjkPlatform::MacOs,
        }
    }
}

/// The faces one deck is drawn with.
pub struct DeckFaces {
    /// The files PowerPoint's faces were found in.
    pub files: Vec<PathBuf>,
    /// The PostScript names the PDF embeds that no folder holds.
    pub missing: Vec<String>,
    /// The PostScript names a folder holds as a file the system has not
    /// registered, so PowerPoint cannot draw with them: a file copied into
    /// `~/Library/Fonts` stays unregistered until it is installed.
    pub unregistered: Vec<String>,
    resolver: Box<dyn FontResolver + Send + Sync>,
}

/// The PostScript names the system has registered: on macOS the indented
/// lines `atsutil fonts -list` prints; `None` on a system without that list.
fn registered_names() -> Result<Option<BTreeSet<String>>, Box<dyn Error>> {
    if !cfg!(target_os = "macos") {
        return Ok(None);
    }
    let out = Command::new("atsutil")
        .args(["fonts", "-list"])
        .output()
        .map_err(|e| format!("atsutil fonts -list: {e}"))?;
    if !out.status.success() {
        return Err(format!("atsutil fonts -list exited with {}", out.status).into());
    }
    Ok(Some(parse_registered(&String::from_utf8_lossy(
        &out.stdout,
    ))))
}

/// The names `atsutil fonts -list` printed: every line indented under a
/// section heading.
fn parse_registered(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter(|line| line.starts_with(char::is_whitespace))
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The names `pdffonts` printed: the first column of every line after the
/// rule under the header, the subset prefix removed.
pub fn parse_pdffonts(text: &str) -> BTreeSet<String> {
    text.lines()
        .skip_while(|line| !line.starts_with("---"))
        .skip(1)
        .filter_map(|line| line.split_whitespace().next())
        .map(|name| match name.split_once('+') {
            Some((prefix, rest)) if prefix.len() == 6 => rest.to_owned(),
            _ => name.to_owned(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atsutil_lists_the_indented_names() {
        let text =
            "System Fonts:\n\tArialMT\n\tAlBayan-Bold\nUser Fonts:\n\tNotoSansCJKkr-Regular\n";
        let names: Vec<String> = parse_registered(text).into_iter().collect();
        assert_eq!(names, ["AlBayan-Bold", "ArialMT", "NotoSansCJKkr-Regular"]);
    }

    #[test]
    fn pdffonts_names_lose_their_subset_prefix() {
        let text = "name                                 type              encoding         emb sub uni object ID\n\
------------------------------------ ----------------- ---------------- --- --- --- ---------\n\
AAAAAC+Calibri                       TrueType          WinAnsi          yes yes yes      8  0\n\
AAAAAE+ArialMT                       TrueType          WinAnsi          yes yes yes     10  0\n\
AAAAAG+Calibri                       TrueType          WinAnsi          yes yes yes     17  0\n";
        let names: Vec<String> = parse_pdffonts(text).into_iter().collect();
        assert_eq!(names, ["ArialMT", "Calibri"]);
    }

    /// Two files of a folder holding one PostScript name: the newer face is
    /// kept whichever file sorts last, and a tie keeps the first.
    #[test]
    fn the_newest_face_of_a_name_is_kept() {
        let faces = |order: &[(&str, u32, &str)]| {
            newest_per_name(
                order
                    .iter()
                    .map(|(n, r, p)| ((*n).to_owned(), *r, PathBuf::from(p)))
                    .collect(),
            )
        };
        let v1 = (
            "NotoSansCJKkr-Regular",
            0x0001_0107,
            "NotoSansCJKkr-Regular.otf",
        );
        let v2 = ("NotoSansCJKkr-Regular", 0x0002_0107, "NotoSansCJK.ttc");
        for order in [[v2, v1], [v1, v2]] {
            assert_eq!(
                faces(&order)["NotoSansCJKkr-Regular"],
                PathBuf::from("NotoSansCJK.ttc")
            );
        }
        let tie = faces(&[("A", 1, "a.ttf"), ("A", 1, "b.ttf")]);
        assert_eq!(tie["A"], PathBuf::from("a.ttf"));
    }

    /// The revision is read from the `head` table as stored: DejaVu Sans 2.37.
    #[test]
    fn the_font_revision_is_read_from_the_head_table() {
        let bytes = crate::typecore_dir::fixture_face("DejaVuSans.ttf");
        let names = postscript_names(&bytes);
        assert_eq!(names.len(), 1);
        let (name, revision) = &names[0];
        assert_eq!(name, "DejaVuSans");
        assert_eq!(*revision >> 16, 2);
        assert!(
            (f64::from(*revision) / 65536.0 - 2.37).abs() < 0.001,
            "{revision:#x}"
        );
    }

    /// A folder that is missing or holds no app font file is refused, with the first file
    /// that did not read.
    #[test]
    fn an_app_font_folder_that_reads_no_face_is_refused_with_its_first_file() {
        let base =
            std::env::temp_dir().join(format!("typeslides-vrt-no-face-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let missing = base.join("missing");
        let empty = base.join("empty");
        fs::create_dir_all(&empty).expect("an empty folder");
        for dir in [&missing, &empty] {
            let Err(error) = FontIndex::load(dir) else {
                panic!("{} reads no face and is refused", dir.display());
            };
            let text = error.to_string();
            let first = dir.join("LiberationSans-Regular.ttf");
            assert!(
                text.starts_with(
                    "the app font set reads no face: app font LiberationSans-Regular.ttf"
                ),
                "{text}"
            );
            assert!(text.contains(&*first.to_string_lossy()), "{text}");
        }
        fs::remove_dir_all(&base).expect("the scratch folders");
    }

    #[test]
    fn a_pdf_without_fonts_names_none() {
        let text = "name type encoding emb sub uni object ID\n--- ---\n";
        assert!(parse_pdffonts(text).is_empty());
    }
}
