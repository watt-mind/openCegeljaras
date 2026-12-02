# Synthetic form-create fixtures

Each `*.json` file is a hand-written `form create` spec and the `*.xml` file
of the same name is its golden output, compared byte for byte by the tests.
The data is placeholder only: `Minta Kft.`, the registry number
`0109999999`, `example.com` addresses, and all-zero or all-nine identifiers.
No real company, person, case, or filing appears here, and nothing is derived
from a client dossier or from ignored private material.

| Spec | Covers |
| :--- | :--- |
| `valtozas-minta-kft.json` | The worked example: Adatlap with fees, procedure flags, attachments, and attorney; rovat 2, 5 (one entry deleted, one added), 13, and 1(09) with a natural-person and a company member |
| `valtozas-alternativak.json` | Every remaining choice alternative: the three `Tisztség` forms, foreign tax identifier, both residences, `Cégmutató` with an EUID, all eight procedure flags, the `sorszám` attribute, false booleans, and values that need XML escaping |
| `valtozas-minimal.json` | The smallest accepted spec: a required-only Adatlap |
| `cegbejegyzes-minta-kft.json` | A Kft founding on the contract template: two natural-person members and managing directors with individual representation, 3 000 000 Ft cash split evenly, main and further activities, attachments, attorney, no fee amounts |
| `cegbejegyzes-alternativak.json` | The founding alternatives: joint representation with a fixed term, zero fees, every procedure field, ÁFA points, website and e-mail, an uneven split at the 100 000 Ft minimum, a voting-right note, and values that need XML escaping |

On **2026-12-01**, against a mirror of the pinned bundle that `schemas verify`
reported fully verified, `xmllint --nonet --noout --schema
cegnyomtatvany-20260101.xsd` (libxml2 2.9.13) accepted all three
change-registration golden XML files and both founding golden files. On
**2026-12-02** the same check accepted them again after the official
stylesheet instruction and the producer comment were added. That is
recorded evidence that an ignored test can re-run with
`OPENCEGELJARAS_SCHEMA_BUNDLE`; it is not the technical conditions, not a
signature check, and not acceptance by any authority.

Like the rest of `tests/fixtures`, these files are released under
[CC0](../LICENSE).
