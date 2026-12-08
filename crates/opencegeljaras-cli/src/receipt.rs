//! `receipt inspect`: what a company-court digital receipt (`.et3`) says.
//!
//! The container is opened by `openszigno extract`, the sibling tool that
//! owns e-dossier handling, and the result PDF's text is laid out by
//! `pdftotext -layout`. Both run through the same hardened process adapter as
//! `form validate`'s xmllint: located explicitly, spawned once in a private
//! temporary directory with a cleared environment and a fixed argument list,
//! under a timeout. This command reads; it verifies no signature, sends
//! nothing, and never acknowledges service.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use clap::{Args, Subcommand};
use opencegeljaras_core::receipt::{
    self, Acknowledgement, CheckResult, MAX_ACKNOWLEDGEMENT_BYTES, SHA256_ALGORITHM,
};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use crate::output::{
    CommandError, CommandResult, failure, output, success, write_diagnostic, write_json, write_text,
};
use crate::xmllint::{execute, locate_executable};

const COMMAND: &str = "receipt inspect";
/// The largest receipt accepted. Real ones are a few hundred KiB.
const MAX_RECEIPT_BYTES: u64 = 64 * 1024 * 1024;
/// The largest submitted dossier hashed for `--dossier`.
const MAX_DOSSIER_BYTES: u64 = 1024 * 1024 * 1024;
/// The largest result PDF and the largest text read back from `pdftotext`.
const MAX_PDF_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TEXT_BYTES: u64 = 8 * 1024 * 1024;
/// How long either tool may run.
const TIMEOUT: Duration = Duration::from_secs(60);
const NOTICE: &str = "what the receipt's acknowledgement and result text state; the receipt's signature was not verified (use openszigno verify), nothing was sent, and service was not acknowledged";

/// `receipt` subcommands.
#[derive(Debug, Subcommand)]
pub(crate) enum ReceiptCommand {
    /// Read one company-court digital receipt (.et3). Read-only; verifies no
    /// signature.
    Inspect(InspectArgs),
}

#[derive(Debug, Args)]
pub(crate) struct InspectArgs {
    /// The receipt file (.et3).
    path: PathBuf,
    /// The submitted dossier (.es3), to compare with the receipt's digest.
    #[arg(long, value_name = "ES3")]
    dossier: Option<PathBuf>,
    /// The openszigno executable; default: the first on PATH.
    #[arg(long, value_name = "EXE")]
    openszigno: Option<PathBuf>,
    /// The pdftotext executable (poppler); default: the first on PATH.
    #[arg(long, value_name = "EXE")]
    pdftotext: Option<PathBuf>,
    /// Emit one stable JSON object on stdout.
    #[arg(long)]
    json: bool,
}

/// Why the command stopped or failed, with its exit code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Problem {
    InputUnreadable,
    InputTooLarge,
    DossierUnreadable,
    OpenszignoUnavailable,
    ReceiptUnreadable,
    NotAReceipt,
    CheckResultMissing,
    PdftotextUnavailable,
    PdftotextFailed,
    DigestUnsupported,
    Rejected,
    OutcomeUnknown,
    ReceiptErrors,
    FilingIdMismatch,
    DigestMismatch,
}

