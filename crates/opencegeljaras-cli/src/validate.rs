//! The `form validate` command: XSD conformance through the xmllint adapter.
//!
//! Conformance is established in a fixed order: the `form inspect` boundary
//! accepts the bytes, the schema bundle is digest-verified, a supported
//! validator is located, and only then is one child process spawned over a
//! private copy of the accepted bytes. Nothing here reports the operator's
//! path, the bundle directory, or an unredacted document value unless the
//! operator asked for values. A conforming result means the document matches
//! the pinned 2026 graph as one named libxml2 version interprets it: it is
//! not the technical conditions, not a signature check, and not acceptance by
//! any authority.

use std::path::PathBuf;
use std::time::Duration;

use clap::{Args, ValueEnum};
use opencegeljaras_core::form::{self as core_form, Failure, FormStatus, Inspection, Limits};
use serde_json::{Map, Value, json};

use crate::form;
use crate::jdk;
use crate::output::{
    CommandError, CommandResult, failure, output, quoted, success, write_diagnostic, write_json,
    write_text,
};
use crate::schemas::{self, BundleProblem};
use crate::xmllint::{self, AdapterError, DOCUMENT_NAME, VALIDATOR_NAME};

/// The command name reported in envelopes and diagnostics.
const COMMAND: &str = "form validate";
/// The fixed notice carried by every `form validate` envelope.
const NOTICE: &str = "XSD conformance of one form against the pinned 2026 graph as interpreted by the named libxml2 version; not the technical conditions, not a signature check, not acceptance";
/// The `validator_unavailable` message: the supported range and the way out.
///
/// The version actually read, if any, is `data.validator.version`.
const SUPPORTED_VALIDATORS: &str = "no supported xmllint validator could be run: libxml2 2.9.13 up to but excluding 2.13 (20913 <= version < 21300) is required; name one with --xmllint EXE";
/// How long the CLI lets one validator run take.
const TIMEOUT: Duration = Duration::from_secs(60);
/// Findings kept before the list is reported as truncated.
const MAX_FINDINGS: usize = 256;
/// Unicode scalar values kept from one validator message.
const MESSAGE_SCALARS: usize = 512;
/// Unicode scalar values kept from one reported element name.
const ELEMENT_SCALARS: usize = 128;
/// The text that replaces a message that cannot be redacted safely.
const REDACTED_MESSAGE: &str = "message redacted";
/// The text that replaces one single-quoted span carrying a document value.
const REDACTED_SPAN: &str = "'…'";
/// The text introducing a facet name in a validator message.
const FACET_PREFIX: &str = "[facet ";
/// The text introducing a document value in a validator message.
const VALUE_PREFIX: &str = "The value ";
/// The other position libxml2 prints a document value in: after a quoted name.
///
/// `Element '{ns}Kod': '17' is not a valid value of the atomic type
/// 'xs:integer'.` and its `attribute 'a': '17' …` form both put the value
/// straight after an apostrophe, a colon, and a space.
const VALUE_INFIX: &str = "': ";
/// The separator between the element name and the message on a stderr line.
const ERROR_MARKER: &str = ": Schemas validity error : ";
/// The separator between the line number and the element name.
const ELEMENT_MARKER: &str = " element ";
/// libxml2's fixed content-type keywords, which are never document values.
const CONTENT_TYPES: &[&str] = &["element-only", "mixed", "empty", "simple"];
/// The XSD built-in type names, always printed with the `xs:` prefix.
const BUILTIN_TYPES: &[&str] = &[
    "xs:anyType",
    "xs:anySimpleType",
    "xs:string",
    "xs:boolean",
    "xs:decimal",
    "xs:float",
    "xs:double",
    "xs:duration",
    "xs:dateTime",
    "xs:time",
    "xs:date",
    "xs:gYearMonth",
    "xs:gYear",
    "xs:gMonthDay",
    "xs:gDay",
    "xs:gMonth",
    "xs:hexBinary",
    "xs:base64Binary",
    "xs:anyURI",
    "xs:QName",
    "xs:NOTATION",
    "xs:normalizedString",
    "xs:token",
    "xs:language",
    "xs:NMTOKEN",
    "xs:NMTOKENS",
    "xs:Name",
    "xs:NCName",
    "xs:ID",
    "xs:IDREF",
    "xs:IDREFS",
    "xs:ENTITY",
    "xs:ENTITIES",
    "xs:integer",
    "xs:nonPositiveInteger",
    "xs:negativeInteger",
    "xs:long",
    "xs:int",
    "xs:short",
    "xs:byte",
    "xs:nonNegativeInteger",
    "xs:unsignedLong",
    "xs:unsignedInt",
    "xs:unsignedShort",
    "xs:unsignedByte",
    "xs:positiveInteger",
];
/// The XSD facet names whose quoted spans are never document values.
const FACET_NAMES: &[&str] = &[
    "length",
    "minLength",
    "maxLength",
    "pattern",
    "enumeration",
    "whiteSpace",
    "maxInclusive",
    "maxExclusive",
    "minInclusive",
    "minExclusive",
    "totalDigits",
    "fractionDigits",
    "assertion",
    "explicitTimezone",
];

