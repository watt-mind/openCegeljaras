//! `receipt inspect` against synthetic receipts and stand-in tools.
//!
//! The stand-ins in `tests/fixtures/receipt/bin` are committed shell scripts:
//! the "receipt" is a text bundle they split into an acknowledgement and a
//! fake PDF whose remaining lines are the result text. Nothing real is read.

use std::process::{Command, Output};

use serde_json::Value;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_opencegeljaras"))
        .args(args)
        .output()
        .expect("CLI should run")
}

#[test]
fn a_missing_receipt_is_an_input_error() {
    let output = run(&["receipt", "inspect", "/nonexistent/receipt.et3", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    let body: Value = serde_json::from_slice(&output.stdout).expect("one JSON object");
    assert_eq!(body["error"]["code"], "input_unreadable");
    assert_eq!(body["verified"], false);
    assert_eq!(body["submitted"], false);
}

#[cfg(unix)]
mod faked {
    use std::fs;
    use std::path::{Path, PathBuf};

    use tempfile::TempDir;

    use super::*;

    fn fixture(name: &str) -> String {
        format!(
            "{}/../../tests/fixtures/receipt/{name}",
            env!("CARGO_MANIFEST_DIR")
        )
    }

    /// A receipt bundle with an acknowledgement and an optional result text.
    fn bundle(directory: &Path, result: Option<&str>) -> PathBuf {
        let mut text = String::from("--ack--\n");
        text.push_str(&fs::read_to_string(fixture("acknowledgement.xml")).unwrap());
        if let Some(result) = result {
            text.push_str("--pdf--\n%PDF-fake\n");
            text.push_str(&fs::read_to_string(fixture(result)).unwrap());
        }
        let path = directory.join("receipt.et3");
        fs::write(&path, text).unwrap();
        path
    }

    fn inspect(receipt: &Path, extra: &[&str]) -> Output {
        let openszigno = fixture("bin/openszigno");
        let pdftotext = fixture("bin/pdftotext");
        let mut args = vec![
            "receipt",
            "inspect",
            receipt.to_str().unwrap(),
            "--openszigno",
            &openszigno,
            "--pdftotext",
            &pdftotext,
        ];
        args.extend_from_slice(extra);
        run(&args)
    }

    fn body(output: &Output) -> Value {
        serde_json::from_slice(&output.stdout).expect("one JSON object")
    }

    #[test]
    fn an_accepted_receipt_reports_its_facts_and_exits_zero() {
        let directory = TempDir::new().unwrap();
        let receipt = bundle(directory.path(), Some("accepted.txt"));
        let output = inspect(&receipt, &["--json"]);
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty());
        let body = body(&output);
        assert_eq!(body["ok"], true);
        assert_eq!(body["command"], "receipt inspect");
        assert_eq!(body["verified"], false);
        let data = &body["data"];
        assert_eq!(data["acknowledgement"]["filing_id"], "100000000000001");
        assert_eq!(
            data["acknowledgement"]["creation_date"],
            "2026-01-05T08:07:05Z"
        );
        assert_eq!(data["check_result"]["outcome"], "accepted");
        assert_eq!(
            data["check_result"]["received_at_local"],
            "2026-01-05T09:07:03"
        );
        assert_eq!(data["check_result"]["addressee"]["chamber_id"], "99999999");
        assert_eq!(data["checks"]["filing_id_consistent"], "passed");
        assert_eq!(data["checks"]["error_lines"], "none");
        assert_eq!(data["checks"]["dossier_digest"], "not_performed");
        assert_eq!(data["checks"]["signature"], "not_performed");
        assert_eq!(data["tools"][0]["name"], "openszigno");
        assert_eq!(data["tools"][1]["name"], "pdftotext");
    }

    #[test]
    fn the_human_report_states_the_outcome_and_what_was_not_done() {
        let directory = TempDir::new().unwrap();
        let receipt = bundle(directory.path(), Some("accepted.txt"));
        let output = inspect(&receipt, &[]);
        assert_eq!(output.status.code(), Some(0));
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.starts_with("outcome: accepted\nfiling id: 100000000000001\n"));
        assert!(text.contains("errors: none\n"));
        assert!(text.contains("signature: not verified (use openszigno verify)\n"));
    }

    #[test]
    fn a_rejected_receipt_fails_with_its_error_lines() {
        let directory = TempDir::new().unwrap();
        let receipt = bundle(directory.path(), Some("rejected.txt"));
        let output = inspect(&receipt, &["--json"]);
        assert_eq!(output.status.code(), Some(4));
        let body = body(&output);
        assert_eq!(body["ok"], false);
        assert_eq!(body["error"]["code"], "filing_rejected");
        let result = &body["data"]["check_result"];
        assert_eq!(result["outcome"], "rejected");
        assert_eq!(result["errors"].as_array().unwrap().len(), 1);
        assert!(
            result["errors"][0]["lines"][0]
                .as_str()
                .unwrap()
                .starts_with("Hiba, nem felel meg")
        );
        assert_eq!(body["data"]["checks"]["error_lines"], "present");
    }

    #[test]
    fn the_submitted_dossier_is_matched_against_the_file_digest() {
        let directory = TempDir::new().unwrap();
        let receipt = bundle(directory.path(), Some("accepted.txt"));
        let submitted = fixture("submitted.es3");
        let output = inspect(&receipt, &["--json", "--dossier", &submitted]);
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(body(&output)["data"]["checks"]["dossier_digest"], "passed");

        let other = fixture("accepted.txt");
        let output = inspect(&receipt, &["--json", "--dossier", &other]);
        assert_eq!(output.status.code(), Some(4));
        let body = body(&output);
        assert_eq!(body["error"]["code"], "dossier_digest_mismatch");
        assert_eq!(body["data"]["checks"]["dossier_digest"], "failed");
    }

    #[test]
    fn a_receipt_without_its_result_document_cannot_be_judged() {
        let directory = TempDir::new().unwrap();
        let receipt = bundle(directory.path(), None);
        let output = inspect(&receipt, &["--json"]);
        assert_eq!(output.status.code(), Some(5));
        let body = body(&output);
        assert_eq!(body["error"]["code"], "check_result_missing");
        assert_eq!(
            body["data"]["acknowledgement"]["filing_id"],
            "100000000000001"
        );
    }

    #[test]
    fn a_container_openszigno_refuses_is_unreadable() {
        let directory = TempDir::new().unwrap();
        let receipt = directory.path().join("receipt.et3");
        fs::write(&receipt, "--fail--\n").unwrap();
        let output = inspect(&receipt, &["--json"]);
        assert_eq!(output.status.code(), Some(4));
        assert_eq!(body(&output)["error"]["code"], "receipt_unreadable");
    }

    #[test]
    fn a_missing_tool_is_reported_not_guessed() {
        let directory = TempDir::new().unwrap();
        let receipt = bundle(directory.path(), Some("accepted.txt"));
        let output = run(&[
            "receipt",
            "inspect",
            receipt.to_str().unwrap(),
            "--openszigno",
            "/nonexistent/openszigno",
            "--json",
        ]);
        assert_eq!(output.status.code(), Some(5));
        assert_eq!(body(&output)["error"]["code"], "tool_unavailable");
    }
}
