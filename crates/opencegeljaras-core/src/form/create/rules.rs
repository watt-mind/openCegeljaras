//! Facet checks derived from the pinned 2026 form schemas.
//!
//! Each check mirrors one `simpleType` restriction of the schema text: the
//! `cjszoveg` character pattern, `maxLength`, enumerations, and the handful
//! of fixed patterns (registry number, e-mail, tax identifiers, EUID). They
//! are written by hand rather than through a regex engine, and they err on
//! the narrow side. Passing them is not XSD conformance.

use serde::Serialize;

/// The largest number of findings reported for one spec.
pub const FINDING_LIMIT: usize = 256;

/// Why one spec value was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleCode {
    InvalidCharacters,
    TooLong,
    NotAllowed,
    InvalidFormat,
    InvalidDate,
    EmptyList,
    TooMany,
    ChoiceConflict,
    ChoiceMissing,
    MustBeTrue,
    RovatNotForCegforma,
    SectionEmpty,
    BelowStatutoryMinimum,
    CapitalMismatch,
    SingleEntryExpected,
}

impl RuleCode {
    /// The fixed message for this code. It never contains a spec value.
    #[must_use]
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidCharacters => {
                "contains a character the cjszoveg pattern does not allow, or starts with a space"
            }
            Self::TooLong => "is longer than the element's maxLength",
            Self::NotAllowed => "is not one of the values the schema allows",
            Self::InvalidFormat => "does not match the pattern the schema requires",
            Self::InvalidDate => "is not a calendar date written YYYY-MM-DD",
            Self::EmptyList => "must contain at least one entry",
            Self::TooMany => "has more than 1000 entries",
            Self::ChoiceConflict => "gives more than one alternative of an XSD choice",
            Self::ChoiceMissing => "gives no alternative of a required XSD choice",
            Self::MustBeTrue => "may only be true or omitted",
            Self::RovatNotForCegforma => "is not a rovat of the given cegforma",
            Self::SectionEmpty => "is present but contains no supported rovat",
            Self::BelowStatutoryMinimum => {
                "is below the statutory minimum (Ptk. 3:161. §: 100 000 Ft per contribution, 3 000 000 Ft in total)"
            }
            Self::CapitalMismatch => {
                "the members' contributions do not add up to the registered capital (Ptk. 3:161. § (4))"
            }
            Self::SingleEntryExpected => "must contain exactly one entry in a founding request",
        }
    }
}

/// One refused spec value, addressed by an RFC 6901 JSON Pointer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub pointer: String,
    pub code: RuleCode,
    pub message: &'static str,
}

/// The findings of one spec, capped at [`FINDING_LIMIT`].
#[derive(Debug, Default)]
pub struct Findings {
    pub list: Vec<Finding>,
    pub truncated: bool,
}

impl Findings {
    /// Record one finding, or mark the list truncated once it is full.
    pub fn push(&mut self, pointer: &str, code: RuleCode) {
        if self.list.len() >= FINDING_LIMIT {
            self.truncated = true;
            return;
        }
        self.list.push(Finding {
            pointer: pointer.to_owned(),
            code,
            message: code.message(),
        });
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.list.is_empty() && !self.truncated
    }
}

/// Whether `character` belongs to the `cjszoveg` set, space excluded.
fn cjszoveg_character(character: char) -> bool {
    character.is_ascii_alphanumeric()
        || "ÁÉÍÓÖŐÚÜŰáéíóöőúüű!\"&'<>()*+./,:;@?#$%=[]_{|}^~§äÄß-".contains(character)
}

/// The `cjszoveg` pattern: one non-space allowed character, then allowed
/// characters or spaces. The empty string does not match.
#[must_use]
pub fn is_cjszoveg(text: &str) -> bool {
    let mut characters = text.chars();
    characters.next().is_some_and(cjszoveg_character)
        && characters.all(|character| character == ' ' || cjszoveg_character(character))
}

/// Count Unicode scalar values the way `maxLength` does.
#[must_use]
pub fn length(text: &str) -> usize {
    text.chars().count()
}

