# Receipt inspection

`receipt inspect RECEIPT.et3` reads one company-court digital receipt
(*digitális tértivevény*) and reports what it states: whether the filing was
accepted and forwarded to the court or rejected, the filing id, when it was
received, who it was addressed to, which court it went to, and every
`Hiba,` line of the automatic check. It is read-only. It verifies no
signature, sends nothing, and never acknowledges service.

## The receipt

A receipt is an e-Szignó dossier with two documents:

1. an acknowledgement (`es:Acknowledge`) with `CreationDate` (UTC),
   `SourceLocation` (its last path segment is the filing id), and
   `FileDigest`, the SHA-256 of the submitted dossier;
2. a PDF, *Informatikai vizsgálat eredménye*, attached to the receipt's
   signature (`es:SignatureProfile/es:Comment`), not listed among the
   dossier's own documents.

## Tools

The container is opened by `openszigno extract`; this command copies no
container or signature code. The PDF's text is laid out by `pdftotext
-layout -enc UTF-8` (poppler). Both are located with `--openszigno EXE` and
`--pdftotext EXE`, or as the first on `PATH`, and run through the same
hardened adapter as `form validate`'s xmllint: a private temporary
directory, a cleared environment (only `PATH` kept), a fixed argument list,
and a 60 second timeout. An openszigno that does not extract documents
attached to a signature (0.9.0 and earlier) yields the acknowledgement only,
and the command stops with `check_result_missing`.

## Output

`--json` prints one envelope (`schema_version` 1, `verified: false`,
`submitted: false`). `data` holds:

- `receipt.bytes`;
- `acknowledgement`: `creation_date`, `source_location`, `filing_id`,
  `file_digest.algorithm`, `file_digest.value`;
- `check_result`: `outcome` (`accepted`, `rejected`, `unknown`),
  `received_at_local` (`YYYY-MM-DDTHH:MM:SS`, `time_zone`
  `Europe/Budapest`), `filing_id`, `subject`, `addressee` (`name`,
  `chamber_id`, `email`), `court`, `errors` (each `check` and `lines`,
  duplicates removed), `errors_truncated`;
- `dossier`: `bytes` and `sha256_base64` of `--dossier ES3`, when given;
- `tools`: each tool's name and exit code;
- `checks`: `outcome`, `error_lines` (`none`, `present`),
  `filing_id_consistent` and `dossier_digest` (`passed`, `failed`,
  `not_performed`), and `signature`, always `not_performed`.

Fields the receipt does not state are `null`. A rejected receipt names no
lawyer and no court; only the e-mail address is reported.

Without `--json` the same facts are printed one per line; characters other
than letters, digits, and printable ASCII are escaped as `\uXXXX`.

## Exit codes

| Exit | Code | Meaning |
| --- | --- | --- |
| 0 | | accepted, no `Hiba,` lines, ids consistent, digest matched or not asked |
| 1 | `input_unreadable`, `input_too_large`, `dossier_unreadable` | an input could not be read |
| 4 | `filing_rejected` | not forwarded; the filing is deemed not submitted |
| 4 | `outcome_unknown` | neither outcome in the known wording |
| 4 | `receipt_errors` | `Hiba,` lines in an otherwise accepted receipt |
| 4 | `filing_id_mismatch` | the result text and the acknowledgement disagree |
| 4 | `dossier_digest_mismatch` | `--dossier` is not the dossier receipted |
| 4 | `receipt_unreadable`, `not_a_receipt` | not a receipt this command reads |
| 5 | `tool_unavailable`, `tool_failed` | a tool could not be run or failed |
| 5 | `check_result_missing` | the result PDF was not extracted |
| 5 | `dossier_digest_unsupported` | the digest is not SHA-256 |

A failure also writes one diagnostic line to standard error.

## Limits

The receipt is at most 64 MiB, the dossier 1 GiB, the acknowledgement
64 KiB, the result text 8 MiB; at most 32 distinct error blocks of 16 lines
each are kept. The wording matched is the court portal's as of December
2026. The outcome is what the receipt's text says; its authenticity is a
separate question for `openszigno verify`.
