# hc-x509

X.509 certificate verification for TLS servers in pure Rust from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. It parses a DER certificate, builds a path from it through the intermediates to a trust anchor, checks the signatures, the validity, the basic constraints, the server authentication usage, and the name constraints along that path, and matches the DNS name or IP address of the server against the subject alternative name. It depends only on `hc-roots` and `hc-tls-provider`.

## Installation

```bash
cargo add hc-x509 hc-roots
```

## Usage

```rust
use std::time::{SystemTime, UNIX_EPOCH};

use hc_x509::{Certificate, Error, ServerName};

fn check(chain: &[&[u8]], host: &str) -> Result<(), Error> {
    let leaf = Certificate::parse(chain[0])?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is past 1970")
        .as_secs();
    leaf.verify_for_server(&chain[1..], &hc_roots::TLS_SERVER_ROOTS, now)?;
    leaf.verify_name(&ServerName::parse(host).expect("valid server name"))
}
```

## Contents

| Item | Contents |
| --- | --- |
| `Certificate::parse` | Reads a version 3 certificate and borrows its fields from the DER |
| `Certificate::verify_for_server` | Builds a path to one of the anchors at a time in seconds since 1970 and checks every certificate on it |
| `Certificate::verify_name` | Matches a `ServerName` against the subject alternative name |
| `Certificate::verify_signature` | Checks a signature with the public key of the certificate |
| `ServerName` | A DNS name or an IP address, from `ServerName::parse` |
| `Error` | The reason a certificate is refused |
| `Anchor` | The trust anchor of `hc-roots`, re-exported |

Path building stops after 100 signature checks, 200000 tries of an intermediate, or 250000 name comparisons, allows at most 6 intermediates between the certificate and its anchor, and refuses the keys of 8 distrusted CA certificates.

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