/// `count` ASCII digits and nothing else.
fn digits(text: &str, count: usize) -> bool {
    text.len() == count && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// `(0[1-9]|1\d|20)` followed by the rest of a registry-style number.
fn court_prefix(text: &str) -> bool {
    matches!(
        text.as_bytes(),
        [b'0', b'1'..=b'9', ..] | [b'1', b'0'..=b'9', ..] | [b'2', b'0', ..]
    )
}

/// `cgjsz:cjcegjegyzekszam`: `(0[1-9]|1\d|20)([0-1]\d|2[0-3])(\d{6})`.
#[must_use]
pub fn is_cegjegyzekszam(text: &str) -> bool {
    digits(text, 10)
        && court_prefix(text)
        && matches!(
            text.as_bytes()[2..4],
            [b'0' | b'1', _] | [b'2', b'0'..=b'3']
        )
}

/// `nfh:NévfoglalásiHatározat`: `(0[1-9]|1\d|20)(00)(\d{6})`.
#[must_use]
pub fn is_nevfoglalasi_hatarozat(text: &str) -> bool {
    digits(text, 10) && court_prefix(text) && &text[2..4] == "00"
}

/// `emailcim:cjemailcim`:
/// `[0-9A-Za-z!"&'*+./?#$%=_{|}^~§-]+@([-a-zA-Z0-9]+\.)+[a-zA-Z0-9]+`.
#[must_use]
pub fn is_email(text: &str) -> bool {
    let Some((local, domain)) = text.split_once('@') else {
        return false;
    };
    let local_ok = !local.is_empty()
        && local.chars().all(|character| {
            character.is_ascii_alphanumeric() || "!\"&'*+./?#$%=_{|}^~§-".contains(character)
        });
    let labels: Vec<&str> = domain.split('.').collect();
    let Some((last, first)) = labels.split_last() else {
        return false;
    };
    local_ok
        && !first.is_empty()
        && first.iter().all(|label| {
            !label.is_empty()
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
        && !last.is_empty()
        && last.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// `orszag:Ország`: `[A-Z]{2}`.
#[must_use]
pub fn is_country(text: &str) -> bool {
    text.len() == 2 && text.bytes().all(|byte| byte.is_ascii_uppercase())
}

/// `pn:Pénznem`: `[A-Z]{3}`.
#[must_use]
pub fn is_currency(text: &str) -> bool {
    text.len() == 3 && text.bytes().all(|byte| byte.is_ascii_uppercase())
}

/// An `xs:anyURI` kept narrow: an `http` or `https` address of printable
/// ASCII with no space, quote, angle bracket, or backslash.
#[must_use]
pub fn is_web_address(text: &str) -> bool {
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"));
    rest.is_some_and(|rest| {
        !rest.is_empty()
            && text
                .bytes()
                .all(|byte| byte.is_ascii_graphic() && !b"\"<>\\`{}|^".contains(&byte))
    })
}

/// `aj:AdóazonosítóJel`: `8\d{9}`.
#[must_use]
pub fn is_adoazonosito_jel(text: &str) -> bool {
    digits(text, 10) && text.starts_with('8')
}

/// `ca:Adószám`: `\d{11}`.
#[must_use]
pub fn is_adoszam(text: &str) -> bool {
    digits(text, 11)
}

/// The `alrovat` attribute `AktuálisSorszám`: `\d{5}`.
#[must_use]
pub fn is_aktualis_sorszam(text: &str) -> bool {
    digits(text, 5)
}

/// `evnysz:EgyéniVállalkozóiNyilvántartásiSzám`: `\d{1,19}`.
#[must_use]
pub fn is_ev_nyilvantartasi_szam(text: &str) -> bool {
    (1..=19).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// `euid:EUID`: `[A-Z]{2}[^ ]{2,15}\..{3,35}`, where XSD `.` is any
/// character but CR and LF.
#[must_use]
pub fn is_euid(text: &str) -> bool {
    let characters: Vec<char> = text.chars().collect();
    if characters.len() < 2 + 2 + 1 + 3 || !characters[..2].iter().all(char::is_ascii_uppercase) {
        return false;
    }
    if characters
        .iter()
        .any(|&character| matches!(character, '\n' | '\r') || !is_xml_char(character))
    {
        return false;
    }
    (2..=15).any(|middle| {
        let dot = 2 + middle;
        characters.get(dot) == Some(&'.')
            && characters[2..dot].iter().all(|&character| character != ' ')
            && (3..=35).contains(&(characters.len() - dot - 1))
    })
}

/// The XML 1.0 `Char` production: `#x9 | #xA | #xD | [#x20-#xD7FF] |
/// [#xE000-#xFFFD] | [#x10000-#x10FFFF]`.
#[must_use]
pub fn is_xml_char(character: char) -> bool {
    matches!(character, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..)
}

/// An `xs:date` written `YYYY-MM-DD` with no time zone, naming a real day.
#[must_use]
pub fn is_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let number = |range: std::ops::Range<usize>| -> Option<u32> {
        let part = &text[range];
        part.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    };
    let (Some(year), Some(month), Some(day)) = (number(0..4), number(5..7), number(8..10)) else {
        return false;
    };
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    year >= 1 && (1..=days).contains(&day)
}

/// The `VezetőTisztségviselő` pattern over its fixed alternatives.
pub const VEZETO_TISZTSEGVISELO: &[&str] = &[
    "intézőbizottsági tag",
    "igazgatósági tag",
    "igazgató elnök",
    "igazgatóság elnöke",
    "ügyvezető",
    "igazgatótanácsi tag",
    "vezérigazgató",
    "egyéb",
];

/// The `Tisztségviselő` pattern over its fixed alternatives.
pub const TISZTSEGVISELO: &[&str] = &[
    "cégvezető",
    "tag",
    "végelszámoló",
    "más munkavállaló",
    "felügyelőbiztos",
    "felszámoló",
    "egyéb",
];

/// One of the fixed titles, or `egyéb: ` followed by at least one character.
#[must_use]
pub fn is_title(text: &str, titles: &[&str]) -> bool {
    titles.contains(&text)
        || text
            .strip_prefix("egyéb: ")
            .is_some_and(|rest| !rest.is_empty())
}
