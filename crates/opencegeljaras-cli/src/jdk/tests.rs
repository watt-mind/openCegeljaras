//! Tests of the JDK engine: the protocol parser always, and the embedded
//! helper against the synthetic CC0 mini graph whenever a `java` is on
//! `PATH`. Nothing private is read and nothing is fetched.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::*;

/// A stored fixture path at the repository root.
fn fixture(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(relative)
}

/// The mini graph's verified mirror and its canonical root schema.
fn mini() -> (PathBuf, PathBuf) {
    let bundle = fs::canonicalize(fixture("schemas/good")).expect("mini bundle");
    let root = bundle.join("schema.e-cegjegyzek.hu/schema/mini/wrapper-20260101.xsd");
    (bundle, root)
}

/// The `java` the real-helper tests use, or `None` to skip them.
fn java() -> Option<PathBuf> {
    let found = locate(None);
    if found.is_none() {
        eprintln!("no java on PATH: the real JDK helper tests are skipped");
    }
    found
}

const TIMEOUT: Duration = Duration::from_secs(120);

#[test]
fn a_conforming_run_needs_the_version_the_result_and_exit_zero() {
    let run = parse("version\t17.0.1\nresult\tconforming\n", Some(0)).expect("a run");
    assert_eq!(run.version, "17.0.1");
    assert!(run.conforming);
    assert_eq!(run.unparsed, 0);
}

#[test]
fn a_nonconforming_run_carries_its_findings() {
    let stderr = "version\t21\nfinding\t4\t28\tcvc-pattern-valid\tcvc-pattern-valid: Value 'x'.\nresult\tnonconforming\n";
    let run = parse(stderr, Some(3)).expect("a run");
    assert!(!run.conforming);
    assert_eq!(
        run.findings,
        vec![Finding {
            line: 4,
            column: 28,
            key: "cvc-pattern-valid".to_owned(),
            message: "cvc-pattern-valid: Value 'x'.".to_owned(),
        }]
    );
}

#[test]
fn anything_but_a_complete_record_set_is_not_a_result() {
    let unavailable = parse("Error: could not find or load main class\n", Some(1));
    assert!(matches!(
        unavailable,
        Err(Failure {
            error: AdapterError::Unavailable { .. },
            version: None
        })
    ));
    for (stderr, code) in [
        ("version\t21\nfailed\tunresolved_schema\n", Some(2)),
        ("version\t21\nresult\tconforming\n", Some(3)),
        ("version\t21\nresult\tnonconforming\n", Some(3)),
        (
            "version\t21\nfinding\t1\t1\tk\tm\nresult\tconforming\n",
            Some(0),
        ),
        ("version\t21\nresult\tconforming\n", None),
    ] {
        let failure = parse(stderr, code).expect_err(stderr);
        assert_eq!(failure.version.as_deref(), Some("21"), "{stderr}");
        assert!(
            matches!(failure.error, AdapterError::Failed { .. }),
            "{stderr}"
        );
    }
}

#[test]
fn the_pinned_jar_digest_is_lowercase_hex() {
    assert_eq!(OFFICIAL_JAR_SHA256.len(), 64);
    assert!(
        OFFICIAL_JAR_SHA256
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    );
    assert_eq!(
        sha256(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn the_real_helper_accepts_a_conforming_mini_instance() {
    let Some(java) = java() else { return };
    let (bundle, root) = mini();
    let document = fs::read(fixture("schemas/instance-conforming.xml")).expect("instance");
    let run = run(
        &java,
        &Schemas::Mirror {
            bundle: &bundle,
            root: &root,
        },
        &document,
        TIMEOUT,
    )
    .expect("the helper answers");
    assert!(run.conforming, "{run:?}");
    assert!(run.findings.is_empty());
}

#[test]
fn the_real_helper_reports_xerces_keys_for_a_nonconforming_mini_instance() {
    let Some(java) = java() else { return };
    let (bundle, root) = mini();
    let document = fs::read(fixture("schemas/instance-nonconforming.xml")).expect("instance");
    let run = run(
        &java,
        &Schemas::Mirror {
            bundle: &bundle,
            root: &root,
        },
        &document,
        TIMEOUT,
    )
    .expect("the helper answers");
    assert!(!run.conforming);
    assert_eq!(run.exit_code, 3);
    assert!(
        run.findings
            .iter()
            .any(|finding| finding.key == "cvc-pattern-valid"),
        "{run:?}"
    );
    assert!(run.findings.iter().all(|finding| finding.line > 0));
}

#[test]
fn the_real_helper_refuses_a_schema_location_outside_the_mirror() {
    let Some(java) = java() else { return };
    let directory = tempfile::TempDir::new().expect("temp dir");
    let bundle = fs::canonicalize(directory.path()).expect("canonical");
    let host = bundle.join("schema.e-cegjegyzek.hu/schema/mini");
    fs::create_dir_all(&host).expect("mirror dirs");
    let root = host.join("root.xsd");
    fs::write(
        &root,
        r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" targetNamespace="urn:r" xmlns:o="urn:o">
  <xs:import namespace="urn:o" schemaLocation="https://example.invalid/other.xsd"/>
  <xs:element name="R" type="xs:string"/>
</xs:schema>
"#,
    )
    .expect("root schema");
    let failure = run(
        &java,
        &Schemas::Mirror {
            bundle: &bundle,
            root: &root,
        },
        b"<R xmlns=\"urn:r\">x</R>",
        TIMEOUT,
    )
    .expect_err("an unresolvable import is never fetched");
    assert!(
        matches!(failure.error, AdapterError::Failed { .. }),
        "{failure:?}"
    );
    assert!(failure.version.is_some());
}
