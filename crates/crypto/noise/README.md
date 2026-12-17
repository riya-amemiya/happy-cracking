# hc-noise

ChaCha20-Poly1305, BLAKE2s, X25519, Edwards25519 points, the `Noise_XX_25519_ChaChaPoly_BLAKE2s` handshake, and ChaCha20 random generators from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project, written in safe Rust with no dependencies. `hc-tls-provider` takes its ChaCha20-Poly1305, X25519, Edwards25519 points, and random bytes from this crate, and `hc-internal` re-exports it as `noise`.

## Installation

```bash
cargo add hc-noise
```

## Usage

```rust
use hc_noise::noise::{Handshake, Keypair, MESSAGE, Role};

let initiator_key = Keypair::generate()?;
let responder_key = Keypair::generate()?;
let mut initiator = Handshake::new(Role::Initiator, &initiator_key, Keypair::generate()?, b"prologue");
let mut responder = Handshake::new(Role::Responder, &responder_key, Keypair::generate()?, b"prologue");
let (mut message, mut payload) = (vec![0; MESSAGE], vec![0; MESSAGE]);
let n = initiator.write_message(b"", &mut message)?;
responder.read_message(&message[..n], &mut payload)?;
let n = responder.write_message(b"", &mut message)?;
initiator.read_message(&message[..n], &mut payload)?;
let n = initiator.write_message(b"", &mut message)?;
responder.read_message(&message[..n], &mut payload)?;
let (initiator, responder) = (initiator.into_transport()?, responder.into_transport()?);
let n = initiator.write_message(0, b"flag{noise}", &mut message)?;
let read = responder.read_message(0, &message[..n], &mut payload)?;
assert_eq!(&payload[..read], b"flag{noise}");
```

## Modules

| Module     | Contents                                                                                          |
| ---------- | ------------------------------------------------------------------------------------------------- |
| `noise`    | The XX handshake (`Handshake`, `Keypair`, `Role`) and its stateless transport (`Transport`) with explicit counters |
| `aead`     | ChaCha20-Poly1305 of RFC 8439, out of place and in place                                          |
| `chacha20` | The ChaCha20 stream cipher, sixteen blocks at a time                                              |
| `poly1305` | The Poly1305 one-time authenticator                                                               |
| `blake2s`  | BLAKE2s-256                                                                                       |
| `x25519`   | X25519 of RFC 7748                                                                                |
| `edwards`  | Edwards25519 points, their encoding, and fixed-base and variable-base multiplication              |
| `field`    | Arithmetic modulo 2^255 - 19                                                                      |
| `random`   | Random bytes from `/dev/urandom`, a ChaCha20 generator for secrets (`Secret`, `secret`), one for other values (`Rng`), and indices under a bound without bias (`Below`) |

## Related crates

- [`hc-tls-provider`](https://crates.io/crates/hc-tls-provider): TLS client cryptography whose ChaCha20-Poly1305, X25519 key shares, Ed25519 checks, and random bytes are built on this crate
- [`hc-internal`](https://crates.io/crates/hc-internal): shared library that re-exports this crate as `noise`

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
