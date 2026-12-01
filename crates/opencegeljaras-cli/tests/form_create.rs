//! Contract tests for `form create` over the built binary.
//!
//! Every spec used here is synthetic. Output files are written to a
//! per-process scratch directory and removed again; nothing private is read.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{Value, json};

/// A value that must never reach either stream.
const SENTINEL: &str = "SENTINEL-VALUE-7731";
/// The fixed notice of every outcome.
const NOTICE: &str =
    "deterministic form serialisation from a spec; not XSD validation, not signed, not filed";
/// The three stored spec/golden pairs.
const GOLDEN: &[&str] = &[
    "valtozas-minta-kft",
    "valtozas-alternativak",
    "valtozas-minimal",
];
/// The founding (registration request) spec/golden pairs.
const FOUNDING_GOLDEN: &[&str] = &["cegbejegyzes-minta-kft", "cegbejegyzes-alternativak"];

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/create")
        .join(name)
}

/// A fresh, empty per-test scratch directory.
fn scratch() -> PathBuf {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let directory = std::env::temp_dir().join(format!(
        "opencegeljaras-create-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("a scratch directory should be creatable");
    directory
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_opencegeljaras"))
        .args(args)
        .output()
        .expect("the binary should run")
}

fn create(spec: &Path, out: Option<&Path>, json: bool) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_opencegeljaras"));
    command.args(["form", "create", "--spec"]).arg(spec);
    if let Some(out) = out {
        command.arg("--out").arg(out);
    }
    if json {
        command.arg("--json");
    }
    command.output().expect("the binary should run")
}

fn body(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("stdout should be one JSON object")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Write a spec into `directory` and return its path.
fn write_spec(directory: &Path, spec: &Value) -> PathBuf {
    let path = directory.join("spec.json");
    fs::write(&path, serde_json::to_vec_pretty(spec).expect("serialises")).expect("writable");
    path
}

fn minimal() -> Value {
    serde_json::from_slice(&fs::read(fixture("valtozas-minimal.json")).expect("fixture"))
        .expect("fixture is JSON")
}

#[test]
fn golden_specs_produce_their_golden_xml_on_stdout() {
    for name in GOLDEN.iter().chain(FOUNDING_GOLDEN) {
        let output = create(&fixture(&format!("{name}.json")), None, false);
        assert_eq!(output.status.code(), Some(0), "{name}: {}", stderr(&output));
        assert!(output.stderr.is_empty());
        let golden = fs::read(fixture(&format!("{name}.xml"))).expect("golden XML");
        assert_eq!(output.stdout, golden, "{name} differs from its golden XML");
        assert_eq!(
            create(&fixture(&format!("{name}.json")), None, false).stdout,
            golden
        );
    }
}

#[test]
fn out_writes_the_golden_bytes_and_reports_them() {
    let directory = scratch();
    let out = directory.join("form.xml");
    let output = create(&fixture("valtozas-minta-kft.json"), Some(&out), true);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(output.stderr.is_empty());
    let written = fs::read(&out).expect("the form was written");
    assert_eq!(
        written,
        fs::read(fixture("valtozas-minta-kft.xml")).expect("golden")
    );

    let envelope = body(&output);
    assert_eq!(envelope["schema_version"], 1);
    assert_eq!(envelope["ok"], true);
    assert_eq!(envelope["command"], "form create");
    assert_eq!(envelope["verified"], false);
    assert_eq!(envelope["submitted"], false);
    let data = &envelope["data"];
    assert_eq!(data["form"]["variant"], "valtozasbejegyzesi_kerelem");
    assert_eq!(
        data["form"]["variant_namespace"],
        "http://schema.e-cegjegyzek.hu/schema/cegnyomtatvany/valtozasbejegyzesiKerelem-20240101#"
    );
    assert_eq!(
        data["form"]["wrapper_namespace"],
        "http://schema.e-cegjegyzek.hu/schema/cegnyomtatvany/cegnyomtatvany-20260101#"
    );
    assert_eq!(data["output"]["bytes"], written.len());
    assert_eq!(data["output"]["sha256"].as_str().map(str::len), Some(64));
    assert_eq!(
        data["sections"],
        json!(["adatlap", "r2", "r5", "r13", "r0109"])
    );
    assert_eq!(data["findings"], json!([]));
    assert_eq!(data["findings_truncated"], false);
    assert_eq!(
        data["checks"],
        json!({ "spec_rules": "passed", "xsd_conformance": "not_performed",
                "signature": "not_performed", "authority_acceptance": "not_performed" })
    );
    assert_eq!(data["notice"], NOTICE);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        !text.contains(directory.to_string_lossy().as_ref()),
        "the path must not be echoed"
    );
    let _ = fs::remove_dir_all(directory);
}

#[test]
fn human_report_lists_digest_and_boundaries() {
    let directory = scratch();
    let out = directory.join("form.xml");
    let output = create(&fixture("valtozas-minimal.json"), Some(&out), false);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = String::from_utf8(output.stdout).expect("UTF-8");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "created: valtozasbejegyzesi_kerelem");
    assert!(lines[1].starts_with("bytes: "));
    assert!(lines[2].starts_with("sha256: ") && lines[2].len() == 8 + 64);
    assert_eq!(
        lines[3..],
        [
            "sections: adatlap",
            "spec rules: passed",
            "xsd conformance: not performed",
            "verification: not performed",
            "submission: not performed",
        ]
    );
    let _ = fs::remove_dir_all(directory);
}

