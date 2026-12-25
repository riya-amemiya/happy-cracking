# GNU grep compatibility

`hc-gnu` in `crates/search/gnu` holds the GNU grep behavior that the `hgrep`
name of `hrg` uses: basic, extended, and fixed string patterns with their
leftmost-longest matching, the character classes of the C and UTF-8 locales,
`GREP_COLORS`, the `--include`, `--exclude`, and `--exclude-dir` patterns,
and the layout of output lines. It depends on `matchador` and `haymdall`, and
`hc-internal` re-exports it as `hc_internal::gnu`. It has no dependency on
`hc-grep`. `hrg` joins the two crates with an adapter that implements the
`hc-grep` matcher traits on a `hc-gnu` matcher, as the section on the
`hgrep` name shows.

| Module | Path | Contents |
| --- | --- | --- |
| `regex` | `crates/search/gnu/src/regex/` | `Dialect`, `Scope`, `Options`, `PatternSet`, `Compiled`, `Failure`, and `Matcher` |
| `locale` | `crates/search/gnu/src/locale.rs` | `Locale`, `CharClass`, the decoding of code units, case mapping, and the word, print, and space tests |
| `colors` | `crates/search/gnu/src/colors.rs` | `Colors`, read from `GREP_COLORS` and `GREP_COLOR`, and `term_allows_color` |
| `exclude` | `crates/search/gnu/src/exclude.rs` | `Excludes`, `fnmatch`, and `strip_trailing_slashes` |
| `output` | `crates/search/gnu/src/output.rs` | `OutputConfig`, `LineInfo`, `LineKind`, `LineOutcome`, `BinaryFiles`, `GOOD_READSIZE`, `offset_width`, and `strerror` |
| `tables` | `crates/search/gnu/src/tables.rs` | Private code point ranges of the 12 classes and the two case maps |

## Code units

The regular expressions and the exclude patterns work on code units, which
`locale::decode` reads from bytes. In the C locale each byte is one unit. In
a UTF-8 locale a valid sequence is the unit of its code point, and a byte
that starts no valid sequence is the one-byte unit `INVALID_BASE + byte`,
where `INVALID_BASE` is `0x11_0000`. An invalid byte therefore has a value
of its own, which a set in a pattern can hold or leave out. `decode_before`
reads the unit that ends at an offset, and `encode` writes a unit back as
bytes.

## Regular expressions

`Options` holds the `Dialect` (`Basic`, `Extended`, or `Fixed`),
`ignore_case`, the `Scope` (`Anywhere`, `Words`, or `Lines`), `null_data`,
which makes NUL the line terminator in place of `\n`, and `utf8`.
`PatternSet` collects the patterns.

| Method | Source of patterns |
| --- | --- |
| `add_expression` | Text split at newlines, one pattern per line |
| `add_operand` | The same, after a leading `\-` loses its backslash outside `Dialect::Fixed` |
| `add_file` | File contents split at newlines after one final newline is dropped, with the file name and line kept for error messages, and nothing added for an empty file |

A pattern that is already in the set is not added again. `PatternSet::build`
returns a `Compiled` with the `Matcher` and its warnings, or a `Failure` with
every message.

```mermaid
flowchart TD
    set["PatternSet::build"] --> none{"no pattern"}
    none -- "yes" --> never["Matcher::never matches nothing"]
    none -- "no" --> many{"not Fixed, two or more patterns, try_fixed succeeds"}
    many -- "yes" --> fixed["build_fixed"]
    many -- "no" --> dial{"Dialect::Fixed"}
    dial -- "yes" --> fixed
    dial -- "no" --> regex["build_regex"]
    regex --> syn["syntax::parse each pattern, collect errors"]
    syn --> dfa["dfa::parse the joined patterns, wrapped for Lines or Words"]
    dfa --> sup{"dfa::supported"}
    sup -- "yes" --> eoc["Selector::exact_or_confirm on the dfa node"]
    sup -- "no" --> rp["Selector::regex_path on the union of the syntax nodes"]
    rp --> bk["GnuSet of gnulib::Gre when a group is referred back to"]
    rp --> ss["superset regex from the dfa node"]
    fixed --> sel["Selector"]
    eoc --> sel
    bk --> sel
    ss --> sel
    sel --> m["Matcher::assemble"]
```

