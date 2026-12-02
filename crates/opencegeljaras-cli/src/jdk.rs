//! The opt-in JDK (Xerces) engine used by `form validate --engine jdk`.
//!
//! A single-file Java helper, embedded in the binary, is written into a
//! private temporary directory together with a copy of the accepted document
//! bytes and run once with `java` (JDK 11 or later) under a cleared
//! environment. Schemas come either from a digest-verified mirror or from a
//! private copy of the official jar whose SHA-256 is pinned below. The helper
//! fails the run rather than resolve any schema location outside that mirror
//! or jar, so nothing is fetched over the network. A run establishes XSD
//! conformance as one JDK interprets it: not a signature check and not
//! acceptance by any authority.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::xmllint::{AdapterError, DOCUMENT_NAME, execute};

/// The validator name reported in output.
pub(crate) const VALIDATOR_NAME: &str = "jdk";
/// The embedded helper source.
const HELPER: &str = include_str!("jdk/FormValidator.java");
/// The helper's file name; the single-file launcher needs the `.java` suffix.
const HELPER_NAME: &str = "FormValidator.java";
/// The jar copy's name inside the private directory.
const JAR_NAME: &str = "official.jar";
/// The executable name looked up on `PATH` when `--java` is not given.
const EXECUTABLE: &str = "java";
/// The official jar this engine accepts, by name and digest.
pub(crate) const OFFICIAL_JAR_NAME: &str = "cegnyomtatvany-20260101-java9-1.0.34.jar";
/// Where the official jar is published.
pub(crate) const OFFICIAL_JAR_URL: &str =
    "https://schema.e-cegjegyzek.hu/schema/cegnyomtatvany/cegnyomtatvany-20260101-java9-1.0.34.jar";
/// Lowercase hex SHA-256 of [`OFFICIAL_JAR_NAME`] as published on 2026-12-02.
pub(crate) const OFFICIAL_JAR_SHA256: &str =
    "3d8fe67f9bd5f4767e0f11284343c3a4e0b6933eb9572ab43c42fddcdcca0d65";
/// The root schema's path inside the official jar.
const JAR_ENTRY: &str = "/cegnyomtatvany/cegnyomtatvany-20260101.xsd";
/// The largest jar read; the pinned one is about 640 KiB.
pub(crate) const JAR_LIMIT: u64 = 16 * 1024 * 1024;
/// Environment variables passed to `java` beyond the shared allowlist.
const JAVA_ENVIRONMENT: &[&str] = &["JAVA_HOME"];

/// Where the schemas come from.
pub(crate) enum Schemas<'a> {
    /// A digest-verified `<host>/<path>` mirror and its canonical root schema.
    Mirror { bundle: &'a Path, root: &'a Path },
    /// The bytes of the official jar, already checked against the pin.
    Jar(&'a [u8]),
}

/// One finding reported by the helper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Finding {
    pub(crate) line: u64,
    pub(crate) column: u64,
    /// The Xerces error key, such as `cvc-pattern-valid`, or `unknown`.
    pub(crate) key: String,
    /// The full message; it can quote document values.
    pub(crate) message: String,
}

/// One completed run.
#[derive(Debug)]
pub(crate) struct Run {
    /// The `java.version` the helper reported.
    pub(crate) version: String,
    pub(crate) exit_code: i32,
    pub(crate) conforming: bool,
    pub(crate) findings: Vec<Finding>,
    /// Lines that matched no record of the protocol.
    pub(crate) unparsed: usize,
}

/// Why the engine could not answer, with the Java version when one was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failure {
    pub(crate) error: AdapterError,
    pub(crate) version: Option<String>,
}

/// Locate `java`: the explicit path if given, else the first on `PATH`.
///
/// The path is made absolute but its last link is not followed: version
/// managers install `java` as a shim that dispatches on its own name.
pub(crate) fn locate(explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = explicit {
        return absolute_file(path);
    }
    let search = std::env::var_os("PATH")?;
    for directory in std::env::split_paths(&search) {
        if directory.as_os_str().is_empty() {
            continue;
        }
        let mut names = vec![EXECUTABLE.to_owned()];
        if cfg!(windows) {
            names.push(format!("{EXECUTABLE}.exe"));
        }
        for name in names {
            if let Some(found) = absolute_file(&directory.join(name)) {
                return Some(found);
            }
        }
    }
    None
}

