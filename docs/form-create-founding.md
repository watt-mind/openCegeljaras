# Form creation: Kft founding

Reviewed on **2026-12-01**. This contract extends the
[form creation contract](form-create.md) with a second variant: the
registration request (cégbejegyzési kérelem) for a Kft founded by its
members. Everything that contract says about the command line, spec limits,
parsing, findings, output, exit codes, and no-clobber writes applies here
unchanged. Its output is not proof of XSD conformance, not signed, not
filed, and not accepted by any authority.

Status: implemented.

## Problem and context

Founding a company is filed by an attorney (Ctv. 2006. évi V. tv., with
mandatory legal representation) as a 2026 cégnyomtatvány XML. A Kft founded
on the contract template (szerződésminta, Ctv. 9/A. §) is the common case.
Until now `form create` could only write a change registration.

The evidence is the pinned 2026 form graph, read from a local mirror that
`schemas verify` reported fully verified on 2026-12-01: the wrapper
`cegnyomtatvany-20260101.xsd`, the variant
`cegbejegyzesiKerelem-20260101.xsd`, and the resources it imports. Both
golden outputs below were accepted by `xmllint --nonet --noout --schema
cegnyomtatvany-20260101.xsd` (libxml2 2.9.13) and by `form validate`.

## Scope

The same command; the spec's `form` key picks the variant:

```sh
opencegeljaras form create --spec SPEC.json [--out FILE] [--json]
```

With `"form": "cegbejegyzesi_kerelem"` the output is
`n:Nyomtatvány` > `ck:CégbejegyzésiKérelem` (namespace
`…/cegbejegyzesiKerelem-20260101#`), with the root attribute `Cégforma`:

| Section | Element | Content supported |
| :--- | :--- | :--- |
| Adatlap | `ck:Adatlap` | `KérelmezőAdatai` (`Név`, `TagoltCím`), `KöltségtérítésÖsszeg`, `IlletékÖsszeg`, `EljárásAdatai` (`NévfoglalásiHatározat`, `Szerződésminta`, `Cégjegyzékszám`, `ÁtalakulásNapja`, `OnlineEljárás`), `Mellékletek`, `ÁfaNyilatkozat` (all 34 points), `JogiKépviselőAdatai` |
| Rovat 1 | `r1:Cégforma` | `CégformaMegnevezés`, derived from `cegforma` |
| Rovat 2 | `r2:Cégnév` | as in the change form |
| Rovat 5 | `r5:CégSzékhelye` | as in the change form |
| Rovat 8 | `r8:AlapítóOkiratKelte` | `OkiratDátuma` |
| Rovat 9 | `r9:CégTevékenységiKöre` | `Alrovat1` (main activity) and further `Alrovat` entries: `TEÁOR25`, `TevékenységiKörMegnevezés`, `Főtevékenység` |
| Rovat 11 | `r11:JegyzettTőke` | `Összeg`, `Pénznem`, `VáltozásIdőpontja` |
| Rovat 13 | `r13:KépviseletreJogosultak` | as in the change form |
| Rovat 45 | `r45:ElektronikusElérhetőség` | `Honlap`, `KözvetlenKözleményAHonlapon`, `ElektronikusKézbesítésiCím`, `E-mail`, `VáltozásIdőpontja` |
| Rovat 1(09) | `r0109:KftTagokAdatai` | as in the change form, plus the spec-only `torzsbetet` |

These are exactly the rovatok the variant schema requires, plus 1(09).
Only `cegforma` `"09"` is accepted: every other company form needs
form-dependent rovatok that are not written.

## Spec format

A complete synthetic example is
[`tests/fixtures/create/cegbejegyzes-minta-kft.json`](../tests/fixtures/create/cegbejegyzes-minta-kft.json):
two natural-person members, both managing directors with individual
representation, 3 000 000 Ft cash capital split evenly, a main and two
further activities, an attorney, an attachment list, and no fee amounts. Its
shape, abbreviated:

```json
{
  "spec_version": 1,
  "form": "cegbejegyzesi_kerelem",
  "cegforma": "09",
  "adatlap": {
    "kerelmezo_adatai": { "nev": "Minta Alapító Kft.",
                          "tagolt_cim": { "irsz": "1011", "hely": "Budapest" } },
    "eljaras_adatai": { "szerzodesminta": "igen" },
    "mellekletek": { "melleklet": [ { "megnevezes": "Társasági szerződés (szerződésminta)" } ] },
    "afa_nyilatkozat": {},
    "jogi_kepviselo_adatai": { "nev": "Dr. Minta Ügyvéd",
      "tagolt_cim": { "hely": "Budapest" }, "e_mail": "ugyved@example.com" }
  },
  "altalanos_adatok": {
    "cegnev": [ { "nev": "Minta Alapító Korlátolt Felelősségű Társaság" } ],
    "ceg_szekhelye": [ { "tagolt_cim": { "irsz": "1011", "hely": "Budapest" } } ],
    "alapito_okirat_kelte": [ { "okirat_datuma": "2026-12-01" } ],
    "ceg_tevekenysegi_kore": {
      "fotevekenyseg": { "teaor25": "6210", "megnevezes": "Számítógépes programozás" },
      "tovabbi_tevekenysegek": [ { "teaor25": "7020", "megnevezes": "Üzletviteli, egyéb vezetői tanácsadás" } ]
    },
    "jegyzett_toke": [ { "osszeg": 3000000, "penznem": "HUF" } ],
    "kepviseletre_jogosultak": [
      { "kepviselet_modja": "önálló",
        "tisztseg": { "vezeto_tisztsegviselo": "ügyvezető" },
        "termeszetes_szemely": { "szemelymutato": { "nev": "…", "anyja_neve": "…" } },
        "jogviszony": { "kezdete": "2026-12-01" } }
    ],
    "elektronikus_elerhetoseg": [ { "elektronikus_kezbesitesi_cim": "info@example.com" } ]
  },
  "cegformatol_fuggo_adatok": {
    "kft_tagok_adatai": [
      { "torzsbetet": 1500000,
        "termeszetes_szemely": { "szemelymutato": { "nev": "…", "anyja_neve": "…" } } }
    ]
  }
}
```

There is no root `cegjegyzekszam`: a company being founded has none. A
resubmission names the earlier number in `eljaras_adatai.cegjegyzekszam`.
`altalanos_adatok` and `cegformatol_fuggo_adatok` are required and every
list in them needs at least one entry. Rovat 1 is never written in the spec;
`cegforma` `"09"` becomes `09 Korlátolt felelősségű társaság`.

Key names follow the change form's rule, with three spec-only names:
`fotevekenyseg` (`Alrovat1`) and `tovabbi_tevekenysegek` (the repeated
`Alrovat`) in rovat 9, where `Főtevékenység` is written as `igen` and `nem`
for them; and `torzsbetet`. ÁFA points are the element names with `-` as
`_`, in lower case (`b-pont-G` → `b_pont_g`), each a string such as `"1"`,
`"G"`, or `"X"`. The meaning of each point is the official form's; the tool
checks only the enumeration.

### Fees

Both `KöltségtérítésÖsszeg` and `IlletékÖsszeg` are optional `xs:integer`
elements. A Kft founding is exempt from the court fee (Itv. 45. § (1a)) and
from the publication charge, so the worked example omits both. Writing `0`
is also schema-valid (see `cegbejegyzes-alternativak.json`). Which of the
two the court's own XML check expects is not established; omit them unless
the attorney's practice says otherwise.

### Contributions

The form has no element for a member's contribution: the split lives in the
deed of foundation. `torzsbetet` (forints, cash) is required on every member
so the spec can be checked, and is never written to the XML.