impl Problem {
    fn code(self) -> &'static str {
        match self {
            Self::InputUnreadable => "input_unreadable",
            Self::InputTooLarge => "input_too_large",
            Self::DossierUnreadable => "dossier_unreadable",
            Self::OpenszignoUnavailable | Self::PdftotextUnavailable => "tool_unavailable",
            Self::ReceiptUnreadable => "receipt_unreadable",
            Self::NotAReceipt => "not_a_receipt",
            Self::CheckResultMissing => "check_result_missing",
            Self::PdftotextFailed => "tool_failed",
            Self::DigestUnsupported => "dossier_digest_unsupported",
            Self::Rejected => "filing_rejected",
            Self::OutcomeUnknown => "outcome_unknown",
            Self::ReceiptErrors => "receipt_errors",
            Self::FilingIdMismatch => "filing_id_mismatch",
            Self::DigestMismatch => "dossier_digest_mismatch",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Self::InputUnreadable => "the receipt could not be read as a regular file",
            Self::InputTooLarge => "the receipt is larger than this command accepts",
            Self::DossierUnreadable => {
                "the --dossier file could not be read as a regular file of accepted size"
            }
            Self::OpenszignoUnavailable => {
                "no openszigno could be run; install it or name it with --openszigno EXE"
            }
            Self::ReceiptUnreadable => "openszigno could not extract the receipt's documents",
            Self::NotAReceipt => {
                "the file does not hold exactly one e-Szignó acknowledgement and at most one result PDF"
            }
            Self::CheckResultMissing => {
                "the receipt's result PDF (Informatikai vizsgálat eredménye) was not extracted; an openszigno that extracts documents attached to a signature is required"
            }
            Self::PdftotextUnavailable => {
                "no pdftotext could be run; install poppler or name it with --pdftotext EXE"
            }
            Self::PdftotextFailed => "pdftotext did not produce text from the result PDF",
            Self::DigestUnsupported => {
                "the receipt's file digest is not SHA-256, so --dossier cannot be compared"
            }
            Self::Rejected => {
                "the filing was not forwarded to the court and is deemed not submitted; deadlines keep running"
            }
            Self::OutcomeUnknown => {
                "the result text states neither acceptance nor rejection in the known wording"
            }
            Self::ReceiptErrors => "the result text reports one or more \"Hiba,\" lines",
            Self::FilingIdMismatch => {
                "the filing id in the result text differs from the acknowledgement's"
            }
            Self::DigestMismatch => {
                "the submitted dossier's SHA-256 differs from the receipt's file digest"
            }
        }
    }

    fn exit(self) -> u8 {
        match self {
            Self::InputUnreadable | Self::InputTooLarge | Self::DossierUnreadable => 1,
            Self::OpenszignoUnavailable
            | Self::CheckResultMissing
            | Self::PdftotextUnavailable
            | Self::PdftotextFailed
            | Self::DigestUnsupported => 5,
            _ => 4,
        }
    }
}

/// Everything established, in order.
#[derive(Default)]
struct Report {
    receipt_bytes: Option<u64>,
    acknowledgement: Option<Acknowledgement>,
    result: Option<CheckResult>,
    dossier: Option<(u64, String)>,
    tools: Vec<Value>,
}

pub(crate) fn run(command: &ReceiptCommand) -> CommandResult {
    match command {
        ReceiptCommand::Inspect(args) => inspect(args),
    }
}

fn inspect(args: &InspectArgs) -> CommandResult {
    let mut report = Report::default();
    let problem = establish(args, &mut report)
        .err()
        .or_else(|| judge(&report));
    emit(args, &report, problem)
}

