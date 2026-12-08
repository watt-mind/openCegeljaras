//! The meaning of the *Informatikai vizsgálat eredménye* text.
//!
//! The input is the PDF's text as `pdftotext -layout` lays it out. Every
//! rule here keys on the fixed wording the Céginformációs Szolgálat uses, so
//! a phrase that is not found leaves its field empty rather than guessed.

use crate::truncate_scalars;

/// The phrase both accepted and rejected filings carry: the filing was
/// received under an id.
const RECEIVED: &str = "befogadta";
/// Accepted: forwarded to the competent court.
const FORWARDED: &str = "továbbításra került";
/// Rejected: not forwarded, and deemed not to have been submitted.
const NOT_FORWARDED: [&str; 2] = [
    "nem került továbbításra",
    "be nem nyújtottnak kell tekinteni",
];
/// How an error line begins. The legend's "hiba" never does.
const ERROR_PREFIX: &str = "Hiba,";
/// The longest reported value, in Unicode scalar values.
const VALUE_LIMIT: usize = 512;
/// The most error blocks reported, and the most lines kept in one.
const MAX_BLOCKS: usize = 32;
const MAX_BLOCK_LINES: usize = 16;
/// Hungarian month names, in order.
const MONTHS: [&str; 12] = [
    "január",
    "február",
    "március",
    "április",
    "május",
    "június",
    "július",
    "augusztus",
    "szeptember",
    "október",
    "november",
    "december",
];

/// What the receipt says happened to the filing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Received and forwarded to the court.
    Accepted,
    /// Not forwarded: deemed not to have been submitted; deadlines run on.
    Rejected,
    /// Neither wording was found, or both were.
    Unknown,
}

impl Outcome {
    /// The stable machine-readable code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
            Self::Unknown => "unknown",
        }
    }
}

/// The lawyer the receipt is addressed to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Addressee {
    /// The name on the line before the chamber id.
    pub name: Option<String>,
    /// The *kamarai azonosító szám*.
    pub chamber_id: Option<String>,
    /// The e-mail address the receipt was sent to.
    pub email: Option<String>,
}

/// One "Hiba," line with its continuation lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorBlock {
    /// The check the error belongs to: the non-empty line before it.
    pub check: Option<String>,
    /// The error line and its continuation lines, whitespace-collapsed.
    pub lines: Vec<String>,
}

/// Everything read from the result text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckResult {
    /// Accepted, rejected, or unknown.
    pub outcome: Outcome,
    /// The official receipt time, local (Europe/Budapest), as
    /// `YYYY-MM-DDTHH:MM:SS`. Deadlines are computed from this.
    pub received_at_local: Option<String>,
    /// The filing id the text names.
    pub filing_id: Option<String>,
    /// The `Tárgy:` line.
    pub subject: Option<String>,
    /// The addressee.
    pub addressee: Addressee,
    /// The court the text names for further information.
    pub court: Option<String>,
    /// Every distinct "Hiba," block, in order; the full check list repeats
    /// the summary's, and a repeat is reported once.
    pub errors: Vec<ErrorBlock>,
    /// Whether more blocks were found than are reported.
    pub errors_truncated: bool,
}

/// Collapse every run of whitespace to one space, and trim.
fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Cut a value to the reporting limit.
fn cut(text: &str) -> String {
    truncate_scalars(text, VALUE_LIMIT)
}

/// Interpret the text of one result PDF.
#[must_use]
pub fn interpret_result(text: &str) -> CheckResult {
    let flat = collapse(text);
    let rejected = NOT_FORWARDED.iter().any(|phrase| flat.contains(phrase));
    let accepted = flat.contains(RECEIVED) && flat.contains(FORWARDED);
    let outcome = match (accepted, rejected) {
        (true, false) => Outcome::Accepted,
        (false, true) => Outcome::Rejected,
        _ => Outcome::Unknown,
    };
    let (errors, errors_truncated) = error_blocks(text);
    CheckResult {
        outcome,
        received_at_local: received_at(&flat),
        filing_id: filing_id(&flat),
        subject: subject(text),
        addressee: addressee(text),
        court: court(&flat),
        errors,
        errors_truncated,
    }
}

