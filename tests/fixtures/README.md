# Fixture policy

Fixtures must be synthetic and constructed independently from public
specifications. Never derive fixtures from client dossiers or ignored private
material.

`receipt/` holds synthetic court-receipt material for `receipt inspect`: an
acknowledgement, the laid-out text of an accepted and a rejected result,
and the submitted dossier whose SHA-256 the acknowledgement carries. Only the
portal's fixed standard wording is kept, since the command matches it; every
name, chamber id, address, company, date, and filing id is invented.
`receipt/bin/` holds shell stand-ins for `openszigno` and `pdftotext` that
split a text bundle instead of opening a real container or PDF.

Synthetic fixtures contributed here are released under [CC0](LICENSE).
Official XSDs, stylesheets, and vendor examples are third-party materials;
the fixture license does not apply to them. Redistribution requires a
documented review of their actual terms.