#[test]
fn an_existing_output_is_never_replaced() {
    let directory = scratch();
    let out = directory.join("form.xml");
    fs::write(&out, "keep me").expect("writable");
    let output = create(&fixture("valtozas-minimal.json"), Some(&out), true);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(body(&output)["error"]["code"], "output_exists");
    assert_eq!(
        stderr(&output),
        "opencegeljaras: form create: output_exists (exit 1)\n"
    );
    assert_eq!(fs::read_to_string(&out).expect("still there"), "keep me");
    let _ = fs::remove_dir_all(directory);
}

#[cfg(unix)]
#[test]
fn a_symlink_at_the_output_is_never_followed() {
    let directory = scratch();
    let target = directory.join("target.txt");
    let out = directory.join("form.xml");
    std::os::unix::fs::symlink(&target, &out).expect("symlink");
    let output = create(&fixture("valtozas-minimal.json"), Some(&out), true);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(body(&output)["error"]["code"], "output_exists");
    assert!(
        !target.exists(),
        "the dangling symlink target must not be created"
    );
    let _ = fs::remove_dir_all(directory);
}

#[test]
fn an_unwritable_output_is_exit_3() {
    let directory = scratch();
    let out = directory.join("missing-directory").join("form.xml");
    let output = create(&fixture("valtozas-minimal.json"), Some(&out), true);
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(body(&output)["error"]["code"], "output_unwritable");
    let _ = fs::remove_dir_all(directory);
}

#[test]
fn rule_violations_are_findings_and_write_nothing() {
    let directory = scratch();
    let mut spec = minimal();
    spec["adatlap"]["nev"] = json!(format!("{SENTINEL}\t"));
    spec["adatlap"]["jogi_kepviselo_adatai"]["e_mail"] = json!(SENTINEL);
    let path = write_spec(&directory, &spec);
    let out = directory.join("form.xml");
    let output = create(&path, Some(&out), true);
    assert_eq!(output.status.code(), Some(4));
    assert!(!out.exists());
    assert_eq!(
        stderr(&output),
        "opencegeljaras: form create: spec_nonconformant (exit 4)\n"
    );
    let envelope = body(&output);
    assert_eq!(envelope["ok"], false);
    assert_eq!(envelope["error"]["code"], "spec_nonconformant");
    let data = &envelope["data"];
    assert_eq!(
        data["findings"],
        json!([
            { "pointer": "/adatlap/nev", "code": "invalid_characters",
              "message": "contains a character the cjszoveg pattern does not allow, or starts with a space" },
            { "pointer": "/adatlap/jogi_kepviselo_adatai/e_mail", "code": "invalid_format",
              "message": "does not match the pattern the schema requires" }
        ])
    );
    assert_eq!(data["checks"]["spec_rules"], "failed");
    assert_eq!(data["output"], Value::Null);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(!text.contains(SENTINEL) && !stderr(&output).contains(SENTINEL));

    let plain = create(&path, None, false);
    assert_eq!(plain.status.code(), Some(4));
    assert!(plain.stdout.is_empty(), "no partial XML on stdout");
    let _ = fs::remove_dir_all(directory);
}

