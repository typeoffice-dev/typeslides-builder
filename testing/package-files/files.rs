//! The files of a package and the package of such files, for the tests that change a deck's parts
//! before it is read.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/// The files of the package `bytes` in its order, each with its name.
fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).expect("a zip");
    (0..zip.len())
        .map(|i| {
            let mut entry = zip.by_index(i).expect("an entry");
            let name = entry.name().expect("a UTF-8 name").into_owned();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).expect("reads");
            (name, data)
        })
        .collect()
}

/// The package of `files` in their order.
fn package<'f>(files: impl IntoIterator<Item = (&'f String, &'f Vec<u8>)>) -> Vec<u8> {
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        out.start_file(name.as_str(), SimpleFileOptions::default())
            .expect("starts");
        out.write_all(data).expect("writes");
    }
    out.finish().expect("closes").into_inner()
}

/// The files of the package `bytes` by name.
pub fn files_of(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    entries(bytes).into_iter().collect()
}

/// The package that holds `files`.
pub fn zipped(files: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    package(files)
}

/// The package `bytes` with the files `edit` leaves.
pub fn edited(bytes: &[u8], edit: impl FnOnce(&mut BTreeMap<String, Vec<u8>>)) -> Vec<u8> {
    let mut files = files_of(bytes);
    edit(&mut files);
    zipped(&files)
}

/// The package `bytes` with each file passed through `edit`, left out where that gives none.
pub fn rewritten(bytes: &[u8], edit: impl Fn(&str, Vec<u8>) -> Option<Vec<u8>>) -> Vec<u8> {
    let files: Vec<(String, Vec<u8>)> = entries(bytes)
        .into_iter()
        .filter_map(|(name, data)| edit(&name, data).map(|data| (name, data)))
        .collect();
    package(files.iter().map(|(name, data)| (name, data)))
}
