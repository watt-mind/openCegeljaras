//! Unit tests for form creation: the facet checks, the findings, and the
//! serialiser. Every value here is synthetic.

use serde_json::{Value, json};

use super::rules::{self, FINDING_LIMIT, RuleCode};
use super::xml::{Element, Ns, serialise};
use super::{CreateError, LIST_LIMIT, create};

/// A minimal accepted spec as a JSON value, to be modified per test.
fn minimal() -> Value {
    json!({
        "spec_version": 1,
        "form": "valtozasbejegyzesi_kerelem",
        "cegforma": "09",
        "cegjegyzekszam": "0109999999",
        "adatlap": {
            "nev": "Minta Kft.",
            "tagolt_cim": { "hely": "Budapest" },
            "jogi_kepviselo_adatai": {
                "nev": "Dr. Minta",
                "tagolt_cim": { "hely": "Budapest" },
                "e_mail": "ugyved@example.com"
            }
        }
    })
}

fn run(spec: &Value) -> Result<super::Created, CreateError> {
    create(&serde_json::to_vec(spec).expect("a JSON value serialises"))
}

/// The `(pointer, code)` pairs of a refused spec.
fn findings(spec: &Value) -> Vec<(String, RuleCode)> {
    match run(spec) {
        Err(CreateError::Nonconformant { findings, .. }) => findings
            .into_iter()
            .map(|finding| (finding.pointer, finding.code))
            .collect(),
        other => panic!("expected findings, got {other:?}"),
    }
}

/// The parse failure reason of a refused spec.
fn invalid(bytes: &[u8]) -> String {
    match create(bytes) {
        Err(CreateError::Invalid(error)) => error.reason,
        other => panic!("expected an invalid spec, got {other:?}"),
    }
}

#[test]
fn cjszoveg_matches_the_schema_character_set() {
    for good in [
        "Minta Kft.",
        "Á",
        "a  b ",
        "§ä-Äß",
        "!\"&'<>()*+./,:;@?#$%=[]_{|}^~",
    ] {
        assert!(rules::is_cjszoveg(good), "{good:?} should match");
    }
    for bad in [
        "",
        " leading",
        "tab\there",
        "line\nbreak",
        "ñ",
        "ő\u{0303}",
        "€",
        "\u{00a0}x",
        "x`",
    ] {
        assert!(!rules::is_cjszoveg(bad), "{bad:?} should not match");
    }
}

#[test]
fn length_counts_scalars_not_bytes() {
    assert_eq!(rules::length("őőő"), 3);
}

#[test]
fn registry_numbers_follow_the_court_and_form_ranges() {
    for good in ["0109999999", "2023000000", "1910123456"] {
        assert!(rules::is_cegjegyzekszam(good), "{good}");
    }
    for bad in [
        "0009999999",
        "2109999999",
        "0124999999",
        "010999999",
        "01099999999",
        "01-09-999999",
    ] {
        assert!(!rules::is_cegjegyzekszam(bad), "{bad}");
    }
    assert!(rules::is_nevfoglalasi_hatarozat("0100999999"));
    assert!(!rules::is_nevfoglalasi_hatarozat("0109999999"));
}

#[test]
fn email_follows_the_cjemailcim_pattern() {
    for good in ["a@example.com", "x.y+z@sub.example.com", "§@a-b.c0"] {
        assert!(rules::is_email(good), "{good}");
    }
    for bad in [
        "",
        "@example.com",
        "a@example",
        "a@.com",
        "a@example.",
        "a b@example.com",
        "á@example.com",
        "a@exa_mple.com",
        "a@@example.com",
        "a@example.c-m",
    ] {
        assert!(!rules::is_email(bad), "{bad}");
    }
}

#[test]
fn identifiers_follow_their_patterns() {
    assert!(rules::is_adoazonosito_jel("8000000000"));
    assert!(!rules::is_adoazonosito_jel("7000000000"));
    assert!(rules::is_adoszam("00000000000"));
    assert!(!rules::is_adoszam("0000000000"));
    assert!(rules::is_country("HU"));
    assert!(!rules::is_country("hu"));
    assert!(rules::is_aktualis_sorszam("00001"));
    assert!(!rules::is_aktualis_sorszam("1"));
    assert!(rules::is_ev_nyilvantartasi_szam("1"));
    assert!(rules::is_ev_nyilvantartasi_szam("1234567890123456789"));
    assert!(!rules::is_ev_nyilvantartasi_szam("12345678901234567890"));
    assert!(!rules::is_ev_nyilvantartasi_szam(""));
}