## Rule checks

All checks of the change form apply to the shared sections. In addition:

| Code | Rule |
| :--- | :--- |
| `not_allowed` | `cegforma` other than `"09"`; a `TEÁOR25` code outside the 651 codes the pinned schema enumerates; an ÁFA point value outside its enumeration; `penznem` other than `HUF` |
| `invalid_format` | `Pénznem` not three capital letters; `Honlap` not an `http` or `https` address of printable ASCII without space, quote, angle bracket, backslash, brace, vertical bar, caret, or backtick; `ElektronikusKézbesítésiCím` not matching `cjemailcim` |
| `below_statutory_minimum` | A `torzsbetet` under 100 000 Ft (Ptk. 3:161. § (1)), or a rovat 11 amount under 3 000 000 Ft (Ptk. 3:161. § (4)) |
| `capital_mismatch` | The contributions do not add up to the rovat 11 amount (Ptk. 3:161. § (4)) |
| `single_entry_expected` | Rovat 11 with more than one entry |

The last three are statutory rules, not schema rules; they are kept here
because a filing that breaks them is rejected anyway. They cover cash
contributions in forints only.

Not checked: that rovat 13 names managing directors who are also members,
that the main activity is among the attorney's intended list, that the seat
and `KérelmezőAdatai` agree, that a Kft gives an `ElektronikusKézbesítésiCím`
(the schema makes it optional), or anything about the deed itself.

## Output

As in the change form. JSON `data.form.variant` is
`cegbejegyzesi_kerelem`, `variant_namespace` is
`…/cegbejegyzesiKerelem-20260101#`, and `sections` lists `adatlap`, `r1`,
`r2`, `r5`, `r8`, `r9`, `r11`, `r13`, `r45`, `r0109`. The human report
starts `created: cegbejegyzesi_kerelem`. `form inspect` recognises the
output as `cegbejegyzesi-kerelem-20260101`.

## Not covered yet

- A legal-person (company) member or managing director in a founding:
  `cegmutato` is parsed and serialised, but the capital and representation
  checks are not reviewed for it.
- In-kind contributions (nem pénzbeli hozzájárulás) and capital in a
  currency other than forints.
- A deed drafted individually rather than on the template, and its extra
  attachments and rovatok (for example rovat 3 short name, 4 foreign name,
  6–7 sites and branches, 14 auditor, 15 supervisory board, 53 balance-sheet
  date).
- The template contract itself, `szerzodes_minta-20250301.xsd`: the
  szerződésminta XML that accompanies the request is not written.
- Every other company form and the name-reservation variant.
- Signing, dossier (e-akta) assembly, fee payment, and submission.

## Ownership

| Path | Role |
| :--- | :--- |
| `crates/opencegeljaras-core/src/form/create/founding/` | Founding spec, builder, TEÁOR'25 list, unit tests |
| `crates/opencegeljaras-cli/tests/form_create.rs` | Golden, report, round-trip, and real-schema tests |
| `tests/fixtures/create/cegbejegyzes-*` | Synthetic specs and golden XML (CC0) |

## Verification

```sh
./scripts/check.sh
cargo run --locked -p opencegeljaras-cli -- form create \
  --spec tests/fixtures/create/cegbejegyzes-minta-kft.json --out /tmp/alapitas.xml --json
opencegeljaras form validate /tmp/alapitas.xml --bundle /path/to/mirror
OPENCEGELJARAS_SCHEMA_BUNDLE=/path/to/mirror \
  cargo test --locked -p opencegeljaras-cli --test form_create -- --ignored
```

## Unresolved questions

- Whether the court's XML check wants omitted or `0` fee amounts for an
  exempt founding.
- Whether founding entries should carry `sorszám` or `AktuálisSorszám`; the
  examples carry none.
- The exact attachment list per Ctv. 1. melléklet for a template Kft is the
  attorney's; the example list is illustrative.
