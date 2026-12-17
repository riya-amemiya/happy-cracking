# hc-roots

Root certificates from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. It holds the 112 root certificates of the [CCADB](https://www.ccadb.org/) report of Mozilla's included CA certificates that carry the Websites trust bit, as trust anchors: the subject, the subject public key info, and the name constraints that Mozilla applies. It has no dependencies.

## Installation

```bash
cargo add hc-roots
```

## Usage

```rust
fn main() {
    let roots: &[hc_roots::Anchor] = &hc_roots::TLS_SERVER_ROOTS;
    assert_eq!(roots.len(), 112);
    assert!(roots.iter().all(|anchor| anchor.subject.first() == Some(&0x31)));
}
```

## Contents

| Item               | Contents                                                                                     |
| ------------------ | -------------------------------------------------------------------------------------------- |
| `TLS_SERVER_ROOTS` | An `Anchor` for each root, ordered by the SHA-256 fingerprint of its certificate             |
| `Anchor`           | The DER contents of the subject, of the subject public key info, and of the name constraints |

The fields hold the contents of the DER fields without their outer tag and length, the same bytes as the `TrustAnchor` of `rustls-pki-types`. The one root with name constraints, the TUBITAK Kamu SM SSL root, permits only DNS names under `.tr`.

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
