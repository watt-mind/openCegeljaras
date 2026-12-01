//! The `form create` file adapter: read one spec, write one form, never
//! replace an existing file.
//!
//! Neither path ever appears in any output, and spec values never reach
//! standard error. A created form is not validated, signed, or filed.

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use clap::Args;
use opencegeljaras_core::form::create::{self, CREATE_NOTICE, CreateError, Created, SPEC_LIMIT};
use serde_json::{Value, json};

use crate::output::{CommandError, CommandResult, failure, output, success, write_diagnostic};
use crate::output::{write_json, write_text};

/// The command name reported in envelopes and diagnostics.
const COMMAND: &str = "form create";

/// Arguments of `opencegeljaras form create`.
#[derive(Debug, Args)]
pub(crate) struct CreateArgs {
    /// Path of the JSON spec describing the form.
    #[arg(long)]
    spec: PathBuf,
    /// Write the form to this new file instead of standard output. An
    /// existing file is never replaced.
    #[arg(long)]
    out: Option<PathBuf>,
    /// Emit one stable JSON report on stdout. Requires `--out`.
    #[arg(long, requires = "out")]
    json: bool,
}

/// A refusal with its fixed code, message, and exit code.
struct Refusal {
    code: &'static str,
    message: &'static str,
    exit: u8,
    data: Value,
}

impl Refusal {
    fn plain(code: &'static str, message: &'static str, exit: u8) -> Self {
        Self {
            code,
            message,
            exit,
            data: base_data(),
        }
    }
}

/// The checks block for a run that wrote nothing or something.
fn checks(spec_rules: &str) -> Value {
    json!({
        "spec_rules": spec_rules,
        "xsd_conformance": "not_performed",
        "signature": "not_performed",
        "authority_acceptance": "not_performed",
    })
}

/// The `data` keys shared by every outcome, with nothing yet established.
fn base_data() -> Value {
    json!({
        "form": null,
        "output": null,
        "sections": null,
        "findings": null,
        "findings_truncated": null,
        "checks": checks("not_performed"),
        "notice": CREATE_NOTICE,
    })
}

/// Create one form from a spec file.
pub(crate) fn create(args: &CreateArgs) -> CommandResult {
    match run(args) {
        Ok((created, None)) => output(write_text(&created.xml)),
        Ok((_, Some(data))) => output(if args.json {
            write_json(&success(COMMAND, data))
        } else {
            write_text(&human_report(&data))
        }),
        Err(refusal) => {
            if args.json {
                output(write_json(&failure(
                    COMMAND,
                    refusal.code,
                    refusal.message,
                    refusal.data,
                )))?;
            }
            write_diagnostic(&format!(
                "opencegeljaras: {COMMAND}: {} (exit {})\n",
                refusal.code, refusal.exit
            ));
            Err(CommandError::Reported(refusal.exit))
        }
    }
}

/// Create the form; with `--out`, also write it and return the report data.
fn run(args: &CreateArgs) -> Result<(Created, Option<Value>), Refusal> {
    let bytes = read_spec(&args.spec)?;
    let created = create::create(&bytes).map_err(spec_refusal)?;
    let Some(path) = &args.out else {
        return Ok((created, None));
    };
    write_new(path, created.xml.as_bytes())?;
    let data = created_data(&created);
    Ok((created, Some(data)))
}

fn created_data(created: &Created) -> Value {
    json!({
        "form": {
            "variant": created.variant,
            "wrapper_namespace": create::wrapper_namespace(),
            "variant_namespace": created.variant_namespace,
        },
        "output": { "bytes": created.xml.len(), "sha256": created.sha256 },
        "sections": created.sections,
        "findings": [],
        "findings_truncated": false,
        "checks": checks("passed"),
        "notice": CREATE_NOTICE,
    })
}

/// Read the spec under the size limit, following symlinks. Every failure
/// reason collapses into one code, as `form inspect` does.
fn read_spec(path: &Path) -> Result<Vec<u8>, Refusal> {
    let unreadable = || {
        Refusal::plain(
            "spec_unreadable",
            "the spec could not be read as a regular file",
            1,
        )
    };
    let too_large = || Refusal::plain("spec_too_large", "the spec is larger than 1 MiB", 1);
    let file = fs::File::open(path).map_err(|_| unreadable())?;
    let metadata = file.metadata().map_err(|_| unreadable())?;
    if !metadata.is_file() {
        return Err(unreadable());
    }
    if metadata.len() > SPEC_LIMIT {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    file.take(SPEC_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| unreadable())?;
    if bytes.len() as u64 > SPEC_LIMIT {
        return Err(too_large());
    }
    Ok(bytes)
}

fn spec_refusal(error: CreateError) -> Refusal {
    match error {
        CreateError::Invalid(spec) => {
            let mut data = base_data();
            data["location"] = json!({ "line": spec.line, "column": spec.column });
            data["reason"] = json!(spec.reason);
            Refusal {
                code: "spec_invalid",
                message: "the spec is not a supported form-create JSON document",
                exit: 1,
                data,
            }
        }
        CreateError::Nonconformant {
            findings,
            truncated,
        } => {
            let mut data = base_data();
            data["findings"] = json!(findings);
            data["findings_truncated"] = json!(truncated);
            data["checks"] = checks("failed");
            Refusal {
                code: "spec_nonconformant",
                message: "the spec violates rules of the pinned form schemas",
                exit: 4,
                data,
            }
        }
    }
}

/// Create `path` and write `bytes`, refusing an existing file or symlink and
/// removing a partial file on failure.
fn write_new(path: &Path, bytes: &[u8]) -> Result<(), Refusal> {
    let unwritable = || {
        Refusal::plain(
            "output_unwritable",
            "the output file could not be written",
            3,
        )
    };
    let mut file = match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(Refusal::plain(
                "output_exists",
                "the output file already exists",
                1,
            ));
        }
        Err(_) => return Err(unwritable()),
    };
    if file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .is_err()
    {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(unwritable());
    }
    Ok(())
}

fn human_report(data: &Value) -> String {
    let sections: Vec<&str> = data["sections"]
        .as_array()
        .map(|list| list.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    format!(
        "created: {}\nbytes: {}\nsha256: {}\nsections: {}\nspec rules: passed\nxsd conformance: not performed\nverification: not performed\nsubmission: not performed\n",
        data["form"]["variant"].as_str().unwrap_or_default(),
        data["output"]["bytes"],
        data["output"]["sha256"].as_str().unwrap_or_default(),
        sections.join(", "),
    )
}
