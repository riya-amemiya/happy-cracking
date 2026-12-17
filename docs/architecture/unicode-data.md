# Unicode data

`hc-ucd`, in `crates/search/ucd`, holds the Unicode 17.0.0 data of the two
regex engines: general categories, scripts and script extensions, binary
properties, grapheme breaks, bidi classes, and case folding, with the
property names that PCRE2 takes. Its `charset` module builds sets of code
points from them. The crate has no dependencies. `hc-re` reads it from
`crates/search/re/src/unicode.rs`, as [regex-engine.md](regex-engine.md)
describes, and `hc-pcre` from its parser, compiler, start analysis, and VM,
as [pcre.md](pcre.md) describes, and re-exports it as `hc_pcre::ucd` and
`hc_pcre::charset`. The crate also holds the full canonical decomposition
and the primary composition of code points, which neither engine reads.
`hc-internal` re-exports the crate as `hc_internal::ucd`, which offers them
together with the grapheme breaks.
`nfc` builds Normalization Form C of a string from the decompositions and
the compositions, and `hc-fs` calls it for the file names of macOS, as
[filesystem-helpers.md](filesystem-helpers.md) describes. `hc-url` reads
the IDNA mapping of UTS #46, the bidi classes, the joining types, and
`nfc` for international domain names, as [url.md](url.md) describes.

```mermaid
classDiagram
    class tables {
        GENERAL_CATEGORY
        SCRIPT
        SCRIPT_EXTENSIONS
        SCRIPT_EXTENSION_LISTS
        GRAPHEME_BREAK
        BIDI_CLASS
        BOOL_PROPERTIES
        CASE_FOLD_MAP
        CASE_FOLD_SETS
        PROPERTY_NAMES
        DECOMPOSITION
        DECOMPOSITION_PARTS
        COMPOSITION
        NFC_CLASS_INDEX
        NFC_CLASS_BLOCKS
        JOINING_TYPE
        IDNA_INDEX
        IDNA_BLOCKS
        IDNA_MAPPING_START
        IDNA_MAPPING
    }
    class lookups {
        general_category(c) u8
        script(c) u8
        script_extensions(c) list
        grapheme_break(c) u8
        case_set(c) list
        case_map_range(lo, hi) list
        lookup_property_name(name)
        property_ranges(kind, value) list
        decompose(c) Decomposition
        compose(a, b) u32
        nfc(s) String
        is_nfc(s) bool
        bidi_class(c) u8
        joining_type(c) u8
        is_virama(c) bool
        idna(c) Idna
    }
    class CharSet {
        ranges
        from_ranges(ranges)
        union(other)
        negate(max)
        intersect(other)
        subtract(other, max)
        xor(other, max)
        case_closure(mode)
    }
    class CaseMode {
        unicode
        restrict
        turkish
        max
    }
    lookups ..> tables : binary search
    CharSet ..> lookups : case_map_range, case_set_by_id
    CharSet ..> CaseMode : filters the case forms
```

## Tables

`crates/search/ucd/src/tables.rs` holds the data as static slices, and
`lib.rs` holds the functions that read them. The tables of one value for
each code point are slices of `(first, last, value)` rows, sorted by code
point, with inclusive ranges. `GENERAL_CATEGORY`, `SCRIPT`,
`GRAPHEME_BREAK`, and `BIDI_CLASS` start at 0 and end at `0x10FFFF`, and
unassigned code points have rows of their own, with the category `CN` and
the script `SCRIPT_UNKNOWN`. `lookup` finds the row of a code point with
`partition_point` on the last code point of each row, so a lookup costs a
binary search and no allocation.