fn absolute_file(path: &Path) -> Option<PathBuf> {
    let absolute = std::path::absolute(path).ok()?;
    absolute.is_file().then_some(absolute)
}

/// A path Java can parse: Windows verbatim `\\?\C:\…` prefixes, which
/// `canonicalize` produces and `java.nio` rejects, are dropped for drive paths.
fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if cfg!(windows) && rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => path.to_path_buf(),
    }
}

/// Lowercase hex SHA-256 of `bytes`.
pub(crate) fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Parse the helper's standard error into a run, or the reason there is none.
fn parse(stderr: &str, code: Option<i32>) -> Result<Run, Failure> {
    let mut version = None;
    let mut result = None;
    let mut findings = Vec::new();
    let mut unparsed = 0;
    for raw in stderr.lines() {
        let fields: Vec<&str> = raw.split('\t').collect();
        match fields.as_slice() {
            ["version", value] if version.is_none() => version = Some((*value).to_owned()),
            ["finding", line, column, key, message] => {
                match (line.parse::<u64>(), column.parse::<u64>()) {
                    (Ok(line), Ok(column)) => findings.push(Finding {
                        line,
                        column,
                        key: (*key).to_owned(),
                        message: (*message).to_owned(),
                    }),
                    _ => unparsed += 1,
                }
            }
            ["result", "conforming"] => result = Some(true),
            ["result", "nonconforming"] => result = Some(false),
            ["failed", _] => {}
            _ => unparsed += 1,
        }
    }
    let Some(version) = version else {
        return Err(Failure {
            error: AdapterError::Unavailable { version: None },
            version: None,
        });
    };
    let failed = |version: String| Failure {
        error: AdapterError::Failed {
            version: None,
            exit_code: code,
        },
        version: Some(version),
    };
    match (result, code) {
        (Some(true), Some(0)) if findings.is_empty() => Ok(Run {
            version,
            exit_code: 0,
            conforming: true,
            findings,
            unparsed,
        }),
        (Some(false), Some(3)) if !findings.is_empty() => Ok(Run {
            version,
            exit_code: 3,
            conforming: false,
            findings,
            unparsed,
        }),
        _ => Err(failed(version)),
    }
}

/// Validate one document's bytes with the JDK against `schemas`.
pub(crate) fn run(
    exe: &Path,
    schemas: &Schemas<'_>,
    document: &[u8],
    timeout: Duration,
) -> Result<Run, Failure> {
    let internal = Failure {
        error: AdapterError::Failed {
            version: None,
            exit_code: None,
        },
        version: None,
    };
    let directory = tempfile::TempDir::new().map_err(|_| internal.clone())?;
    let private = directory.path();
    std::fs::write(private.join(HELPER_NAME), HELPER).map_err(|_| internal.clone())?;
    std::fs::write(private.join(DOCUMENT_NAME), document).map_err(|_| internal.clone())?;

    let mut command = Command::new(exe);
    command.current_dir(private).arg(HELPER_NAME);
    match schemas {
        Schemas::Mirror { bundle, root } => {
            command.arg("mirror").arg(plain(bundle)).arg(plain(root));
        }
        Schemas::Jar(bytes) => {
            std::fs::write(private.join(JAR_NAME), bytes).map_err(|_| internal.clone())?;
            command
                .arg("jar")
                .arg(private.join(JAR_NAME))
                .arg(JAR_ENTRY);
        }
    }
    command.arg(DOCUMENT_NAME);
    let Some((code, stderr)) = execute(&mut command, JAVA_ENVIRONMENT, timeout) else {
        return Err(Failure {
            error: AdapterError::Unavailable { version: None },
            version: None,
        });
    };
    parse(&stderr, code)
}

#[cfg(test)]
mod tests;