/// The XSD engine `form validate` runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Engine {
    /// libxml2's `xmllint`, the default.
    Xmllint,
    /// The JDK's built-in (Xerces) validator, through an embedded helper.
    Jdk,
}

/// Arguments of `opencegeljaras form validate`.
#[derive(Debug, Args)]
pub(crate) struct ValidateArgs {
    /// Path of the local form file to validate. `-` is an ordinary name.
    path: PathBuf,
    /// Directory mirroring every pinned URL as `<host>/<path>`.
    #[arg(
        long,
        value_name = "DIR",
        required_unless_present = "official_jar",
        conflicts_with = "official_jar"
    )]
    bundle: Option<PathBuf>,
    /// The XSD engine: `xmllint` (libxml2) or `jdk` (the JDK's Xerces).
    #[arg(long, value_enum, default_value_t = Engine::Xmllint)]
    engine: Engine,
    /// With `--engine jdk`: read the schemas from the official
    /// `cegnyomtatvany-20260101-java9-1.0.34.jar` (SHA-256 pinned) instead of
    /// a bundle.
    #[arg(long, value_name = "FILE")]
    official_jar: Option<PathBuf>,
    /// With `--engine jdk`: path of the `java` executable (JDK 11 or later)
    /// to run instead of the one on `PATH`.
    #[arg(long, value_name = "EXE")]
    java: Option<PathBuf>,
    /// Read the manifest from this local file instead of the compiled one.
    #[arg(long, value_name = "FILE")]
    manifest: Option<PathBuf>,
    /// Path of the xmllint executable to run instead of the one on `PATH`.
    #[arg(long, value_name = "EXE")]
    xmllint: Option<PathBuf>,
    /// Keep document values in findings. This can expose personal data.
    #[arg(long)]
    show_values: bool,
    /// Emit one stable JSON object on stdout.
    #[arg(long)]
    json: bool,
}

impl ValidateArgs {
    /// Whether the engine-specific options match the chosen engine.
    pub(crate) fn coherent(&self) -> bool {
        match self.engine {
            Engine::Xmllint => self.official_jar.is_none() && self.java.is_none(),
            Engine::Jdk => self.xmllint.is_none(),
        }
    }
}

/// One reported schema violation, already cut and redacted.
struct Finding {
    /// Line of the temporary document copy the validator named.
    line: u64,
    /// The column, reported by the JDK engine only.
    column: Option<u64>,
    /// The Xerces error key, reported by the JDK engine only.
    key: Option<String>,
    /// The element name the validator named, cut to a fixed length.
    element: String,
    /// The validator's message, redacted unless values were requested.
    message: String,
}