| Table                    | Row                           | Rows  | Read by                                         |
| ------------------------ | ----------------------------- | ----- | ----------------------------------------------- |
| `GENERAL_CATEGORY`       | `(u32, u32, u8)`              | 4144  | `general_category`, `property_ranges`, `digit_set_zero` |
| `SCRIPT`                 | `(u32, u32, u8)`              | 1717  | `script`, `property_ranges`                     |
| `SCRIPT_EXTENSIONS`      | `(u32, u32, u16)`             | 176   | `script_extensions`, `property_ranges`          |
| `SCRIPT_EXTENSION_LISTS` | `&[u8]`, script ids           | 119   | The `u16` of a `SCRIPT_EXTENSIONS` row indexes it |
| `GRAPHEME_BREAK`         | `(u32, u32, u8)`              | 2041  | `grapheme_break`                                |
| `BIDI_CLASS`             | `(u32, u32, u8)`              | 1267  | `bidi_class`, `property_ranges` for `PropKind::Bidi` |
| `BOOL_PROPERTIES`        | `&[(u32, u32)]`, one property | 57    | `property_ranges` for `PropKind::Bool`          |
| `CASE_FOLD_MAP`          | `(u32, u16)`                  | 2994  | `case_set`, `case_map_range`                    |
| `CASE_FOLD_SETS`         | `&[u32]`, one set of cases    | 1482  | `case_set`, `case_set_by_id`                    |
| `PROPERTY_NAMES`         | `(&str, PropKind, u16)`       | 518   | `lookup_property_name`                          |
| `DECOMPOSITION`          | `(u32, u16, u8)`              | 2081  | `decompose`                                     |
| `DECOMPOSITION_PARTS`    | `u32`, one code point         | 3450  | The `u16` and the `u8` of a `DECOMPOSITION` row give the start and the length of its parts |
| `COMPOSITION`            | `(u32, u32, u32)`             | 961   | `compose`                                       |
| `NFC_CLASS_INDEX`        | `u8`, one block of 256 code points | 763 | `nfc`, the `u8` indexes `NFC_CLASS_BLOCKS`   |
| `NFC_CLASS_BLOCKS`       | `[u8; 256]`, one byte for each code point | 84 | `nfc`                                    |
| `JOINING_TYPE`           | `(u32, u32, u8)`              | 529   | `joining_type`                                  |
| `IDNA_INDEX`             | `u8`, one block of 256 code points | 3586 | `idna`, the `u8` indexes `IDNA_BLOCKS`        |
| `IDNA_BLOCKS`            | `[u16; 256]`, one value for each code point | 156 | `idna`                                 |
| `IDNA_MAPPING_START`     | `u16`, the start of one mapping | 3947 | `idna`, the `u16` indexes `IDNA_MAPPING`       |
| `IDNA_MAPPING`           | `u32`, one code point         | 5492  | `idna`                                          |

`SCRIPT_EXTENSIONS` lists only the code points that have an extension list,
and `script_extensions` returns an empty list for the others. List 0 of
`SCRIPT_EXTENSION_LISTS` is the empty list. `SCRIPT_COUNT`, 175, is the
number of script ids, and `SCRIPT_COMMON`, `SCRIPT_INHERITED`, `SCRIPT_HAN`,
`SCRIPT_HANGUL`, `SCRIPT_HIRAGANA`, `SCRIPT_KATAKANA`, `SCRIPT_BOPOMOFO`,
and `SCRIPT_UNKNOWN` name the ids that the script run check of `hc-pcre`
treats apart.

A general category is a number from 0 to 29. `CC`, `CF`, `CN`, `LL`, `LT`,
`LU`, `MN`, `ND`, `PC`, `ZL`, and `ZP` name the ones that `lib.rs` and the
engines test, and `gentype` maps each to its one-letter group: 0 to 4 to
`C`, 5 to 9 to `L`, 10 to 12 to `M`, 13 to 15 to `N`, 16 to 22 to `P`, 23
to 26 to `S`, and the rest to `Z`, with `GT_C`, `GT_L`, `GT_M`, `GT_N`,
`GT_P`, `GT_S`, and `GT_Z` as the group numbers.

## Property names

`PROPERTY_NAMES` is sorted by name, and `lookup_property_name` finds a name
with a binary search on its bytes. Every name is lowercase and has no
spaces, hyphens, or underscores, so a caller strips them first: `hc-re` in
`unicode::normalize`, and `hc-pcre` in `Parser::get_ucp`. A name gives a
`PropKind` and a value, and `property_ranges` turns the two into sorted
code point ranges.

| `PropKind`   | Names in `PROPERTY_NAMES`               | Ranges                                                      |
| ------------ | --------------------------------------- | ----------------------------------------------------------- |
| `Sc`         | 344 script names and codes              | The `SCRIPT` rows of the script                              |
| `Scx`        | None, the caller picks it               | The `SCRIPT` rows of the script and the `SCRIPT_EXTENSIONS` rows whose list holds it |
| `Pc`         | 30 two-letter categories                | The `GENERAL_CATEGORY` rows of the category                  |
| `Gc`         | 7 one-letter groups                     | The rows whose `gentype` is the group                        |
| `Lamp`       | `l&` and `lc`                           | `Ll`, `Lu`, and `Lt`                                         |
| `Bidi`       | 23 names that start with `bidi`         | The `BIDI_CLASS` rows of the class                           |
| `Bool`       | 106 names of 57 binary properties       | Entry `value` of `BOOL_PROPERTIES`                           |
| `Any`        | `any`                                   | 0 to `0x10FFFF`                                              |
| `Alnum`, `Space`, `PxSpace`, `Word`, `Ucnc` | `xan`, `xsp`, `xps`, `xwd`, `xuc` | Built from the categories and fixed ranges     |
| `PxGraph`, `PxPrint`, `PxPunct`, `PxXdigit` | None, `hc-pcre` picks them for POSIX classes | Built from the categories and fixed ranges |

