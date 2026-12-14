# hc-crack

Password and hash cracking from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. The `hashcrack`, `zipcrack`, and `wordgen` commands of `happy-cracking` are built on it.

## Installation

```bash
cargo add hc-crack
```

## Modules

| Module      | Contents                                                                              |
| ----------- | ------------------------------------------------------------------------------------- |
| `hashcrack` | Dictionary, rule, mask, hybrid, brute-force, and lookup-table attacks on MD4, MD5, NTLM, SHA-1, SHA-256, and SHA-512 hashes |
| `zipcrack`  | Dictionary, brute-force, mask, and random attacks on ZipCrypto and WinZip AES archives |
| `wordgen`   | Random, exhaustive, and mask string generation                                        |

## Related crates

- [`happy-cracking`](https://crates.io/crates/happy-cracking): CTF toolkit whose cracking commands are built on this crate

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