/// Everything parsed out of one validator run's standard error.
struct Findings {
    /// The kept findings, in validator order.
    items: Vec<Finding>,
    /// Whether more findings were reported than are kept.
    truncated: bool,
    /// How many stderr lines did not match the expected format.
    unparsed: usize,
    /// Whether document values were removed from the messages.
    redacted: bool,
}

/// Why `form validate` did not report a conforming document.
#[derive(Debug, Clone, Copy)]
enum ValidateError {
    /// The document is a recognised form and does not conform.
    Nonconformant,
    /// The bundle's form closure did not verify; nothing was spawned.
    BundleUnverified,
    /// No supported validator could be located, spawned, or version-checked.
    ValidatorUnavailable,
    /// No usable `java` could be located or run for the JDK engine.
    JavaUnavailable,
    /// A supported validator ran but produced no conformance result.
    ValidatorFailed,
    /// The form conforms, but its root carries no `xsi:schemaLocation`.
    SchemaLocationMissing,
    /// The form conforms, but its root's `xsi:schemaLocation` does not name
    /// the official wrapper schema.
    SchemaLocationMismatch,
}

impl ValidateError {
    /// The stable machine-readable code.
    fn code(self) -> &'static str {
        match self {
            Self::Nonconformant => "nonconformant",
            Self::BundleUnverified => "bundle_unverified",
            Self::ValidatorUnavailable | Self::JavaUnavailable => "validator_unavailable",
            Self::ValidatorFailed => "validator_failed",
            Self::SchemaLocationMissing => "schema_location_missing",
            Self::SchemaLocationMismatch => "schema_location_mismatch",
        }
    }

    /// The fixed diagnostic text. It never names a path or a document value.
    fn message(self) -> &'static str {
        match self {
            Self::Nonconformant => "the form does not conform to the pinned schema graph",
            Self::BundleUnverified => {
                "the schema bundle's form closure does not match the pinned manifest"
            }
            Self::ValidatorUnavailable => SUPPORTED_VALIDATORS,
            Self::JavaUnavailable => jdk_engine::SUPPORTED_JAVA,
            Self::ValidatorFailed => "the validator did not produce a conformance result",
            Self::SchemaLocationMissing => schema_location::SCHEMA_LOCATION_MISSING,
            Self::SchemaLocationMismatch => schema_location::SCHEMA_LOCATION_MISMATCH,
        }
    }

    /// The exit code: 4 for a performed check that failed, 5 otherwise.
    fn exit(self) -> u8 {
        match self {
            Self::Nonconformant | Self::SchemaLocationMissing | Self::SchemaLocationMismatch => 4,
            _ => 5,
        }
    }
}

/// Everything established so far, in the order the contract establishes it.
struct Outcome<'a> {
    /// The completed inspection, absent when the input was refused.
    inspection: Option<&'a Inspection>,
    /// The `input`, `root`, `form`, and `structure` fields of `form inspect`.
    facts: Map<String, Value>,
    /// The full `schemas verify` `data` object, or null before step 2.
    bundle: Value,
    /// The validator description, or null before step 3.
    validator: Value,
    /// The parsed validator output, or `None` before step 6.
    findings: Option<Findings>,
    /// The `xsd_conformance` check result.
    conformance: &'static str,
    /// Whether no supported validator could be run, for the report's hint.
    unavailable: bool,
    /// The fixed notice of the engine that ran or would have run.
    notice: &'static str,
    /// The engine's `validator_unavailable` hint for the report.
    hint: &'static str,
}

impl<'a> Outcome<'a> {
    /// An outcome carrying only what the `form inspect` boundary established.
    fn inspected(inspection: Option<&'a Inspection>, facts: Map<String, Value>) -> Self {
        Self {
            inspection,
            facts,
            bundle: Value::Null,
            validator: Value::Null,
            findings: None,
            conformance: "not_performed",
            unavailable: false,
            notice: NOTICE,
            hint: SUPPORTED_VALIDATORS,
        }
    }
}

