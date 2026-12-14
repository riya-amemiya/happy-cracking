# hc-cipher

Classic cipher tools from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. The `happy-cracking` command line runs its `rot13`, `rot47`, `caesar`, `vigenere`, `beaufort`, `gronsfeld`, `atbash`, `railfence`, `affine`, `playfair`, `foursquare`, `hill`, `bifid`, `adfgvx`, `columnar`, `enigma`, `baconian`, `polybius`, and `substitution` commands on this crate.

## Installation

```bash
cargo add hc-cipher
```

## Modules

| Module           | Contents                                                                      |
| ---------------- | ----------------------------------------------------------------------------- |
| `adfgvx`         | ADFGVX cipher encryption and decryption                                       |
| `affine`         | Affine cipher encryption, decryption, and brute force                         |
| `atbash`         | Atbash substitution                                                           |
| `baconian`       | Baconian cipher encoding and decoding                                         |
| `beaufort`       | Beaufort cipher encryption and decryption                                     |
| `bifid`          | Bifid cipher encryption and decryption                                        |
| `caesar`         | Caesar cipher encryption, decryption, and brute force                         |
| `columnar`       | Columnar transposition encryption and decryption                              |
| `enigma`         | Enigma I, M3, and M4 encryption, decryption, and crib recovery                |
| `foursquare`     | Four-square cipher encryption and decryption                                  |
| `gronsfeld`      | Gronsfeld cipher encryption and decryption                                    |
| `hill`           | Hill cipher encryption and decryption                                         |
| `playfair`       | Playfair cipher encryption and decryption                                     |
| `polybius`       | Polybius square encryption and decryption                                     |
| `polybius_utils` | Polybius square construction and lookup shared by the square ciphers          |
| `railfence`      | Rail Fence cipher encryption, decryption, and brute force                     |
| `rot`            | ROT13, ROT47, and rotation by any shift                                       |
| `shared`         | Column order of a transposition key                                           |
| `substitution`   | Simple substitution encoding, decoding, and solving                           |
| `vigenere`       | Vigenere cipher encryption, decryption, key length estimation, and cracking   |

## Related crates

- [`happy-cracking`](https://crates.io/crates/happy-cracking): CTF toolkit whose classic cipher commands are built on this crate
- [`hc-math`](https://crates.io/crates/hc-math): number theory tools that the affine cipher uses

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
