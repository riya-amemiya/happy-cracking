# hc-encoding

Encoders and decoders for the text and binary encodings met in CTF challenges, from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. Every encoding command of `happy-cracking` is built on this crate.

## Installation

```bash
cargo add hc-encoding
```

## Usage

```rust
let encoded = hc_encoding::base64::encode("flag{b64}");
let decoded = hc_encoding::base64::decode(&encoded)?;
```

## Modules

| Module            | Encoding                                  |
| ----------------- | ----------------------------------------- |
| `a1z26`           | A=1 to Z=26 letter numbers                |
| `base32`          | Base32                                    |
| `base45`          | Base45 (RFC 9285)                         |
| `base58`          | Base58                                    |
| `base62`          | Base62                                    |
| `base64`          | Base64                                    |
| `base85`          | Base85 (ASCII85)                          |
| `base91`          | Base91                                    |
| `baudot`          | Baudot and ITA2 telegraph code            |
| `binary`          | 8-bit binary                              |
| `braille`         | Braille                                   |
| `hex`             | Hexadecimal                               |
| `morse`           | Morse code                                |
| `nato`            | NATO phonetic alphabet                    |
| `phone`           | Phone keypad multi-tap                    |
| `quotedprintable` | Quoted-Printable (RFC 2045)               |
| `semaphore`       | Flag semaphore                            |
| `tapcode`         | Tap code                                  |
| `url`             | URL percent-encoding                      |
| `uuencode`        | uuencode                                  |

## Related crates

- [`happy-cracking`](https://crates.io/crates/happy-cracking): CTF toolkit whose encoding commands are built on this crate

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
