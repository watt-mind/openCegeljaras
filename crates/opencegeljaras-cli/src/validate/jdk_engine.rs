//! Steps 2 to 7 of `form validate` for `--engine jdk`.
//!
//! The schemas are established first, exactly as for the xmllint engine: a
//! bundle is digest-verified against the manifest, or the official jar is read
//! under a size limit and compared with its pinned SHA-256. Only then is
//! `java` located and the embedded helper run once.

use std::io::Read;
use std::path::Path;

use serde_json::{Value, json};

use super::{
    Finding, Findings, MAX_FINDINGS, MESSAGE_SCALARS, Outcome, REDACTED_MESSAGE, TIMEOUT,
    ValidateArgs, ValidateError, cut, emit, fail,
};
use crate::jdk::{self, Schemas};
use crate::output::{CommandError, CommandResult};
use crate::schemas::{self, BundleProblem};
use crate::xmllint::AdapterError;

/// The fixed notice carried by every `form validate --engine jdk` envelope.
pub(super) const NOTICE: &str = "XSD conformance of one form against the pinned 2026 graph as interpreted by the named JDK's built-in validator; not the technical conditions, not a signature check, not acceptance";
/// The `validator_unavailable` message for the JDK engine.
pub(super) const SUPPORTED_JAVA: &str =
    "no java could be run: a JDK 11 or later is required; name one with --java EXE";
/// Unicode scalar values kept from one Xerces error key.
const KEY_SCALARS: usize = 64;

/// Read the official jar under the size limit; `None` when unreadable.
fn read_jar(path: &Path) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(jdk::JAR_LIMIT + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= jdk::JAR_LIMIT).then_some(bytes)
}

/// The `validator` field for the JDK engine.
fn validator_value(version: Option<String>, exit_code: Option<i32>) -> Value {
    json!({ "name": jdk::VALIDATOR_NAME, "version": version, "exit_code": exit_code })
}

/// Turn the helper's findings into the shared, cut and redacted, findings.
fn collect(run: &jdk::Run, show_values: bool) -> Findings {
    let mut findings = Findings {
        items: Vec::new(),
        truncated: run.findings.len() > MAX_FINDINGS,
        unparsed: run.unparsed,
        redacted: !show_values,
    };
    for finding in run.findings.iter().take(MAX_FINDINGS) {
        let message = if show_values {
            cut(&finding.message, MESSAGE_SCALARS)
        } else {
            REDACTED_MESSAGE.to_owned()
        };
        findings.items.push(Finding {
            line: finding.line,
            column: Some(finding.column),
            key: Some(cut(&finding.key, KEY_SCALARS)),
            element: String::new(),
            message,
        });
    }
    findings
}

/// Verify the schemas, locate `java`, and run the helper once.
pub(super) fn conform(
    outcome: &mut Outcome<'_>,
    bytes: &[u8],
    args: &ValidateArgs,
) -> CommandResult {
    outcome.notice = NOTICE;
    outcome.hint = SUPPORTED_JAVA;
    let jar;
    let bundle_root;
    let schemas = if let Some(path) = args.official_jar.as_deref() {
        let Some(read) = read_jar(path) else {
            return emit(
                outcome,
                args,
                Some((
                    "bundle_unreadable",
                    "the official jar could not be read as a regular file within the size limit",
                    1,
                )),
            );
        };
        let digest = jdk::sha256(&read);
        let verified = digest == jdk::OFFICIAL_JAR_SHA256;
        outcome.bundle = json!({
            "official_jar": {
                "name": jdk::OFFICIAL_JAR_NAME,
                "url": jdk::OFFICIAL_JAR_URL,
                "expected_sha256": jdk::OFFICIAL_JAR_SHA256,
                "sha256": digest,
                "bytes": read.len(),
                "verified": verified,
            }
        });
        if !verified {
            return fail(outcome, args, ValidateError::BundleUnverified);
        }
        jar = read;
        Schemas::Jar(&jar)
    } else {
        let Some(bundle) = args.bundle.as_deref() else {
            return Err(CommandError::Reported(3));
        };
        let check = match schemas::check_bundle(bundle, args.manifest.as_deref()) {
            Ok(check) => check,
            Err(BundleProblem::Internal) => return Err(CommandError::Reported(3)),
            Err(BundleProblem::Refused(error)) => {
                return emit(outcome, args, Some((error.code(), error.message(), 1)));
            }
        };
        outcome.bundle = check.data;
        let Some(root) = check.form_root.filter(|_| check.form_closure_verified) else {
            return fail(outcome, args, ValidateError::BundleUnverified);
        };
        let Ok(canonical) = std::fs::canonicalize(bundle) else {
            return fail(outcome, args, ValidateError::BundleUnverified);
        };
        bundle_root = (canonical, root);
        Schemas::Mirror {
            bundle: &bundle_root.0,
            root: &bundle_root.1,
        }
    };

    let Some(exe) = jdk::locate(args.java.as_deref()) else {
        outcome.validator = validator_value(None, None);
        outcome.unavailable = true;
        return fail(outcome, args, ValidateError::JavaUnavailable);
    };
    match jdk::run(&exe, &schemas, bytes, TIMEOUT) {
        Err(jdk::Failure { error, version }) => match error {
            AdapterError::Unavailable { .. } => {
                outcome.validator = validator_value(version, None);
                outcome.unavailable = true;
                fail(outcome, args, ValidateError::JavaUnavailable)
            }
            AdapterError::Failed { exit_code, .. } => {
                outcome.validator = validator_value(version, exit_code);
                fail(outcome, args, ValidateError::ValidatorFailed)
            }
        },
        Ok(run) => {
            outcome.validator = validator_value(Some(run.version.clone()), Some(run.exit_code));
            outcome.findings = Some(collect(&run, args.show_values));
            if run.conforming {
                outcome.conformance = "passed";
                emit(outcome, args, None)
            } else {
                outcome.conformance = "failed";
                fail(outcome, args, ValidateError::Nonconformant)
            }
        }
    }
}
