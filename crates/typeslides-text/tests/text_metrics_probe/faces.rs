//! The probe's faces: the file PowerPoint drew each family from, looked
//! for where PowerPoint and the system install them.

use std::path::PathBuf;
use std::sync::Arc;

use typecore_font::SetFont;

/// The folders a face file is looked for in, PowerPoint's own bundle
/// first, as `testing/vrt` looks for the faces PowerPoint drew with.
const DIRS: [&str; 5] = [
    "/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts",
    "~/Library/Fonts",
    "/Library/Fonts",
    "/System/Library/Fonts",
    "/System/Library/Fonts/Supplemental",
];

/// Every family the probe decks name: the file PowerPoint drew it from and
/// that face's PostScript name (`readings.json`, `faces`, and the
/// `pdf_font` of each kerning line).
pub(crate) const FACES: [(&str, &str, &str); 11] = [
    ("Calibri", "Calibri.ttf", "Calibri"),
    ("Arial", "arial.ttf", "ArialMT"),
    ("Verdana", "Verdana.ttf", "Verdana"),
    ("Malgun Gothic", "malgun.ttf", "MalgunGothic"),
    ("Meiryo", "meiryo.ttc", "Meiryo"),
    ("Yu Gothic", "YuGothR.ttc", "YuGothic-Regular"),
    ("Microsoft JhengHei", "MSJH.ttf", "MicrosoftJhengHeiRegular"),
    ("Microsoft YaHei", "msyh.ttc", "MicrosoftYaHei"),
    ("Noto Sans", "NotoSans-Regular.ttf", "NotoSans-Regular"),
    (
        "Noto Sans CJK KR",
        "NotoSansCJK.ttc",
        "NotoSansCJKkr-Regular",
    ),
    (
        "Noto Serif CJK KR",
        "NotoSerifCJK.ttc",
        "NotoSerifCJKkr-Regular",
    ),
];

fn dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    DIRS.iter()
        .filter_map(|dir| match dir.strip_prefix("~/") {
            Some(rest) => home.as_ref().map(|home| home.join(rest)),
            None => Some(PathBuf::from(dir)),
        })
        .collect()
}

/// The PostScript name (name id 6) of a face.
pub(crate) fn postscript_name(face: &ttf_parser::Face<'_>) -> Option<String> {
    face.names()
        .into_iter()
        .filter(|name| name.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
        .find_map(|name| name.to_string())
}

/// `file` from the first folder that holds it with a face named
/// `postscript`.
pub(crate) fn find_face(file: &str, postscript: &str) -> Option<Vec<u8>> {
    for dir in dirs() {
        let Ok(bytes) = std::fs::read(dir.join(file)) else {
            continue;
        };
        let count = ttf_parser::fonts_in_collection(&bytes).unwrap_or(1);
        let holds = (0..count).any(|index| {
            ttf_parser::Face::parse(&bytes, index)
                .ok()
                .and_then(|face| postscript_name(&face))
                .is_some_and(|name| name == postscript)
        });
        if holds {
            return Some(bytes);
        }
    }
    None
}

/// The probe's faces, or the first one no folder holds.
pub(crate) fn faces() -> Result<Vec<SetFont>, String> {
    FACES
        .iter()
        .map(|(family, file, postscript)| {
            find_face(file, postscript)
                .map(|bytes| SetFont {
                    bytes: Arc::new(bytes),
                    family: None,
                })
                .ok_or_else(|| format!("{family} ({postscript} in {file})"))
        })
        .collect()
}
