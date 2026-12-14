# hc-grep

Line search tools from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. The `hrg`, `hgrep`, and `hg` commands search files with this crate, and `hc-internal` re-exports it as `hc_internal::grep`.

## Installation

```bash
cargo add hc-grep
```

## Modules

| Module     | Contents                                                                        |
| ---------- | ------------------------------------------------------------------------------- |
| `bytes`    | UTF-8 decoding and escaped debug output of byte strings                         |
| `matcher`  | The `Matcher` trait and the match and capture types it reports                 |
| `regex`    | A `Matcher` built on the `regex` crate, with literal extraction                 |
| `searcher` | Line-oriented search over slices, readers, and memory maps, with context lines |
| `printer`  | Standard, summary, and JSON output with colors, paths, and hyperlinks          |

## Related crates

- [`hrg`](https://crates.io/crates/hrg): GNU grep and ripgrep compatible searcher built on this crate
- [`hc-internal`](https://crates.io/crates/hc-internal): shared helpers that re-export this crate as `grep`

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
