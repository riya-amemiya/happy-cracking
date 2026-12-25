# hc-hash

Hash, checksum, and token tools from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. The `hash`, `hashid`, `hmac`, `crc32`, `crc32-forge`, `hash-ext`, and `jwt` commands of `happy-cracking` are built on this crate.

## Installation

```bash
cargo add hc-hash
```

## Modules

| Module        | Contents                                                              |
| ------------- | --------------------------------------------------------------------- |
| `crc32`       | CRC32 checksum computation and verification                           |
| `crc32_forge` | Suffix forgery that gives data a chosen CRC32                         |
| `hash`        | MD5, SHA-1, SHA-256, and SHA-512 digests                              |
| `hash_ext`    | SHA-256 hash length extension attack                                  |
| `hashid`      | Hash type identification from a string                                |
| `hmac`        | HMAC with MD5, SHA-1, SHA-256, and SHA-512, and tag verification      |
| `jwt`         | JWT decoding, vulnerability analysis, secret cracking, and forgery    |

## Related crates

- [`hc-crc32`](https://crates.io/crates/hc-crc32): the CRC-32 behind the `crc32` and `crc32_forge` modules
- [`happy-cracking`](https://crates.io/crates/happy-cracking): CTF toolkit whose hash commands are built on this crate

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