#[test]
fn euid_needs_a_country_a_register_a_dot_and_an_id() {
    for good in ["HUOCCSZ.01-09-999997", "HU12.abc", "DEAB.x y z"] {
        assert!(rules::is_euid(good), "{good}");
    }
    for bad in [
        "HUAB.x\u{0001}yz",
        "HUAB.x\u{0000}yz",
        "HUAB.x\u{FFFF}yz",
        "HU1.abc",
        "hu12.abc",
        "HU12.ab",
        "HU1 2.abc",
        "HU12abc",
        "HU12.a\nb",
    ] {
        assert!(!rules::is_euid(bad), "{bad}");
    }
}

#[test]
fn dates_must_name_real_days() {
    for good in ["2026-11-30", "2024-02-29", "2000-02-29", "0001-01-01"] {
        assert!(rules::is_date(good), "{good}");
    }
    for bad in [
        "2026-02-29",
        "1900-02-29",
        "2026-13-01",
        "2026-00-10",
        "2026-1-01",
        "2026-11-31",
        "0000-01-01",
        "2026-11-30Z",
        "+026-11-30",
    ] {
        assert!(!rules::is_date(bad), "{bad}");
    }
}

#[test]
fn titles_accept_fixed_values_or_egyeb_with_text() {
    assert!(rules::is_title("ügyvezető", rules::VEZETO_TISZTSEGVISELO));
    assert!(rules::is_title("egyéb: elnök", rules::TISZTSEGVISELO));
    assert!(!rules::is_title("egyéb: ", rules::TISZTSEGVISELO));
    assert!(!rules::is_title("ügyvezető", rules::TISZTSEGVISELO));
}

/// The declaration, the official stylesheet instruction, and the producer
/// comment every created form starts with.
const PROLOG: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<?xml-stylesheet type=\"text/xsl\" ",
    "href=\"https://schema.e-cegjegyzek.hu/schema/cegnyomtatvany/cegnyomtatvany-20260101.xslt\" ?>\n",
    "<!-- Program: openCegeljaras ",
    env!("CARGO_PKG_VERSION"),
    " -->\n"
);

#[test]
fn created_forms_carry_the_official_stylesheet_and_the_producer_comment() {
    let created = run(&minimal()).expect("the minimal spec is accepted");
    let inspection = crate::form::inspect(created.xml.as_bytes(), &crate::form::Limits::default())
        .expect("a created form is inspectable");
    assert!(inspection.input.stylesheet_pi);
    assert!(inspection.input.official_stylesheet);
    assert!(inspection.input.prolog_comment);
    assert_eq!(
        inspection.input.root_schema_location,
        crate::form::RootSchemaLocation::Official
    );
}

#[test]
fn serialiser_escapes_and_declares_only_used_namespaces() {
    let root = Element::parent(
        Ns::N,
        "Nyomtatvány",
        vec![Element::text(Ns::Nev, "Név", "a&b<c>\"d\"").with("x", "\"&<")],
    );
    let xml = serialise(&root);
    assert_eq!(
        xml,
        format!(
            "{PROLOG}<n:Nyomtatvány\n    xmlns:n=\"{}\"\n    xmlns:nev=\"{}\"\n    xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"\n    xsi:schemaLocation=\"{} {}\">\n  <nev:Név x=\"&quot;&amp;&lt;\">a&amp;b&lt;c&gt;\"d\"</nev:Név>\n</n:Nyomtatvány>\n",
            Ns::N.uri(),
            Ns::Nev.uri(),
            crate::form::WRAPPER_NAMESPACE,
            crate::form::WRAPPER_SCHEMA
        )
    );
}

#[test]
fn namespace_prefixes_are_unique() {
    let mut prefixes: Vec<_> = Ns::ALL.iter().map(|ns| ns.prefix()).collect();
    prefixes.sort_unstable();
    prefixes.dedup();
    assert_eq!(prefixes.len(), Ns::ALL.len());
}

#[test]
fn minimal_spec_creates_a_document_with_a_digest() {
    let created = run(&minimal()).expect("the minimal spec is accepted");
    assert!(
        created
            .xml
            .starts_with(&format!("{PROLOG}<n:Nyomtatvány\n"))
    );
    assert!(
        created.xml.contains(
            "<vk:VáltozásbejegyzésiKérelem Cégforma=\"09\" cégjegyzékszám=\"0109999999\">"
        )
    );
    assert!(created.xml.ends_with("</n:Nyomtatvány>\n"));
    assert_eq!(created.sha256.len(), 64);
    assert_eq!(created.sections, ["adatlap"]);
}