### Two parsers

`build_regex` parses every pattern twice, because the two parsers report
different things.

`syntax::parse` in `crates/search/gnu/src/regex/syntax.rs` reads one
pattern into an `ast::Node` with numbered groups and backreferences. Its
`RegError::message` is the text that the user sees, such as `Unmatched ( or
\(`, `Invalid back reference`, `Invalid character class name`, or `Regular
expression too big` for a repeat count above `RE_DUP_MAX` (`0x7fff`). The
test `gnu_error_messages` pins these texts. A failure in any pattern fails
the build, and a message from a pattern file starts with `name:line: `.

`dfa::parse` in `crates/search/gnu/src/regex/dfa.rs` reads all patterns
joined with newlines, where a newline separates alternatives. Under
`Scope::Lines` the joined text is wrapped in `^\(` and `\)$`, or `^(` and
`)$` for the extended dialect. Under `Scope::Words` it is wrapped in
`\(^\|[^[:alnum:]_]\)\(` and `\)\([^[:alnum:]_]\|$\)`, or
`(^|[^[:alnum:]_])(` and `)([^[:alnum:]_]|$)`. The parse writes warnings
such as `warning: * at start of expression`, `warning: {...} at start of
expression`, and `warning: stray \ before d`, and errors such as `character
class syntax is [[:space:]], not [:space:]`. The test `gnu_warnings` pins
them. `Compiled::warnings` carries the warnings of a build that succeeds,
and when `dfa::parse` fails, `Failure::messages` lists them before its
error.

`dfa::supported` holds when the dfa node has no backreference and no
`Node::Unsupported`, and, in a UTF-8 locale, no word assertion. A supported
node goes to `Selector::exact_or_confirm`. Any other pattern goes to
`Selector::regex_path` with the union of the syntax nodes, whose group
numbers are shifted so that every pattern keeps its own groups.

### Fixed strings

