# hc-tls-provider

A pure Rust [rustls](https://crates.io/crates/rustls) `CryptoProvider` from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. It replaces the `ring` provider that rustls deprecated, and `happy-cracking httpload` uses it for every TLS connection.

## Installation

```bash
cargo add hc-tls-provider
```

## Usage

```rust
use std::sync::Arc;

use rustls::{ClientConfig, RootCertStore};

let config = ClientConfig::builder_with_provider(Arc::new(hc_tls_provider::provider()))
    .with_safe_default_protocol_versions()?
    .with_root_certificates(RootCertStore::empty())
    .with_no_client_auth();
```

## Algorithms

| Area                  | Supported                                                                    |
| --------------------- | ---------------------------------------------------------------------------- |
| TLS 1.3 cipher suites | `TLS13_AES_256_GCM_SHA384`, `TLS13_AES_128_GCM_SHA256`, `TLS13_CHACHA20_POLY1305_SHA256` |
| TLS 1.2 cipher suites | ECDHE with ECDSA or RSA, each with AES-256-GCM, AES-128-GCM, and ChaCha20-Poly1305 |
| Key exchange          | X25519, secp256r1, secp384r1                                                 |
| Signature checks      | ECDSA P-256 and P-384 with SHA-256 or SHA-384, Ed25519, RSA PKCS#1 v1.5 and PSS with SHA-256, SHA-384, or SHA-512 on 2048 to 8192 bit keys |
| Hashes and HMAC       | SHA-256, SHA-384, SHA-512                                                    |

AES-GCM, ChaCha20, Poly1305, the X25519 and Ed25519 field, the P-256 and P-384 curves, DER parsing, and RSA and ECDSA verification are implemented in this crate. The AES block cipher comes from `aes`, the SHA-2 family from `sha2`, big integer arithmetic for signature verification from `num-bigint`, and randomness from the ChaCha20 generator of `hc-noise`, whose key comes from `/dev/urandom`.

The provider verifies servers only. `KeyProvider::load_private_key` returns an error, so it cannot load a client certificate key or run a TLS server.

## Related crates

- [`happy-cracking`](https://crates.io/crates/happy-cracking): CTF toolkit whose `httpload` command is built on this provider

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
