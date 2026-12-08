---
name: opencegeljaras
description: Discover the capabilities and reference sources of the openCegeljaras development scaffold for Hungarian electronic company-court filings, recognise the format of a local company-form XML file, list its fields as stable paths or compare two forms field by field, write a change-registration or Kft founding form XML from a JSON spec, check a local mirror of the pinned official schemas against its digests, and check one form's XSD conformance against that verified mirror.
---

# openCegeljaras

Run `opencegeljaras capabilities --json` before choosing an operation.
The current stage is `scaffold`. The document operations are `form inspect`,
`form validate`, `form fields`, `form diff`, `form create`, `schemas list`,
and `schemas verify`; `capabilities`, `sources`, `skill`, help, and version
describe the tool itself.

## Inspecting a form

Run `opencegeljaras form inspect <PATH> --json` on a file you are allowed to
read. It reports the encoding, the wrapper and variant it recognises, and
structural counts for one local XML file. It never opens a network connection
and never resolves anything the document names.

Exit 0 means the file is a well-formed 2026 company form of a known variant.
That is format recognition only. Exit 0 never means the form is valid,
verified, complete, correct, accepted, or filed. XSD validation, cryptographic
verification, submission, and authority acceptance are **not performed** by
this tool, and `checks` reports each of them as `not_performed`.

Exit 4 means the file is well-formed XML but is not a supported 2026 form:
an unknown variant, an unsupported wrapper version, or an unrelated root.
Report it as "not a supported 2026 form", never as invalid or rejected by an
authority. Exit 1 means the input was refused before recognition (unreadable,
too large, an unsupported or invalid encoding, a prohibited DTD, a resource
limit, or malformed XML). Exit 2 is a usage error and exit 3 an output
failure. Diagnostics are fixed lines; do not add the path or file content to
them when relaying a failure.

Branch on the exit status first, then on `ok`, then on `error.code`; never on
the wording of a message. Exit 2 with `error.code` `usage.arguments` means the
invocation itself was wrong — an unknown command, a missing or extra argument,
or conflicting options — not that the document or bundle was bad: fix the
command line and run `opencegeljaras --help`. That envelope appears on stdout
only when `--json` is in the arguments before any `--` terminator; otherwise
exit 2 is one fixed stderr line and stdout is empty.

## Listing and comparing fields

Run `opencegeljaras form fields <PATH> --json` on a recognised form to list
its fields as paths, and `opencegeljaras form diff OLD NEW --json` to compare
two of them field by field. Both run the `form inspect` boundary first, so
exit 1 and exit 4 mean there what they mean for `form inspect`; `form diff`
reads OLD first, never opens NEW when OLD fails, and reports `error.code`
`old_not_recognized` or `new_not_recognized` at exit 4 with `data.side` naming
the side. Exit 0 from `form diff` means both documents are recognised, whether
or not they differ: read `data.identical`, never the exit code, to learn
whether anything changed.

A path is the element local names from the variant root down, joined with
`/`, with attributes as `@name`. **Paths are positional**: every element that
has a same-named sibling carries a 1-based index, so inserting or removing one
entry renumbers the others. A single such edit therefore surfaces as several
`changed` entries plus one `added` or `removed` entry; say so rather than
reporting that many fields were edited. `field_count` is the number of listed
fields, and `fields_truncated` marks a listing that stopped at the 10 000-field
cap: entries near the cap may then be artefacts of it, and `identical` is
false whatever else matched.

Field values are personal and company data. They are hidden by default, and
`values_redacted` is `true`; `value_length` still shows whether a field is
empty or filled. Pass `--show-values` **only** when the operator asked to see
or compare values, and say that the output then contains personal and company
data. Values never reach standard error.

Listing or comparing fields is neither validation, verification, nor
acceptance. It says nothing about whether a form is schema-valid, signed,
complete, correct, currently accepted, or filed.

## Creating a change-registration form