/// Read the receipt and the optional dossier, run both tools, and fill in
/// what each step established. The first step that cannot go on stops it.
fn establish(args: &InspectArgs, report: &mut Report) -> Result<(), Problem> {
    let bytes = read_bounded(&args.path, MAX_RECEIPT_BYTES).map_err(|too_large| {
        if too_large {
            Problem::InputTooLarge
        } else {
            Problem::InputUnreadable
        }
    })?;
    report.receipt_bytes = Some(bytes.len() as u64);
    if let Some(dossier) = &args.dossier {
        report.dossier = Some(hash_file(dossier).ok_or(Problem::DossierUnreadable)?);
    }

    let directory = tempfile::TempDir::new().map_err(|_| Problem::ReceiptUnreadable)?;
    // openszigno refuses an output path through a symbolic link, and the
    // platform temporary directory is one on some systems.
    let root = fs::canonicalize(directory.path()).map_err(|_| Problem::ReceiptUnreadable)?;
    fs::write(root.join("receipt.et3"), &bytes).map_err(|_| Problem::ReceiptUnreadable)?;

    let openszigno = locate_executable(args.openszigno.as_deref(), "openszigno")
        .ok_or(Problem::OpenszignoUnavailable)?;
    let mut extract = Command::new(&openszigno);
    extract
        .current_dir(&root)
        .args(["extract", "receipt.et3", "--output", "out", "--json"]);
    let (code, _) = execute(&mut extract, &[], TIMEOUT).ok_or(Problem::OpenszignoUnavailable)?;
    report
        .tools
        .push(json!({ "name": "openszigno", "exit_code": code }));
    if code != Some(0) {
        return Err(Problem::ReceiptUnreadable);
    }

    let (acknowledgements, pdfs) = extracted(&root.join("out"));
    let [acknowledgement] = acknowledgements.as_slice() else {
        return Err(Problem::NotAReceipt);
    };
    report.acknowledgement = Some(acknowledgement.clone());
    let pdf = match pdfs.as_slice() {
        [] => return Err(Problem::CheckResultMissing),
        [pdf] => pdf,
        _ => return Err(Problem::NotAReceipt),
    };
    fs::write(root.join("result.pdf"), pdf).map_err(|_| Problem::PdftotextFailed)?;

    let pdftotext = locate_executable(args.pdftotext.as_deref(), "pdftotext")
        .ok_or(Problem::PdftotextUnavailable)?;
    let mut layout = Command::new(&pdftotext);
    layout
        .current_dir(&root)
        .args(["-layout", "-enc", "UTF-8", "result.pdf", "result.txt"]);
    let (code, _) = execute(&mut layout, &[], TIMEOUT).ok_or(Problem::PdftotextUnavailable)?;
    report
        .tools
        .push(json!({ "name": "pdftotext", "exit_code": code }));
    let text = (code == Some(0))
        .then(|| read_bounded(&root.join("result.txt"), MAX_TEXT_BYTES).ok())
        .flatten()
        .ok_or(Problem::PdftotextFailed)?;
    report.result = Some(receipt::interpret_result(&String::from_utf8_lossy(&text)));
    Ok(())
}

/// The acknowledgements and PDFs among the extracted top-level files.
///
/// Only regular files directly in `out` are read; an embedded dossier's
/// directory is not a receipt document. Each is recognised by its content,
/// never by the name openszigno derived from the receipt's titles.
fn extracted(out: &Path) -> (Vec<Acknowledgement>, Vec<Vec<u8>>) {
    let mut acknowledgements = Vec::new();
    let mut pdfs = Vec::new();
    let Ok(entries) = fs::read_dir(out) else {
        return (acknowledgements, pdfs);
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    for path in paths {
        let Ok(bytes) = read_bounded(&path, MAX_PDF_BYTES) else {
            continue;
        };
        if bytes.starts_with(b"%PDF-") {
            pdfs.push(bytes);
        } else if bytes.len() <= MAX_ACKNOWLEDGEMENT_BYTES
            && let Ok(acknowledgement) = receipt::parse_acknowledgement(&bytes)
        {
            acknowledgements.push(acknowledgement);
        }
    }
    (acknowledgements, pdfs)
}

/// Read a regular file of at most `limit` bytes. `Err(true)` means too large.
fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>, bool> {
    let file = fs::File::open(path).map_err(|_| false)?;
    let metadata = file.metadata().map_err(|_| false)?;
    if !metadata.is_file() {
        return Err(false);
    }
    if metadata.len() > limit {
        return Err(true);
    }
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| false)?;
    if bytes.len() as u64 > limit {
        return Err(true);
    }
    Ok(bytes)
}

/// The size and base64 SHA-256 of one regular file, streamed.
fn hash_file(path: &Path) -> Option<(u64, String)> {
    let file = fs::File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > MAX_DOSSIER_BYTES {
        return None;
    }
    let mut reader = file.take(MAX_DOSSIER_BYTES + 1);
    let mut hasher = Sha256::new();
    let mut chunk = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let read = reader.read(&mut chunk).ok()?;
        if read == 0 {
            break;
        }
        total += read as u64;
        hasher.update(&chunk[..read]);
    }
    (total <= MAX_DOSSIER_BYTES).then(|| (total, receipt::base64(&hasher.finalize())))
}

/// The check results, each `passed`, `failed`, or `not_performed`.
struct Checks {
    outcome: &'static str,
    error_lines: &'static str,
    filing_id: &'static str,
    dossier_digest: &'static str,
}