`property_ranges` filters a whole table for each call and merges adjacent
rows with `push_range`, so it allocates a new `Vec`. `hc-pcre` calls it only
while it parses a pattern. `hc-re` calls it while it parses a pattern, and
once for each of the three sets that `\d`, `\s`, and `\w` need, which it
keeps in a `OnceLock` each.

## Case folding

`CASE_FOLD_MAP` maps every code point that has another case form to the id
of its set, and `CASE_FOLD_SETS` lists the members of each set, such as
`[0x41, 0x61]` for `A` and `a`. `case_set` finds the set of one code point
with a binary search. `case_map_range` returns the slice of map entries
between two code points with two binary searches, so
`CharSet::case_closure` reads the entries of each range of a set without a
lookup for each code point.

`charset::CaseMode` filters the case forms that a closure adds.

| Field      | Effect                                                                         |
| ---------- | ------------------------------------------------------------------------------ |
| `unicode`  | Off, only ASCII code points fold, and only into ASCII code points              |
| `restrict` | On, an ASCII code point and a non-ASCII one never fold into each other         |
| `turkish`  | On, `I` pairs with `U+0131` and `i` with `U+0130`, and not with each other     |
| `max`      | The highest code point that a closure may add, `0x10FFFF` or `0xFF`            |

`caseless_equivalents` returns the case forms of one code point under a
`CaseMode`, which `hc-pcre` uses for each literal under `i`. `hc-re` folds
with `unicode` on and `restrict` and `turkish` off.

## CharSet

`charset::CharSet` is a sorted list of disjoint inclusive ranges.
`CharSet::from_ranges` sorts its input and merges ranges that overlap or
touch, so equal sets have equal lists, and the type derives `Eq` and `Hash`.
`hc-pcre` uses it as the key of the map that gives each distinct class one
`ClassMatcher`. `negate`, `subtract`, and `xor` take the highest code point
as an argument, which `hc-re` gives as `0x10FFFF` in Unicode mode and `0xFF`
without it. `intersect` walks both lists at once, `subtract` intersects
with the negation, and `xor` is the union of the two differences. `hc-re`
runs the bracket operators `&&`, `--`, and `~~` through these methods.

## Grapheme breaks

`GRAPHEME_BREAK` gives each code point one of the `GB_*` values, in which
`GB_EXT_PICT`, 14, stands for Extended_Pictographic. `GB_TABLE` has one row
for each left value, and bit `r` of a row is set when no break falls
between that left value and the right value `r`. `Vm::ext_uni` of
`hc-pcre` reads the table for `\X`, and handles a ZWJ before an
Extended_Pictographic and pairs of regional indicators apart from it.
`hc-re` does not read this table: its `\p{gcb=...}` comes from the
`Grapheme_Cluster_Break` table in `crates/search/re/src/tables.rs`.

`GB_CR`, `GB_LF`, and `GB_CONTROL` name the values 0 to 2, which a grapheme
cluster parser compares with the other `GB_*` values.

## Canonical decomposition and composition

`decompose` returns the full canonical decomposition of a code point, the
mapping of `UnicodeData.txt` applied again to each part until no part has
one, or `None` for a code point without a mapping. Its `Decomposition` holds
up to four code points, the longest full decomposition in Unicode 17.0.0,
and `as_slice` returns them. A Hangul syllable, from `0xAC00` to `0xD7A3`,
is split into its two or three jamo by arithmetic, and every other code
point is looked up in `DECOMPOSITION`, which lists each code point with a
mapping once, sorted by code point, and points into `DECOMPOSITION_PARTS`.
A singleton such as `U+2126` decomposes to one code point, so a
decomposition of length 1 does not mean that the code point maps to itself.

`compose` returns the primary composite of two code points, or `None`. A
leading jamo and a vowel jamo compose to an LV syllable, and an LV syllable
and a trailing jamo from `0x11A8` to `0x11C2` to an LVT syllable, by
arithmetic. Every other pair is looked up in `COMPOSITION`, sorted by the
first and then the second code point, which holds the two-part canonical
mappings of the code points outside `Full_Composition_Exclusion`. A
singleton, a code point whose decomposition starts with a non-starter, and
a script-specific exclusion such as `U+0958` therefore compose from no pair.