#[test]
fn key_order_does_not_change_the_output() {
    let forward = br#"{"spec_version":1,"form":"valtozasbejegyzesi_kerelem","cegforma":"09","cegjegyzekszam":"0109999999","adatlap":{"nev":"M","tagolt_cim":{"hely":"B","irsz":"1"},"jogi_kepviselo_adatai":{"nev":"D","tagolt_cim":{"hely":"B"},"e_mail":"a@example.com"}}}"#;
    let backward = br#"{"adatlap":{"jogi_kepviselo_adatai":{"e_mail":"a@example.com","tagolt_cim":{"hely":"B"},"nev":"D"},"tagolt_cim":{"irsz":"1","hely":"B"},"nev":"M"},"cegjegyzekszam":"0109999999","cegforma":"09","form":"valtozasbejegyzesi_kerelem","spec_version":1}"#;
    assert_eq!(create(forward), create(backward));
}

#[test]
fn every_bad_value_is_reported_by_pointer() {
    let mut spec = minimal();
    spec["cegforma"] = json!("99");
    spec["cegjegyzekszam"] = json!("0109");
    spec["adatlap"]["nev"] = json!(" Minta");
    spec["adatlap"]["tagolt_cim"]["irsz"] = json!("1".repeat(21));
    spec["adatlap"]["jogi_kepviselo_adatai"]["e_mail"] = json!("nem e-mail");
    spec["adatlap"]["eljaras_adatai"] = json!({ "online_eljaras": "talán" });
    spec["adatlap"]["mellekletek"] = json!({ "melleklet": [] });
    spec["altalanos_adatok"] = json!({
        "ceg_szekhelye": [{
            "alrovat": { "aktualis_sorszam": "1" },
            "tagolt_cim": { "hely": "Budapest" },
            "valtozas_idopontja": "2026-02-30"
        }]
    });
    assert_eq!(
        findings(&spec),
        [
            ("/cegforma".to_owned(), RuleCode::NotAllowed),
            ("/cegjegyzekszam".to_owned(), RuleCode::InvalidFormat),
            ("/adatlap/nev".to_owned(), RuleCode::InvalidCharacters),
            ("/adatlap/tagolt_cim/irsz".to_owned(), RuleCode::TooLong),
            (
                "/adatlap/eljaras_adatai/online_eljaras".to_owned(),
                RuleCode::NotAllowed
            ),
            (
                "/adatlap/mellekletek/melleklet".to_owned(),
                RuleCode::EmptyList
            ),
            (
                "/adatlap/jogi_kepviselo_adatai/e_mail".to_owned(),
                RuleCode::InvalidFormat
            ),
            (
                "/altalanos_adatok/ceg_szekhelye/0/valtozas_idopontja".to_owned(),
                RuleCode::InvalidDate
            ),
            (
                "/altalanos_adatok/ceg_szekhelye/0/alrovat/aktualis_sorszam".to_owned(),
                RuleCode::InvalidFormat
            ),
        ]
    );
}

#[test]
fn choices_must_have_exactly_one_alternative() {
    let person = json!({ "szemelymutato": { "nev": "A", "anyja_neve": "B" } });
    let company = json!({ "ceg_azonosito": { "nev": "C", "tagolt_cim": { "hely": "D" } } });
    let mut spec = minimal();
    spec["cegformatol_fuggo_adatok"] = json!({ "kft_tagok_adatai": [
        { "termeszetes_szemely": person, "cegmutato": company },
        {},
        { "cegmutato": company },
        { "termeszetes_szemely": { "szemelymutato": {
            "nev": "A", "anyja_neve": "B", "adoazonosito_jel": "8000000000",
            "nincs_adoazonosito_jel": false } } }
    ]});
    let list = "/cegformatol_fuggo_adatok/kft_tagok_adatai";
    assert_eq!(
        findings(&spec),
        [
            (format!("{list}/0"), RuleCode::ChoiceConflict),
            (format!("{list}/1"), RuleCode::ChoiceMissing),
            (
                format!("{list}/2/cegmutato/ceg_azonosito"),
                RuleCode::ChoiceMissing
            ),
            (
                format!("{list}/3/termeszetes_szemely/szemelymutato"),
                RuleCode::ChoiceConflict
            ),
            (
                format!("{list}/3/termeszetes_szemely/szemelymutato/nincs_adoazonosito_jel"),
                RuleCode::MustBeTrue
            ),
        ]
    );
}

#[test]
fn kft_members_need_cegforma_09_and_sections_need_a_rovat() {
    let mut spec = minimal();
    spec["cegforma"] = json!("10");
    spec["altalanos_adatok"] = json!({});
    spec["cegformatol_fuggo_adatok"] = json!({ "kft_tagok_adatai": [
        { "termeszetes_szemely": { "szemelymutato": { "nev": "A", "anyja_neve": "B" } } }
    ]});
    assert_eq!(
        findings(&spec),
        [
            ("/altalanos_adatok".to_owned(), RuleCode::SectionEmpty),
            (
                "/cegformatol_fuggo_adatok/kft_tagok_adatai".to_owned(),
                RuleCode::RovatNotForCegforma
            ),
        ]
    );
}

