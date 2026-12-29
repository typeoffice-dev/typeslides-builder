//! The checks a package as read gets that an authored deck gets from the registry: every
//! typed part's attributes and simple child elements against their simple types' facets, and
//! every chart's and extended chart's cell references against the workbook it embeds.

use std::sync::OnceLock;

use typecore_model::facets::{Scanned, scan};
use typecore_ooxml::TypeBinding;
use typeslides_model::facets::PRESENTATION_FACETS;
use typeslides_model::schema::PRESENTATION_EXTENSIONS;

use crate::assemble::chart_ranges::{self, LISTED};
use crate::{Content, Deferred, Package};
use typecore_package::{Finding, ReadLimits};

/// A value outside its simple type in one part.
#[derive(Debug, Clone, PartialEq)]
pub struct PartScan {
    /// The part name, as the package spells it.
    pub part: String,
    pub scanned: Scanned,
}

/// What [`check`] found, the first [`LISTED`] of each.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Checked {
    /// Values outside their simple types, part by part in package order.
    pub facets: Vec<PartScan>,
    /// Chart and extended chart formulas that name a sheet or cells the part's embedded
    /// workbook lacks.
    pub chart_ranges: Vec<Finding>,
}

/// Checks the typed parts of `package` as they are held: the values each keeps as read, the
/// formulas each chart and extended chart keeps beside its workbook, each workbook read within
/// the default [`ReadLimits`].
pub fn check(package: &Package) -> Checked {
    check_with(package, &ReadLimits::default())
}

/// As [`check`], each embedded workbook read within `limits`.
pub fn check_with(package: &Package, limits: &ReadLimits) -> Checked {
    checked(package, limits, &|_| None)
}

/// As [`check_with`] for a package read with its binary parts left in it: each embedded
/// workbook is inflated from where the package lives for the check, and let go after it.
pub fn check_deferred(deferred: &Deferred, limits: &ReadLimits) -> Checked {
    checked(&deferred.package, limits, &|name| {
        deferred.parts.inflate(name).ok()
    })
}

/// The checks of `package`, a binary part it does not hold inflated by `binary`.
fn checked(
    package: &Package,
    limits: &ReadLimits,
    binary: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Checked {
    let mut facets = Vec::new();
    for part in &package.parts {
        let Content::Typed { root, .. } = &part.content else {
            continue;
        };
        let Some(binding) = binding(root.ct()) else {
            continue;
        };
        // A part past the bound is not read at all.
        let left = LISTED.saturating_sub(facets.len());
        if left == 0 {
            break;
        }
        facets.extend(
            scan(
                &root.write(),
                binding,
                Some(&PRESENTATION_EXTENSIONS),
                &PRESENTATION_FACETS,
                left,
            )
            .into_iter()
            .take(left)
            .map(|scanned| PartScan {
                part: part.name.clone(),
                scanned,
            }),
        );
    }
    Checked {
        facets,
        chart_ranges: chart_ranges::package_findings_with(package, limits, binary),
    }
}

/// The binding of the complex type `ct`.
pub(crate) fn binding(ct: &str) -> Option<TypeBinding> {
    static BINDINGS: OnceLock<Vec<TypeBinding>> = OnceLock::new();
    BINDINGS
        .get_or_init(typeslides_model::schema::bindings)
        .iter()
        .find(|t| t.ct == ct)
        .copied()
}