Neither function reorders marks by their canonical combining class. `nfc`
does that for Normalization Form C, and a caller that builds another form
applies the decompositions and the pairs in the order it needs. The tests in
`crates/search/ucd/src/tests.rs` check that every row of `COMPOSITION`
decomposes back to its pair, that `decompose` finds every row of its table
and no other code point but the Hangul syllables, that `compose` finds every
row of its table and no other pair of a first and a second code point of its
rows, and that both tables stay sorted.

### The slots of the two tables

`decompose` and `compose` read hash tables that `lib.rs` builds from the
sorted tables when the crate is compiled: `DECOMPOSITION_SLOT`, 4096 slots
for the 2081 rows of `DECOMPOSITION`, and `COMPOSITION_SLOT`, 2048 slots for
the 961 rows of `COMPOSITION`. `decomposition_slot` multiplies a code point
by a constant and keeps the top 12 bits of the 32-bit product, and
`composition_slot` multiplies the two code points of a pair by two constants
and keeps the top 11 bits of the exclusive or of the products. A row goes
into the slot of its key, or into the first free slot after it, and the walk
from one slot to the next wraps around at the end of the array. No row
starts with the code point 0, so a slot whose first field is 0 is free.

`mapping` and `composite` start at the slot of their argument and walk
forward until they find the key or a free slot. `mapping` returns the parts
of a code point as a slice of `DECOMPOSITION_PARTS`, which `decompose`
copies into a `Decomposition`, and `composite` returns the composite of a
pair, which `compose` passes on for a pair that is not Hangul.

## Normalization Form C

`nfc` returns Normalization Form C of a string, as UAX #15 defines it, with
the data of Unicode 17.0.0. It walks the code points once and writes into a
`String` whose capacity starts at the length of the input.

`NFC_CLASS_INDEX` and `NFC_CLASS_BLOCKS` give every code point one byte,
which `nfc_class` reads. `NFC_CLASS_INDEX` gives each block of 256 code
points up to `0x2FAFF` the index of its 256 bytes in `NFC_CLASS_BLOCKS`,
which stores equal blocks once. `nfc_class` returns 0 without a table read
for a code point below `0xC0`, where every byte is 0, and for one past the
last block.

| Byte     | Constant     | Code points                                                                  |
| -------- | ------------ | ---------------------------------------------------------------------------- |
| 0        |              | Inert, without a row in `DECOMPOSITION`                                      |
| 1 to 252 |              | A mark without a row in `DECOMPOSITION`, with its canonical combining class as the byte |
| 253      | `NFC_JOINS`  | A starter without a row in `DECOMPOSITION` that is the second code point of a row of `COMPOSITION`, a vowel jamo, or a trailing jamo |
| 254      | `NFC_SPLIT`  | Inert, with a row in `DECOMPOSITION`, such as `U+00E9`                       |
| 255      | `NFC_LOOKUP` | Active, with a row in `DECOMPOSITION`, such as `U+0344` and `U+2126`         |

A code point is active when one of these holds, and inert otherwise:

- Its canonical combining class is not 0.
- It is in `Full_Composition_Exclusion`.
- It is the second code point of a row of `COMPOSITION`, a vowel jamo, or a
  trailing jamo.
- Its full decomposition starts with a code point of one of these kinds.

```mermaid
flowchart TD
    cp["Next code point"] --> inert{"It is inert"}
    inert -- yes --> held{"A code point is held"}
    held -- yes --> same["Write the held code point unchanged"]
    held -- no --> flush["Write the starter and the marks of the Composer"]
    same --> hold["Hold the new code point"]
    flush --> hold
    inert -- no --> move["Push the held code point into the Composer"]
    move --> add["Push the new code point into the Composer"]
```

An inert code point is a starter that composes with nothing before it, and
that NFC leaves as it is when no active code point follows it. `nfc` keeps
such a code point in `held`, and writes it unchanged when the next code
point is inert too, so text that is already composed costs one byte read
for each code point. An active code point moves the held code point and
then itself into a `Composer`, which holds one starter and the marks that
follow it.

`Composer::push` takes a code point with its byte. A mark goes to the end of
`marks` with its class, a starter to `push_starter`, and a code point with
the byte `NFC_SPLIT` or `NFC_LOOKUP` is replaced by the parts that `mapping`
returns, each of which is a mark or a starter without a decomposition.
`push_starter` first composes the marks into the starter with
`compose_marks`. When no mark is left and the new starter has the byte
`NFC_JOINS`, it asks `compose` for the composite of the two starters, which
then replaces the starter. Otherwise `write_cluster` writes the starter and
its marks, and the new starter takes the place of the old one.

