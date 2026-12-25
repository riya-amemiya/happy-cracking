# hc-tls-provider

The cryptography of TLS clients in pure Rust from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project: AEADs, hashes, HMAC and HKDF, key exchange, and the checks of server signatures. `hc-tls` builds its TLS 1.3 and TLS 1.2 client on it, and `hc-x509` checks certificate signatures with it.

## Installation

```bash
cargo add hc-tls-provider
```

## Usage

```rust
use hc_tls_provider::digest::HashAlg;
use hc_tls_provider::hmac::{hkdf_expand, hkdf_extract};
use hc_tls_provider::kx::Group;

fn main() {
    let client = Group::X25519.start().unwrap();
    let server = Group::X25519.start().unwrap();
    let shared = client.complete(server.public()).unwrap();
    assert_eq!(Some(shared.clone()), server.complete(client.public()));

    let prk = hkdf_extract(HashAlg::Sha256, &[], &shared);
    let key = hkdf_expand(HashAlg::Sha256, &prk, &[b"flag{key}"], 16);
    assert_eq!(key.len(), 16);
}
```

## Algorithms

| Module   | Contents                                                                                                                                     |
| -------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| `aead`   | AES-128-GCM, AES-256-GCM, and ChaCha20-Poly1305                                                                                                |
| `hash`   | SHA-256 and SHA-384 states that report the digest so far and keep hashing                                                                     |
| `hmac`   | HMAC with SHA-256, SHA-384, or SHA-512, and HKDF extract and expand                                                                            |
| `kx`     | X25519, secp256r1, and secp384r1 key shares                                                                                                    |
| `verify` | ECDSA P-256 and P-384 with SHA-256 or SHA-384, Ed25519, RSA PKCS#1 v1.5 and PSS with SHA-256, SHA-384, or SHA-512 on 2048 to 8192 bit keys, and the TLS signature schemes that map to them |
| `random` | Random bytes from the ChaCha20 generator of `hc-noise`, whose key comes from `/dev/urandom`                                                  |

AES-GCM, the P-256 and P-384 curves, DER parsing, and RSA and ECDSA verification are implemented in this crate. ChaCha20-Poly1305, X25519, and the Edwards25519 points come from `hc-noise`, the AES block cipher from `hc-aes`, the SHA-2 family from `sha2`, and big integer arithmetic for signature verification from [`digitan`](https://crates.io/crates/digitan).

The crate verifies signatures and does not make them, so it serves TLS clients that check servers and present no certificate of their own.

## Related crates

- [`hc-tls`](https://crates.io/crates/hc-tls): TLS 1.3 and TLS 1.2 client built on this crate
- [`hc-x509`](https://crates.io/crates/hc-x509): X.509 certificate verification that checks signatures with this crate

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