fn checks(report: &Report) -> Checks {
    let outcome = report
        .result
        .as_ref()
        .map_or("not_performed", |result| result.outcome.code());
    let error_lines = report.result.as_ref().map_or("not_performed", |result| {
        if result.errors.is_empty() {
            "none"
        } else {
            "present"
        }
    });
    let filing_id = match (
        report
            .acknowledgement
            .as_ref()
            .and_then(|ack| ack.filing_id.as_deref()),
        report
            .result
            .as_ref()
            .and_then(|result| result.filing_id.as_deref()),
    ) {
        (Some(acknowledged), Some(stated)) if acknowledged == stated => "passed",
        (Some(_), Some(_)) => "failed",
        _ => "not_performed",
    };
    let dossier_digest = match (&report.dossier, &report.acknowledgement) {
        (Some((_, mine)), Some(ack))
            if ack.digest_algorithm.as_deref() == Some(SHA256_ALGORITHM) =>
        {
            if ack.digest_value.as_deref() == Some(mine.as_str()) {
                "passed"
            } else {
                "failed"
            }
        }
        _ => "not_performed",
    };
    Checks {
        outcome,
        error_lines,
        filing_id,
        dossier_digest,
    }
}

/// The first failed check, once everything was established.
fn judge(report: &Report) -> Option<Problem> {
    let checks = checks(report);
    match checks.outcome {
        "rejected" => return Some(Problem::Rejected),
        "unknown" => return Some(Problem::OutcomeUnknown),
        _ => {}
    }
    if checks.error_lines == "present" {
        return Some(Problem::ReceiptErrors);
    }
    if checks.filing_id == "failed" {
        return Some(Problem::FilingIdMismatch);
    }
    match (checks.dossier_digest, report.dossier.is_some()) {
        ("failed", _) => Some(Problem::DigestMismatch),
        ("not_performed", true) => Some(Problem::DigestUnsupported),
        _ => None,
    }
}

fn data(report: &Report) -> Value {
    let acknowledgement = report.acknowledgement.as_ref().map(|ack| {
        json!({
            "creation_date": ack.creation_date,
            "source_location": ack.source_location,
            "filing_id": ack.filing_id,
            "file_digest": {
                "algorithm": ack.digest_algorithm,
                "value": ack.digest_value,
            },
        })
    });
    let result = report.result.as_ref().map(|result| {
        let errors: Vec<Value> = result
            .errors
            .iter()
            .map(|block| json!({ "check": block.check, "lines": block.lines }))
            .collect();
        json!({
            "outcome": result.outcome.code(),
            "received_at_local": result.received_at_local,
            "time_zone": "Europe/Budapest",
            "filing_id": result.filing_id,
            "subject": result.subject,
            "addressee": {
                "name": result.addressee.name,
                "chamber_id": result.addressee.chamber_id,
                "email": result.addressee.email,
            },
            "court": result.court,
            "errors": errors,
            "errors_truncated": result.errors_truncated,
        })
    });
    let dossier = report
        .dossier
        .as_ref()
        .map(|(bytes, sha256)| json!({ "bytes": bytes, "sha256_base64": sha256 }));
    let checks = checks(report);
    json!({
        "receipt": { "bytes": report.receipt_bytes },
        "acknowledgement": acknowledgement,
        "check_result": result,
        "dossier": dossier,
        "tools": report.tools,
        "checks": {
            "outcome": checks.outcome,
            "error_lines": checks.error_lines,
            "filing_id_consistent": checks.filing_id,
            "dossier_digest": checks.dossier_digest,
            "signature": "not_performed",
        },
        "notice": NOTICE,
    })
}

