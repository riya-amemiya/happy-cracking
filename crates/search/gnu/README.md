# hc-gnu

GNU grep compatibility layer from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. The `hgrep` binary of `hrg` uses this crate to match patterns, print lines, and filter files the way GNU grep does.

## Installation

```bash
cargo add hc-gnu
```

## Modules

| Module    | Contents                                                                          |
| --------- | --------------------------------------------------------------------------------- |
| `colors`  | Parsing of `GREP_COLORS` and the check of whether the terminal allows color        |
| `exclude` | The `--include`, `--exclude`, and `--exclude-dir` patterns of GNU grep             |
| `locale`  | Locale detection and the character classes of the C and UTF-8 locales             |
| `output`  | Line prefixes, separators, binary file handling, and error messages of GNU grep   |
| `regex`   | Basic, extended, and fixed string patterns with the syntax and matching of GNU grep |

## Related crates

- [`hc-internal`](https://crates.io/crates/hc-internal): re-exports this crate as `hc_internal::gnu`
- [`hrg`](https://crates.io/crates/hrg): GNU grep and ripgrep compatible searcher built on this crate

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
