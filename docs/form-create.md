# Form creation contract

Reviewed on **2026-12-01**. This contract specifies the first preparation
operation of roadmap milestone 3: `form create`, which turns a reviewed JSON
case specification into one change-registration form XML. It describes
deterministic serialisation and spec-level rule checks only. Its output is
not proof of XSD conformance, not signed, not filed, and not accepted by any
authority.

Status: implemented; this document remains the contract the implementation
is held to.

## Problem and context

A company change registration (változásbejegyzés) is filed by an attorney as
a 2026 cégnyomtatvány XML inside a signed e-akta. Today the XML comes from a
commercial form-filling program. Nothing in this repository could produce
one, so an attorney or agent that already knows the case data still needed
that program. `form create` is the smallest useful writer: one variant, a
named set of sections, exact schema order, and refusals instead of guesses.

The evidence for this contract is the pinned 2026 form graph, read from a
local mirror verified with `schemas verify` on 2026-12-01 (149 of 149
resources verified, import audit passed). The relevant schemas are the
wrapper `cegnyomtatvany-20260101.xsd`, the variant
`valtozasbejegyzesiKerelem-20240101.xsd`, and the resources it imports for
the sections listed below. A hand-written instance of the same shape was
accepted by `xmllint --nonet --noout --schema cegnyomtatvany-20260101.xsd`
(libxml2 2.9.13) before implementation, and every golden output of the test
suite was accepted the same way (see Verification).

## Scope

```sh
opencegeljaras form create --spec SPEC.json [--out FILE] [--json]
```

Without `--out` the XML is written to standard output and nothing else is;
`--json` then is a usage error (exit 2), because the two cannot share a
stream. With `--out` the XML is written to `FILE`, which must not exist, and
standard output carries the report (human or `--json`).

Supported: the change-registration variant (`vk:VáltozásbejegyzésiKérelem`,
namespace `…/valtozasbejegyzesiKerelem-20240101#`) wrapped in
`n:Nyomtatvány` (`…/cegnyomtatvany-20260101#`), where `…` stands for
`http://schema.e-cegjegyzek.hu/schema/cegnyomtatvany`, with:

| Section | Element | Content supported |
| :--- | :--- | :--- |
| Adatlap | `vk:Adatlap` | `Cégjegyzékszám`, `Név`, `TagoltCím`, `KöltségtérítésÖsszeg`, `IlletékÖsszeg`, `EljárásAdatai` (all eight children), `Mellékletek`, `JogiKépviselőAdatai` |
| Rovat 2 | `r2:Cégnév` | `Név`, `KormányhatározatSzáma` |
| Rovat 5 | `r5:CégSzékhelye` | `TagoltCím` |
| Rovat 13 | `r13:KépviseletreJogosultak` | `KépviseletMódja`, `MeghatározóAláíró`, `MásikAláíróNeve`, `Tisztség`, `TermészetesSzemély`, `Cégmutató`, `CímpéldányCsatolva`, `Jogviszony` |
| Rovat 1(09) | `r0109:KftTagokAdatai` | `SzavazatiJogMértéke`, `TermészetesSzemély` or `Cégmutató`, `KözösKépviselő`, `Jogviszony`, `BizalmiVagyonkezelő`, `EgyéniVállalkozóiNyilvántartásiSzám` |

Every rovat entry (`Alrovat`) carries the `alrovat` attribute group
(`sorszám`, `AktuálisSorszám`, `Törölve`, `Módosítva`) and an optional
`VáltozásIdőpontja`, which modifying or deleting an existing registry entry
needs. `TermészetesSzemély` supports `Személymutató` (name, birth date,
mother's name, one tax-identifier alternative, domestic and foreign
residence). `Cégmutató` supports `CégAzonosító` with an optional
`Cégjegyzékszám`, `EUID` or `NincsEUID`, `Név`, `TagoltCím`, and an optional
`Adószám`.