/// Keep letters, digits, and printable ASCII; escape everything else, so
/// that a control or bidirectional character never reaches a terminal raw.
fn display(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_alphanumeric() || (' '..='~').contains(&character) || character == '–' {
            shown.push(character);
        } else {
            let mut units = [0u16; 2];
            for unit in character.encode_utf16(&mut units) {
                shown.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    shown
}

fn or_none(value: Option<&str>) -> String {
    value.map_or_else(|| String::from("none"), display)
}

fn human(report: &Report) -> String {
    let checks = checks(report);
    let ack = report.acknowledgement.as_ref();
    let result = report.result.as_ref();
    let mut text = format!("outcome: {}\n", checks.outcome.replace('_', " "));
    text.push_str(&format!(
        "filing id: {}\n",
        or_none(ack.and_then(|ack| ack.filing_id.as_deref()))
    ));
    text.push_str(&format!(
        "received at (Europe/Budapest): {}\n",
        or_none(result.and_then(|result| result.received_at_local.as_deref()))
    ));
    text.push_str(&format!(
        "receipt issued (UTC): {}\n",
        or_none(ack.and_then(|ack| ack.creation_date.as_deref()))
    ));
    if let Some(result) = result {
        text.push_str(&format!(
            "subject: {}\n",
            or_none(result.subject.as_deref())
        ));
        text.push_str(&format!(
            "addressee: {} (chamber id {}, e-mail {})\n",
            or_none(result.addressee.name.as_deref()),
            or_none(result.addressee.chamber_id.as_deref()),
            or_none(result.addressee.email.as_deref())
        ));
        text.push_str(&format!("court: {}\n", or_none(result.court.as_deref())));
        if result.errors.is_empty() {
            text.push_str("errors: none\n");
        } else {
            text.push_str("errors:\n");
            for block in &result.errors {
                text.push_str(&format!("  {}\n", or_none(block.check.as_deref())));
                for line in &block.lines {
                    text.push_str(&format!("    {}\n", display(line)));
                }
            }
        }
    }
    text.push_str(&format!(
        "file digest: {}\n",
        or_none(ack.and_then(|ack| ack.digest_value.as_deref()))
    ));
    text.push_str(&format!(
        "filing id consistent: {}\n",
        checks.filing_id.replace('_', " ")
    ));
    text.push_str(&format!(
        "dossier digest: {}\n",
        checks.dossier_digest.replace('_', " ")
    ));
    text.push_str("signature: not verified (use openszigno verify)\nsubmission: not performed\n");
    text
}

fn emit(args: &InspectArgs, report: &Report, problem: Option<Problem>) -> CommandResult {
    let data = data(report);
    let written = match (args.json, problem) {
        (true, None) => write_json(&success(COMMAND, data)),
        (true, Some(problem)) => {
            write_json(&failure(COMMAND, problem.code(), problem.message(), data))
        }
        (false, _) if report.receipt_bytes.is_some() => write_text(&human(report)),
        (false, _) => Ok(()),
    };
    output(written)?;
    let Some(problem) = problem else {
        return Ok(());
    };
    write_diagnostic(&format!(
        "opencegeljaras: {COMMAND}: {}: {} (exit {})\n",
        problem.code(),
        problem.message(),
        problem.exit()
    ));
    Err(CommandError::Reported(problem.exit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_keeps_hungarian_letters_and_escapes_controls() {
        assert_eq!(display("Fővárosi Törvényszék"), "Fővárosi Törvényszék");
        assert_eq!(display("a\u{202e}b\nc"), "a\\u202eb\\u000ac");
    }

    #[test]
    fn every_problem_has_a_distinct_meaning_and_a_known_exit() {
        for problem in [
            Problem::InputUnreadable,
            Problem::InputTooLarge,
            Problem::DossierUnreadable,
            Problem::OpenszignoUnavailable,
            Problem::ReceiptUnreadable,
            Problem::NotAReceipt,
            Problem::CheckResultMissing,
            Problem::PdftotextUnavailable,
            Problem::PdftotextFailed,
            Problem::DigestUnsupported,
            Problem::Rejected,
            Problem::OutcomeUnknown,
            Problem::ReceiptErrors,
            Problem::FilingIdMismatch,
            Problem::DigestMismatch,
        ] {
            assert!([1, 4, 5].contains(&problem.exit()));
            assert!(!problem.message().is_empty());
            assert!(!problem.code().is_empty());
        }
    }
}
