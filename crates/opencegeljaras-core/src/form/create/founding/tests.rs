//! Unit tests for the registration request. Every value here is synthetic.

use serde_json::{Value, json};

use super::super::rules::{self, RuleCode};
use super::super::{CreateError, FOUNDING_VARIANT, create};
use super::teaor::{TEAOR25, is_teaor25};

/// The worked example fixture, to be modified per test.
fn example() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../tests/fixtures/create/cegbejegyzes-minta-kft.json"
    ))
    .expect("the fixture is JSON")
}

fn run(spec: &Value) -> Result<super::super::Created, CreateError> {
    create(&serde_json::to_vec(spec).expect("a JSON value serialises"))
}

fn findings(spec: &Value) -> Vec<(String, RuleCode)> {
    match run(spec) {
        Err(CreateError::Nonconformant { findings, .. }) => findings
            .into_iter()
            .map(|finding| (finding.pointer, finding.code))
            .collect(),
        other => panic!("expected findings, got {other:?}"),
    }
}

fn invalid(spec: &Value) -> String {
    match run(spec) {
        Err(CreateError::Invalid(error)) => error.reason,
        other => panic!("expected an invalid spec, got {other:?}"),
    }
}

fn pair(pointer: &str, code: RuleCode) -> (String, RuleCode) {
    (pointer.to_owned(), code)
}

const MEMBERS: &str = "/cegformatol_fuggo_adatok/kft_tagok_adatai";

#[test]
fn the_example_creates_a_founding_request() {
    let created = run(&example()).expect("the example is accepted");
    assert_eq!(created.variant, FOUNDING_VARIANT);
    assert_eq!(
        created.variant_namespace,
        "http://schema.e-cegjegyzek.hu/schema/cegnyomtatvany/cegbejegyzesiKerelem-20260101#"
    );
    assert_eq!(
        created.sections,
        [
            "adatlap", "r1", "r2", "r5", "r8", "r9", "r11", "r13", "r45", "r0109"
        ]
    );
    assert!(
        created
            .xml
            .contains("<ck:CégbejegyzésiKérelem Cégforma=\"09\">")
    );
    assert!(created.xml.contains(
        "<r1:CégformaMegnevezés>09 Korlátolt felelősségű társaság</r1:CégformaMegnevezés>"
    ));
    assert!(!created.xml.contains("KöltségtérítésÖsszeg"));
    assert!(!created.xml.contains("IlletékÖsszeg"));
    assert!(!created.xml.contains("torzsbetet"));
    assert!(created.xml.contains("<r9:Alrovat1>"));
    assert!(
        created
            .xml
            .contains("<r9:Főtevékenység>igen</r9:Főtevékenység>")
    );
    assert!(
        created
            .xml
            .contains("<r9:Főtevékenység>nem</r9:Főtevékenység>")
    );
    assert_eq!(run(&example()).expect("accepted").xml, created.xml);
}

#[test]
fn zero_fees_are_written_when_given() {
    let mut spec = example();
    spec["adatlap"]["koltsegterites_osszeg"] = json!(0);
    spec["adatlap"]["illetek_osszeg"] = json!(0);
    let xml = run(&spec).expect("accepted").xml;
    assert!(xml.contains("<ko:KöltségtérítésÖsszeg>0</ko:KöltségtérítésÖsszeg>"));
    assert!(xml.contains("<io:IlletékÖsszeg>0</io:IlletékÖsszeg>"));
}

#[test]
fn only_a_kft_can_be_founded() {
    let mut spec = example();
    spec["cegforma"] = json!("03");
    assert_eq!(findings(&spec), [pair("/cegforma", RuleCode::NotAllowed)]);
}