Out of scope, and refused as unknown keys: the name-reservation variant,
every other rovat, `AláíróTanúsítvány`,
`KézbesítésiMegbízott`, `KiskorúKépviselője`, foreign registry identifiers
in `CégAzonosító`, signing, dossier (e-akta) assembly, fee payment, and
submission. Legal sufficiency of the content, the attachment list, and the
relation between rovat entries and the current registry are the attorney's.

The registration (founding) variant, `"form": "cegbejegyzesi_kerelem"`,
has its own contract: [Kft founding](form-create-founding.md).

## Spec format

A UTF-8 JSON object, at most 1 MiB, parsed with unknown keys refused at
every level. Key names are the XSD local element names with accents removed
and camel case turned into snake case (`KöltségtérítésÖsszeg` →
`koltsegterites_osszeg`, `E-mail` → `e_mail`). Lists hold repeated
elements. A complete synthetic example is
[`tests/fixtures/create/valtozas-minta-kft.json`](../tests/fixtures/create/valtozas-minta-kft.json);
its shape, abbreviated:

```json
{
  "spec_version": 1,
  "form": "valtozasbejegyzesi_kerelem",
  "cegforma": "09",
  "cegjegyzekszam": "0109999999",
  "adatlap": {
    "nev": "Minta Kft.",
    "tagolt_cim": { "irsz": "1011", "hely": "Budapest", "terulet": "Minta",
                    "jelleg": "utca", "hsz": "1" },
    "koltsegterites_osszeg": 3000,
    "illetek_osszeg": 15000,
    "mellekletek": { "melleklet": [ { "megnevezes": "Meghatalmazás" } ] },
    "jogi_kepviselo_adatai": { "nev": "Dr. Minta Ügyvéd",
      "tagolt_cim": { "hely": "Budapest" }, "e_mail": "ugyved@example.com" }
  },
  "altalanos_adatok": {
    "ceg_szekhelye": [
      { "alrovat": { "aktualis_sorszam": "00002" },
        "tagolt_cim": { "irsz": "1012", "hely": "Budapest" },
        "valtozas_idopontja": "2026-11-30" }
    ]
  },
  "cegformatol_fuggo_adatok": { "kft_tagok_adatai": [] }
}
```

`spec_version` must be `1` and `form` must be `valtozasbejegyzesi_kerelem`.
`cegjegyzekszam` is written both as the root `cégjegyzékszám` attribute and
as `Adatlap/Cégjegyzékszám`, so the two cannot disagree. `cegforma` is the
`cegformaKod` enumeration value (`"09"` is Kft.).

Shape rules enforced by the parser: amounts and counts are non-negative JSON
integers; `alrovat.sorszam` is a non-negative integer; `torolve` and
`modositva` are booleans; `tisztseg` is an object with exactly one of
`vezeto_tisztsegviselo`, `tisztsegviselo`, or `tisztseg`. A shape violation
is `spec_invalid` (exit 1).

## Rule checks

After parsing, every value is checked against the facets the pinned schema
imposes on the element it becomes, before anything is written. Each failure
is one finding with a JSON Pointer (RFC 6901) into the spec, a fixed code,
and a fixed message; the value itself is never echoed.

| Code | Rule |
| :--- | :--- |
| `invalid_characters` | Text outside the `cjszoveg` pattern: first character from the allowed set without space, the rest from the set with space (digits, ASCII letters, `ÁÉÍÓÖŐÚÜŰáéíóöőúüű`, `äÄß§`, and the ASCII punctuation the pattern lists, which includes the vertical bar) |
| `too_long` | Longer than the element's `maxLength`, counted in Unicode scalar values |
| `not_allowed` | Not one of the element's enumeration values, or a `Tisztség` value outside its pattern |
| `invalid_format` | Cégjegyzékszám, névfoglalási határozat, e-mail, country code, tax identifier, EUID (also refusing characters outside XML 1.0 `Char`), adószám, `AktuálisSorszám` (five digits), or egyéni vállalkozói nyilvántartási szám not matching its pattern |
| `invalid_date` | Not a calendar date written `YYYY-MM-DD` |
| `empty_list` | A list whose element requires at least one occurrence |
| `too_many` | More than 1000 entries in one list |
| `choice_conflict` | More than one alternative of an XSD choice given |
| `choice_missing` | No alternative of a required XSD choice given |
| `must_be_true` | `nincs_adoazonosito_jel` or `nincs_euid` given as false |
| `rovat_not_for_cegforma` | `kft_tagok_adatai` with a `cegforma` other than `"09"` |
| `section_empty` | `altalanos_adatok` or `cegformatol_fuggo_adatok` present with no rovat |