`PatternSet::try_fixed` turns two or more patterns of the basic or extended
dialect into fixed strings when none of them has a special character: `$`,
`*`, `.`, `[`, or `^`, one of `(`, `+`, `?`, `{`, and `|` in the extended
dialect, or a backslash before a newline, before one of `B`, `S`, `W`, `'`,
`<`, `b`, `s`, `w`, `` ` ``, `>`, and `1` to `9`, or, in the basic dialect,
before one of `(`, `+`, `?`, `{`, `|`, and `)`. `fgrep_charlen` refuses an
invalid byte, and under `ignore_case` in a UTF-8 locale it also refuses an
ASCII character with a case variant outside ASCII and a multibyte character
with any case variant.

`build_fixed` turns each string into a sequence of sets. With `ignore_case`
the sets that select lines come from `UnitSet::dfa_fold`, which adds the
`case_folded_counterparts` of each unit, and the sets that find match spans
come from `UnitSet::upper_preimage`, which holds every unit whose uppercase
form is in the set. `Scope::Lines` adds line anchors. `Scope::Words` adds a
non-word unit or a line edge on both sides in the C locale, and uses
`Selector::regex_path` with `Mode::Words` in a UTF-8 locale.

### Translation to matchador

`translate::translate_with` in `crates/search/gnu/src/regex/translate.rs`
writes a node as a `matchador` pattern, and `translate::build` compiles it with
the locale's Unicode mode, multi-line mode, the terminator as the line
terminator, size and DFA limits of `1 << 28`, and a nest limit of 2000. A set
loses the terminator and becomes a class of code points, written as
`\x{...}` in a UTF-8 locale. Line anchors become `(?m:^)` and `(?m:$)`, and
word assertions become `(?-u:\b{start})`, `(?-u:\b{end})`, `(?-u:\b)`, and
`(?-u:\B)` outside a UTF-8 locale. `Translation::exact` records whether the
regex matches exactly the lines that the node matches. These parts make it
inexact.

| Node part | Written as |
| --- | --- |
| A set with invalid-byte units | `(?:class\|(?-u:[bytes]))`, a choice of a class and a byte class |
| A backreference | A copy of its group, nested at most 8 deep, or any units repeated |
| A word assertion in a UTF-8 locale, unless `ascii_words` is set | `(?:)` |
| A line anchor in `regex_path` and the find engine when `null_data` is on | `(?:)` |
| `Node::Unsupported` | A class that matches nothing |

### Selector and Matcher

A `Selector` holds the checks that decide whether a line matches, and
`Matcher` holds the `Selector` and the parts that find match spans.

| `Selector` field | Built when | Role |
| --- | --- | --- |
| `dfa` | `LineDfa::build` succeeds for an exact selector | Decides a line, and finds the next matching line |
| `re` | The translation compiles | Decides a line when the selector is exact, and filters lines otherwise |
| `strategy` | The selector is exact | `Regex`, `Dfa`, or `Lits`, the way `find_line` finds candidates |
| `engine` | The selector is not exact | Confirms a line with leftmost-longest matching |
| `superset` | The dfa node has sets, and either unsupported parts or a UTF-8 locale | A filter from the dfa node with unsupported parts and backreferences widened to any units, and word assertions dropped in a UTF-8 locale |
| `fast_valid`, `fast_valid_dfa` | `Scope::Words` in a UTF-8 locale with an exact translation | Decides lines of valid UTF-8 with explicit non-word units around the pattern |
| `fast_ascii` | Not `Words`, a UTF-8 locale, an inexact translation, no backreference, and no invalid-byte unit | Decides ASCII lines with ASCII word assertions |
| `gnu` | The union has a backreference | A `GnuSet` decides the line |

`exact_parts` picks the strategy of an exact selector. It picks `Regex` when
`literals::good_prefix` finds that every match starts with one of a set of
literals that are all 2 bytes or longer, or that number at most 3 when the
shortest is 1 byte. It picks `Lits` when `literals::required_literals` finds
at most 64 literals of 2 bytes or more of which every match holds one, `Dfa`
when a `LineDfa` was built, and `Regex` otherwise.

```mermaid
flowchart TD
    line["Matcher::is_match on a line"] --> ex{"exact with a LineDfa"}
    ex -- "yes" --> ld["LineDfa::is_match_line"]
    ex -- "no" --> re["re must match"]
    re --> acc["accept"]
    acc --> sup{"superset matches"}
    sup -- "no" --> no["no match"]
    sup -- "yes" --> exact{"exact"}
    exact -- "yes" --> yes["match"]
    exact -- "no" --> fv["fast_valid, then fast_ascii for an ASCII line"]
    fv --> gnu["GnuSet when the pattern refers back to a group"]
    gnu --> eng["Engine: search, whole line, or words"]
```

`Matcher::find_line(buf, at)` returns the start and the end, terminator
included, of the first selected line at or after `at`. Its candidates come
from `LineDfa::find`, from a `LitFinder` followed by a check of the line, or
from `shortest_match_at` of the `matchador` regex. A `LitFinder` is a
`haymdall::memmem::Finder` for one literal, and a `matchador` byte alternation for
more. `Matcher::find_at(line, at)` returns one match span in a line. When
no `GnuSet` decides, it builds its `Engine` on its first call, with the
translated regex as a prefilter, so a search that only selects lines never
builds it. `match_spans` collects every non-empty span and moves one byte
past an empty match.

Under `Scope::Words`, `words_from` accepts a match when neither the unit
before it nor the unit after it is a word unit, which
`locale::is_word_grep` defines as `_` or a letter or digit of the locale.
Otherwise it tries a shorter match at the same start, and then the next
match from one byte further on.

### Engines

`LineDfa` in `crates/search/gnu/src/regex/linedfa.rs` compiles a node into
byte instructions, with UTF-8 ranges split into byte sequences, and builds a
complete DFA over byte classes when the matcher is built. A line start and a
word boundary in the C locale become contexts of the states. The terminator
returns the DFA to its first state, so `find` scans a buffer of many lines
and restarts at each line. A state that only a few bytes leave skips ahead
with `memchr`, `memchr2`, or `memchr3` for 1 to 3 such bytes, and with a
256-entry table for up to 200. `build` returns `None` in a UTF-8 locale when
the node has a word assertion, and past `MAX_STATES` (3000) states,
`MAX_INSTS` (60,000) instructions, or `MAX_WORK` (6,000,000) steps.

`Engine` in `crates/search/gnu/src/regex/engine.rs` finds leftmost-longest
matches, and the test `leftmost_longest` pins that `a|ab` matches `ab`. A
node without backreferences compiles to a Pike VM program of `Set`, `Split`,
`Look`, and `Match` instructions. The VM keeps the earliest start and the
longest end for it. A node with backreferences runs a backtracker, first
with `QUICK_BUDGET` (20,000) steps and then with memoized states, and a state
evaluated after `MAX_EVAL_WORK` (2,000,000) evaluations yields no match. In
a UTF-8 locale, `align` moves a start inside a multibyte sequence to its
end.

`GnuSet` handles patterns that refer back to a group. `possible_backrefs`
picks the patterns that hold `\1` to `\9`, `Gre::new` in
`crates/search/gnu/src/regex/gnulib.rs` compiles each of them alone, and the
other patterns are joined with newlines into one more `Gre`. `select` asks
each `Gre` in turn, and `find` keeps the leftmost and then the longest span.
`Gre` keeps the states it has built in a thread-local cache per regex. The
cache is cleared when it holds more than 64 regexes, and the states of one
regex are cleared past `MAX_CACHED_STATES` (50,000).

| Constant | Value | Defined in |
| --- | --- | --- |
| `RE_DUP_MAX` | `0x7fff` | `crates/search/gnu/src/regex/syntax.rs`, `crates/search/gnu/src/regex/dfa.rs` |
| `BRACKET_NAME_BUF_SIZE` | 32 bytes of a `[:name:]`, `[=x=]`, or `[.x.]` | `crates/search/gnu/src/regex/syntax.rs` |
| `MAX_LITS`, `MAX_LEN`, `MAX_SET` | 64 literals, 16 bytes, 16 units per set | `crates/search/gnu/src/regex/literals.rs` |
| `MAX_STATES`, `MAX_INSTS`, `MAX_WORK` | 3000, 60,000, 6,000,000 | `crates/search/gnu/src/regex/linedfa.rs` |
| `MAX_INSTS` | 4,000,000 | `crates/search/gnu/src/regex/engine.rs` |
| `MAX_EVAL_WORK`, `QUICK_BUDGET` | 2,000,000, 20,000 | `crates/search/gnu/src/regex/engine.rs` |
| `MAX_TREE`, `MAX_CACHED_STATES`, `MAX_SET_REGS_STEPS` | 400,000, 50,000, 50,000,000 | `crates/search/gnu/src/regex/gnulib.rs` |
| Size and DFA limit, nest limit | `1 << 28`, 2000 | `crates/search/gnu/src/regex/translate.rs` |

## Locale and character classes

`Locale::from_env` reads the first non-empty value of `LC_ALL`, `LC_CTYPE`,
and `LANG`. `Locale::from_name` returns the C locale for `C`, `POSIX`, and a
name that does not exist. On macOS a name exists when
`/usr/share/locale/<name>` is a directory, and elsewhere when it holds no
`/`. The locale is UTF-8 when the codeset after `.` and before `@` is
`utf-8` or `utf8` in any case.

`CharClass` names the 12 POSIX classes from `alpha` to `blank`. Below `0x80`
it uses the ASCII tests of Rust, and above them it looks the unit up in the
ranges of `tables` in a UTF-8 locale and holds nothing in the C locale.
`to_upper` and `to_lower` look a unit up in the case maps.
`case_folded_counterparts` returns the other cases of a unit, and also checks
the 19 lowercase letters of `LONESOME_LOWER`, such as U+017F and U+0131,
whose uppercase form maps back to another letter. The test
`case_folding_matches_libc` pins that `s` folds to `S` and U+017F.

`is_word_grep` treats an invalid byte as a non-word unit, and `is_word_regex`
treats it as a word unit when its byte value is a letter or digit in
Latin-1. The test `classes_follow_locale` pins both.

## Tables

`crates/search/gnu/src/tables.rs` holds static sorted `(u32, u32)` arrays.

| Table | Contents | Read by |
| --- | --- | --- |
| `ALPHA`, `UPPER`, `LOWER`, `DIGIT`, `XDIGIT`, `SPACE`, `PUNCT`, `ALNUM`, `PRINT`, `GRAPH`, `CNTRL`, `BLANK` | Inclusive code point ranges of each class | `CharClass::contains` and `CharClass::ranges` through a binary search |
| `TO_UPPER` | 1450 pairs from a code point to its uppercase form | `locale::to_upper`, and `upper_changing` for `UnitSet::upper_preimage` |
| `TO_LOWER` | 1430 pairs from a code point to its lowercase form | `locale::to_lower` |

`DIGIT` and `XDIGIT` hold only ASCII ranges, and `BLANK` holds tab and space.

## Colors

`Colors::from_env` reads `GREP_COLORS` and `GREP_COLOR`.
`Colors::from_values` starts from the defaults, applies `GREP_COLOR` to both
match colors when it is made only of digits and `;`, and then parses
`GREP_COLORS`.

| Key | Field | Default |
| --- | --- | --- |
| `ms` | `selected_match` | `01;31` |
| `mc` | `context_match` | `01;31` |
| `mt` | Both match colors | |
| `fn` | `filename` | `35` |
| `ln` | `line_number` | `32` |
| `bn` | `byte_offset` | `32` |
| `se` | `separator` | `36` |
| `sl` | `selected_line` | empty |
| `cx` | `context_line` | empty |
| `rv` | `reverse` | off |
| `ne` | `no_erase` | off |

Entries are separated by `:`, and a value may hold only digits and `;`. The
parse stops at the first character that breaks those rules and keeps the
entries before it, and an unknown key is skipped. When `GREP_COLOR` still
sets a match color after `GREP_COLORS`, `from_values` returns the warning
`warning: GREP_COLOR='V' is deprecated; use GREP_COLORS='mt=V'`. `start`
writes `\x1b[<value>m` and `end` writes `\x1b[m`, each followed by `\x1b[K`
unless `ne` is set, and an empty value writes nothing. `term_allows_color`
holds when `TERM` is set, non-empty, and not `dumb`.

## Exclude patterns

`Excludes` keeps the patterns of files and of directories, each in two
lists that hold the same patterns. `skip_file` and `skip_dir` match a name
from the walk against the first list as a whole name, and a command-line
operand against the second list at the start and after every `/`. A list is
a sequence of segments, where a segment groups adjacent patterns of the same
kind and the same include or exclude sense.

1. A pattern without `?`, `*`, or `[` is a `Hash` pattern, kept with its
   backslashes removed and compared byte for byte.
2. Any other pattern is a `Pattern`, matched by `fnmatch`.
3. The last segment that matches decides. A name that no segment matches is
   excluded when the oldest segment is an include, so `--include` alone
   keeps only the names it matches.

`fnmatch` decodes the pattern and the name into units and fails when either
holds an invalid byte. It supports `?`, `*`, `\`, and brackets with ranges,
`[:class:]` names from `CharClass`, and `!` for negation, and `^` too unless
`POSIXLY_CORRECT` is set. An unknown class name, or one of 256 characters,
fails the match. `add_exclude_from` adds one pattern per line with trailing
white space removed and skips empty lines, and `add_exclude_dir` removes
trailing slashes.

## Output

`OutputConfig` writes the lines of the GNU printer into a `Vec<u8>`.

| Field | Effect |
| --- | --- |
| `prefix` | File name, line number, and byte offset before a line |
| `layout` | `only_matching`, `initial_tab`, and `null_after_name` |
| `offset_width` | Width to which line numbers and offsets are padded with spaces |
| `eol` | Terminator written after each line |
| `colors` | `Colors` when output is colored |
| `invert` | Inverted matching, which swaps the separators of `only_matching` and the line colors under `rv` |
| `binary_files` | `Binary`, `Text`, or `WithoutMatch` |
| `utf8` | Whether the locale is UTF-8 |

`write_line` writes the prefix fields with `:` after each field of a
selected line and `-` after each field of a context line, a NUL in place of
the separator after the file name under `null_after_name`, and a tab before
a non-empty line under `initial_tab`. Matches are colored with
`selected_match` or `context_match`, and the rest of the line with
`selected_line` or `context_line`, without a final `\r`. Under
`only_matching` each span gets its own line and prefix, whose byte offset is
the offset of the span. Outside `BinaryFiles::Text`, a line with an encoding
error in a UTF-8 locale is not written, and `write_line` returns
`LineOutcome::Suppressed`. `write_group_separator`, `write_count`, and
`write_file_name_line` write the group separator, the count of a file, and a
file name.

`offset_width` is the number of decimal digits of the file size, or of the
size plus one with line numbers, and 19, the digits of `i64::MAX`, when the
size is unknown. `strerror` cuts the ` (os error N)` suffix off an
`io::Error` text. `GOOD_READSIZE` is 96 KiB.
The tests in the same file pin `f1:2:two`, `f1-3-three`, ` 2:\ttwo`, the
byte offsets of `only_matching`, and the escapes of a colored match.

## Use under the hgrep name

`hrg` takes the `Personality::Grep` of `crates/app/hrg/src/app.rs` for the
`hgrep` name. With the default engine it builds a `hc-gnu` matcher, and it
builds the GNU printer unless `rg_only_output` is set in its parsed
arguments.

| `hc-gnu` item | Use in `hrg` | File |
| --- | --- | --- |
| `regex::Options`, `Dialect`, `Scope`, `PatternSet` | `build_gnu` builds the matcher from expression, operand, and file sources, and prints the warnings | `crates/app/hrg/src/matchers.rs` |
| `regex::Dialect` | `gnu_spec` picks `Basic`, `Extended`, or `Fixed` | `crates/app/hrg/src/hiargs.rs` |
| `regex::Matcher` | `GnuAdapter` implements the `Matcher` and `ParallelMatcher` traits of `hc-grep` on it | `crates/app/hrg/src/matchers.rs` |
| `regex::Matcher::find_line`, `match_spans` | `GnuExec for GnuAdapter` finds lines and spans | `crates/app/hrg/src/gnu_search.rs` |
| `output::OutputConfig`, `LineInfo`, `LineKind`, `LineOutcome`, `BinaryFiles` | The GNU printer writes lines, and a suppressed line leads to `binary file matches` | `crates/app/hrg/src/gnu_search.rs`, `crates/app/hrg/src/hiargs.rs` |
| `output::GOOD_READSIZE`, `offset_width`, `strerror` | Read size, number width, and error texts of the GNU search | `crates/app/hrg/src/gnu_search.rs` |
| `colors::Colors`, `term_allows_color` | `gnu_colors` reads the colors and prints the deprecation warning | `crates/app/hrg/src/hiargs.rs` |
| `exclude::Excludes` | `excludes_of` and `exclude_filter` for the walk, and the GNU walk and command-line operands | `crates/app/hrg/src/hiargs.rs`, `crates/app/hrg/src/gnuwalk.rs`, `crates/app/hrg/src/ordered.rs` |
| `locale::Locale::from_env` | `utf8_locale` decides once whether the locale is UTF-8 | `crates/app/hrg/src/hiargs.rs` |

`hc-find`, the implementation of `hfd`, uses `output::strerror` in `crates/search/find/src/walk.rs`.
[hgrep](hgrep.md) explains the search path of `hrg` that calls these items,
and [Searcher and printer](searcher-and-printer.md) explains the `hc-grep`
side of `GnuAdapter`.

## Tests

`crates/search/gnu/src/regex/gnu_suite.rs` holds table-driven cases.
`spencer_bre_ere_exit_status` runs the 862 `STATUS_CASES` of a pattern, a
dialect, an input, and a locale against an expected status.
`only_matching_output` runs 20 `ONLY_CASES`, `diagnostics_match_gnu` runs 34
`DIAG_CASES` of warnings and errors, and `foad1_backref_word_delim_ports`
runs 339 `PORT_CASES` of command lines through a small driver in the same
file. `matcher_is_thread_safe` checks that `Matcher` and `Excludes` are
`Send` and `Sync`, and `backref_multibyte_is_not_slow` runs a backreference
pattern over 13,000 lines.
