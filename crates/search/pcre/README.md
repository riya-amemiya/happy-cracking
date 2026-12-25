# hc-pcre

PCRE2 compatible regular expression engine from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. `hrg` searches with this crate when PCRE2 is enabled with `--pcre2`.

## Installation

```bash
cargo add hc-pcre
```

## Modules

| Module    | Contents                                                                                |
| --------- | --------------------------------------------------------------------------------------- |
| `charset` | Sets of code point ranges with union, negation, and case closure, from `runicode`       |
| `ucd`     | Unicode general categories, scripts, properties, and case folding, the `runicode` crate |

The crate root exports `Regex`, `Config`, `MatchOptions`, `CaptureLocations`, `Error`, and `escape`.

## Related crates

- [`runicode`](https://crates.io/crates/runicode): Unicode character data and sets of code points, which this crate re-exports as `ucd` and `charset`
- [`matchador`](https://crates.io/crates/matchador): regex engine with the syntax of the `regex` crate, with which this crate searches for the literals that a match starts with
- [`hc-internal`](https://crates.io/crates/hc-internal): re-exports this crate as `hc_internal::pcre`

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
