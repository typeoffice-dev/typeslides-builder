//! What converting a binary presentation may hold in memory.
//!
//! All a conversion makes stands in memory until the package is written: the pages read, the
//! pictures, the objects of other programs, the newer copies and the XML of the parts. They draw on
//! one sum. Each asks before its work, and what the work took counts whether or not anything came
//! of it, so that neither many pieces nor many failures add up past it.

use std::cell::Cell;
use std::io::Read;
use std::mem::size_of;

use flate2::read::ZlibDecoder;
use typecore_package::limits::{Limit, LimitExceeded, ReadLimits};

use super::links::TextLink;
use super::record::{Record, kind};
use super::sheet::{MAX_GROUP_DEPTH, Shape, Sheet};
use super::text::{Chars, Para, Run};

/// The most bytes read from a file of `file` bytes that stand in memory together within `limits`:
/// those a package may hold loaded, and the file's own, since what the file holds as it is (a
/// photograph, a sound) takes no more than the file does.
pub(crate) fn most_loaded(limits: &ReadLimits, file: usize) -> u64 {
    limits
        .loaded_bytes
        .saturating_add(file as u64)
        .min(limits.total_bytes)
}

/// The sum of what one conversion holds.
#[derive(Debug, Default)]
pub(crate) struct Held {
    limits: ReadLimits,
    used: Cell<u64>,
}

impl Held {
    /// The sum of a file of `file` bytes ([`most_loaded`]). The XML the newer copies unpack to is
    /// held to the XML limit and the file's length in the same way.
    pub fn new(limits: &ReadLimits, file: usize) -> Held {
        Held {
            limits: ReadLimits {
                loaded_bytes: most_loaded(limits, file),
                total_xml_bytes: limits.total_xml_bytes.saturating_add(file as u64),
                ..*limits
            },
            used: Cell::new(0),
        }
    }

    /// The limits what is unpacked is held to, with the file's own length in the sums.
    pub fn limits(&self) -> &ReadLimits {
        &self.limits
    }

    /// The bytes that may still be taken.
    pub fn left(&self) -> u64 {
        self.limits.loaded_bytes.saturating_sub(self.used.get())
    }

    /// Counts the `bytes` that `part` takes; refuses them past the sum.
    pub fn take(&self, part: &str, bytes: u64) -> Result<(), LimitExceeded> {
        let within = bytes <= self.left();
        self.used.set(self.used.get().saturating_add(bytes));
        match within {
            true => Ok(()),
            false => Err(LimitExceeded {
                limit: Limit::TotalBytes,
                part: Some(part.to_string()),
                bound: self.limits.loaded_bytes,
            }),
        }
    }

    /// The first `most` bytes the zlib stream `deflated` inflates to, taken for `part`; none when it
    /// is damaged before them. The bytes inflated count either way, or those read where they are
    /// more: a stream may be long and hold nothing.
    pub fn inflate(
        &self,
        part: &str,
        deflated: &[u8],
        most: u64,
    ) -> Result<Option<Vec<u8>>, LimitExceeded> {
        let mut decoder = ZlibDecoder::new(deflated);
        let mut data = Vec::new();
        // One byte past what is left tells a stream that goes on from one that ends there.
        let read = (&mut decoder)
            .take(most.min(self.left().saturating_add(1)))
            .read_to_end(&mut data);
        self.take(part, decoder.total_in().max(data.len() as u64))?;
        Ok(read.is_ok().then_some(data))
    }
}

/// What a page takes whatever it holds: its lists, its names and the parts it is written as.
const PAGE: usize = size_of::<Sheet>() + 4096;

/// The most bytes a map takes for one entry of a table of properties: its value, and its data with
/// the counts they are shared by.
const PROPERTY: usize = 96;

/// The shortest run of a text, and of its levels, in the records.
const RUN: usize = 6;

/// How deep the records that are read stand in a page: the groups, what holds the outermost one and
/// what the innermost shape holds. Nothing is read of those below.
const DEEPEST: usize = MAX_GROUP_DEPTH + 8;

/// The most bytes reading the page, or the list of texts, `container` takes: what the records in it
/// are read into, by their headers alone.
pub(crate) fn weight(container: &Record<'_>) -> u64 {
    let run = size_of::<Run<Para>>().max(size_of::<Run<Chars>>());
    let mut sum = PAGE;
    let mut stack = vec![container.children()];
    while let Some(records) = stack.last_mut() {
        let Some(record) = records.next() else {
            stack.pop();
            continue;
        };
        let length = record.data.len();
        sum = sum.saturating_add(match record.kind {
            kind::SP_CONTAINER => size_of::<Shape>(),
            kind::FOPT | kind::SECONDARY_FOPT | kind::TERTIARY_FOPT => {
                usize::from(record.instance).min(length / 6) * PROPERTY + length
            }
            kind::STYLE_TEXT_PROP_ATOM
            | kind::MASTER_TEXT_PROP_ATOM
            | kind::TEXT_SPECIAL_INFO_ATOM => length / RUN * run,
            kind::TX_MASTER_STYLE_ATOM => 5 * size_of::<(Para, Chars)>(),
            // Two bytes for a character stated in one, and a link or a field for the rest.
            _ => size_of::<TextLink>() + if record.is_container() { 0 } else { 2 * length },
        });
        if stack.len() < DEEPEST {
            stack.push(record.children());
        }
    }
    sum as u64
}
