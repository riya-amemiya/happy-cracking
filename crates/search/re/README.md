# hc-re

Regular expression engine with the syntax of the `regex` crate from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project.

## Installation

```bash
cargo add hc-re
```

## Usage

```rust
use hc_re::Regex;

let re = Regex::new(r"flag\{[a-z]+\}").unwrap();
assert!(re.is_match(b"the flag{hidden} is here"));
```

The crate root exports `Regex`, `RegexBuilder`, `RegexSet`, `RegexSetBuilder`, `SetMatches`, `SetMatchesIter`, `Match`, `CaptureLocations`, `Error`, and `escape`. `Regex` and `RegexSet` search byte slices, and a `RegexSet` reports every pattern that matches a haystack in one scan.

## Benchmark

```bash
cargo bench -p hc-re
```

## Related crates

- [`runicode`](https://crates.io/crates/runicode): Unicode character data and sets of code points, from which this crate builds its Unicode classes
- [`hc-pcre`](https://crates.io/crates/hc-pcre): PCRE2 compatible engine, which searches with this crate for the literals that a match starts with
- [`hc-internal`](https://crates.io/crates/hc-internal): re-exports this crate as `hc_internal::re`

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
