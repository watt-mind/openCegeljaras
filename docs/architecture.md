# Architecture

## Purpose and crate boundaries

The procedure layer turns a reviewed company-filing case into explicit
documents, schema-bound fields, check results, and receipt evidence. It does
not own general electronic-signature implementation, mailbox infrastructure,
or business-registry scraping.

Start with two crates. `opencegeljaras-core` contains immutable capability and
source metadata today; future work adds profile selection, bounded form
models, and deterministic checks. `opencegeljaras-cli` owns command parsing,
output, and later file/process adapters. Split a forms or authoring crate only
when implementation complexity warrants it. Sibling tools are not build
dependencies at this stage.

## Current CLI contract

| Command | Behavior |
| :--- | :--- |
| `capabilities [--json]` | Reports scaffold status, the implemented document operations, introspection commands |
| `sources [--json]` | Prints bundled reference metadata; no fetching or freshness check |
| `skill [--json]` | Prints the embedded agent instructions |
| `form inspect <PATH> [--json]` | Recognises one local form document's format under fixed limits |
| `form validate <PATH> --bundle DIR [--manifest FILE] [--xmllint EXE] [--show-values] [--json]` | Checks XSD conformance against a verified local bundle through an external `xmllint` |
| `form fields <PATH> [--show-values] [--json]` | Lists one recognised form's fields as stable positional paths |
| `form diff OLD NEW [--show-values] [--json]` | Compares two recognised forms field by field |
| `dossier inspect <PATH> [--show-values] [--json]` | Reports what one local 2026 e-dossier says about itself and about the form it carries |
| `dossier preflight <PATH> [--bundle DIR] [--manifest FILE] [--xmllint EXE] [--show-values] [--json]` | Turns that report into deterministic findings and, with a verified bundle, one XSD result for the outer dossier |
| `schemas list [--json \| --urls]` | Prints the pinned schema manifest compiled into the binary; fetches nothing |
| `schemas verify --bundle DIR [--manifest FILE] [--json]` | Digest-checks a local schema mirror and audits the form graph's imports |
| `--help`, `--version` | Prints CLI usage or package version |

Successful JSON output is one object with `schema_version: 1`, `ok: true`,
`command`, command-specific `data`, `verified: false`, and `submitted: false`.
The capability schema's `operations` contains implemented document/workflow
operations only; its `introspection_commands` lists bootstrap commands.
`ok` describes command execution, not a dossier, a filing, or legal compliance.
`ok` is true only on exit 0; it never describes validity, filing, or legal
compliance.

Exit 0 denotes success (including help/version); exit 1 denotes a refused
document or bundle input; exit 2 denotes usage errors; exit 3 denotes
output/internal failure. Exit 4 denotes a performed check that failed; exit 5
denotes a required check that could not be performed. A performed check that
failed is a well-formed document that is not a recognised form, a bundle that
does not match its manifest, or a recognised form that does not conform to the
pinned schema graph.
Exit 1, exit 4, exit 5, and a `--json` usage error on exit 2 use an error
envelope, additive within schema version 1: `schema_version`, `ok: false`,
`command`, `error` with a fixed `code` and `message`, `data` holding the facts
established before the failure, `verified`, and `submitted`. On exit 4
`error.code` equals `data.form.status` when the document is not a recognised
form or, for `form diff`, names the unrecognised side, and is `nonconformant`
when a recognised form failed a check that was performed. On a `--json` usage
error `error.code` is `usage.arguments`, shared by every command because no
command was selected. Whenever the
exit code is not 0, exactly one fixed stderr line names the code and the exit
code — except a `--json` usage error, which reports on stdout and leaves
stderr empty — and it never contains the path, document bytes, a name, a
namespace, a declared encoding label, or a parser position. The
[form inspection contract](form-inspection.md) fixes the codes and messages.
`schemas verify` uses the same envelope with these fixed codes and messages:

| Code | Exit | Message |
| :--- | :--- | :--- |
| `bundle_unreadable` | 1 | the bundle directory could not be read |
| `manifest_unreadable` | 1 | the manifest could not be read as a regular file |
| `manifest_invalid` | 1 | the manifest does not satisfy the pinned schema rules |
| `bundle_unverified` | 4 | the bundle does not match the pinned manifest |

Verifying a bundle is a digest comparison plus an import audit of the form
closure. It is not a redistribution licence, not XSD validation, and not
acceptance: `checks.xsd_conformance` stays `not_performed`. The bundle
directory never appears in any output, and bundle-derived strings follow the
`form inspect` escaping rule and 128-scalar cut.
The [schema conformance contract](schema-conformance.md) fixes the manifest
rules, the resource statuses, and both output shapes.