`compose_marks` sorts `marks` by class with a stable sort, and only when a
mark has a lower class than the mark before it, so marks of the same class
keep their order and marks in order cost one pass. It then asks `composite`
for the composite of the starter and each mark whose class is higher than
the class of the last mark that stayed. A composite replaces the starter,
and a mark without a composite stays in `marks`.

The tests check `nfc` on composed text, marks out of order, a run of 100,000
marks, Hangul jamo, singletons, and composition exclusions.
`nfc_class_tells_the_rows_of_the_decomposition_table_apart` walks every code
point and checks that its byte is `NFC_SPLIT` or `NFC_LOOKUP` exactly when
`DECOMPOSITION` has a row for it, and
`code_points_that_nfc_tries_to_join_to_a_starter_are_second_code_points_or_jamo`
checks the code points with the byte `NFC_JOINS`.
`code_points_that_nfc_holds_are_starters_that_join_nothing_before_them`
checks that an inert code point is the second code point of no row of
`COMPOSITION`, and that the first code point of its decomposition, or the
code point itself without one, has the byte 0, is no second code point, and
is no vowel or trailing jamo.
`nfc_of_one_code_point_that_it_holds_is_that_code_point` checks that such a
code point comes back unchanged from a `Composer`.

## IDNA mapping, bidi classes, and joining types

`hc-url` reads these lookups when it writes an international domain name
in ASCII.

`idna` returns the status of a code point in the IDNA mapping table of UTS
#46 for Unicode 17.0.0 as an `Idna`: `Valid`, `Ignored`, `Disallowed`,
`Deviation`, or `Mapped` with the code points that the code point maps to.
`IDNA_INDEX` gives each block of 256 code points up to `0xE01FF` the index
of its 256 values in `IDNA_BLOCKS`, which stores equal blocks once, and a
code point past the last block is `Disallowed`. A value from 0 to 3 is a
status, and a value of 4 or more is 4 plus the number of a mapping.
`IDNA_MAPPING_START` gives the start of each of the 3946 mappings in
`IDNA_MAPPING` and ends with the length of that table, so `idna` returns a
mapping as a slice of the table without an allocation.
`every_idna_mapping_is_a_slice_of_the_mapping_table` checks that the
starts rise, that the last one is the length of `IDNA_MAPPING`, and that
every value of `IDNA_BLOCKS` and every index of `IDNA_INDEX` stays inside
its table.

`bidi_class` returns the Bidi_Class of a code point from `BIDI_CLASS` as
one of the 23 `BIDI_*` values, from `BIDI_AL`, 0, to `BIDI_WS`, 22.
`bidi_class_constants_are_the_values_of_the_property_names` checks each
constant against the value that `lookup_property_name` returns for the
name of its class. `joining_type` returns the Joining_Type from
`JOINING_TYPE` as `JT_C`, `JT_D`, `JT_L`, `JT_R`, or `JT_T`, and `JT_U`
for a code point without a row.

`is_virama` tells whether the canonical combining class of a code point is
9, Virama. It reads the byte of `nfc_class`, which is the combining class
of a mark without a row in `DECOMPOSITION`, and
`is_virama_is_true_for_the_marks_of_combining_class_9` counts its 69 code
points. `is_nfc` tells whether a string is in Normalization Form C. It
returns `true` after one pass when every code point has the byte 0 or
`NFC_SPLIT`, and compares the string with `nfc` of it otherwise.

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
`hc-re` takes the script. `hc-ucd` defines `Bidi_Mirrored` by the code points
that have a mirrored glyph, as PCRE2 does, so `hc-re` reads its own
`Bidi_Mirrored` from its `tables.rs`, together with nine binary properties
that `hc-ucd` lacks.

## Unicode version

Both `crates/search/ucd/src/tables.rs` and `crates/search/re/src/tables.rs`
hold Unicode 17.0.0. `\p{...}` of `hc-re` takes some properties from each,
so a new Unicode version updates both files in one change.
`age_names_the_code_points_that_unicode_17_added` in the tests of `hc-re`
pins the 4803 code points that Unicode 17.0 added, and `unicode_17_scripts`
in the tests of `hc-pcre` checks that the names `Sidetic` and `Tolong_Siki`
resolve.
`unicode_properties_agree_with_the_regex_crate_on_code_points_older_than_unicode_17`
compares the properties with the `regex` crate only on the code points that
`\p{age=16.0}` of the `regex` crate matches.
