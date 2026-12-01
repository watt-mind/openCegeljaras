//! Deterministic creation of one change-registration or registration
//! (founding) form from a JSON spec; the spec's `form` key picks the variant.
//!
//! The spec is parsed strictly, every value is checked against the facets
//! the pinned 2026 schemas impose on the element it becomes, and only then is
//! the XML serialised. This module performs no filesystem, network, clock, or
//! process work. Its output is not XSD-validated, not signed, and not filed.

mod build;
mod founding;
mod parties;
mod rules;
mod spec;
mod xml;

#[cfg(test)]
mod tests;

use sha2::{Digest, Sha256};

pub use build::LIST_LIMIT;
pub use rules::{FINDING_LIMIT, Finding, RuleCode};
pub use spec::SPEC_VERSION;

use build::Builder;
use rules::Findings;
use xml::{Element, Ns};

/// The change-registration variant name used in the spec's `form` key.
pub const VARIANT: &str = "valtozasbejegyzesi_kerelem";
/// The registration (founding) variant name used in the spec's `form` key.
pub const FOUNDING_VARIANT: &str = founding::VARIANT;
/// Every supported variant name.
pub const VARIANTS: &[&str] = &[FOUNDING_VARIANT, VARIANT];
/// The largest accepted spec in bytes.
pub const SPEC_LIMIT: u64 = 1024 * 1024;
/// The fixed notice attached to every created form.
pub const CREATE_NOTICE: &str =
    "deterministic form serialisation from a spec; not XSD validation, not signed, not filed";
/// The `cegformaKod` enumeration of the pinned schema.
const CEGFORMA: &[&str] = &[
    "01", "02", "03", "06", "07", "08", "09", "10", "10/Z", "10/Ny", "11", "12", "13", "14", "15",
    "16", "17", "18", "19", "20", "21", "22", "23",
];

/// A created form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Created {
    /// The variant written, one of [`VARIANTS`].
    pub variant: &'static str,
    /// The variant namespace URI.
    pub variant_namespace: String,
    /// The complete UTF-8 document.
    pub xml: String,
    /// Lowercase hex SHA-256 of `xml`.
    pub sha256: String,
    /// The sections written, in document order (`adatlap`, `r2`, …).
    pub sections: Vec<&'static str>,
}

/// Why a spec produced no form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreateError {
    /// The spec is not JSON of the supported shape.
    Invalid(SpecError),
    /// The spec parsed, but some values violate the schema rules.
    Nonconformant {
        findings: Vec<Finding>,
        truncated: bool,
    },
}

/// Where and why a spec failed to parse. `reason` names at most a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecError {
    pub line: usize,
    pub column: usize,
    pub reason: String,
}

/// The wrapper namespace URI.
#[must_use]
pub fn wrapper_namespace() -> String {
    Ns::N.uri()
}

/// Keep serde's message only when it names a key, never a value.
fn reason(error: &serde_json::Error) -> String {
    let message = error.to_string();
    let message = message
        .rsplit_once(" at line ")
        .map_or(message.as_str(), |(head, _)| head);
    let names_key =
        message.starts_with("unknown field `") || message.starts_with("missing field `");
    if names_key && message.len() <= 512 && message.is_ascii() {
        message.to_owned()
    } else if error.is_syntax() || error.is_eof() {
        String::from("not well-formed JSON")
    } else {
        String::from("invalid value or type")
    }
}