`form validate` reuses that verification and adds these fixed codes and
messages:

| Code | Exit | Message |
| :--- | :--- | :--- |
| `nonconformant` | 4 | the form does not conform to the pinned schema graph |
| `bundle_unverified` | 5 | the schema bundle's form closure does not match the pinned manifest |
| `validator_unavailable` | 5 | no supported xmllint validator could be run |
| `validator_failed` | 5 | the validator did not produce a conformance result |

It also returns `form inspect`'s own exit 1 codes unchanged, and `schemas
verify`'s `bundle_unreadable`, `manifest_unreadable`, and `manifest_invalid`
at exit 1, with `command` reported as `form validate`.

XSD conformance is delegated to a caller-installed `xmllint` through an
explicit process adapter in the CLI crate, so the core keeps no C dependency
and no `unsafe`. The adapter accepts libxml2 2.9.14 up to but excluding 2.13,
because later releases changed the diagnostic formats it parses. It writes the
bytes the inspect boundary accepted into a private temporary directory, spawns
one child there with a cleared environment plus `PATH` (and `SystemRoot`,
`SYSTEMROOT`, `TEMP`, `TMP`, and `PATHEXT` on Windows), passes exactly
`--nonet --noout --schema ROOT document.xml`, discards stdout, and drains
stderr under a 1 MiB cap with a reader bounded by the same deadline as the
child. `--nonet` only makes libxml2 warn when it skips an absolute location and
it can still exit 0, so any stderr line reporting a network entity, a failed
external entity, or a schema parser warning is `validator_failed` whatever the
exit code. Document values in findings are replaced by `'…'` unless the
operator passes `--show-values`; a quoted span survives only where libxml2
never prints a value, and a span that could be either is refused by replacing
the whole message. A conforming result is not the technical conditions, not a
signature check, and not acceptance.

`form fields` and `form diff` run that same boundary first and return its
exit 1 and exit 4 outcomes unchanged except for the reported `command`. Field
paths are the element local names from the variant root down, with a 1-based
positional index on every component that has a same-named sibling and
attributes as `@name`; they follow the `form inspect` escaping rule, are cut at
128 scalars per component and 1024 scalars per path, and at most 10 000 fields
are listed. Values are cut at 4096 scalars, are reported only with
`--show-values`, and never reach standard error; `value_length` is structure
and is always reported. `form diff` reads OLD first, never opens NEW when OLD
fails, compares the two listings on their untruncated paths, and exits 0
whenever both sides are recognised, identical or not: the difference is in
`data.identical`, not in the exit code. It adds these fixed codes and messages:

| Code | Exit | Message |
| :--- | :--- | :--- |
| `old_not_recognized` | 4 | the OLD document is not a recognised form |
| `new_not_recognized` | 4 | the NEW document is not a recognised form |

On those exits the failing side's key (`data.old` or `data.new`) holds its
four inspect fact fields (`input`, `root`, `form`, `structure`); `checks`
and `notice` stay at the top level of `data`.

The [form fields and diff contract](form-fields.md) fixes the path model, both
output shapes, and the caps. Listing or comparing fields is neither
validation, verification, nor acceptance.

`dossier inspect` and `dossier preflight` read one 2026 company-court e-dossier
through the same bounded entry point under a second `Limits` profile: input and
one text node up to 64 MiB, 1 000 000 elements, four times that in parser nodes,
depth 128, 64 attributes and 256 namespace declarations per element. Both
profiles are constants in the core with a unit test asserting each field.
Recognition takes the root element `Dossier`; structural lookups take the first
`DossierProfile` and the first `Documents` child in the dossier's own namespace,
and a `ds:Object` belongs to the `Document` that contains it by containment
only — `OBJREF`, `Id`, `SIGREF`, and `SIGREFLIST` are never resolved, and
`Location` and `AckEmail` are never followed or contacted. The 194 document-role
patterns of the schema are compiled once as fully anchored regular expressions
under a 1 MiB compiled-program limit; a matched `role` is the pattern's own
fixed text, never the declared title. Only a document whose chain is exactly
`base64` and whose declared media type is XML has its payload decoded, into
memory, at most 16 MiB, and inspected by `form inspect`; zip and encrypt
transforms are never applied and a nested dossier is flagged, never opened.
Reading a receipt dossier never acknowledges service.

`dossier preflight` evaluates eleven findings, each `{ code, status, source,
detail }` where `detail` is fixed by the code and the status and is never a
document value. With `--bundle` it verifies the bundle with the package 3 rules,
requires `dossier_closure_verified` — every resource reachable from the
manifest's second root, digest-verified; the dossier closure's two DOCTYPE
resources are digest-only by contract — and runs the same xmllint adapter with
`ROOT` set to that root and the dossier bytes as `document.xml`, so the
temporary copy is up to 64 MiB for a dossier. A manifest that pins no second
root is `manifest_invalid`. `schemas verify` gains `dossier_closure_verified` in
both of its output forms, additively. Both commands add these fixed codes and
messages:

| Code | Exit | Message |
| :--- | :--- | :--- |
| `input_too_large` | 1 | the input exceeds the 64 MiB limit |
| `unsupported_version` | 4 | the dossier namespace version is not supported |
| `unrecognized_root` | 4 | the root element is not a company dossier |
| `preflight_failed` | 4 | at least one preflight finding failed |
| `bundle_unverified` | 5 | the schema bundle's dossier closure does not match the pinned manifest |
| `payload_exceeds_validator_limit` | 5 | a text node exceeds the validator's 10 000 000-byte limit |
| `validator_unavailable` | 5 | no supported xmllint validator could be run |
| `validator_failed` | 5 | the validator did not produce a conformance result |

`dossier preflight` also returns `form inspect`'s exit 1 codes and `schemas
verify`'s `bundle_unreadable`, `manifest_unreadable`, and `manifest_invalid` at
exit 1. An unperformed XSD check is reported at exit 5 even when a deterministic
finding also failed, so that the operator learns the conformance question was
never answered rather than believing it was; `preflight.status` still reports
`failed` in that case. `preflight.status` is `passed` when every finding passed
or did not apply and the XSD check was performed, `failed` when any finding
failed, `incomplete` when nothing failed but something was not performed, and
`not_applicable` for a receipt. A `passed` status means those findings passed
and the outer XML conforms, and nothing more.

Each finding's `detail` is one of these fixed strings:

| Code | Status | Detail |
| :--- | :--- | :--- |
| `procedure_title` | `passed` | the procedure title is one of the six enumerated titles |
| `procedure_title` | `failed` | the procedure title is not one of the six enumerated titles |
| `dossier_category` | `passed` | the dossier category is a filing category |
| `dossier_category` | `failed` | the dossier category is not a filing category |
| `documents_id` | `passed` | the documents container carries the fixed identifier |
| `documents_id` | `failed` | the documents container does not carry the fixed identifier |
| `form_document_present` | `passed` | exactly one document carries the application-form role |
| `form_document_present` | `failed` | the application-form role is carried by no document or by several |
| `form_document_present` | `not_performed` | the document list was cut at the document limit |
| `form_recognized` | `passed` | the form document is a recognised 2026 company form |
| `form_recognized` | `failed` | the form document is not a recognised 2026 company form |
| `form_recognized` | `not_performed` | no inspected form payload was available |
| `form_matches_procedure` | `passed` | the form variant is the one the procedure title requires |
| `form_matches_procedure` | `failed` | the form variant is not the one the procedure title requires |
| `form_matches_procedure` | `not_applicable` | the procedure title requires no particular form variant |
| `form_matches_procedure` | `not_performed` | no recognised form was available to compare |
| `document_roles_known` | `passed` | every listed document title matches a schema role pattern |
| `document_roles_known` | `failed` | a listed document title matches no schema role pattern |
| `document_roles_known` | `not_performed` | the document list was cut at the document limit |
| `transforms_supported` | `passed` | every transform chain is one the specification defines |
| `transforms_supported` | `failed` | a transform chain is not one the specification defines |
| `transforms_supported` | `not_performed` | the document list was cut at the document limit |
| `signature_present` | `passed` | at least one signature element is present; validity was not assessed |
| `signature_present` | `failed` | no signature element is present |
| `timestamp_present` | `passed` | at least one timestamp element is present; validity was not assessed |
| `timestamp_present` | `failed` | no timestamp element is present |
| `xsd_conformance` | `passed` | the dossier conforms to the pinned 2026 dossier graph |
| `xsd_conformance` | `failed` | the dossier does not conform to the pinned 2026 dossier graph |
| `xsd_conformance` | `not_performed` | `no schema bundle was given`, or the exit-5 code that stopped the check |
| any filing rule | `not_applicable` | the dossier is a receipt |

The [dossier preflight contract](dossier-preflight.md) fixes the recognition
rules, the payload precedence, both output shapes, and the caps.

A usage error is any rejected command line: an unknown command, a missing or
extra argument, or conflicting options such as `schemas list --urls --json`.
Since 2026-09-10 it answers in the caller's requested form, as the reviewed
sibling CLI does. When the raw arguments contain the exact option `--json`
before any `--` terminator, the rejection is one newline-terminated envelope on
stdout with nothing on stderr, exit 2: `ok: false`, `command: "usage"`,
`error.code` `usage.arguments`, `error.message` `Unsupported invocation. Run
opencegeljaras --help.`, and `data: null`. `--json` is detected by scanning the
raw arguments, because the parse itself has already failed; after `--` it is a
value, not an option, and does not select JSON. Without it the rejection stays
the fixed stderr line `opencegeljaras: invalid command line; run
opencegeljaras --help (exit 2)` with empty stdout. Neither form echoes a
rejected argument, and a failed write of the envelope is the usual exit 3.
`--help`, `-h`, `--version`, and `-V` stay plain text on stdout with exit 0
even alongside `--json`; the `help` subcommand is disabled, so `help` is a
usage error like any other unknown command. Proposed document
commands are rejected as unknown commands. Do not add permissive stubs.

| Code | Exit | Message |
| :--- | :--- | :--- |
| `usage.arguments` | 2 | Unsupported invocation. Run opencegeljaras --help. |

Additive JSON fields can retain schema version 1; removing, renaming, retyping,
or changing a field's meaning requires an explicit compatibility decision.
Consumers should ignore unknown fields and reject unknown schema versions.

## Proposed domain model

The following is a design, not an implemented API. A `ProcedureProfile` binds
procedure kind, effective period, outer dossier schema, form schema, dependency
bundle digest, attachment rules, and separately evidenced delivery channels.
The form's namespace is evidence of format, not proof that that format is
currently accepted. Schema acquisition must be an explicit maintainer action.

A `Finding` has a stable code, check identifier, location, severity,
provenance, and `passed`, `failed`, `not_performed`, or `not_applicable` status.
No complete/acceptable verdict is permitted while a required check is
unperformed. Remote identity, registry, and authority decisions must stay
outside purely local check claims. Human review findings remain distinct from
mechanical schema failures.

A `ReceiptEvent` preserves original evidence and separately represents the
authority's asserted outcome, authentication status, correlation confidence,
and timestamp provenance. Outbound preparation, transport handoff, receipt,
technical rejection, forwarding, court decision, and acknowledgment of service
are different events. Their order can be incomplete or ambiguous. Do not
compute legal deadlines from an email Date header.

## Proposed composition

```text
Reviewed case data + existing documents
                 |
       openCegeljaras forms / preflight
                 |
       openSzigno ES3 writer / signer / verifier
       or a separately supported container adapter
                 |
       Explicit channel handoff, separately authorized
                 |
       Original receipts -> verifier -> receipt interpretation
                 |
       Correspondence archive / attorney review
