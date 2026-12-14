# hc-symmetric

Block cipher, stream cipher, and byte tools from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. The `happy-cracking` command line runs its `aes`, `des`, `rc4`, `xor`, `otp`, `bitrot`, and `padding` commands on this crate.

## Installation

```bash
cargo add hc-symmetric
```

## Modules

| Module       | Contents                                                                          |
| ------------ | --------------------------------------------------------------------------------- |
| `aes_cipher` | AES-128 ECB and CBC encryption and decryption, and ECB detection                  |
| `des_cipher` | DES and Triple-DES encryption and decryption                                      |
| `rc4`        | RC4 stream cipher and its key schedule                                            |
| `xor`        | XOR cipher, single-byte brute force, key length detection, cracking, and crib drag |
| `otp`        | One-time pad encryption and decryption                                            |
| `bitrot`     | Bit rotation over 8, 16, and 32 bit words                                         |
| `padding`    | PKCS#7 and zero padding                                                           |

## Related crates

- [`happy-cracking`](https://crates.io/crates/happy-cracking): CTF toolkit whose AES, DES, RC4, XOR, and padding commands are built on this crate

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