/// Parse `bytes` as a spec, check it, and serialise the form.
///
/// # Errors
///
/// [`CreateError::Invalid`] when the bytes are not a spec of the supported
/// shape; [`CreateError::Nonconformant`] when any value breaks a rule.
pub fn create(bytes: &[u8]) -> Result<Created, CreateError> {
    if form_name(bytes).as_deref() == Some(FOUNDING_VARIANT) {
        let spec: founding::spec::FoundingSpec = parse(bytes)?;
        if spec.form != FOUNDING_VARIANT {
            return Err(unsupported());
        }
        check_version(spec.spec_version)?;
        let mut builder = Builder {
            findings: Findings::default(),
        };
        let kerelem = founding::build(&mut builder, spec);
        return finish(builder, FOUNDING_VARIANT, Ns::Ck, kerelem);
    }

    let spec: spec::Spec = parse(bytes)?;
    if spec.form != VARIANT {
        return Err(unsupported());
    }
    check_version(spec.spec_version)?;

    let mut builder = Builder {
        findings: Findings::default(),
    };
    if !CEGFORMA.contains(&spec.cegforma.as_str()) {
        builder.findings.push("/cegforma", RuleCode::NotAllowed);
    }
    if !rules::is_cegjegyzekszam(&spec.cegjegyzekszam) {
        builder
            .findings
            .push("/cegjegyzekszam", RuleCode::InvalidFormat);
    }

    let mut children = vec![builder.adatlap(&spec.cegjegyzekszam, &spec.adatlap)];
    if let Some(adatok) = &spec.altalanos_adatok {
        children.push(builder.altalanos_adatok(adatok));
    }
    if let Some(adatok) = &spec.cegformatol_fuggo_adatok {
        children.push(builder.cegformatol_fuggo(&spec.cegforma, adatok));
    }
    let kerelem = Element::parent(Ns::Vk, "VáltozásbejegyzésiKérelem", children)
        .with("Cégforma", spec.cegforma.as_str())
        .with("cégjegyzékszám", spec.cegjegyzekszam.as_str());
    finish(builder, VARIANT, Ns::Vk, kerelem)
}

/// The top-level `form` string, if the bytes are a JSON object that has
/// one. Anything else falls through to the strict parse and its error.
fn form_name(bytes: &[u8]) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Head {
        form: String,
    }
    serde_json::from_slice::<Head>(bytes)
        .ok()
        .map(|head| head.form)
}

fn parse<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, CreateError> {
    serde_json::from_slice(bytes).map_err(|error| {
        CreateError::Invalid(SpecError {
            line: error.line(),
            column: error.column(),
            reason: reason(&error),
        })
    })
}

fn unsupported() -> CreateError {
    CreateError::Invalid(SpecError {
        line: 0,
        column: 0,
        reason: String::from("unsupported spec_version or form"),
    })
}

fn check_version(version: u32) -> Result<(), CreateError> {
    if version == SPEC_VERSION {
        Ok(())
    } else {
        Err(unsupported())
    }
}

/// Refuse on any finding, otherwise wrap `kerelem` and serialise.
fn finish(
    builder: Builder,
    variant: &'static str,
    variant_ns: Ns,
    kerelem: Element,
) -> Result<Created, CreateError> {
    if !builder.findings.is_empty() {
        return Err(CreateError::Nonconformant {
            findings: builder.findings.list,
            truncated: builder.findings.truncated,
        });
    }
    let mut sections = vec!["adatlap"];
    if let xml::Content::Children(children) = &kerelem.content {
        for section in children.iter().skip(1) {
            sections.extend(rovat_ids(section));
        }
    }
    let root = Element::parent(Ns::N, "Nyomtatvány", vec![kerelem]);
    let xml = xml::serialise(&root);
    if !xml.chars().all(rules::is_xml_char) {
        // Every text field is checked by a pattern that excludes these; this
        // is a backstop so that exit 0 never comes with unparseable XML.
        let mut findings = Findings::default();
        findings.push("", RuleCode::InvalidCharacters);
        return Err(CreateError::Nonconformant {
            findings: findings.list,
            truncated: false,
        });
    }
    let sha256 = Sha256::digest(xml.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok(Created {
        variant,
        variant_namespace: variant_ns.uri(),
        xml,
        sha256,
        sections,
    })
}

/// The short ids of the rovat elements directly under a section.
fn rovat_ids(section: &Element) -> Vec<&'static str> {
    let xml::Content::Children(children) = &section.content else {
        return Vec::new();
    };
    children.iter().map(|child| child.ns.prefix()).collect()
}
