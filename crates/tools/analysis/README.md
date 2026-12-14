# hc-analysis

Data inspection tools from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. The `cipherid`, `entropy`, `filetype`, `frequency`, `hexdump`, `strings`, and `str` commands of `happy-cracking` are built on it.

## Installation

```bash
cargo add hc-analysis
```

## Modules

| Module      | Contents                                                                 |
| ----------- | ------------------------------------------------------------------------ |
| `cipherid`  | Heuristic encoding and cipher identification                             |
| `entropy`   | Shannon entropy analysis                                                 |
| `filetype`  | File type identification from magic bytes                                |
| `frequency` | Character frequency analysis, chi-squared score, and index of coincidence |
| `hexdump`   | Hex dump display and reversal                                            |
| `strings`   | Printable string extraction in ASCII and UTF-16LE                        |
| `strtools`  | String reversal, ord, and chr                                            |

## Related crates

- [`happy-cracking`](https://crates.io/crates/happy-cracking): CTF toolkit whose analysis commands are built on this crate
- [`hc-encoding`](https://crates.io/crates/hc-encoding): Encoders and decoders that `strings` uses to read hex input

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
