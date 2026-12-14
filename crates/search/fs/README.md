# hc-fs

Filesystem helpers from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. The `hrg` searcher and the `hfd` walker read ignore files and git configuration through this crate.

## Installation

```bash
cargo add hc-fs
```

## Modules

| Module      | Contents                                                                        |
| ----------- | ------------------------------------------------------------------------------- |
| `ignore`    | Parsing and matching of gitignore style ignore rules                            |
| `gitconfig` | Git configuration lookup for excludes files, case folding, and precomposed names |
| `nfc`       | NFC normalization of file names on macOS                                        |
| `unixhome`  | Home directory lookup of a user on Unix                                         |

## Related crates

- [`hc-internal`](https://crates.io/crates/hc-internal): shared helpers for hrg and hfd that re-export this crate
- [`hrg`](https://crates.io/crates/hrg): GNU grep and ripgrep compatible searcher
- [`hfd`](https://crates.io/crates/hfd): find and fd compatible walker

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
