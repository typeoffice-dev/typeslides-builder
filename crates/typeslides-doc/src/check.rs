//! Diagnostics of a package as read: what [`typeslides_pptx::check`] finds, with the codes
//! an authored deck's registry gives the same mistakes. A package has no source position, so
//! each message starts with the part (and for a value, the element path) instead.

use typecore_package::ReadLimits;
use typecore_registry::diagnostic::value_range;
use typecore_registry::{Code, Diagnostic};
use typeslides_pptx::{Checked, Deferred, Package};

/// The diagnostics of `package`: `value-range` for a value outside its simple type,
/// `chart-range-outside` for a chart or extended chart formula outside the workbook it embeds,
/// each workbook read within the default [`ReadLimits`].
pub fn package_diagnostics(package: &Package) -> Vec<Diagnostic> {
    package_diagnostics_with(package, &ReadLimits::default())
}

/// As [`package_diagnostics`], each embedded workbook read within `limits`.
pub fn package_diagnostics_with(package: &Package, limits: &ReadLimits) -> Vec<Diagnostic> {
    diagnostics_of(&typeslides_pptx::check_with(package, limits))
}

/// As [`package_diagnostics_with`] for a package read with its binary parts left where it
/// lives: each embedded workbook is inflated from there for the check.
pub fn package_diagnostics_deferred(deferred: &Deferred, limits: &ReadLimits) -> Vec<Diagnostic> {
    diagnostics_of(&typeslides_pptx::check_deferred(deferred, limits))
}

/// The diagnostics of what a check found.
fn diagnostics_of(checked: &Checked) -> Vec<Diagnostic> {
    let mut out: Vec<Diagnostic> = checked
        .facets
        .iter()
        .map(|f| {
            value_range(&f.scanned.violation)
                .context(format_args!("{} {}", f.part, f.scanned.path))
                .at(None::<&typecore_registry::Source>)
        })
        .collect();
    out.extend(checked.chart_ranges.iter().map(|f| {
        Diagnostic::new(
            Code::ChartRangeOutside,
            format!("{}: {}", f.part, f.message),
        )
    }));
    out
}