As a backstop, a serialised document containing any character outside the
XML 1.0 `Char` production is refused with one `invalid_characters` finding
at the empty pointer; the checks above make this unreachable.

Not checked, because the schema does not enforce it: that a
`Személymutató` carries `lakohely` or `kulfoldi_lakohely` (the schema's own
annotation calls one of them required). The attorney must supply it where
the court expects it.

At most 256 findings are reported, then `findings_truncated: true`. These
checks are derived from the schema text and kept narrower where in doubt;
they are not an XSD validator, and passing them is not conformance.

## Output

The XML is UTF-8 with the declaration `<?xml version="1.0"
encoding="UTF-8"?>`, then the official stylesheet instruction
`<?xml-stylesheet type="text/xsl"
href="https://schema.e-cegjegyzek.hu/schema/cegnyomtatvany/cegnyomtatvany-20260101.xslt"
?>` that the e-cégeljárás technical conditions expect, then the recommended
producer comment `<!-- Program: openCegeljaras VERSION -->` with the crate
version, so the golden files change when the version does. The root
`n:Nyomtatvány` also declares `xmlns:xsi` and an `xsi:schemaLocation` pairing
the namespace
`http://schema.e-cegjegyzek.hu/schema/cegnyomtatvany/cegnyomtatvany-20260101#`
with the schema
`http://schema.e-cegjegyzek.hu/schema/cegnyomtatvany/cegnyomtatvany-20260101.xsd`,
last among its attributes: the court's portal rejected an XSD-conforming
form without it on 2026-12-08. The stylesheet
is named, never fetched. The document uses LF line ends, two-space
indentation of element-only content, no whitespace inside simple content,
and a final newline. Every namespace used is declared once on
`n:Nyomtatvány`, in a fixed order, with the prefixes of the official variant
schema; unused namespaces are not declared. Elements follow XSD sequence
order regardless of spec key order; the fixed `rovat` and `fejléc`
attributes are always written. Text and attribute values escape `&`, `<`,
`>`, and in attributes `"`. Identical spec bytes give identical output bytes
on every platform: no clock, no environment, no randomness.

`--out FILE` opens `FILE` with create-new semantics, so an existing file or
symlink is never followed or replaced; on a write failure the partial file
is removed. That removal is by path, so a file swapped in by another
process between the failed write and the removal could be deleted; this is
reachable only on an I/O failure in a directory another party controls.
The path never appears in any output.

JSON `data` on exit 0:

```json
{
  "form": { "variant": "valtozasbejegyzesi_kerelem",
            "wrapper_namespace": "…/cegnyomtatvany-20260101#",
            "variant_namespace": "…/valtozasbejegyzesiKerelem-20240101#" },
  "output": { "bytes": 4321, "sha256": "…" },
  "sections": ["adatlap", "r2", "r5", "r13", "r0109"],
  "findings": [],
  "findings_truncated": false,
  "checks": { "spec_rules": "passed", "xsd_conformance": "not_performed",
              "signature": "not_performed",
              "authority_acceptance": "not_performed" },
  "notice": "deterministic form serialisation from a spec; not XSD validation, not signed, not filed"
}
```