```

Integration must pin tool versions, validate JSON contract versions, keep
argv free of secrets, and preserve original signed bytes. The authoring API
must demonstrate support for domain metadata and form placement; the ability
to create a generic ES3 does not establish that support. Unsupported containers
remain unsupported rather than being renamed or silently converted.

## Resource and trust boundaries

Before accepting input, implement limits for bytes, XML depth, node/text counts,
per-element attribute and namespace-declaration counts, archive entry count,
expanded size, and compression ratio. A cap that only the parser would enforce
is not enough when the parser's own handling of that construct is quadratic:
`form inspect` caps both attributes and namespace declarations per element in
its pre-parse scan for that reason, and re-checks them on the parsed tree.
One shared entry point, "parse bytes under `Limits` into a bounded tree",
serves both the form classifier and the schema import audit, so both refuse the
same encodings, declarations, and limits under one default `Limits`. The
per-element namespace-declaration cap is 256, not 64, because the official
variant schemas declare 82 and 85 prefixes on their root element and generated
forms may do the same; the per-element attribute cap stays 64.
Reject DTD/entity expansion and resolve XSD imports only from an audited local
bundle. Preserve
original encoding and bytes where signatures depend on them. External XSLT
and HTML content must not execute during inspection.

The bounded parse runs on a dedicated thread with a 16 MiB stack because
the XML tokenizer recurses once per nesting level and the main thread's
stack is 1 MiB on Windows; the documented depth limit therefore holds on
every platform and in debug builds. A scoped worker thread joined before
the call returns is a computational resource, not the process spawning the
core boundary forbids.

No ambient network or clock belongs in the core. Future checks needing a date
or external evidence receive those explicitly. Do not write cryptography or
assume that a signature timestamp alone proves qualified status. No local
report is an authority receipt or a determination of legal effect.