Run `opencegeljaras form create --spec SPEC.json --out FILE --json` to write
one 2026 change-registration form from a spec the operator or attorney
reviewed. The spec format is in `docs/form-create.md` of the repository and
`tests/fixtures/create/valtozas-minta-kft.json` is a complete synthetic
example; keys are the XSD element names without accents in snake case, and
unknown keys are refused. Only the Adatlap and rovat 2, 5, 13, and 1(09) are
supported; do not invent keys for other rovatok. Without `--out` the XML goes
to stdout and `--json` is a usage error. `--out` never replaces an existing
file: exit 1 `output_exists` means pick a new name, never delete the old file
unasked.

Exit 4 `spec_nonconformant` means some values break the pinned schema's
rules; `data.findings` lists each as a JSON Pointer into the spec with a fixed
code, and nothing was written. Fix those spec values with the operator; do not
guess legal content such as rovat entries, sequence numbers, or fees. Exit 1
`spec_invalid` means the JSON shape is wrong: `data.reason` names an unknown
or missing key when it can, and `data.location` the line and column.

Exit 0 means the XML was serialised and its values passed the spec rules.
That is **not** XSD validation, **not** signing, and **not** filing:
`checks.xsd_conformance` is `not_performed`. Next steps are `form validate`
against a verified bundle, review with the attorney (for example `form fields
--show-values` when they ask to see values), and the authority's own XML check
before signing. The spec and the output contain personal and company data.

## Creating a Kft founding form

The same command writes a registration request when the spec says
`"form": "cegbejegyzesi_kerelem"`; `docs/form-create-founding.md` has the
format and `tests/fixtures/create/cegbejegyzes-minta-kft.json` an example.
Only `cegforma` `"09"` (Kft.) is accepted. Every member needs a cash
`torzsbetet` in forints; they must add up to the single rovat 11 amount, at
least 100 000 Ft each and 3 000 000 Ft in total, or exit 4 reports
`below_statutory_minimum` or `capital_mismatch`. Do not choose ÁFA points,
TEÁOR codes, fee amounts, or attachments for the attorney. The
template-contract XML, legal-person members, and in-kind contributions are
not supported.

## Reading a court receipt

`opencegeljaras receipt inspect RECEIPT.et3 --json [--dossier SUBMITTED.es3]`
reads a company-court digital receipt (`.et3`). Needs `openszigno` (with
signature-attached document extraction) and `pdftotext` on `PATH`, or
`--openszigno` / `--pdftotext`. Read `data.check_result.outcome`
(`accepted`, `rejected`, `unknown`), `data.acknowledgement.filing_id`,
`data.check_result.errors[].lines`, and `data.checks`. Exit 0: accepted, no
`Hiba,` lines. Exit 4 `filing_rejected`: the filing is deemed not submitted
and deadlines keep running; tell the lawyer at once and quote the error
lines. Exit 5: a tool is missing; the receipt was not judged. The receipt's
signature is not verified here; run `openszigno verify` for that. Never
acknowledge service or open the receipt in the portal on the user's behalf.

## Checking a schema bundle

Run `opencegeljaras schemas list --json` to see the pinned schema manifest
compiled into the binary. It fetches nothing. `schemas list --urls` prints the
pinned URLs, one per line, so that an operator can mirror them with their own
tool into a directory laid out as `<host>/<path>`. Never present that list as
permission to redistribute the schemas, and do not download them on the
operator's behalf unless they asked.

Run `opencegeljaras schemas verify --bundle DIR --json` on a mirror the
operator already has. It compares each pinned resource's bytes against the
recorded SHA-256 digest and checks that every `xs:import` and `xs:include` in
the form graph resolves to a pinned URL. It reads only the files the manifest
names, opens no network connection, and writes nothing. Symlinks inside the
bundle directory are followed, so never run it with elevated privileges over a
directory the operator does not control.

