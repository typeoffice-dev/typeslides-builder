//! A PDF to one PNG per page, the size a slide is compared at.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Why a PDF could not be rasterised.
#[derive(Debug, thiserror::Error)]
pub enum RasterError {
    /// `pdftocairo` could not be started.
    #[error("pdftocairo: {0}; install poppler")]
    Spawn(io::Error),
    /// `pdftocairo` ran and refused the file.
    #[error("pdftocairo would not read {0}")]
    Refused(PathBuf),
    /// `pdftocairo -v` answered nothing that names a version.
    #[error("`pdftocairo -v` named no version")]
    NoVersion,
    /// `pdfinfo` could not be started, refused the file or named no page
    /// count.
    #[error("pdfinfo named no page count for {0}; install poppler")]
    NoPageCount(PathBuf),
    /// The pages `pdftocairo` wrote are not pages 1 to the count `pdfinfo` reports, each once.
    #[error(
        "{folder}: pdfinfo reports {page_count} pages and the pages written do not match: missing \
         {missing:?}, repeated {repeated:?}, beyond the count {beyond:?}"
    )]
    PageNames {
        /// The folder the pages were written to.
        folder: PathBuf,
        /// The pages `pdfinfo` reports.
        page_count: u32,
        /// Page numbers with no file.
        missing: Vec<u32>,
        /// Page numbers with more than one file.
        repeated: Vec<u32>,
        /// Page numbers outside 1 to the count.
        beyond: Vec<u32>,
    },
    /// The output folder could not be read or written.
    #[error("{path}: {source}")]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// What the file system said.
        source: io::Error,
    },
}

fn io_at(path: &Path) -> impl FnOnce(io::Error) -> RasterError + '_ {
    move |source| RasterError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// One PDF page per PNG, at 96 dpi so a page is one CSS pixel per point and the render is
/// the size a slide is compared at. Returns the pages written, `out/slide-<page>.png`, in
/// page order.
///
/// `pdftocairo`, not `pdftoppm`: poppler's Splash rasteriser puts each glyph at a
/// whole-pixel vertical origin, so at 96 dpi its text lands 0.13 to 0.53 px above where
/// the page's vectors put it (measured in `TypeSlides` 1 on `PowerPoint`'s PDFs of its text
/// decks against the same pages drawn at 960 dpi and averaged down). Cairo keeps the
/// vertical origin. `TypeSlides` 1 also drew each page at eight times 96 dpi and reduced it
/// through the filter its own renderer used; that filter is not in this repository, so the
/// pages here are drawn at 96 dpi directly ([`RASTERIZER`]).
///
/// The numbers in the names are PDF page numbers. Where a deck hides slides they are not
/// slide numbers; [`crate::deck::map_pages`] says which slide each page is.
pub fn rasterize(pdf: &Path, out: &Path) -> Result<Vec<PathBuf>, RasterError> {
    std::fs::create_dir_all(out).map_err(io_at(out))?;
    let output = Command::new("pdftocairo")
        .args(RASTERIZER_ARGS)
        .arg(pdf)
        .arg(out.join("slide"))
        .output()
        .map_err(RasterError::Spawn)?;
    // poppler reports what it had to reconstruct on stderr; it is passed on with the PDF it
    // is about, so a warning can be traced to its deck.
    let said = String::from_utf8_lossy(&output.stderr);
    for line in said.lines().filter(|l| !l.trim().is_empty()) {
        eprintln!("pdftocairo: {}: {line}", pdf.display());
    }
    if !output.status.success() {
        return Err(RasterError::Refused(pdf.to_path_buf()));
    }
    number_pages(out, page_count(pdf)?)
}

/// Renames the pages `pdftocairo` wrote into `out` from `slide-01.png` to `slide-1.png`, the
/// names the corpus reads, and returns them in page order, after checking they are pages 1 to
/// `page_count` each once.
///
/// The folder is listed whole before anything is renamed: a file renamed while the listing is
/// read can be listed again under its new name (APFS does), which counted a page twice.
pub fn number_pages(out: &Path, page_count: u32) -> Result<Vec<PathBuf>, RasterError> {
    let mut written: Vec<(u32, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(out).map_err(io_at(out))? {
        let path = entry.map_err(io_at(out))?.path();
        let number = path
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|stem| stem.strip_prefix("slide-"))
            .and_then(|n| n.parse::<u32>().ok());
        if let Some(number) = number {
            written.push((number, path));
        }
    }
    written.sort_by_key(|(number, _)| *number);
    let numbers: Vec<u32> = written.iter().map(|(n, _)| *n).collect();
    if numbers != (1..=page_count).collect::<Vec<_>>() {
        let mut repeated: Vec<u32> = numbers
            .windows(2)
            .filter(|w| w[0] == w[1])
            .map(|w| w[0])
            .collect();
        repeated.dedup();
        return Err(RasterError::PageNames {
            folder: out.to_path_buf(),
            page_count,
            missing: (1..=page_count)
                .filter(|n| numbers.binary_search(n).is_err())
                .collect(),
            repeated,
            beyond: numbers
                .iter()
                .copied()
                .filter(|n| *n == 0 || *n > page_count)
                .collect(),
        });
    }
    let mut pages = Vec::with_capacity(written.len());
    for (number, path) in written {
        let target = out.join(format!("slide-{number}.png"));
        if target != path {
            std::fs::rename(&path, &target).map_err(io_at(&target))?;
        }
        pages.push(target);
    }
    Ok(pages)
}

/// The number of pages `pdfinfo` reports for `pdf`.
pub fn page_count(pdf: &Path) -> Result<u32, RasterError> {
    let output = Command::new("pdfinfo")
        .arg(pdf)
        .output()
        .map_err(RasterError::Spawn)?;
    if !output.status.success() {
        return Err(RasterError::NoPageCount(pdf.to_path_buf()));
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|line| line.strip_prefix("Pages:"))
        .and_then(|n| n.trim().parse().ok())
        .ok_or_else(|| RasterError::NoPageCount(pdf.to_path_buf()))
}

/// The `pdftocairo` build on this machine, as its `-v` names it.
pub fn pdftocairo_version() -> Result<String, RasterError> {
    let output = Command::new("pdftocairo")
        .arg("-v")
        .output()
        .map_err(RasterError::Spawn)?;
    // poppler prints its version on stderr.
    let text = String::from_utf8_lossy(&output.stderr).into_owned()
        + &String::from_utf8_lossy(&output.stdout);
    text.lines()
        .map(str::trim)
        .find(|line| line.starts_with("pdftocairo version"))
        .map(ToOwned::to_owned)
        .ok_or(RasterError::NoVersion)
}

/// The arguments every page is drawn with, ahead of the PDF and the output prefix.
const RASTERIZER_ARGS: [&str; 3] = ["-r", "96", "-png"];

/// The rasteriser and its settings, as one string a reader can rerun.
pub const RASTERIZER: &str = "pdftocairo -r 96 -png";