/// `… 2026. január 5. 9 óra 7 perc 3 másodperckor …`
fn received_at(flat: &str) -> Option<String> {
    let tokens: Vec<&str> = flat.split(' ').collect();
    let at = tokens.iter().position(|token| *token == "másodperckor")?;
    let window = tokens.get(at.checked_sub(8)?..at)?;
    let [year, month, day, hour, "óra", minute, "perc", second] = window else {
        return None;
    };
    let number = |token: &str, digits: usize| {
        let token = token.strip_suffix('.').unwrap_or(token);
        (!token.is_empty()
            && token.len() <= digits
            && token.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| token.parse::<u32>().ok())
        .flatten()
    };
    let year = number(year, 4).filter(|year| *year >= 2000)?;
    let month = MONTHS.iter().position(|name| name == month)? + 1;
    let day = number(day, 2).filter(|day| (1..=31).contains(day))?;
    let hour = number(hour, 2).filter(|hour| *hour < 24)?;
    let minute = number(minute, 2).filter(|minute| *minute < 60)?;
    let second = number(second, 2).filter(|second| *second < 61)?;
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}"
    ))
}

/// `… a(z) 100000000000001 azonosító számon …`
fn filing_id(flat: &str) -> Option<String> {
    let (before, _) = flat.split_once(" azonosító számon")?;
    let candidate = before.rsplit(' ').next()?;
    (!candidate.is_empty()
        && candidate.len() <= 32
        && candidate.bytes().all(|byte| byte.is_ascii_digit()))
    .then(|| candidate.to_owned())
}

/// The `Tárgy:` line, without its label.
fn subject(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .find_map(|line| line.strip_prefix("Tárgy:"))
        .map(collapse)
        .filter(|subject| !subject.is_empty())
        .map(|subject| cut(&subject))
}

/// The header block before `FIGYELEM:`: name, chamber id, and e-mail.
fn addressee(text: &str) -> Addressee {
    let header: Vec<&str> = text
        .lines()
        .map(str::trim)
        .take_while(|line| !line.starts_with("FIGYELEM"))
        .collect();
    let marker = "(Kamarai azonosító szám:";
    let chamber_line = header.iter().position(|line| line.starts_with(marker));
    let chamber_id = chamber_line.and_then(|index| {
        let digits: String = header[index][marker.len()..]
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        (!digits.is_empty()).then_some(digits)
    });
    let name = chamber_line.and_then(|index| {
        header[..index]
            .iter()
            .rev()
            .find(|line| !line.is_empty())
            .map(|line| cut(&collapse(line)))
    });
    let email = header
        .iter()
        .flat_map(|line| line.split_whitespace())
        .find(|token| is_email(token))
        .map(cut);
    Addressee {
        name,
        chamber_id,
        email,
    }
}

/// A plain `local@domain.tld` token.
fn is_email(token: &str) -> bool {
    let Some((local, domain)) = token.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && token
            .chars()
            .all(|character| character.is_ascii_graphic() && character != '<' && character != '>')
}

/// `… további információt a Fővárosi Törvényszék Cégbírósága tud adni.`
fn court(flat: &str) -> Option<String> {
    let (_, after) = flat.split_once("további információt ")?;
    let (court, _) = after.split_once(" tud adni")?;
    let court = ["a(z) ", "az ", "a "]
        .iter()
        .find_map(|article| court.strip_prefix(article))
        .unwrap_or(court);
    (!court.is_empty()).then(|| cut(court))
}

/// The width of a line's leading whitespace, in characters.
fn indent(line: &str) -> usize {
    line.chars()
        .take_while(|character| character.is_whitespace())
        .count()
}

/// Every distinct "Hiba," block: the error line, then each following
/// non-blank line indented at least as deep, up to a blank line.
fn error_blocks(text: &str) -> (Vec<ErrorBlock>, bool) {
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks: Vec<ErrorBlock> = Vec::new();
    let mut truncated = false;
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        if !line.trim_start().starts_with(ERROR_PREFIX) {
            index += 1;
            continue;
        }
        let depth = indent(line);
        let check = lines[..index]
            .iter()
            .rev()
            .map(|line| line.trim())
            .find(|line| !line.is_empty())
            .map(|line| cut(&collapse(line)));
        let mut kept = vec![cut(&collapse(line))];
        index += 1;
        while let Some(next) = lines.get(index) {
            if next.trim().is_empty() || indent(next) < depth {
                break;
            }
            if kept.len() < MAX_BLOCK_LINES {
                kept.push(cut(&collapse(next)));
            }
            index += 1;
        }
        let block = ErrorBlock { check, lines: kept };
        if blocks
            .iter()
            .any(|seen| seen.lines.join(" ") == block.lines.join(" "))
        {
            continue;
        }
        if blocks.len() == MAX_BLOCKS {
            truncated = true;
            continue;
        }
        blocks.push(block);
    }
    (blocks, truncated)
}
