# hc-tls

A TLS 1.3 and TLS 1.2 client in pure Rust from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. `Stream` wraps any `Read + Write` stream, runs the handshake on its first read or write, checks the certificate chain and the name of the server with `hc-x509` against the trust anchors of its `Config`, and resumes later connections to the same server from the session cache of the `Config`.

## Installation

```bash
cargo add hc-tls hc-roots
```

## Usage

```rust
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;

use hc_tls::{Config, ServerName, Stream};

fn main() -> std::io::Result<()> {
    let config = Arc::new(Config::new(&hc_roots::TLS_SERVER_ROOTS));
    let name = ServerName::parse("example.com").expect("valid server name");
    let tcp = TcpStream::connect("example.com:443")?;
    let mut tls = Stream::new(config, name, tcp);
    tls.write_all(b"GET / HTTP/1.1\r\nHost: example.com\r\nConnection: close\r\n\r\n")?;
    let mut response = Vec::new();
    tls.read_to_end(&mut response)?;
    println!("{}", String::from_utf8_lossy(&response));
    Ok(())
}
```

## Protocol

| Item | Supported |
| --- | --- |
| Versions | TLS 1.3 and TLS 1.2 |
| TLS 1.3 cipher suites | `TLS_AES_256_GCM_SHA384`, `TLS_AES_128_GCM_SHA256`, `TLS_CHACHA20_POLY1305_SHA256` |
| TLS 1.2 cipher suites | ECDHE with ECDSA or RSA and AES-256-GCM, AES-128-GCM, or ChaCha20-Poly1305 |
| Key exchange | X25519, secp256r1, secp384r1, with `HelloRetryRequest` |
| Signatures | ECDSA P-256 and P-384, Ed25519, RSA-PSS, and RSA PKCS#1 v1.5 in TLS 1.2 |
| Resumption | TLS 1.3 tickets with `psk_dhe_ke`, TLS 1.2 tickets and session ids |
| Other | extended master secret, key updates, secure renegotiation signalling |

The client presents no certificate of its own and answers a request for one with an empty `Certificate`. `Config::insecure()` skips the checks of the chain and the name and keeps the check of the handshake signature.

## Related crates

- [`hc-x509`](https://crates.io/crates/hc-x509): X.509 certificate verification that checks the chain and the name of the server
- [`hc-tls-provider`](https://crates.io/crates/hc-tls-provider): ciphers, hashes, key shares, and signature checks that the client runs on
- [`hc-roots`](https://crates.io/crates/hc-roots): root certificates that Mozilla trusts for TLS servers, as trust anchors

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