#[test]
fn contributions_follow_the_ptk_minimums_and_add_up() {
    let mut spec = example();
    spec["cegformatol_fuggo_adatok"]["kft_tagok_adatai"][1]["torzsbetet"] = json!(99_999);
    assert_eq!(
        findings(&spec),
        [
            pair(
                &format!("{MEMBERS}/1/torzsbetet"),
                RuleCode::BelowStatutoryMinimum
            ),
            pair(MEMBERS, RuleCode::CapitalMismatch),
        ]
    );

    let mut spec = example();
    spec["altalanos_adatok"]["jegyzett_toke"][0]["osszeg"] = json!(2_000_000);
    spec["cegformatol_fuggo_adatok"]["kft_tagok_adatai"][0]["torzsbetet"] = json!(1_000_000);
    spec["cegformatol_fuggo_adatok"]["kft_tagok_adatai"][1]["torzsbetet"] = json!(1_000_000);
    assert_eq!(
        findings(&spec),
        [pair(
            "/altalanos_adatok/jegyzett_toke/0/osszeg",
            RuleCode::BelowStatutoryMinimum
        )]
    );

    let mut spec = example();
    spec["cegformatol_fuggo_adatok"]["kft_tagok_adatai"][0]["torzsbetet"] = json!(u64::MAX);
    spec["cegformatol_fuggo_adatok"]["kft_tagok_adatai"][1]["torzsbetet"] = json!(u64::MAX);
    assert_eq!(findings(&spec), [pair(MEMBERS, RuleCode::CapitalMismatch)]);
}

#[test]
fn registered_capital_is_one_forint_entry() {
    let mut spec = example();
    spec["altalanos_adatok"]["jegyzett_toke"][0]["penznem"] = json!("EUR");
    assert_eq!(
        findings(&spec),
        [pair(
            "/altalanos_adatok/jegyzett_toke/0/penznem",
            RuleCode::NotAllowed
        )]
    );

    let mut spec = example();
    spec["altalanos_adatok"]["jegyzett_toke"][0]["penznem"] = json!("huf");
    let found = findings(&spec);
    assert!(found.contains(&pair(
        "/altalanos_adatok/jegyzett_toke/0/penznem",
        RuleCode::InvalidFormat
    )));

    let mut spec = example();
    let entry = spec["altalanos_adatok"]["jegyzett_toke"][0].clone();
    spec["altalanos_adatok"]["jegyzett_toke"] = json!([entry.clone(), entry]);
    assert_eq!(
        findings(&spec),
        [pair(
            "/altalanos_adatok/jegyzett_toke",
            RuleCode::SingleEntryExpected
        )]
    );

    let mut spec = example();
    spec["altalanos_adatok"]["jegyzett_toke"] = json!([]);
    assert_eq!(
        findings(&spec),
        [pair("/altalanos_adatok/jegyzett_toke", RuleCode::EmptyList)]
    );
}

