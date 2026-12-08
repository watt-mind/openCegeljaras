# Synthetic form fixtures

These files are hand-constructed from the public element and namespace names
of the company-form schemas, as recorded in the
[form inspection contract](../../../docs/form-inspection.md). They contain
placeholder text only: no real company, person, case number, or filing appears
in them, and none of them is derived from a client dossier or from any ignored
private material.

Most of them are **not** asserted to be XSD-valid: they exercise format
recognition, encoding handling, resource limits, and rejection paths. The two
name-reservation fixtures below are the exception. On **2026-09-10**, against a
digest-verified mirror of the pinned schema bundle, `xmllint` from libxml2
2.9.14 and the independent Python `xmlschema` 4.3.2 agreed that
`nevfoglalasi-conforming.xml` conforms to the 2026 form graph and that
`nevfoglalasi-bad-registry-number.xml` violates the `cegjegyzekszam` pattern.
On **2026-12-08** the conforming fixture gained the root
`xsi:schemaLocation` the court's portal requires; an XSI attribute does not
change XSD conformance. `nevfoglalasi-no-schema-location.xml` is the same form
without it: XSD-conforming, but `form validate` fails it with
`schema_location_missing`, because the portal rejected exactly such a form on
2026-12-08.
That is recorded evidence, not something the test suite re-establishes on every
run, and it is not the technical conditions, not a signature check, and not
acceptance by any authority. Nothing here establishes signature validity,
filing, or acceptance.

`fields-repeated-siblings.xml` carries the placeholder value
`SENTINEL-VALUE-7731`, which the tests use to prove that a field value reaches
standard output only with `--show-values` and standard error never.

Like the rest of `tests/fixtures`, they are released under [CC0](../LICENSE).

Oversized, over-deep, over-wide, and long-text inputs, a missing file, a
directory, and an oversized declaration are generated inside the tests rather
than stored here.

| Fixture | Purpose |
| :--- | :--- |
| `fields-repeated-siblings.xml` | Name reservation exercising the field walk: three `Névfoglalás` entries, root and indexed-element attributes, two same-local-name attributes in different namespaces, same-named siblings in different namespaces, empty, whitespace-only, CDATA and comment-split leaves, a mixed element, an XSI attribute, and a comment |
| `fields-repeated-siblings-edited.xml` | The same with the first `Névfoglalás` removed, one value changed, and one attribute added |
| `fields-other-variant.xml` | A registration variant sharing the first paths, for `same_variant: false` with a non-empty `unchanged` |
| `nevfoglalasi-conforming.xml` | Name-reservation instance recorded as XSD-conforming on 2026-09-10 |
| `nevfoglalasi-bad-registry-number.xml` | The same with a registry number violating the `cegjegyzekszam` pattern |
| `cegbejegyzesi-minimal-utf8.xml` | Recognised registration variant, declaration, no BOM |
| `valtozasbejegyzesi-stylesheet-bom.xml` | Change variant with BOM and `xml-stylesheet` PI |
| `nevfoglalasi-iso-8859-2.xml` | Name-reservation variant in ISO-8859-2 bytes |
| `nevfoglalasi-no-declaration.xml` | UTF-8 without an XML declaration |
| `cegbejegyzesi-no-encoding-label.xml` | Declaration without `encoding`; XSI schema location |
| `wrapper-no-namespace.xml` | Unnamespaced wrapper, exit 4 `unrecognized_root` |
| `bom-declared-iso-8859-2.xml` | BOM with an ISO-8859-2 label, exit 1 `invalid_encoding` |
| `wrapper-20240101-unsupported.xml` | Other wrapper date, exit 4 `unsupported_version` |
| `wrapper-unknown-child.xml` | Unknown single child, exit 4 `unrecognized_variant` |
| `wrapper-two-children.xml` | Two variant children, exit 4 `unrecognized_variant` |
| `unrecognized-root.xml` | Unrelated document, exit 4 `unrecognized_root` |
| `doctype.xml` | Internal subset, exit 1 `prohibited_construct` |
| `undeclared-entity.xml` | Undeclared entity reference, exit 1 `malformed_xml` |
| `malformed.xml` | Unclosed element, exit 1 `malformed_xml` |
| `utf16-bom.xml` | UTF-16 BOM, exit 1 `unsupported_encoding` |
| `declared-utf8-invalid-bytes.xml` | ISO-8859-2 bytes under a UTF-8 label, exit 1 `invalid_encoding` |
| `declared-windows-1250.xml` | Unsupported label, exit 1 `unsupported_encoding` |
