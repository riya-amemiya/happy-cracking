# Unicode data

The Unicode 18.0.0 data of the two regex engines and of `hc-fs` comes from
the [runicode](https://github.com/riya-amemiya/runicode) crate: general
categories, scripts and script extensions, binary properties, grapheme
breaks, bidi classes, case folding, the property names that PCRE2 takes, and
Normalization Form C. Its `charset` module builds sets of code points from
them. The
[architecture document](https://github.com/riya-amemiya/runicode/blob/main/docs/architecture.md)
of runicode describes its tables, its lookups, and the tool that generates
the tables. This file describes what `matchador` and the crates of the
workspace read from them.

```mermaid
flowchart LR
    matchador["matchador: src/unicode.rs"] --> runicode["runicode"]
    pcre["hc-pcre: parser, compiler, start analysis, VM"] --> runicode
    fs["hc-fs: src/nfc.rs, macOS only"] --> runicode
    internal["hc-internal: hc_internal::ucd"] --> runicode
```

`hc-pcre` re-exports the crate as `hc_pcre::ucd` and its `charset` module as
`hc_pcre::charset`, and `hc-internal` re-exports it as `hc_internal::ucd`.
`hc-fs` calls `nfc` for the file names of macOS, as
[filesystem-helpers.md](filesystem-helpers.md) describes. [pcre.md](pcre.md)
and the [architecture
document](https://github.com/riya-amemiya/matchador/blob/main/docs/architecture.md)
of `matchador` describe the engines.

## Property names

The lookups take a lowercase name without spaces, hyphens, and underscores,
so each engine strips them first: `matchador` in `unicode::normalize`, and
`hc-pcre` in `Parser::get_ucp`. `lookup_property_name` knows the names of
PCRE2, and `lookup_property_value` and `lookup_binary_property` know the names
and the aliases of Unicode. Each gives a `Property`, and `property_ranges`
turns it into sorted code point ranges. `lookup_property_name` gives a script
as `Property::Script`, which `get_ucp` turns into `ScriptExtensions` unless the
pattern asks for `sc`. `PosixGraph`, `PosixPrint`, `PosixPunct`, and
`PosixXdigit` have no name, and `hc-pcre` picks them for POSIX classes.

`property_ranges` filters a whole table for each call and allocates a new
`Vec`. `hc-pcre` calls it only while it parses a pattern. `matchador` calls it
while it parses a pattern, and once for each of the three sets that `\d`,
`\s`, and `\w` need, which it keeps in a `OnceLock` each.

## Case folding and sets

`charset::CaseMode` filters the case forms that a closure adds. `matchador`
folds with `unicode` on and `restrict` and `turkish` off, and `hc-pcre` sets
the fields from its options in `compile::case_mode` and reads the case forms
of each literal under `i` from `caseless_equivalents`.

`hc-pcre` uses a `CharSet` as the key of the map that gives each distinct
class one `ClassMatcher`. `negate`, `subtract`, and `xor` take the highest
code point as an argument, which `matchador` gives as `0x10FFFF` in Unicode mode
and `0xFF` without it. `matchador` runs the bracket operators `&&`, `--`, and
`~~` through `intersect`, `subtract`, and `xor`.

## Grapheme breaks

`grapheme_joins` of runicode follows the rules GB3 to GB13 of UAX #29. It
takes the `GraphemeBreak` values of two neighbors and returns whether no break
falls between them. `Vm::ext_uni` of `hc-pcre` calls it for `\X`, and handles
a ZWJ before an Extended_Pictographic and pairs of regional indicators apart
from it.

PCRE2 10.42 ends a cluster at four pairs that UAX #29 joins, so `ext_uni`
also breaks at them: a Prepend before an
Extended_Pictographic, and a regional indicator before an Extend, a
SpacingMark, or a ZWJ. `grapheme_clusters_end_where_pcre2_ends_them` in
`crates/search/pcre/src/tests.rs` pins the four pairs.

`matchador` does not call `grapheme_joins`: its `\p{gcb=...}` takes the code
points of one `GraphemeBreak` value from `property_ranges`.

## Calls from the engines

| Item                                         | `matchador`                                   | `hc-pcre`                                                |
| -------------------------------------------- | --------------------------------------------- | -------------------------------------------------------- |
| `lookup_property_name`                       |                                               | `Parser::get_ucp`                                        |
| `lookup_property_value`, `lookup_binary_property` | `unicode::property` and its helpers      |                                                          |
| `property_ranges`                            | `\p`, `\d`, `\s`, `\w`                        | `\p`, `\d`, `\s`, `\w`, POSIX classes under `ucp`        |
| `script_extensions`                          | `scx` of `Common` and `Inherited`             | `Vm::script_run`                                         |
| `charset::CharSet`                           | Every class operation and case folding        | Classes in the parser, compiler, and literal analysis    |
| `charset::CaseMode`                          | The `FOLD` mode of `unicode.rs`               | `compile::case_mode`                                     |
| `caseless_equivalents`                       |                                               | `compile::lit_equivalents`                               |
| `case_set`                                   |                                               | `start.rs`, for the case forms of literals               |
| `general_category`, `GeneralCategory::group` |                                               | Group names in `Parser::read_name`                       |
| `hspace`, `vspace`                           |                                               | `\h` and `\v`                                            |
| `is_word_ucp`                                |                                               | Word boundaries under `ucp` in the VM                    |
| `grapheme_break`, `grapheme_joins`           |                                               | `\X` in `Vm::ext_uni`                                    |
| `script`, `Script`, `digit_set_zero`         |                                               | Script runs in `Vm::script_run`                          |

The two engines read the same tables through different definitions. `\w`
of `matchador` is `Alphabetic`, the marks, `Nd`, `Pc`, and `Join_Control`, while
`Property::Word` of `hc-pcre` is the letters, the numbers, `Mn`, and `Pc`.
A bare script name in `hc-pcre` takes the script extensions, while one in
`matchador` takes the script. `lookup_property_name` gives `Bidi_Mirrored` as
the code points that have a mirrored glyph, as PCRE2 does, and
`lookup_binary_property` gives it as Unicode defines it.

## Unicode version

runicode holds all of the data, of Unicode 18.0.0, so a runicode with a new
Unicode version moves the whole workspace to it. `matchador` and `uriel` depend
on runicode too, and a build holds one copy of the tables while the versions
that they and the workspace take are compatible. `unicode_18_scripts` in the
tests of `hc-pcre` checks that the names `Jurchen` and `Proto_Cuneiform`
resolve.