#[test]
fn every_founding_value_is_checked_by_pointer() {
    let mut spec = example();
    let adatok = &mut spec["altalanos_adatok"];
    adatok["ceg_tevekenysegi_kore"]["fotevekenyseg"]["teaor25"] = json!("6201");
    adatok["ceg_tevekenysegi_kore"]["tovabbi_tevekenysegek"][0]["megnevezes"] = json!(" x");
    adatok["alapito_okirat_kelte"][0]["okirat_datuma"] = json!("2026-02-30");
    adatok["elektronikus_elerhetoseg"][0] = json!({
        "honlap": "ftp://example.com",
        "kozvetlen_kozlemeny_a_honlapon": "talán",
        "elektronikus_kezbesitesi_cim": "nincs",
        "e_mail": "a@b"
    });
    adatok["cegnev"] = json!([]);
    spec["adatlap"]["afa_nyilatkozat"] = json!({ "a_pont": "4", "b_pont_g": "x" });
    spec["adatlap"]["eljaras_adatai"] = json!({
        "nevfoglalasi_hatarozat": "0109999999",
        "szerzodesminta": "yes",
        "cegjegyzekszam": "123",
        "online_eljaras": "igen"
    });
    spec["adatlap"]["kerelmezo_adatai"]["nev"] = json!("");
    let pointers: Vec<(String, RuleCode)> = findings(&spec);
    let expected = [
        pair("/adatlap/kerelmezo_adatai/nev", RuleCode::InvalidCharacters),
        pair(
            "/adatlap/eljaras_adatai/nevfoglalasi_hatarozat",
            RuleCode::InvalidFormat,
        ),
        pair(
            "/adatlap/eljaras_adatai/szerzodesminta",
            RuleCode::NotAllowed,
        ),
        pair(
            "/adatlap/eljaras_adatai/cegjegyzekszam",
            RuleCode::InvalidFormat,
        ),
        pair("/adatlap/afa_nyilatkozat/a_pont", RuleCode::NotAllowed),
        pair("/adatlap/afa_nyilatkozat/b_pont_g", RuleCode::NotAllowed),
        pair("/altalanos_adatok/cegnev", RuleCode::EmptyList),
        pair(
            "/altalanos_adatok/alapito_okirat_kelte/0/okirat_datuma",
            RuleCode::InvalidDate,
        ),
        pair(
            "/altalanos_adatok/ceg_tevekenysegi_kore/fotevekenyseg/teaor25",
            RuleCode::NotAllowed,
        ),
        pair(
            "/altalanos_adatok/ceg_tevekenysegi_kore/tovabbi_tevekenysegek/0/megnevezes",
            RuleCode::InvalidCharacters,
        ),
        pair(
            "/altalanos_adatok/elektronikus_elerhetoseg/0/honlap",
            RuleCode::InvalidFormat,
        ),
        pair(
            "/altalanos_adatok/elektronikus_elerhetoseg/0/kozvetlen_kozlemeny_a_honlapon",
            RuleCode::NotAllowed,
        ),
        pair(
            "/altalanos_adatok/elektronikus_elerhetoseg/0/elektronikus_kezbesitesi_cim",
            RuleCode::InvalidFormat,
        ),
        pair(
            "/altalanos_adatok/elektronikus_elerhetoseg/0/e_mail",
            RuleCode::InvalidFormat,
        ),
    ];
    assert_eq!(pointers, expected);
}

#[test]
fn founding_specs_are_parsed_strictly() {
    let mut spec = example();
    spec["cegjegyzekszam"] = json!("0109999999");
    assert!(invalid(&spec).starts_with("unknown field `cegjegyzekszam`"));

    let mut spec = example();
    spec["adatlap"]
        .as_object_mut()
        .expect("object")
        .remove("afa_nyilatkozat");
    assert_eq!(invalid(&spec), "missing field `afa_nyilatkozat`");

    let mut spec = example();
    spec["cegformatol_fuggo_adatok"]["kft_tagok_adatai"][0]
        .as_object_mut()
        .expect("object")
        .remove("torzsbetet");
    assert_eq!(invalid(&spec), "missing field `torzsbetet`");

    let mut spec = example();
    spec["cegformatol_fuggo_adatok"]["kft_tagok_adatai"][0]["torzsbetet"] = json!("1500000");
    assert_eq!(invalid(&spec), "invalid value or type");

    let mut spec = example();
    spec["spec_version"] = json!(2);
    assert_eq!(invalid(&spec), "unsupported spec_version or form");
}

#[test]
fn teaor_list_is_the_sorted_four_digit_enumeration() {
    assert_eq!(TEAOR25.len(), 651);
    assert!(TEAOR25.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(
        TEAOR25
            .iter()
            .all(|code| code.len() == 4 && code.bytes().all(|byte| byte.is_ascii_digit()))
    );
    assert!(is_teaor25("0111"));
    assert!(is_teaor25("6210"));
    assert!(!is_teaor25("111"));
    assert!(!is_teaor25("6201"));
}

#[test]
fn currency_and_web_address_patterns() {
    assert!(rules::is_currency("HUF"));
    assert!(!rules::is_currency("HU"));
    assert!(!rules::is_currency("Huf"));
    assert!(rules::is_web_address("https://example.com/a?b=1&c=2"));
    assert!(rules::is_web_address("http://example.com"));
    assert!(!rules::is_web_address("https://"));
    assert!(!rules::is_web_address("https://exa mple.com"));
    assert!(!rules::is_web_address("https://example.com/\"x\""));
    assert!(!rules::is_web_address("example.com"));
}
