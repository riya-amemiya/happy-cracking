# Root certificates

`hc-roots`, in `crates/tools/roots`, holds the root certificates that
Mozilla trusts for TLS servers, as trust anchors. It has no dependencies and
no `unsafe`. `httpload` of `hc-net` fills the `RootCertStore` of its rustls
configuration with them when `--insecure` is not given, as
[network.md](network.md) and [tls-provider.md](tls-provider.md) describe.

```mermaid
flowchart TD
    report["CCADB report of Mozilla's included CA certificates"] --> filter["rows with the Websites trust bit"]
    filter --> cert["certificate of each row, checked against its SHA-256 fingerprint"]
    cert --> fields["subject and subject public key info of the TBSCertificate"]
    filter --> constraints["Mozilla Applied Constraints of the row"]
    fields --> tables["tables.rs: TLS_SERVER_ROOTS, sorted by fingerprint"]
    constraints --> tables
    tables --> lib["lib: Anchor, TLS_SERVER_ROOTS"]
    net["hc-net httpload"] --> lib
```

## Anchor

An `Anchor` holds three slices of DER:

| Field                     | Contents                                                                   |
| ------------------------- | -------------------------------------------------------------------------- |
| `subject`                 | The contents of the subject `Name`, a sequence of `SET`s of attributes     |
| `subject_public_key_info` | The contents of the `SubjectPublicKeyInfo`, the algorithm and the key bits |
| `name_constraints`        | The contents of a `NameConstraints`, or `None`                             |

Each slice leaves out the tag and the length of the outer field, which is the
form of `TrustAnchor` in `rustls-pki-types`, so `httpload` wraps each slice
in a `Der` without copying it. The one root with name constraints is the
TUBITAK Kamu SM SSL root, whose applied constraint `*.tr` becomes the
permitted DNS subtree `.tr`.

## Layout

`tables.rs` holds `TLS_SERVER_ROOTS`, a static array of 112 `Anchor`s whose
fields point into byte strings of the binary. An `Anchor` is 48 bytes, two
slices and an optional slice whose `None` takes no extra space, against the
72 bytes of a `TrustAnchor` of `rustls-pki-types`. `httpload` builds its
`RootCertStore` from the array with one pass of `iter().map()`, which wraps
each slice in a `Der` without copying the bytes.

## Generation

The table is written by a script from the CSV report
`IncludedCACertificateReportPEMCSV` of the CCADB. The script keeps every row
whose `Trust Bits` hold `Websites`, including the rows with a
`Distrust for TLS After Date`, decodes the PEM of the row, checks its SHA-256
against the `SHA-256 Fingerprint` of the row, and reads the subject and the
subject public key info from the TBSCertificate. A `Mozilla Applied
Constraints` value of DNS names becomes a `[0]` list of permitted subtrees,
each a `dNSName` without its leading `*`. The roots are sorted by
fingerprint, and each field is written as `\x` escapes in a byte string
whose lines continue with a backslash. The report of 2026-12-17 gives the
same 112 anchors, byte for byte and in the same order, as `webpki-roots`
1.0.12.

## Tests

`roots_test.rs` checks that there are 112 roots, that every subject parses
as `SET`s of attribute sequences, that every public key is an algorithm
followed by a bit string with no unused bits, that no subject and no key
appears twice, that only the TUBITAK root carries name constraints and that
they permit `.tr`, and the keys of ISRG Root X1 and ISRG Root X2.
