# Unicode data

The Unicode 17.0.0 data of the two regex engines and of `hc-fs` comes from
the [runicode](https://github.com/riya-amemiya/runicode) crate: general
categories, scripts and script extensions, binary properties, grapheme
breaks, bidi classes, case folding, the property names that PCRE2 takes, and
Normalization Form C. Its `charset` module builds sets of code points from
them. The
[architecture document](https://github.com/riya-amemiya/runicode/blob/main/docs/architecture.md)
of runicode describes its tables, its lookups, and the tool that generates
the tables. This file describes what the crates of the workspace read from
them.

```mermaid
flowchart LR
    re["hc-re: src/unicode.rs"] --> runicode["runicode"]
    pcre["hc-pcre: parser, compiler, start analysis, VM"] --> runicode
    fs["hc-fs: src/nfc.rs, macOS only"] --> runicode
    internal["hc-internal: hc_internal::ucd"] --> runicode
```

`hc-pcre` re-exports the crate as `hc_pcre::ucd` and its `charset` module as
`hc_pcre::charset`, and `hc-internal` re-exports it as `hc_internal::ucd`.
`hc-fs` calls `nfc` for the file names of macOS, as
[filesystem-helpers.md](filesystem-helpers.md) describes.
[regex-engine.md](regex-engine.md) and [pcre.md](pcre.md) describe the
engines.

## Property names

`lookup_property_name` takes a lowercase name without spaces, hyphens, and
underscores, so each engine strips them first: `hc-re` in
`unicode::normalize`, and `hc-pcre` in `Parser::get_ucp`. The name gives a
`PropKind` and a value, and `property_ranges` turns the two into sorted code
point ranges. Two groups of kinds have no name in the table, and the engines
pick them: `Scx` for the script extensions of a script, and `PxGraph`,
`PxPrint`, `PxPunct`, and `PxXdigit`, which `hc-pcre` picks for POSIX
classes.

`property_ranges` filters a whole table for each call and allocates a new
`Vec`. `hc-pcre` calls it only while it parses a pattern. `hc-re` calls it
while it parses a pattern, and once for each of the three sets that `\d`,
`\s`, and `\w` need, which it keeps in a `OnceLock` each.

## Case folding and sets

`charset::CaseMode` filters the case forms that a closure adds. `hc-re`
folds with `unicode` on and `restrict` and `turkish` off, and `hc-pcre` sets
the fields from its options in `compile::case_mode` and reads the case forms
of each literal under `i` from `caseless_equivalents`.

`hc-pcre` uses a `CharSet` as the key of the map that gives each distinct
class one `ClassMatcher`. `negate`, `subtract`, and `xor` take the highest
code point as an argument, which `hc-re` gives as `0x10FFFF` in Unicode mode
and `0xFF` without it. `hc-re` runs the bracket operators `&&`, `--`, and
`~~` through `intersect`, `subtract`, and `xor`.

## Grapheme breaks

`GB_TABLE` of runicode follows the rules GB3 to GB13 of UAX #29. Bit `r` of
the row of a left value is set when no break falls between that left value
and the right value `r`. `Vm::ext_uni` of `hc-pcre` reads the table for
`\X`, and handles a ZWJ before an Extended_Pictographic and pairs of
regional indicators apart from it.

PCRE2 10.42 ends a cluster at four pairs that UAX #29 joins, so `ext_uni`
breaks at them before it reads the table: a Prepend before an
Extended_Pictographic, and a regional indicator before an Extend, a
SpacingMark, or a ZWJ. `grapheme_clusters_end_where_pcre2_ends_them` in
`crates/search/pcre/src/tests.rs` pins the four pairs.

`hc-re` does not read this table: its `\p{gcb=...}` comes from the
`Grapheme_Cluster_Break` table in `crates/search/re/src/tables.rs`.

## Calls from the engines

| Item                                         | `hc-re`                                       | `hc-pcre`                                                |
| -------------------------------------------- | --------------------------------------------- | -------------------------------------------------------- |
| `lookup_property_name`                       | `unicode::property` and its helpers           | `Parser::get_ucp`                                        |
| `property_ranges`                            | General categories, scripts, binary properties, `\d`, `\s`, `\w` | `\p`, `\d`, `\s`, `\w`, POSIX classes under `ucp` |
| `script_extensions`                          | `scx` of `Common` and `Inherited`             | `Vm::script_run`                                         |
| `charset::CharSet`                           | Every class operation and case folding        | Classes in the parser, compiler, and literal analysis    |
| `charset::CaseMode`                          | The `FOLD` mode of `unicode.rs`               | `compile::case_mode`                                     |
| `caseless_equivalents`                       |                                               | `compile::lit_equivalents`                               |
| `case_set`                                   |                                               | `start.rs`, for the case forms of literals               |
| `general_category`, `gentype`                |                                               | Group names in `Parser::read_name`                       |
| `hspace`, `vspace`                           |                                               | `\h` and `\v`                                            |
| `is_word_ucp`                                |                                               | Word boundaries under `ucp` in the VM                    |
| `grapheme_break`, `GB_TABLE`, `GB_*`         |                                               | `\X` in `Vm::ext_uni`                                    |
| `script`, `SCRIPT_*`, `digit_set_zero`       |                                               | Script runs in `Vm::script_run`                          |

The two engines read the same tables through different definitions. `\w`
of `hc-re` is `Alphabetic`, the marks, `Nd`, `Pc`, and `Join_Control`, while
`PropKind::Word` of `hc-pcre` is the letters, the numbers, `Mn`, and `Pc`.
A bare script name in `hc-pcre` takes the script extensions, while one in
`hc-re` takes the script. runicode defines `Bidi_Mirrored` by the code points
that have a mirrored glyph, as PCRE2 does, so `hc-re` reads its own
`Bidi_Mirrored` from its `tables.rs`, together with nine binary properties
that runicode lacks.

## Unicode version

runicode 0.1 and `crates/search/re/src/tables.rs` both hold Unicode 17.0.0.
`\p{...}` of `hc-re` takes some properties from each, so the change that
moves the workspace to a runicode with a new Unicode version updates
`tables.rs` too.
`age_names_the_code_points_that_unicode_17_added` in the tests of `hc-re`
pins the 4803 code points that Unicode 17.0 added, and `unicode_17_scripts`
in the tests of `hc-pcre` checks that the names `Sidetic` and `Tolong_Siki`
resolve.
`unicode_properties_agree_with_the_regex_crate_on_code_points_older_than_unicode_17`
compares the properties with the `regex` crate only on the code points that
`\p{age=16.0}` of the `regex` crate matches.