#[test]
fn malformed_specs_are_refused_without_echoing_values() {
    let directory = scratch();
    let mut spec = minimal();
    spec["adatlap"]["illetek_osszeg"] = json!(SENTINEL);
    let path = write_spec(&directory, &spec);
    let output = create(&path, None, false);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        stderr(&output),
        "opencegeljaras: form create: spec_invalid (exit 1)\n"
    );

    let output = run(&[
        "form",
        "create",
        "--spec",
        path.to_str().expect("UTF-8"),
        "--out",
        "/nonexistent/x.xml",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    let envelope = body(&output);
    assert_eq!(envelope["error"]["code"], "spec_invalid");
    assert_eq!(envelope["data"]["reason"], "invalid value or type");
    assert!(
        envelope["data"]["location"]["line"]
            .as_u64()
            .is_some_and(|line| line > 0)
    );
    assert!(!String::from_utf8_lossy(&output.stdout).contains(SENTINEL));

    let mut spec = minimal();
    spec["altalanos_adatok"] = json!({ "jegyzett_toke": [] });
    let path = write_spec(&directory, &spec);
    let output = create(&path, Some(&directory.join("x.xml")), true);
    assert_eq!(output.status.code(), Some(1));
    let reason = body(&output)["data"]["reason"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        reason.starts_with("unknown field `jegyzett_toke`"),
        "{reason}"
    );
    let _ = fs::remove_dir_all(directory);
}

#[test]
fn unreadable_and_oversized_specs_are_refused() {
    let directory = scratch();
    let output = create(&directory.join("absent.json"), None, false);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "opencegeljaras: form create: spec_unreadable (exit 1)\n"
    );

    let output = create(&directory, Some(&directory.join("x.xml")), true);
    assert_eq!(body(&output)["error"]["code"], "spec_unreadable");

    let big = directory.join("big.json");
    fs::write(&big, vec![b' '; 1024 * 1024 + 1]).expect("writable");
    let output = create(&big, Some(&directory.join("x.xml")), true);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(body(&output)["error"]["code"], "spec_too_large");
    assert!(!directory.join("x.xml").exists());
    let _ = fs::remove_dir_all(directory);
}

#[test]
fn json_without_out_is_a_usage_error() {
    let spec = fixture("valtozas-minimal.json");
    let output = run(&[
        "form",
        "create",
        "--spec",
        spec.to_str().expect("UTF-8"),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(body(&output)["error"]["code"], "usage.arguments");
}

#[test]
fn created_forms_round_trip_through_inspect_and_fields() {
    for name in GOLDEN {
        let golden = fixture(&format!("{name}.xml"));
        let inspect = run(&["form", "inspect", golden.to_str().expect("UTF-8"), "--json"]);
        assert_eq!(inspect.status.code(), Some(0), "{name}");
        let data = &body(&inspect)["data"];
        assert_eq!(data["form"]["status"], "recognized");
        assert_eq!(
            data["form"]["variant"]["id"],
            "valtozasbejegyzesi-kerelem-20240101"
        );

        let fields = run(&[
            "form",
            "fields",
            golden.to_str().expect("UTF-8"),
            "--show-values",
            "--json",
        ]);
        assert_eq!(fields.status.code(), Some(0), "{name}");
        let listed = body(&fields)["data"]["fields"].clone();
        let value = |path: &str| {
            listed
                .as_array()
                .and_then(|list| list.iter().find(|field| field["path"] == path))
                .map(|field| field["value"].clone())
        };
        assert_eq!(value("@cégjegyzékszám"), Some(json!("0109999999")));
        assert_eq!(value("Adatlap/Cégjegyzékszám"), Some(json!("0109999999")));
    }
}

#[test]
fn capabilities_list_form_create() {
    let output = run(&["capabilities", "--json"]);
    let operations = body(&output)["data"]["operations"].clone();
    assert!(
        operations
            .as_array()
            .is_some_and(|list| list.contains(&json!("form create")))
    );
}

/// Validate every golden XML with the real `xmllint` against a local mirror
/// of the pinned bundle. CI does not run this.
#[test]
#[ignore = "needs a real mirror named by OPENCEGELJARAS_SCHEMA_BUNDLE and xmllint on PATH"]
fn golden_outputs_conform_to_the_real_schema_graph() {
    let bundle = std::env::var("OPENCEGELJARAS_SCHEMA_BUNDLE")
        .expect("set OPENCEGELJARAS_SCHEMA_BUNDLE to a local mirror of the pinned schema bundle");
    let root = Path::new(&bundle)
        .join("schema.e-cegjegyzek.hu/schema/cegnyomtatvany/cegnyomtatvany-20260101.xsd");
    for name in GOLDEN.iter().chain(FOUNDING_GOLDEN) {
        let output = Command::new("xmllint")
            .arg("--nonet")
            .arg("--noout")
            .arg("--schema")
            .arg(&root)
            .arg(fixture(&format!("{name}.xml")))
            .output()
            .expect("xmllint should run");
        let report = stderr(&output);
        assert_eq!(output.status.code(), Some(0), "{name}: {report}");
        assert!(report.trim_end().ends_with("validates"), "{name}: {report}");
        assert!(!report.contains("warning"), "{name}: {report}");
    }
}

#[test]
fn founding_request_is_reported_as_its_own_variant() {
    let directory = scratch();
    let out = directory.join("alapitas.xml");
    let output = create(&fixture("cegbejegyzes-minta-kft.json"), Some(&out), true);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        fs::read(&out).expect("written"),
        fs::read(fixture("cegbejegyzes-minta-kft.xml")).expect("golden")
    );
    let data = &body(&output)["data"];
    assert_eq!(data["form"]["variant"], "cegbejegyzesi_kerelem");
    assert_eq!(
        data["form"]["variant_namespace"],
        "http://schema.e-cegjegyzek.hu/schema/cegnyomtatvany/cegbejegyzesiKerelem-20260101#"
    );
    assert_eq!(
        data["sections"],
        json!([
            "adatlap", "r1", "r2", "r5", "r8", "r9", "r11", "r13", "r45", "r0109"
        ])
    );
    assert_eq!(data["checks"]["xsd_conformance"], "not_performed");

    let human = directory.join("human.xml");
    let output = create(&fixture("cegbejegyzes-minta-kft.json"), Some(&human), false);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        text.starts_with("created: cegbejegyzesi_kerelem\n"),
        "{text}"
    );
    assert!(
        text.contains("\nxsd conformance: not performed\n"),
        "{text}"
    );
    let _ = fs::remove_dir_all(directory);
}