/// One technical-conditions warning: never fatal, never a conformance result.
struct Warning {
    /// The stable machine-readable code.
    code: &'static str,
    /// The fixed message. It never names a path or a document value.
    message: &'static str,
}

/// The technical-conditions warnings the inspected prolog gives rise to.
///
/// The official e-cégeljárás conditions expect the official stylesheet
/// instruction and recommend a comment naming the producing program. Neither
/// is part of the XSD, so a missing one is a warning, not a finding.
fn warnings(inspection: &Inspection) -> Vec<Warning> {
    let mut warnings = Vec::new();
    if !inspection.input.official_stylesheet {
        warnings.push(Warning {
            code: "stylesheet_missing",
            message: "the official xml-stylesheet instruction (type=\"text/xsl\", href=\"https://schema.e-cegjegyzek.hu/schema/cegnyomtatvany/cegnyomtatvany-20260101.xslt\") does not precede the root element",
        });
    }
    if !inspection.input.prolog_comment {
        warnings.push(Warning {
            code: "producer_comment_missing",
            message: "no comment naming the producing program and its version precedes the root element",
        });
    }
    warnings
}

/// Cut an untrusted string to a fixed number of Unicode scalar values.
fn cut(text: &str, limit: usize) -> String {
    let mut kept: String = text.chars().take(limit).collect();
    if text.chars().nth(limit).is_some() {
        kept.push('…');
    }
    kept
}

/// Copy the four `form inspect` fact fields out of an inspect `data` object.
pub(crate) fn facts_of(source: &Value) -> Map<String, Value> {
    let mut facts = Map::new();
    for key in ["input", "root", "form", "structure"] {
        facts.insert(
            key.to_owned(),
            source.get(key).cloned().unwrap_or(Value::Null),
        );
    }
    facts
}

/// Validate one local file against one verified schema bundle.
pub(crate) fn validate(args: &ValidateArgs) -> CommandResult {
    let limits = Limits::default();
    let bytes = match form::read_input(&args.path, &limits) {
        Ok(bytes) => bytes,
        Err(rejection) => return refuse(&rejection, args),
    };
    let inspection = match core_form::inspect(&bytes, &limits) {
        Ok(inspection) => inspection,
        Err(rejection) => return refuse(&rejection, args),
    };

    let facts = facts_of(&form::inspection_data(&inspection));
    let mut outcome = Outcome::inspected(Some(&inspection), facts);
    if inspection.form.status != FormStatus::Recognized {
        let code = inspection.form.status.code();
        let message = inspection
            .form
            .status
            .message()
            .unwrap_or("the document is not a recognised company form");
        return emit(&outcome, args, Some((code, message, 4)));
    }

    conform(&mut outcome, &bytes, args)
}