Exit 0 means every pinned resource matched and the form graph's imports
audited. That is a digest and import audit of the operator's own copy. It is
**not** a redistribution licence, **not** XSD validation, and **not**
acceptance: `checks.xsd_conformance` is `not_performed`, and no form has been
validated against anything. Exit 4 means the mirror does not match the
manifest; read `data.problems` for the pinned URLs and their status
(`missing`, `mismatch`, `oversize`, `unparseable`, `unpinned_import`) and
report it as "the local mirror does not match the pinned digests", never as a
schema being wrong or an authority rejecting anything. Exit 1 means the bundle
directory or the manifest could not be read or is invalid. Read
`data.checks`, not the exit code alone. `--manifest FILE` replaces the pinned
manifest with an unpinned one; say so whenever a result was produced that way,
because the notice then ends with "unpinned manifest".

## Checking XSD conformance

Verify the bundle before you validate anything against it. Then run
`opencegeljaras form validate <PATH> --bundle DIR --json`. It inspects the
file, re-verifies the bundle itself, and runs one `xmllint` from libxml2
2.9.13 up to but excluding 2.13, which the operator installed (the macOS
system `/usr/bin/xmllint` qualifies; Homebrew's libxml2 does not): `--xmllint EXE`
names it, otherwise the first one on `PATH` is used. The accepted bytes are
copied into a private temporary directory, the child is spawned there with a
cleared environment and a fixed argument list, and nothing the document names
is ever resolved.

For a second opinion from the Java side, add `--engine jdk`: the JDK's own
XSD validator runs through an embedded helper, with `--java EXE` or the
`java` on `PATH` (JDK 11+), against the verified `--bundle` or, with
`--official-jar FILE`, the official
`cegnyomtatvany-20260101-java9-1.0.34.jar` whose SHA-256 is pinned. Its
findings carry `line`, `column`, `key`, and `message`. Never download the
jar yourself unless the operator asked; never pass `--show-values` unasked.

Read `data.checks.xsd_conformance`, not the exit code alone. Exit 0 with
`passed` means the form conforms to the pinned 2026 graph as the named libxml2
version interprets it. That is **not** the technical conditions, **not** a
signature check, and **not** acceptance: never call a conforming form valid,
accepted, or filed. Exit 4 means a check was performed and failed: either the
file is not a supported 2026 form, or `error.code` is `nonconformant` and
`data.findings` lists `line`, `element`, and `message` for each violation,
or `error.code` is `schema_location_missing` or `schema_location_mismatch`:
the form conforms, but its root does not carry the official
`xsi:schemaLocation` pair, and the court's portal rejects such a form
(`data.checks.schema_location` is `failed`). Tell the operator to add the
value the message names; never call such a form ready to file.
Exit 5 means a required check could not be performed at all — `bundle_unverified`,
`validator_unavailable`, or `validator_failed` — and `xsd_conformance` stays
`not_performed`; report it as "not checked", never as the form being wrong.

A message whose values cannot be removed unambiguously is reported as the
fixed text `message redacted`. Findings otherwise have every document value
replaced by `'…'`, and `values_redacted` is `true`. Never pass
`--show-values` unless the operator asked for the values: it keeps them and
can expose personal data. `unparsed_lines` counts validator
output that did not match the expected format; that text is never echoed.

Use `opencegeljaras sources --json` for a bundled, dated reference catalog.
This prints metadata without fetching sites or establishing current rules.
Consult the repository research and roadmap for proposed future commands;
do not call them as though they exist.

`ok: true` means the command ran; it is true only on exit 0 and never
describes validity, filing, or legal compliance. `verified: false` and
`submitted: false` mean no signature was verified and no case was submitted.
Never report a filing as valid, accepted, delivered, or legally sufficient
from this tool's output.

Company registration, legality supervision, e-Papír correspondence, and KRX
packaging are different concerns. Do not substitute one channel for another.
Future form/schema checks cannot replace registry checks or attorney review.

Do not read private fixtures or expose client identities, dossier contents,
signing material, or credentials. Read-only receipt inspection must never
acknowledge service. Any future signing, submission, payment, or service
acknowledgment requires an explicit, separately supported operation.
