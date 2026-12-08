//! The `schema_location` check: whether the root names the wrapper schema.
//!
//! The court's portal rejects a form without the root schema location even
//! when it conforms; xmllint and the JDK engine are given the schema
//! explicitly and never read the attribute, so it is checked here.

use opencegeljaras_core::form::{FormStatus, Inspection, RootSchemaLocation};

use super::ValidateError;

/// The diagnostic for a root without `xsi:schemaLocation`.
pub(super) const SCHEMA_LOCATION_MISSING: &str = "the root Nyomtatvány carries no xsi:schemaLocation; the portal rejects such a form even when it conforms. Add xsi:schemaLocation=\"http://schema.e-cegjegyzek.hu/schema/cegnyomtatvany/cegnyomtatvany-20260101# http://schema.e-cegjegyzek.hu/schema/cegnyomtatvany/cegnyomtatvany-20260101.xsd\"";
/// The same, for an attribute that names something else.
pub(super) const SCHEMA_LOCATION_MISMATCH: &str = "the root Nyomtatvány's xsi:schemaLocation does not pair the 2026 wrapper namespace with http://schema.e-cegjegyzek.hu/schema/cegnyomtatvany/cegnyomtatvany-20260101.xsd, the one schema the portal accepts";

/// The `schema_location` check, from the inspected root alone.
pub(super) fn check(inspection: &Inspection) -> (&'static str, Option<ValidateError>) {
    if inspection.form.status != FormStatus::Recognized {
        return ("not_performed", None);
    }
    match inspection.input.root_schema_location {
        RootSchemaLocation::Official => ("passed", None),
        RootSchemaLocation::Absent => ("failed", Some(ValidateError::SchemaLocationMissing)),
        RootSchemaLocation::Other => ("failed", Some(ValidateError::SchemaLocationMismatch)),
    }
}

/// The human report's `schema location:` line, plus the expected value when
/// the check failed.
pub(super) fn report_lines(inspection: &Inspection) -> String {
    let (status, problem) = check(inspection);
    let mut lines = format!("schema location: {}\n", status.replace('_', " "));
    if let Some(problem) = problem {
        lines.push_str(&format!("  {}\n", problem.message()));
    }
    lines
}
