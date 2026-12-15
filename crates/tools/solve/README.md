# hc-solve

Automatic solving tools from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. The `auto`, `chain`, and `solve` commands of `happy-cracking` are built on it.

## Installation

```bash
cargo add hc-solve
```

## Modules

| Module       | Contents                                                                      |
| ------------ | ----------------------------------------------------------------------------- |
| `autodecode` | Detection and recursive decoding of common encodings                          |
| `chain`      | CyberChef-style chains of encoding, decoding, rotation, and string operations |
| `solve`      | Aggressive trials of encodings and classic ciphers ranked by plaintext score  |

## Related crates

- [`happy-cracking`](https://crates.io/crates/happy-cracking): CTF toolkit whose solving commands are built on this crate
- [`hc-analysis`](https://crates.io/crates/hc-analysis): Cipher identification, frequency analysis, and string tools that `solve` and `chain` use
- [`hc-cipher`](https://crates.io/crates/hc-cipher): Classic ciphers that `solve`, `chain`, and `autodecode` try
- [`hc-encoding`](https://crates.io/crates/hc-encoding): Encoders and decoders that `autodecode` and `chain` apply

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
