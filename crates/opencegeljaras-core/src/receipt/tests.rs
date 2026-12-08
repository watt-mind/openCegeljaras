//! Unit tests for the receipt interpreters, over synthetic texts only.

use super::*;

const ACCEPTED: &str = include_str!("../../../../tests/fixtures/receipt/accepted.txt");
const REJECTED: &str = include_str!("../../../../tests/fixtures/receipt/rejected.txt");
const ACKNOWLEDGEMENT: &[u8] =
    include_bytes!("../../../../tests/fixtures/receipt/acknowledgement.xml");

#[test]
fn an_accepted_receipt_is_read_completely() {
    let result = interpret_result(ACCEPTED);
    assert_eq!(result.outcome, Outcome::Accepted);
    assert_eq!(
        result.received_at_local.as_deref(),
        Some("2026-01-05T09:07:03")
    );
    assert_eq!(result.filing_id.as_deref(), Some("100000000000001"));
    assert_eq!(
        result.subject.as_deref(),
        Some("Elektronikus Igazolás - Példa Korlátolt Felelősségű Társaság c égbejegyzési kérelem")
    );
    assert_eq!(result.addressee.name.as_deref(), Some("dr. Minta Ügyvéd"));
    assert_eq!(result.addressee.chamber_id.as_deref(), Some("99999999"));
    assert_eq!(
        result.addressee.email.as_deref(),
        Some("minta.ugyved@example.com")
    );
    assert_eq!(
        result.court.as_deref(),
        Some("Fővárosi Törvényszék Cégbírósága")
    );
    // The legend says "hibát talált"; that is not an error line.
    assert!(result.errors.is_empty());
}

#[test]
fn a_rejected_receipt_reports_its_error_once_with_its_check() {
    let result = interpret_result(REJECTED);
    assert_eq!(result.outcome, Outcome::Rejected);
    assert_eq!(
        result.received_at_local.as_deref(),
        Some("2026-01-05T08:59:10")
    );
    assert_eq!(result.filing_id.as_deref(), Some("100000000000000"));
    assert_eq!(
        result.addressee,
        Addressee {
            name: None,
            chamber_id: None,
            email: Some("minta.ugyved@example.com".to_owned()),
        }
    );
    assert_eq!(result.court, None);
    assert_eq!(result.errors.len(), 1, "{:?}", result.errors);
    let block = &result.errors[0];
    assert_eq!(
        block.check.as_deref(),
        Some("Formanyomtatvány sémadefiníciója.")
    );
    assert_eq!(block.lines.len(), 5);
    assert_eq!(
        block.lines[0],
        "Hiba, nem felel meg egyik érvényes XML sémadefinicíóknak sem. Érvényes"
    );
    assert!(block.lines[4].starts_with("Javasoljuk forduljon"));
    assert!(!result.errors_truncated);
}

#[test]
fn contradictory_or_missing_wording_is_unknown() {
    assert_eq!(interpret_result("").outcome, Outcome::Unknown);
    assert_eq!(
        interpret_result("befogadta, de nem került továbbításra; továbbításra került").outcome,
        Outcome::Unknown
    );
    // "befogadta" alone is in rejections too.
    assert_eq!(interpret_result("befogadta").outcome, Outcome::Unknown);
}

#[test]
fn an_impossible_receipt_time_is_not_reported() {
    let text = "2026. január 5. 25 óra 7 perc 3 másodperckor";
    assert_eq!(interpret_result(text).received_at_local, None);
    let text = "2026. hónap 5. 9 óra 7 perc 3 másodperckor";
    assert_eq!(interpret_result(text).received_at_local, None);
    let text = "másodperckor";
    assert_eq!(interpret_result(text).received_at_local, None);
}

#[test]
fn distinct_errors_are_kept_apart_and_capped() {
    let mut text = String::new();
    for index in 0..40 {
        text.push_str(&format!("   Check {index}.\n      Hiba, {index}.\n\n"));
    }
    let result = interpret_result(&text);
    assert_eq!(result.errors.len(), 32);
    assert!(result.errors_truncated);
    assert_eq!(result.errors[1].check.as_deref(), Some("Check 1."));
    assert_eq!(result.errors[1].lines, vec!["Hiba, 1.".to_owned()]);
}

#[test]
fn a_shallower_line_ends_an_error_block() {
    let text = "  Check.\n    Hiba, first.\n      deeper.\n  Next check.\n";
    let result = interpret_result(text);
    assert_eq!(result.errors[0].lines, vec!["Hiba, first.", "deeper."]);
}

#[test]
fn the_acknowledgement_names_the_filing_and_the_digest() {
    let acknowledgement = parse_acknowledgement(ACKNOWLEDGEMENT).expect("readable");
    assert_eq!(
        acknowledgement.creation_date.as_deref(),
        Some("2026-01-05T08:07:05Z")
    );
    assert_eq!(
        acknowledgement.filing_id.as_deref(),
        Some("100000000000001")
    );
    assert_eq!(
        acknowledgement.digest_algorithm.as_deref(),
        Some(SHA256_ALGORITHM)
    );
    assert_eq!(
        acknowledgement.digest_value.as_deref(),
        Some("LuaDwd/BopIwQ89Tipa+QENdE1sLmqumLIjNKuQXfDU=")
    );
}

#[test]
fn a_foreign_or_hostile_acknowledgement_is_refused() {
    assert_eq!(
        parse_acknowledgement(b"<Acknowledge/>"),
        Err(AcknowledgementError::NotAnAcknowledgement)
    );
    assert_eq!(
        parse_acknowledgement(b"<!DOCTYPE x [<!ENTITY a \"b\">]><x>&a;</x>"),
        Err(AcknowledgementError::Malformed)
    );
    assert_eq!(
        parse_acknowledgement(b"\xff\xfe"),
        Err(AcknowledgementError::Malformed)
    );
    assert_eq!(
        parse_acknowledgement(&vec![b' '; MAX_ACKNOWLEDGEMENT_BYTES + 1]),
        Err(AcknowledgementError::TooLarge)
    );
}

#[test]
fn a_non_numeric_last_segment_is_no_filing_id() {
    let xml = format!(
        "<es:Acknowledge xmlns:es=\"{ACKNOWLEDGEMENT_NAMESPACE}\">\
         <es:SourceLocation>/a/b/12x</es:SourceLocation></es:Acknowledge>"
    );
    let acknowledgement = parse_acknowledgement(xml.as_bytes()).expect("readable");
    assert_eq!(acknowledgement.source_location.as_deref(), Some("/a/b/12x"));
    assert_eq!(acknowledgement.filing_id, None);
    assert_eq!(acknowledgement.digest_value, None);
}

#[test]
fn base64_matches_rfc_4648() {
    for (input, expected) in [
        (&b""[..], ""),
        (b"f", "Zg=="),
        (b"fo", "Zm8="),
        (b"foo", "Zm9v"),
        (b"foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(base64(input), expected);
    }
}
