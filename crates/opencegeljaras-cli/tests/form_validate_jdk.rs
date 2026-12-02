//! Contract tests for `form validate --engine jdk` over the built binary.
//!
//! The refusal paths need no Java. The real-helper test runs whenever a
//! `java` is on `PATH` and is skipped otherwise; it validates a synthetic form
//! against the synthetic CC0 mini graph, which does not declare the form's
//! root, so the JDK must report a finding. Two `#[ignore]` tests use an
//! operator's own mirror and official jar, named by environment variables.
//! Nothing private is read and nothing is fetched.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn fixture(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(relative)
}

fn text(path: &Path) -> String {
    path.to_str().expect("test paths are UTF-8").to_owned()
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_opencegeljaras"))
        .args(args)
        .output()
        .expect("CLI should run")
}

/// `form validate --engine jdk` of one fixture against the mini bundle.
fn validate_mini(document: &str, extra: &[&str]) -> Output {
    let document = text(&fixture(document));
    let bundle = text(&fixture("schemas/good"));
    let manifest = text(&fixture("schemas/manifest.json"));
    let mut args = vec![
        "form",
        "validate",
        &document,
        "--engine",
        "jdk",
        "--bundle",
        &bundle,
        "--manifest",
        &manifest,
    ];
    args.extend_from_slice(extra);
    run(&args)
}

/// `form validate --engine jdk --official-jar JAR` of one fixture.
fn validate_jar(document: &str, jar: &str, extra: &[&str]) -> Output {
    let document = text(&fixture(document));
    let mut args = vec![
        "form",
        "validate",
        &document,
        "--engine",
        "jdk",
        "--official-jar",
        jar,
    ];
    args.extend_from_slice(extra);
    run(&args)
}

fn body(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("stdout should be one JSON object")
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("diagnostics should be UTF-8")
}

fn assert_single_diagnostic(output: &Output, code: &str, exit: i32) {
    assert_eq!(output.status.code(), Some(exit), "{}", stderr(output));
    assert_eq!(
        stderr(output),
        format!("opencegeljaras: form validate: {code} (exit {exit})\n")
    );
}

fn java_on_path() -> bool {
    let Some(search) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&search)
        .any(|directory| directory.join("java").is_file() || directory.join("java.exe").is_file())
}

#[test]
fn an_unpinned_jar_is_refused_before_java_runs() {
    let jar = text(&fixture("schemas/manifest.json"));
    let output = validate_jar(
        "forms/nevfoglalasi-conforming.xml",
        &jar,
        &["--json", "--java", "/no/such/java"],
    );
    assert_single_diagnostic(&output, "bundle_unverified", 5);
    let data = &body(&output)["data"];
    let jar = &data["bundle"]["official_jar"];
    assert_eq!(jar["verified"], false);
    assert_eq!(jar["name"], "cegnyomtatvany-20260101-java9-1.0.34.jar");
    assert_eq!(
        jar["expected_sha256"],
        "3d8fe67f9bd5f4767e0f11284343c3a4e0b6933eb9572ab43c42fddcdcca0d65"
    );
    assert_eq!(data["validator"], Value::Null);
    assert_eq!(data["checks"]["xsd_conformance"], "not_performed");
    assert!(
        data["notice"]
            .as_str()
            .is_some_and(|notice| notice.contains("JDK"))
    );
}

#[test]
fn an_unreadable_jar_is_refused() {
    let output = validate_jar(
        "forms/nevfoglalasi-conforming.xml",
        "/no/such/official.jar",
        &["--json"],
    );
    assert_single_diagnostic(&output, "bundle_unreadable", 1);
}

#[test]
fn a_missing_java_is_reported_as_unavailable_with_the_way_out() {
    let output = validate_mini(
        "forms/nevfoglalasi-conforming.xml",
        &["--java", "/no/such/java"],
    );
    assert_single_diagnostic(&output, "validator_unavailable", 5);
    let report = String::from_utf8(output.stdout).expect("UTF-8 report");
    assert!(
        report.contains("\nbundle: verified\nvalidator: none\n  no java could be run: a JDK 11 or later is required; name one with --java EXE\n"),
        "{report}"
    );
}

#[test]
fn engine_options_must_match_the_engine() {
    let document = text(&fixture("forms/nevfoglalasi-conforming.xml"));
    let bundle = text(&fixture("schemas/good"));
    for args in [
        vec![
            "form", "validate", &document, "--bundle", &bundle, "--java", "x",
        ],
        vec!["form", "validate", &document, "--official-jar", "x"],
        vec![
            "form",
            "validate",
            &document,
            "--engine",
            "jdk",
            "--bundle",
            &bundle,
            "--xmllint",
            "x",
        ],
        vec![
            "form",
            "validate",
            &document,
            "--engine",
            "jdk",
            "--bundle",
            &bundle,
            "--official-jar",
            "x",
        ],
        vec!["form", "validate", &document, "--engine", "jdk"],
        vec![
            "form", "validate", &document, "--engine", "saxon", "--bundle", &bundle,
        ],
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
    }
}

#[test]
fn the_real_jdk_reports_redacted_xerces_findings() {
    if !java_on_path() {
        eprintln!("no java on PATH: skipped");
        return;
    }
    let output = validate_mini("forms/nevfoglalasi-conforming.xml", &["--json"]);
    assert_single_diagnostic(&output, "nonconformant", 4);
    let data = &body(&output)["data"];
    assert_eq!(data["validator"]["name"], "jdk");
    assert!(data["validator"]["version"].is_string());
    assert_eq!(data["validator"]["exit_code"], 3);
    assert_eq!(data["checks"]["xsd_conformance"], "failed");
    assert_eq!(data["values_redacted"], true);
    let finding = &data["findings"][0];
    assert!(finding["line"].as_u64().is_some_and(|line| line > 0));
    assert!(finding["column"].is_u64());
    assert!(
        finding["key"]
            .as_str()
            .is_some_and(|key| key.starts_with("cvc-")),
        "{finding}"
    );
    assert_eq!(finding["message"], "message redacted");
    assert_eq!(finding.get("element"), None);
}

/// Validate one created golden form with an operator-supplied source.
fn operator_run(variable: &str, flag: &str) -> Option<Output> {
    let Some(source) = std::env::var_os(variable) else {
        eprintln!("{variable} is not set: skipped");
        return None;
    };
    let source = source.to_str().expect("UTF-8 path").to_owned();
    let document = text(&fixture("create/cegbejegyzes-minta-kft.xml"));
    Some(run(&[
        "form", "validate", &document, "--engine", "jdk", flag, &source, "--json",
    ]))
}

#[test]
#[ignore = "needs an operator's verified mirror in OPENCEGELJARAS_SCHEMA_BUNDLE and a JDK"]
fn a_created_form_conforms_under_the_jdk_against_a_verified_mirror() {
    let Some(output) = operator_run("OPENCEGELJARAS_SCHEMA_BUNDLE", "--bundle") else {
        return;
    };
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(body(&output)["data"]["checks"]["xsd_conformance"], "passed");
}

#[test]
#[ignore = "needs the official jar in OPENCEGELJARAS_OFFICIAL_JAR and a JDK"]
fn a_created_form_conforms_under_the_jdk_against_the_official_jar() {
    let Some(output) = operator_run("OPENCEGELJARAS_OFFICIAL_JAR", "--official-jar") else {
        return;
    };
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let data = &body(&output)["data"];
    assert_eq!(data["bundle"]["official_jar"]["verified"], true);
    assert_eq!(data["checks"]["xsd_conformance"], "passed");
}
