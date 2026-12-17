# hc-ucd

Unicode character data and sets of code points from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. The regex engines `hc-re` and `hc-pcre` read their general categories, scripts, properties, and case folding from this crate, which also holds the grapheme breaks and the canonical decomposition and composition of code points, and builds Normalization Form C of a string with `nfc`.

## Installation

```bash
cargo add hc-ucd
```

## Contents

| Item                                                                | Contents                                                              |
| ------------------------------------------------------------------- | --------------------------------------------------------------------- |
| `general_category`, `script`, `script_extensions`, `grapheme_break` | The value of a property of one code point in Unicode 17.0.0           |
| `lookup_property_name`, `property_ranges`                           | The property that a PCRE2 name stands for, and its code point ranges  |
| `case_set`, `case_map_range`, `case_set_by_id`                      | The code points that differ from a code point only in case            |
| `decompose`, `compose`                                              | The full canonical decomposition of a code point, and the primary composite of a pair of code points, Hangul syllables included |
| `nfc`                                                               | Normalization Form C of a string                                      |
| `charset::CharSet`                                                  | Sets of code point ranges with union, negation, and case closure      |

## Related crates

- [`hc-re`](https://crates.io/crates/hc-re): regex engine with the syntax of the `regex` crate, which builds its Unicode classes from this crate
- [`hc-pcre`](https://crates.io/crates/hc-pcre): PCRE2 compatible engine, which re-exports this crate as its `ucd` module and `charset` module
- [`hc-internal`](https://crates.io/crates/hc-internal): shared library of happy-cracking, which re-exports this crate as its `ucd` module

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