#[test]
fn findings_are_capped() {
    let mut spec = minimal();
    let bad = json!({ "megnevezes": " x" });
    spec["adatlap"]["mellekletek"] = json!({ "melleklet": vec![bad; FINDING_LIMIT + 10] });
    match run(&spec) {
        Err(CreateError::Nonconformant {
            findings,
            truncated,
        }) => {
            assert_eq!(findings.len(), FINDING_LIMIT);
            assert!(truncated);
        }
        other => panic!("expected findings, got {other:?}"),
    }
}

#[test]
fn oversized_lists_are_refused() {
    let mut spec = minimal();
    spec["adatlap"]["mellekletek"] =
        json!({ "melleklet": vec![json!({ "megnevezes": "x" }); LIST_LIMIT + 1] });
    assert_eq!(
        findings(&spec),
        [(
            "/adatlap/mellekletek/melleklet".to_owned(),
            RuleCode::TooMany
        )]
    );
}

#[test]
fn parse_failures_name_keys_but_never_values() {
    let mut spec = minimal();
    spec["adatlap"]["titok"] = json!("SENTINEL-VALUE-7731");
    let reason = invalid(&serde_json::to_vec(&spec).expect("serialises"));
    assert!(reason.starts_with("unknown field `titok`"), "{reason}");

    let mut spec = minimal();
    spec["altalanos_adatok"] = json!({ "kepviseletre_jogosultak": [{
        "kepviselet_modja": "önálló",
        "tisztseg": "SENTINEL-VALUE-7731",
        "termeszetes_szemely": { "szemelymutato": { "nev": "A", "anyja_neve": "B" } }
    }]});
    assert_eq!(
        invalid(&serde_json::to_vec(&spec).expect("serialises")),
        "invalid value or type"
    );

    let mut spec = minimal();
    spec["adatlap"]["illetek_osszeg"] = json!("SENTINEL-VALUE-7731");
    assert_eq!(
        invalid(&serde_json::to_vec(&spec).expect("serialises")),
        "invalid value or type"
    );

    let mut spec = minimal();
    spec["adatlap"]["illetek_osszeg"] = json!(-1);
    assert_eq!(
        invalid(&serde_json::to_vec(&spec).expect("serialises")),
        "invalid value or type"
    );

    let mut spec = minimal();
    spec["adatlap"]
        .as_object_mut()
        .expect("object")
        .remove("nev");
    assert!(
        invalid(&serde_json::to_vec(&spec).expect("serialises")).starts_with("missing field `nev`")
    );

    assert_eq!(invalid(b"{\"spec_version\": 1,"), "not well-formed JSON");
    assert_eq!(invalid(b"\xff"), "not well-formed JSON");
}

#[test]
fn unsupported_versions_and_forms_are_refused() {
    let mut spec = minimal();
    spec["spec_version"] = json!(2);
    assert_eq!(
        invalid(&serde_json::to_vec(&spec).expect("serialises")),
        "unsupported spec_version or form"
    );
    let mut spec = minimal();
    spec["form"] = json!("nevfoglalasi_kerelem");
    assert_eq!(
        invalid(&serde_json::to_vec(&spec).expect("serialises")),
        "unsupported spec_version or form"
    );
}

#[test]
fn non_xml_characters_never_reach_a_created_document() {
    for character in ['\u{0}', '\u{1}', '\u{1f}', '\u{fffe}', '\u{ffff}'] {
        assert!(!rules::is_xml_char(character), "{character:?}");
    }
    for character in [
        '\t',
        '\n',
        '\r',
        ' ',
        '\u{d7ff}',
        '\u{e000}',
        '\u{fffd}',
        '\u{10000}',
    ] {
        assert!(rules::is_xml_char(character), "{character:?}");
    }
    let mut spec = minimal();
    spec["cegformatol_fuggo_adatok"] = json!({ "kft_tagok_adatai": [{ "cegmutato": {
        "ceg_azonosito": { "euid": "HUAB.x\u{0001}yz", "nev": "C", "tagolt_cim": { "hely": "D" } }
    }}]});
    assert_eq!(
        findings(&spec),
        [(
            "/cegformatol_fuggo_adatok/kft_tagok_adatai/0/cegmutato/ceg_azonosito/euid".to_owned(),
            RuleCode::InvalidFormat
        )]
    );
}
