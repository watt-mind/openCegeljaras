//! What a company-court digital receipt (`.et3`, *Digitális tértivevény*)
//! says, read from its two documents.
//!
//! A receipt is an e-dossier issued by the Céginformációs Szolgálat. It
//! carries an `acknowledgement.xml` (when it was issued, the filing id, and
//! the digest of the submitted dossier) and, attached to its signature, the
//! *Informatikai vizsgálat eredménye* PDF, the human-readable result. This
//! module interprets the acknowledgement's bytes and the PDF's extracted text.
//! It opens no container, reads no file, runs no process, and verifies no
//! signature: a receipt's meaning is only as good as the signature the
//! caller checks separately.

use roxmltree::{Document, ParsingOptions};

use crate::truncate_scalars;

mod text;

pub use text::{Addressee, CheckResult, ErrorBlock, Outcome, interpret_result};

/// The namespace of the e-Szignó acknowledgement.
pub const ACKNOWLEDGEMENT_NAMESPACE: &str = "https://www.microsec.hu/ds/e-szigno30#";
/// The XMLDSig namespace of the digest elements.
const XMLDSIG_NAMESPACE: &str = "http://www.w3.org/2000/09/xmldsig#";
/// The digest algorithm whose value `--dossier` can be compared with.
pub const SHA256_ALGORITHM: &str = "http://www.w3.org/2001/04/xmlenc#sha256";
/// The largest acknowledgement accepted. Real ones are well under 1 KiB.
pub const MAX_ACKNOWLEDGEMENT_BYTES: usize = 64 * 1024;
/// The longest acknowledgement value reported, in Unicode scalar values.
const VALUE_LIMIT: usize = 512;

/// Why an acknowledgement could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcknowledgementError {
    /// Larger than [`MAX_ACKNOWLEDGEMENT_BYTES`].
    TooLarge,
    /// Not UTF-8, not well-formed, or carrying a DTD.
    Malformed,
    /// Well-formed, but the root is not an e-Szignó `Acknowledge`.
    NotAnAcknowledgement,
}

impl AcknowledgementError {
    /// The stable machine-readable code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::TooLarge => "acknowledgement_too_large",
            Self::Malformed => "acknowledgement_malformed",
            Self::NotAnAcknowledgement => "not_an_acknowledgement",
        }
    }
}

/// The acknowledgement, as the receipt states it. Nothing is verified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acknowledgement {
    /// `CreationDate`: when the receipt was issued (UTC). This is not the
    /// official receipt time, which the result PDF states.
    pub creation_date: Option<String>,
    /// `SourceLocation`, verbatim.
    pub source_location: Option<String>,
    /// The filing id (*beadványazonosító*): the last `/`-separated segment
    /// of `SourceLocation`, when it is all ASCII digits.
    pub filing_id: Option<String>,
    /// `FileDigest/ds:DigestMethod/@Algorithm`.
    pub digest_algorithm: Option<String>,
    /// `FileDigest/ds:DigestValue`, the base64 digest of the submitted
    /// dossier, whitespace removed.
    pub digest_value: Option<String>,
}

/// Read one acknowledgement document.
///
/// # Errors
///
/// Returns an [`AcknowledgementError`] for an oversized, malformed, or
/// foreign document.
pub fn parse_acknowledgement(bytes: &[u8]) -> Result<Acknowledgement, AcknowledgementError> {
    if bytes.len() > MAX_ACKNOWLEDGEMENT_BYTES {
        return Err(AcknowledgementError::TooLarge);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| AcknowledgementError::Malformed)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: 4096,
        ..ParsingOptions::default()
    };
    let document =
        Document::parse_with_options(text, options).map_err(|_| AcknowledgementError::Malformed)?;
    let root = document.root_element();
    if root.tag_name().name() != "Acknowledge"
        || root.tag_name().namespace() != Some(ACKNOWLEDGEMENT_NAMESPACE)
    {
        return Err(AcknowledgementError::NotAnAcknowledgement);
    }
    let child = |name: &str| {
        root.children().find(|node| {
            node.is_element()
                && node.tag_name().name() == name
                && node.tag_name().namespace() == Some(ACKNOWLEDGEMENT_NAMESPACE)
        })
    };
    let value = |node: roxmltree::Node<'_, '_>| {
        let text: String = node
            .children()
            .filter(roxmltree::Node::is_text)
            .filter_map(|child| child.text())
            .collect();
        let text = text.trim();
        (!text.is_empty()).then(|| truncate_scalars(text, VALUE_LIMIT))
    };
    let source_location = child("SourceLocation").and_then(value);
    let filing_id = source_location.as_deref().and_then(filing_id_of);
    let digest = child("FileDigest");
    let digest_child = |name: &str| {
        digest.and_then(|digest| {
            digest.children().find(|node| {
                node.is_element()
                    && node.tag_name().name() == name
                    && node.tag_name().namespace() == Some(XMLDSIG_NAMESPACE)
            })
        })
    };
    Ok(Acknowledgement {
        creation_date: child("CreationDate").and_then(value),
        source_location,
        filing_id,
        digest_algorithm: digest_child("DigestMethod")
            .and_then(|node| node.attribute("Algorithm"))
            .map(|algorithm| truncate_scalars(algorithm, VALUE_LIMIT)),
        digest_value: digest_child("DigestValue")
            .and_then(value)
            .map(|digest| digest.split_whitespace().collect()),
    })
}

/// The last `/`-separated segment of a `SourceLocation`, when it is digits.
fn filing_id_of(location: &str) -> Option<String> {
    let last = location.trim_end_matches('/').rsplit('/').next()?;
    (!last.is_empty() && last.len() <= 32 && last.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| last.to_owned())
}

/// Standard base64 (RFC 4648, with padding) of a digest, for comparison
/// with `FileDigest`.
#[must_use]
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let triple = chunk.iter().enumerate().fold(0u32, |acc, (index, byte)| {
            acc | (u32::from(*byte) << (16 - 8 * index))
        });
        for position in 0..4 {
            if position <= chunk.len() {
                let index = (triple >> (18 - 6 * position)) & 0x3f;
                out.push(char::from(ALPHABET[index as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