/// Steps 2 to 7: verify the bundle, locate the validator, and run it once.
fn conform(outcome: &mut Outcome<'_>, bytes: &[u8], args: &ValidateArgs) -> CommandResult {
    if args.engine == Engine::Jdk {
        return jdk_engine::conform(outcome, bytes, args);
    }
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

    let Some(exe) = xmllint::locate(args.xmllint.as_deref()) else {
        outcome.validator = validator_value(None, None);
        outcome.unavailable = true;
        return fail(outcome, args, ValidateError::ValidatorUnavailable);
    };

    match xmllint::run(&exe, &root, bytes, TIMEOUT) {
        Err(AdapterError::Unavailable { version }) => {
            outcome.validator = validator_value(version, None);
            outcome.unavailable = true;
            fail(outcome, args, ValidateError::ValidatorUnavailable)
        }
        Err(AdapterError::Failed { version, exit_code }) => {
            outcome.validator = validator_value(version, exit_code);
            fail(outcome, args, ValidateError::ValidatorFailed)
        }
        Ok(run) => {
            outcome.validator = validator_value(Some(run.version), Some(run.exit_code));
            outcome.findings = Some(collect(&run.stderr, args.show_values));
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

/// Report one failure that stopped or answered the conformance question.
fn fail(outcome: &Outcome<'_>, args: &ValidateArgs, error: ValidateError) -> CommandResult {
    emit(
        outcome,
        args,
        Some((error.code(), error.message(), error.exit())),
    )
}

/// The `validator` field: the name plus whatever was established about it.
fn validator_value(version: Option<u32>, exit_code: Option<i32>) -> Value {
    json!({ "name": VALIDATOR_NAME, "version": version, "exit_code": exit_code })
}

/// Report a refused input exactly as `form inspect` would, at exit 1.
fn refuse(rejection: &Failure, args: &ValidateArgs) -> CommandResult {
    let facts = facts_of(&form::rejection_data(rejection));
    let outcome = Outcome::inspected(None, facts);
    emit(
        &outcome,
        args,
        Some((rejection.code.code(), rejection.code.message(), 1)),
    )
}

/// Write the envelope or the report, then the one fixed diagnostic line.
fn emit(
    outcome: &Outcome<'_>,
    args: &ValidateArgs,
    error: Option<(&str, &str, u8)>,
) -> CommandResult {
    // A conforming form whose root does not name its schema still fails: the
    // portal rejects it. Any earlier error stays the one reported.
    let error = error.or_else(|| {
        outcome
            .inspection
            .and_then(|inspection| schema_location::check(inspection).1)
            .map(|error| (error.code(), error.message(), error.exit()))
    });
    let data = data(outcome);
    let written = match (args.json, error) {
        (true, None) => write_json(&success(COMMAND, data)),
        (true, Some((code, message, _))) => write_json(&failure(COMMAND, code, message, data)),
        (false, _) => match outcome.inspection {
            None => Ok(()),
            Some(inspection) => write_text(&report(outcome, inspection)),
        },
    };
    output(written)?;
    let Some((code, _, exit)) = error else {
        return Ok(());
    };
    write_diagnostic(&format!(
        "opencegeljaras: {COMMAND}: {code} (exit {exit})\n"
    ));
    Err(CommandError::Reported(exit))
}

/// The `data` object, with every field the contract fixes for this command.
fn data(outcome: &Outcome<'_>) -> Value {
    let mut object = outcome.facts.clone();
    object.insert("bundle".to_owned(), outcome.bundle.clone());
    object.insert("validator".to_owned(), outcome.validator.clone());
    let jdk = outcome.validator["name"] == jdk::VALIDATOR_NAME;
    match &outcome.findings {
        None => {
            for key in [
                "findings",
                "findings_truncated",
                "unparsed_lines",
                "values_redacted",
            ] {
                object.insert(key.to_owned(), Value::Null);
            }
        }
        Some(findings) => {
            let listed: Vec<Value> = findings
                .items
                .iter()
                .map(|finding| {
                    if jdk {
                        json!({
                            "line": finding.line,
                            "column": finding.column,
                            "key": finding.key,
                            "message": finding.message,
                        })
                    } else {
                        json!({
                            "line": finding.line,
                            "element": finding.element,
                            "message": finding.message,
                        })
                    }
                })
                .collect();
            object.insert("findings".to_owned(), Value::Array(listed));
            object.insert("findings_truncated".to_owned(), json!(findings.truncated));
            object.insert("unparsed_lines".to_owned(), json!(findings.unparsed));
            object.insert("values_redacted".to_owned(), json!(findings.redacted));
        }
    }
    let checks = if outcome.inspection.is_none() {
        Value::Null
    } else {
        json!({
            "well_formed": "passed",
            "xsd_conformance": outcome.conformance,
            "schema_location": outcome
                .inspection
                .map_or("not_performed", |inspection| schema_location::check(inspection).0),
            "signature": "not_performed",
            "authority_acceptance": "not_performed",
        })
    };
    object.insert("checks".to_owned(), checks);
    let listed = outcome.inspection.map(|inspection| {
        warnings(inspection)
            .iter()
            .map(|warning| json!({ "code": warning.code, "message": warning.message }))
            .collect::<Vec<Value>>()
    });
    object.insert("warnings".to_owned(), json!(listed));
    object.insert("notice".to_owned(), json!(outcome.notice));
    Value::Object(object)
}

/// The human report: the inspect facts, the new lines, then the boundaries.
fn report(outcome: &Outcome<'_>, inspection: &Inspection) -> String {
    let mut report = form::human_facts(inspection);
    report.push_str(&format!("bundle: {}\n", bundle_verdict(&outcome.bundle)));
    report.push_str(&format!(
        "validator: {}\n",
        validator_verdict(&outcome.validator)
    ));
    if outcome.unavailable {
        report.push_str(&format!("  {}\n", outcome.hint));
    }
    report.push_str(&format!(
        "xsd conformance: {}\n",
        outcome.conformance.replace('_', " ")
    ));
    if let Some(findings) = &outcome.findings {
        for finding in &findings.items {
            match (&finding.key, finding.column) {
                (Some(key), Some(column)) => report.push_str(&format!(
                    "  line {} column {column} {}: {}\n",
                    finding.line,
                    quoted(key),
                    quoted(&finding.message)
                )),
                _ => report.push_str(&format!(
                    "  line {} element {}: {}\n",
                    finding.line,
                    quoted(&finding.element),
                    quoted(&finding.message)
                )),
            }
        }
        if findings.truncated {
            report.push_str("  …\n");
        }
    }
    report.push_str(&schema_location::report_lines(inspection));
    for warning in warnings(inspection) {
        report.push_str(&format!("warning: {}: {}\n", warning.code, warning.message));
    }
    report.push_str("verification: not performed\nsubmission: not performed\n");
    report
}

/// How a bundle verification turned out, in one word or phrase.
fn bundle_verdict(bundle: &Value) -> &'static str {
    if let Some(verified) = bundle["official_jar"]["verified"].as_bool() {
        return if verified {
            "official jar verified"
        } else {
            "official jar unverified"
        };
    }
    let results = &bundle["bundle"];
    match results.get("verified").and_then(Value::as_bool) {
        None => "not performed",
        Some(true) => "verified",
        Some(false) => {
            if results["form_closure_verified"] == Value::Bool(true) {
                "form closure verified"
            } else {
                "unverified"
            }
        }
    }
}

/// The validator name and version, or `none` when none was established.
fn validator_verdict(validator: &Value) -> String {
    let name = validator["name"].as_str().unwrap_or(VALIDATOR_NAME);
    match &validator["version"] {
        Value::Number(version) => format!("{name} {version}"),
        Value::String(version) => format!("{name} {version}"),
        _ => String::from("none"),
    }
}

/// Parse one validator run's standard error into findings.
///
/// The two fixed summary lines the validator ends with, one for each of the
/// exit codes this adapter accepts, are expected output rather than something
/// that could not be interpreted, so neither is counted as unparsed.
fn collect(stderr: &str, show_values: bool) -> Findings {
    let expected = [
        format!("{DOCUMENT_NAME} fails to validate"),
        format!("{DOCUMENT_NAME} validates"),
    ];
    let mut findings = Findings {
        items: Vec::new(),
        truncated: false,
        unparsed: 0,
        redacted: !show_values,
    };
    for raw in stderr.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if line.is_empty() || expected.iter().any(|known| known == line) {
            continue;
        }
        let Some((number, element, message)) = parse_line(line) else {
            findings.unparsed += 1;
            continue;
        };
        if findings.items.len() >= MAX_FINDINGS {
            findings.truncated = true;
            continue;
        }
        let message = if show_values {
            message.to_owned()
        } else {
            redact(message)
        };
        findings.items.push(Finding {
            line: number,
            column: None,
            key: None,
            element: cut(element, ELEMENT_SCALARS),
            message: cut(&message, MESSAGE_SCALARS),
        });
    }
    findings
}

/// Match one `document.xml:LINE: element NAME: Schemas validity error : TEXT`.
///
/// The [`xmllint`] adapter shares this matcher so that the
/// incomplete-graph markers are never looked for inside a line that quotes
/// the operator's own document.
pub(crate) fn parse_line(line: &str) -> Option<(u64, &str, &str)> {
    let rest = line.strip_prefix(DOCUMENT_NAME)?.strip_prefix(':')?;
    let (number, rest) = rest.split_once(':')?;
    let number = number.parse::<u64>().ok()?;
    let rest = rest.strip_prefix(ELEMENT_MARKER)?;
    let marker = rest.find(ERROR_MARKER)?;
    let element = &rest[..marker];
    if element.is_empty() {
        return None;
    }
    Some((number, element, rest[marker + ERROR_MARKER.len()..].trim()))
}

/// How one single-quoted span in a validator message is treated.
enum Span {
    /// Structural text that carries no document value.
    Keep,
    /// A document value, replaced by a fixed placeholder.
    Redact,
    /// Not classifiable; the whole message is replaced instead.
    Ambiguous,
}

/// Remove every document value from one validator message.
///
/// Only two kinds of quoted span survive: a qualified name in Clark notation
/// and the facet name that follows `[facet `. An odd number of apostrophes, or
/// one span that could be either structure or a value, replaces the whole
/// message rather than risk printing personal data.
fn redact(message: &str) -> String {
    let quotes: Vec<usize> = message
        .char_indices()
        .filter(|(_, character)| *character == '\'')
        .map(|(index, _)| index)
        .collect();
    if !quotes.len().is_multiple_of(2) {
        return REDACTED_MESSAGE.to_owned();
    }

    let mut redacted = String::with_capacity(message.len());
    let mut cursor = 0;
    for pair in quotes.as_chunks::<2>().0 {
        let (open, close) = (pair[0], pair[1]);
        redacted.push_str(&message[cursor..open]);
        match classify(&message[..open], &message[open + 1..close]) {
            Span::Keep => redacted.push_str(&message[open..=close]),
            Span::Redact => redacted.push_str(REDACTED_SPAN),
            Span::Ambiguous => return REDACTED_MESSAGE.to_owned(),
        }
        cursor = close + 1;
    }
    redacted.push_str(&message[cursor..]);
    redacted
}

/// Decide what one quoted span is, from the text before it and its content.
///
/// Structural text is kept only where libxml2 never prints a document value.
/// A value can be shaped like anything, a qualified name and a type name
/// included, so a structural-looking span in a value position is refused as
/// ambiguous rather than printed.
fn classify(before: &str, content: &str) -> Span {
    if before.ends_with(FACET_PREFIX) {
        return if FACET_NAMES.contains(&content) {
            Span::Keep
        } else {
            Span::Ambiguous
        };
    }
    if !is_structural(content) {
        return Span::Redact;
    }
    if before.ends_with(VALUE_PREFIX) || before.ends_with(VALUE_INFIX) {
        Span::Ambiguous
    } else {
        Span::Keep
    }
}

/// Whether one span names structure rather than describing a document value.
fn is_structural(content: &str) -> bool {
    is_qualified_name(content)
        || CONTENT_TYPES.contains(&content)
        || BUILTIN_TYPES.contains(&content)
}

/// Whether one span is a qualified name in Clark notation.
fn is_qualified_name(content: &str) -> bool {
    let Some(rest) = content.strip_prefix('{') else {
        return false;
    };
    let Some((namespace, local)) = rest.split_once('}') else {
        return false;
    };
    !namespace.contains('{') && !local.chars().any(char::is_whitespace)
}

mod jdk_engine;
mod schema_location;

#[cfg(test)]
mod tests;