Human output with `--out`: `created: valtozasbejegyzesi_kerelem`,
`bytes: N`, `sha256: HEX`, `sections: LIST`, then `spec rules: passed`,
`xsd conformance: not performed`, `verification: not performed`,
`submission: not performed`.

Exit codes and fixed codes:

| Code | Exit | Message |
| :--- | :--- | :--- |
| `spec_unreadable` | 1 | the spec could not be read as a regular file |
| `spec_too_large` | 1 | the spec is larger than 1 MiB |
| `spec_invalid` | 1 | the spec is not a supported form-create JSON document |
| `output_exists` | 1 | the output file already exists |
| `spec_nonconformant` | 4 | the spec violates rules of the pinned form schemas |
| `output_unwritable` | 3 | the output file could not be written |

On `spec_invalid`, `data.location` holds `line` and `column` and
`data.reason` is one of: the parser's message when it names a key
(`unknown field …` or `missing field …`); `not well-formed JSON`;
`unsupported spec_version or form`; or the fixed text `invalid value or
type` for every other shape error, including a wrong value where a choice
object such as `tisztseg` is expected, so values never leak. On `spec_nonconformant`,
`data.findings` lists `{ pointer, code, message }` and no file is created.
The stderr line is `opencegeljaras: form create: <code> (exit N)` on every
non-zero exit.

## Verifying the result

The tool deliberately does not call itself a validator. The intended flow
is: `form create --out FILE`, then `form validate FILE --bundle DIR` (or
`xmllint --nonet --noout --schema …/cegnyomtatvany-20260101.xsd FILE`
against a verified mirror), then review with `form fields --show-values`,
then the official *XML ellenőrzése* check on the company-information portal
before signing. Only that official check speaks for the authority.

## Ownership

| Path | Role |
| :--- | :--- |
| `crates/opencegeljaras-core/src/form/create/` | Spec types, rule checks, XML tree and writer; pure |
| `crates/opencegeljaras-cli/src/create.rs`, `main.rs` wiring | Spec read, no-clobber write, envelopes |
| `crates/opencegeljaras-cli/tests/form_create.rs` | Contract and golden tests |
| `tests/fixtures/create/` | Synthetic specs and golden XML (CC0) |

## Fixtures and tests

Synthetic specs under `tests/fixtures/create/`, placeholder data only
(`Minta Kft.`, `0109999999`, `example.com`, all-zero or all-nine
identifiers): a full spec covering every supported section and
choice alternative split over two files, and a minimal Adatlap-only spec,
each with its golden XML. Tests cover: byte-identical golden output and
determinism across runs;
spec key order not affecting output; every rule code; unknown keys,
wrong types, and oversize specs refused without echoing values; no-clobber
on an existing file and an existing symlink; no file left behind on
refusal; `--json` without `--out` as a usage error; the round trip through
`form inspect` and `form fields`; and `capabilities` listing the operation.
An `#[ignore]` test validates every golden XML with the real `xmllint`
against the bundle named by `OPENCEGELJARAS_SCHEMA_BUNDLE` and panics with
a fixed message when the variable is unset.

## Verification

```sh
./scripts/check.sh
cargo run --locked -p opencegeljaras-cli -- form create \
  --spec tests/fixtures/create/valtozas-minta-kft.json --out /tmp/minta.xml --json
OPENCEGELJARAS_SCHEMA_BUNDLE=/path/to/mirror \
  cargo test --locked -p opencegeljaras-cli --test form_create -- --ignored
```

## Unresolved questions

- Whether the authority's *XML ellenőrzése* applies checks beyond the XSD
  (cross-field rules, fee amounts, rovat consistency with the registry); only
  a real filing can show it.
- Which `sorszám`/`AktuálisSorszám` values the court expects for new,
  modified, and deleted entries; the tool writes what the spec says and
  checks only the lexical form.
- Whether more rovatok should come from a schema-driven generator rather
  than hand-written builders; the builder table is small enough to review
  by hand for now.