#[test]
fn founding_requests_round_trip_through_inspect_and_fields() {
    for name in FOUNDING_GOLDEN {
        let golden = fixture(&format!("{name}.xml"));
        let inspect = run(&["form", "inspect", golden.to_str().expect("UTF-8"), "--json"]);
        assert_eq!(inspect.status.code(), Some(0), "{name}");
        let data = &body(&inspect)["data"];
        assert_eq!(data["form"]["status"], "recognized");
        assert_eq!(
            data["form"]["variant"]["id"],
            "cegbejegyzesi-kerelem-20260101"
        );
        let fields = run(&[
            "form",
            "fields",
            golden.to_str().expect("UTF-8"),
            "--show-values",
            "--json",
        ]);
        assert_eq!(fields.status.code(), Some(0), "{name}");
        let listed = body(&fields)["data"]["fields"].clone();
        let value = |path: &str| {
            listed
                .as_array()
                .and_then(|list| list.iter().find(|field| field["path"] == path))
                .map(|field| field["value"].clone())
        };
        assert_eq!(value("@Cégforma"), Some(json!("09")));
    }
}

#[test]
fn founding_capital_rules_are_findings_and_write_nothing() {
    let directory = scratch();
    let mut spec: Value =
        serde_json::from_slice(&fs::read(fixture("cegbejegyzes-minta-kft.json")).expect("fixture"))
            .expect("JSON");
    spec["cegformatol_fuggo_adatok"]["kft_tagok_adatai"][0]["torzsbetet"] = json!(50_000);
    let path = write_spec(&directory, &spec);
    let out = directory.join("form.xml");
    let output = create(&path, Some(&out), true);
    assert_eq!(output.status.code(), Some(4), "{}", stderr(&output));
    assert!(!out.exists());
    let envelope = body(&output);
    assert_eq!(envelope["error"]["code"], "spec_nonconformant");
    let codes: Vec<(String, String)> = envelope["data"]["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            (
                finding["pointer"].as_str().unwrap_or_default().to_owned(),
                finding["code"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        codes,
        [
            (
                String::from("/cegformatol_fuggo_adatok/kft_tagok_adatai/0/torzsbetet"),
                String::from("below_statutory_minimum")
            ),
            (
                String::from("/cegformatol_fuggo_adatok/kft_tagok_adatai"),
                String::from("capital_mismatch")
            ),
        ]
    );
    let _ = fs::remove_dir_all(directory);
}
