//! The parts of the package as a conversion writes them.

use typecore_package::limits::{Limit, LimitExceeded, Produced, ReadLimits};

use super::held::Held;
use super::xml::Context;
use crate::PptxError;

/// Parts by their names.
pub(crate) type Parts = Vec<(String, Vec<u8>)>;

/// How much a part may still hold.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stop {
    /// The bytes.
    pub bytes: usize,
    /// The limit they come from, and the bound that one states.
    limit: Limit,
    stated: u64,
}

impl Stop {
    /// Refuses the part `name` when writing it with `cx` passed the bytes it may hold.
    pub fn refuse(&self, cx: &Context<'_>, name: &str) -> Result<(), PptxError> {
        match cx.exceeded.get() {
            false => Ok(()),
            true => Err(PptxError::Limit(LimitExceeded {
                limit: self.limit,
                part: Some(name.to_string()),
                bound: self.stated,
            })),
        }
    }
}

/// The parts written so far, each held to what the package may hold as it is added.
pub(crate) struct Written<'a> {
    parts: Parts,
    produced: Produced<'a>,
    held: &'a Held,
}

impl<'a> Written<'a> {
    pub fn new(limits: &'a ReadLimits, held: &'a Held) -> Written<'a> {
        Written {
            parts: Vec::new(),
            produced: Produced::new(limits),
            held,
        }
    }

    /// How much the part `name` may hold beside those written.
    pub fn stop(&self, name: &str) -> Stop {
        let (bytes, limit, stated) = self.produced.bound_of(name);
        Stop {
            bytes: usize::try_from(bytes).unwrap_or(usize::MAX),
            limit,
            stated,
        }
    }

    /// Adds the part `name`, which counts with all the conversion holds.
    pub fn push(&mut self, name: &str, bytes: impl Into<Vec<u8>>) -> Result<(), PptxError> {
        let bytes = bytes.into();
        self.held
            .take(name, bytes.len() as u64)
            .map_err(PptxError::Limit)?;
        self.push_held([(name.to_string(), bytes)])
    }

    /// Adds parts whose bytes counted as they were read.
    pub fn push_held(
        &mut self,
        parts: impl IntoIterator<Item = (String, Vec<u8>)>,
    ) -> Result<(), PptxError> {
        for part in parts {
            self.parts.push(part);
            self.produced.check(&self.parts).map_err(PptxError::Limit)?;
        }
        Ok(())
    }

    /// The names of the parts.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().map(|(name, _)| name.as_str())
    }

    /// The parts, the last `leading` of them put before the others.
    pub fn finish(mut self, leading: usize) -> Parts {
        let leading = leading.min(self.parts.len());
        self.parts.rotate_right(leading);
        self.parts
    }
}
