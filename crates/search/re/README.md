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

The crate root exports `Regex`, `RegexBuilder`, `Match`, `CaptureLocations`, `Error`, and `escape`. `Regex` searches byte slices.

## Benchmark

```bash
cargo bench -p hc-re
```

## Related crates

- [`hc-pcre`](https://crates.io/crates/hc-pcre): PCRE2 compatible engine whose Unicode tables this crate reads
- [`hc-internal`](https://crates.io/crates/hc-internal): re-exports this crate as `hc_internal::re`

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
