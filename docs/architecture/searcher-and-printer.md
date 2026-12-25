# Searcher and printer

`hc-grep` in `crates/search/grep` is the line search library behind the
ripgrep-style search of `hrg`, and `hc-internal` re-exports it as
`hc_internal::grep`. It depends on `haymdall`, `hc-par`, `matchador`, `memmap2`,
and `ninjson`. Outside the tests, each of its five public modules
uses only the modules above it in the table. `Flags` in
`crates/search/grep/src/lib.rs` is the `u32` bit set in which the builders of
every module keep their boolean options.

| Module | Path | Contents |
| --- | --- | --- |
| `bytes` | `crates/search/grep/src/bytes.rs` | `decode` and `decode_utf8` for UTF-8, and `debug_bytes` for escaped byte strings in messages |
| `matcher` | `crates/search/grep/src/matcher.rs` | The `Matcher` and `ParallelMatcher` traits, `Match`, `LineTerminator`, `ByteSet`, `Captures`, and `interpolate` |
| `regex` | `crates/search/grep/src/regex/` | `RegexMatcherBuilder` and `RegexMatcher`, a `Matcher` built on `matchador` |
| `searcher` | `crates/search/grep/src/searcher/` | `SearcherBuilder`, `Searcher`, the `Sink` trait, `BinaryDetection`, `MmapChoice`, `LineIter`, `LineStep`, and `split_chunks` |
| `printer` | `crates/search/grep/src/printer/` | The `Standard`, `Summary`, and `JSON` printers, `PathPrinterBuilder`, `ColorSpecs`, the hyperlink types, `Stats`, and `termcolor` |

A search joins the layers through three traits. The searcher asks a `Matcher`
where lines match, and reports every matching line and every context line to
a `Sink`. The printers are sinks, and the standard and summary printers write
to a `WriteColor`.

```mermaid
classDiagram
    class Matcher {
        <<trait>>
        find_at()
        new_captures()
        line_terminator()
        non_matching_bytes()
        find_candidate_line()
        parallel()
    }
    class ParallelMatcher {
        <<trait>>
        par_candidate_line()
        par_is_match()
        par_find_at()
        par_fork()
        par_literal()
    }
    class Sink {
        <<trait>>
        matched()
        context()
        context_break()
        binary_data()
        begin()
        finish()
        count_mode()
        matched_count()
    }
    class WriteColor {
        <<trait>>
        supports_color()
        set_color()
        reset()
        set_hyperlink()
    }
    RegexMatcher ..|> Matcher
    RegexMatcher ..|> ParallelMatcher
    StandardSink ..|> Sink
    SummarySink ..|> Sink
    JSONSink ..|> Sink
    NoColor ..|> WriteColor
    Ansi ..|> WriteColor
    Searcher --> Matcher : finds lines with
    Searcher --> Sink : reports lines to
    StandardSink --> WriteColor : writes to
    SummarySink --> WriteColor : writes to
```

The [architecture
document](https://github.com/riya-amemiya/matchador/blob/main/docs/architecture.md)
of `matchador` explains the engine that runs the patterns, and
[hgrep](hgrep.md) explains how `hrg` builds a matcher, a searcher, and a
printer from its command line. [Why hgrep and hfind outrun ripgrep and
fd](../hgrep-hfind-performance.md) explains when `FastLine` replaces the regex
for a single fixed string and how `hrg` coalesces parallel output in a 256 KiB
buffer, so this file does not repeat either.

## Bytes

`decode` reads one UTF-8 sequence from the start of a slice and returns
`Decoded::Char(char, len)`, `Decoded::Invalid(len)`, or `Decoded::Incomplete`.
One `match` on the slice handles ASCII, the three-byte leads `0xE1..=0xEC` and
`0xEE..=0xEF`, and the two-byte leads `0xC2..=0xDF` together with their
continuation bytes. Every other lead goes to `decode_general`, which checks
the narrower second-byte ranges of `0xE0`, `0xED`, `0xF0`, and `0xF4`, so an
overlong form, a surrogate, and a value above U+10FFFF come back as
`Invalid(1)`. An invalid sequence reports the length of its maximal subpart,
and a sequence cut by the end of the slice reports `Incomplete`. The tests in
the same file decode every scalar value and pin the invalid and incomplete
cases.

`decode_utf8` folds the result into `(Option<char>, usize)`. `debug_bytes`
writes a byte string as a quoted literal with `\0`, the ASCII escapes, and
`\xNN` for bytes that are not UTF-8. The error messages of the regex matcher
and the binary file messages of the standard printer use it.

## Matcher

A type that implements `Matcher` supplies `find_at` and `new_captures`, and
every other search method has a default built on those two. The searcher
reads four more methods.

| Method | Default | What the searcher does with it |
| --- | --- | --- |
| `line_terminator` | `None` | A matcher that returns a terminator never matches it, and when it equals the searcher's terminator and is not NUL, the searcher may search many lines at once |
| `non_matching_bytes` | `None` | A `ByteSet` of bytes no match contains, which also allows the many-line search when it holds the terminator |
| `find_candidate_line` | `shortest_match` as `LineMatchKind::Confirmed` | Finds the next matching line in a buffer of many lines |
| `parallel` | `None` | A `ParallelMatcher` for the search workers |

`ParallelMatcher` is a `Sync` trait whose search methods return
`Result<_, String>`. `par_fork` gives each worker its own copy of the
matcher, and `par_literal` returns the needle of a matcher that searches for
one fixed string, which the line counter uses. `LineMatchKind::Candidate`
exists only under `cfg(test)`, so every matcher outside the tests reports
confirmed lines.

`Match` is a byte range. `LineTerminator` is one byte or CRLF, and the
`as_byte` of CRLF is `\n`. `ByteSet` is a 256-bit set in four `u64` words.
`interpolate` expands `$1`, `$name`, `${name}`, and `$$` in replacement text.

## Regex matcher

`RegexMatcherBuilder` keeps its options as bits of `Config::flags`, from
`CASE_INSENSITIVE` to `WHOLE_LINE`, next to `size_limit`, `dfa_size_limit`,
`nest_limit`, the line terminator, and a banned byte. `UNICODE` is the only
bit set by default. `build_many` turns a list of patterns into a
`RegexMatcher`.

```mermaid
flowchart TD
    p["patterns"] --> fixed{"Config::is_fixed_strings"}
    fixed -- "yes" --> bf["build_fixed: escaped alternation and literal list"]
    fixed -- "no" --> join["build_regex: each pattern in a non-capturing group"]
    join --> parse["ast::Parser"]
    parse --> smart["AstAnalysis decides smart case"]
    smart --> tr["hir::Translator builds Hir and text edits"]
    tr --> ban["hir::ban_check"]
    ban --> strip["hir::strip for each terminator byte"]
    strip --> edits["hir::apply_edits rewrites the pattern"]
    bf --> wrap["WHOLE_LINE or WORD wrapper"]
    edits --> wrap
    wrap --> build["matchador::RegexBuilder::build"]
    build --> nm["hir::non_matching_bytes"]
    build --> anchor{"hir::has_anchor_haystack"}
    anchor -- "yes" --> nolt["matcher has no line terminator"]
    anchor -- "no" --> lt["matcher keeps the configured terminator"]
    lt --> fast{"fixed path, one non-empty literal, no WORD or WHOLE_LINE"}
    fast -- "yes" --> fl["FastLine over haymdall::memmem::Finder"]
```

`build_fixed` escapes every pattern with `matchador::escape`, joins them into
`(?u-ix:...)`, and keeps their bytes as the literal list. With no pattern the
body is `[a&&b]`, an empty class, so the matcher matches nothing.

`build_regex` parses the joined patterns with its own `Parser` in
`crates/search/grep/src/regex/ast.rs`, and uses the parse for three answers
about the pattern itself.

1. `AstAnalysis` records whether the pattern has a literal and whether a
   literal is uppercase. Smart case turns on case-insensitive matching only
   when a literal exists and none is uppercase, so the `S` of `\S` does not
   count.
2. `Translator::translate` in `crates/search/grep/src/regex/hir.rs` builds an
   `Hir` and records an `Edit` for every part of the text that could match a
   terminator. A dot becomes `[^\x0A]`, a class becomes `[...&&[^\x0A]]`, and
   a literal terminator becomes `[a&&b]`, so the regex that `matchador` compiles
   can never match the terminator.
3. `hir::non_matching_bytes` computes the `ByteSet` that the searcher reads,
   and `hir::has_anchor_haystack` finds `\A` and `\z`, and `^` and `$` outside
   multi-line mode. A matcher with such an anchor reports no line
   terminator, and its non-matching bytes lack `\n`, so with `\n` as the
   terminator the searcher runs it on one line at a time.

`hir::strip` refuses a literal that holds a terminator, and a class that
holds nothing but a terminator. A class that holds other bytes loses the
terminator, so `a|\n` matches `a` and not a line break. `hir::ban_check`
refuses a pattern that can only match the banned byte, which `hrg` sets to
NUL when binary detection is on. The parser stops at a nesting depth of
10,000. When the parser fails or a check refuses the pattern,
`Config::syntax_error` first compiles the joined text with `matchador` and a size
limit of 0, and a syntax error of `matchador`, when there is one, is the error
that the build returns.

| `ErrorKind` | Message |
| --- | --- |
| `Regex` | The text of the `matchador` error, or `compiled regex exceeds size limit of N` for `CompiledTooBig` |
| `NotAllowed` | `the literal "\n" is not allowed in a regex` |
| `InvalidLineTerminator` | `line terminators must be ASCII, but "\xff" is not` |
| `Banned` | `pattern contains "\0" but it is impossible to match` |

`WHOLE_LINE` wraps the pattern in `(?m:^)(?:...)(?m:$)`, and `WORD` wraps it
in `\b{start-half}(?:...)\b{end-half}`. The build raises `nest_limit` by 16 for
the wrapper. `find_at`, `shortest_match_at`, and the candidate line search
use `FastLine` when the matcher has one, and the `matchador::Regex` otherwise.
`par_fork` clones the matcher.

## Searcher

`SearcherBuilder` sets the line terminator, inverted matching, line numbers,
multi-line mode, before and after context, passthru, the memory map choice,
BOM sniffing, stopping at the first line that does not match after a match,
a match limit, and a transcoder. A built `Searcher` takes its binary
detection from `set_binary_detection`. The builder methods for binary
detection, a heap limit, and the parallel search exist only under
`cfg(test)`. Line numbers, BOM sniffing, and the parallel search are on by
default, the terminator is `\n`, `MmapChoice` is off, and `BinaryDetection`
is `None`. `build` sets both context sizes to 0 under passthru. A `Searcher`
keeps a `LineBuffer`, a multi-line buffer, and a file buffer in `RefCell`s
and reuses them for every file it searches.

`check_config` refuses a matcher whose line terminator differs from the
searcher's with `ConfigError::MismatchedLineTerminators`, and a heap limit
of 0 without memory maps with `ConfigError::SearchUnavailable`.

### From a file to the sink

```mermaid
flowchart TD
    path["search_path opens the file"] --> file["search_file"]
    file --> regular{"regular file"}
    regular -- "no" --> stream["search_reader or the multi-line buffer"]
    regular -- "yes" --> raw["read_raw"]
    raw --> size{"1 MiB or more and the map succeeds"}
    size -- "yes" --> map["memmap2 map with WillNeed advice"]
    size -- "no" --> buf["read into the reused file buffer"]
    map --> sem{"MmapChoice::slice_semantics and no transcoding"}
    buf --> sem
    sem -- "yes" --> slice["SliceByLine or MultiLine over the bytes"]
    sem -- "no" --> dec["decode_contents: transcoder or BOM"]
    dec --> rsem["MultiLine or search_reader_semantics"]
    stream --> rbl["ReadByLine over LineBufferReader, or MultiLine"]
```

`read_raw` maps a regular file of `MMAP_THRESHOLD` (1 MiB) or more whatever
`MmapChoice` says, and reads a smaller file into the reused file buffer.
`MmapChoice` picks only how the bytes are searched. `slice_semantics` holds
when the choice is on and the target is not macOS, and then the bytes are
searched as one slice. Otherwise they are searched with the semantics of the
line buffer, as if they were read from a stream.

`decode_contents` hands the bytes to the transcoder when one is set and it
returns `Some`. Otherwise, with BOM sniffing on, it decodes UTF-16 after an
`FF FE` or `FE FF` mark to UTF-8, and skips the three bytes of a UTF-8 mark.
`search_reader` does the same for a stream. It reads the whole stream when a
transcoder is set, and otherwise `decoding_reader` peeks at three bytes for a
mark before it hands the stream to the line buffer.

### Line buffer and binary detection

`LineBuffer` in `crates/search/grep/src/searcher/line_buffer.rs` starts with
`DEFAULT_BUFFER_CAPACITY` (64 KiB). `fill` moves the unconsumed tail to the
front, reads, and exposes the bytes up to the last terminator it has read. A
read without a terminator makes it read again, and a full buffer grows by
twice its length. A heap limit caps that growth, and reaching the cap
returns the error `configured allocation limit (N) exceeded`.
`BinaryDetection::quit(byte)` makes `fill` stop at the first such byte and
report its offset. `BinaryDetection::convert(byte)` replaces every such byte
with the terminator and reports the first offset. When `fill` rolls the buffer,
`Core::roll` keeps the lines that before-context may still need.

`SliceByLine` and `MultiLine` check the first `DEFAULT_BUFFER_CAPACITY` bytes
of a slice for the binary byte before they search. After that,
`Core::detect_binary` checks each line that reaches the sink. `ReadByLine`
learns of a binary byte from the read that brings it in.

### Reader semantics over memory

`search_reader_semantics` searches bytes that are already in memory and
gives the sink the same calls that reading them through the line buffer
would give. The test `guarded_search_matches_reader` compares the two
without a NUL byte and with NUL bytes at 13 offsets, with and without a long
line, and with context, inverted matching, a match limit, both binary
detection modes, and the parallel search.

1. With a heap limit, which only the tests set, `read_by_line` feeds the
   bytes through the line buffer with a `VirtualReader`. Its first read
   returns three bytes when no BOM was found, the size of the peek of
   `decoding_reader`, so the reads end at the same offsets as for a stream.
   The test above uses this path as its reference.
2. Without binary detection, the bytes are searched as one slice.
3. When the sink accepts bulk counting, `count_reader_semantics` counts the
   lines.
4. Otherwise the guarded search runs over the whole buffer in regions of
   `GUARD_STEP` (1 MiB). `parallel::check_region` returns `Region::Binary`
   when a region holds the binary byte, and `Region::LongLine` when a window
   of `DEFAULT_BUFFER_CAPACITY / (max_context + 3) / 2` bytes holds no
   terminator. Each step searches up to the last terminator that lies at
   least `DEFAULT_BUFFER_CAPACITY` bytes before the end of the checked part,
   or to the end when the whole buffer is checked. A binary region, or a
   long line with a binary byte after it, ends the guarded search with
   `Flow::Replay`. The `Replay` sink counts the match, context, and break
   calls it has passed on, and `read_by_line` then searches again from the
   start while `Replay::pass` drops that many calls. A long line without a
   binary byte after it turns the guard off for the rest of the buffer.

### Parallel search

`Searcher::can_parallelize` holds when the parallel search is on, the buffer
holds at least `PARALLEL_THRESHOLD` (4 MiB), the calling thread is not a
helper of `hc-par`, and `hc_par::threads` is more than one. `split_chunks`
cuts the buffer into chunks that end on terminators. The search then takes a
lease of up to one helper per thread, at most one per chunk, from `hc-par`,
as [parallel.md](parallel.md) describes, and searches on the calling thread
alone when the lease grants no helper. `chunk_size` is the length
divided by 64 chunks per thread, clamped between 1 MiB, or the threshold
when it is smaller, and 16 MiB. The guarded search uses chunks of at least
`DEFAULT_BUFFER_CAPACITY`.

```mermaid
sequenceDiagram
    participant Main as Calling thread
    participant Shared as parallel::Shared
    participant Worker as hc-par helper
    Main->>Worker: spawn one worker per leased helper in hc_par::scope
    loop each chunk
        Worker->>Shared: claim the next chunk within the window
        Worker->>Worker: check_region, then search_chunk or search_lines_chunk
        Worker->>Shared: store matching line ranges and line counts
    end
    loop chunks in order
        Main->>Shared: take chunk k, waiting on the condition variable
        Main->>Main: Core feeds the lines to the sink in order
    end
    Main->>Shared: finish sets the stop flag
```

`Shared::claim` hands out chunk `k` only while `k` is less than the index of
the next chunk the calling thread will take plus the thread count, so the
stored results stay bounded. Each worker forks the matcher with `par_fork`
and catches a panic as the error `search worker panicked`. A worker searches
its chunk with `par_candidate_line` when the matcher may search many lines
at once, and tests each line with `par_is_match` otherwise. It stores the
matching line ranges in a `ChunkOut`, and with line numbers on, the count of
terminators before each of them.

The calling thread runs the same `Core` as the sequential search, with a
`parallel::Feed` as its source of matching lines. `Core` therefore handles
context, passthru, the match limit, and binary detection in one place, and
the feed turns the stored counts into absolute line numbers. The tests
`parallel_matches_sequential` and `parallel_per_line_matches_sequential`
compare the output of the parallel search with the sequential one.

### Counting

When the searcher runs without passthru, without stopping at a non-matching
line, without a match limit, and with a matcher that may search many lines
at once, it asks the sink for a `SinkCount`. A sink that answers `Lines` or
`LinesAndMatches` receives one `matched_count` call per file in place of a
`matched` call per line. `count_chunk` counts the lines of a chunk with
`find_candidate_line`, and counts the matches of each line with
`count_matches_at` when the sink wants them, at least one per line.

When only lines are counted and the matcher searches for one fixed string of
1 to 4 bytes without the terminator, `bitcount::literal_line_counts` counts
on `aarch64` and `x86_64` without a regex. It loads 64-byte blocks, builds a
bitmask of the terminator and of each needle byte with NEON or SSE2
compares, and combines the shifted masks into the positions where the needle
starts. One addition with carry over the masks marks every line that holds
no needle start. The tail is padded with a byte that is neither the
terminator nor in the needle. `count_byte` counts terminators with one `u8`
counter per byte lane over groups of `BLOCK * 255` bytes, the most that a
lane can count before it overflows.

In the convert mode, a count copies each chunk with the binary byte replaced
by the terminator, as the line buffer does. A guarded count gives up when a
chunk holds the binary byte. `count_reader_semantics` then searches through
the line buffer in the quit mode, and counts again with the byte converted
in the convert mode.

### Context and multi-line search

`Core` in `crates/search/grep/src/searcher/core.rs` sends before-context
lines, after-context lines, and a `context_break` between groups that do not
touch. After the match limit, a matching line inside the after context is
sent as a match. Line numbers come from counting terminators since the last
counted position, or from the line number that the parallel feed reports
when that position is closer.

`Searcher::multi_line_with_matcher` holds only when multi-line mode is on
and the matcher may match the terminator, that is, when neither its line
terminator nor its non-matching bytes rule the terminator out. `MultiLine`
then searches the whole input as one slice, so a stream is read into the
multi-line buffer first. Each match grows to the whole lines it touches, and
a match whose lines touch the previous one extends it, so one `SinkMatch` can
hold many lines. An empty match moves the search one byte forward.

## Printers

The printers implement `Sink`. `Standard`, `Summary`, and `JSON` write
through a `CounterWriter`, which counts the bytes of the current search and
of all searches for the separators and for `Stats`. They find the matches
inside a reported range with `find_iter_at_in_context`. It searches the line
without its terminator, or in multi-line mode the range and at most
`MAX_LOOK_AHEAD` (128) bytes after it, and stops at the first match that
starts at or after the end of the range.

| Printer | Built by | Output |
| --- | --- | --- |
| `Standard` | `StandardBuilder` | Lines with an optional path, line number, column, and byte offset |
| `Summary` | `SummaryBuilder` | One of the six `SummaryKind`s per file |
| `JSON` | `JSONBuilder` | One JSON message per line of output |
| `PathPrinter` | `PathPrinterBuilder` | One path per entry, colored and linked, followed by a terminator |

### Standard

`StandardSink::matched` collects the positions of the matches only when a
setting needs them: a colored match, the column, a replacement, one line per
match, only the matching parts, or statistics. Without them, `sink_fast`
writes the prelude and the line. Before the first line of a search,
`write_search_prelude` writes `separator_search` when an earlier search
wrote output, and the path line when headings are on. The prelude writes the
path unless headings are on, then the line number, the column of the match
counted from 1, and the byte offset. `:` follows each field of a matching
line and `-` each field of a context line, and a path terminator replaces
the separator after the path. `context_break` writes `--`.

A line longer than `max_columns` bytes becomes `[Omitted long matching
line]`, `[Omitted long context line]`, or `[Omitted long line with N
matches]`. With the preview on, the line is cut after `max_columns` grapheme
clusters, which `grapheme_len` finds with a `\p{gcb=...}` regex of `matchador`,
and ends in ` [... omitted end of long line]` or ` [... N more matches]`.
`finish` writes `WARNING: stopped searching binary file after match (found
"\0" byte around offset N)` for the quit mode and `binary file matches
(found "\0" byte around offset N)` for the convert mode, only when the file
had a match. In the convert mode the sink stops at the first line it is
given after the searcher has reported the binary byte.

### Summary

| `SummaryKind` | Writes | Stops at the first match |
| --- | --- | --- |
| `Count` | Path, separator, and the number of matching lines | No |
| `CountMatches` | Path, separator, and the number of matches from `Stats` | No |
| `PathWithMatch` | The path of a file with a match | Yes, without statistics |
| `PathWithoutMatch` | The path of a file without a match | No |
| `QuietWithMatch` | Nothing | Yes, without statistics |
| `QuietWithoutMatch` | Nothing | No |

`Count` and `CountMatches` leave out files with no match unless
`exclude_zero` is off. A file that the quit mode stopped at a binary byte
writes nothing, and its match count is set to 0. `SummarySink::count_mode`
answers `Lines` for `Count`, `PathWithoutMatch`, and `QuietWithoutMatch`,
`LinesAndMatches` when statistics are on, and `None` in multi-line mode.

### JSON

`JSONSink` writes one object per line, with `type` set to `begin`, `match`,
`context`, or `end` and the payload in `data`. `begin` carries the path.
`match` and `context` carry `path`, `lines`, `line_number`, `absolute_offset`,
and `submatches`, whose entries hold `match`, an optional `replacement`,
`start`, and `end`. `end` carries `path`, `binary_offset`, and the `Stats` of
the file. Text that is valid UTF-8 is written as `{"text": ...}`, and other
bytes as `{"bytes": ...}` in standard base64, which `base64_standard` in the
same file encodes. `begin` waits for the first match or context line unless
`always_begin_end` is on, and a file without output writes no `end`.

The messages, `Stats`, and its `NiceDuration` implement `ToJson` of
[ninjson](https://github.com/riya-amemiya/ninjson). `Json::write_message`
clears the `line` buffer that the printer keeps, appends the message to it
with `ninjson::append`, or with `ninjson::append_pretty` when `pretty` is on,
adds the newline, and hands the line to the writer in one `write_all`.

### Colors and hyperlinks

A `UserColorSpec` reads `type:spec:value`. The type is `path`, `line`,
`column`, `match`, or `highlight`. The spec is `fg`, `bg`, `style`, or `none`.
A color is a name from black, blue, green, red, cyan, magenta, yellow, and
white, an ANSI 256 number in decimal or `0x` hex, or an `r,g,b` triple.
`ColorSpecs::new` merges the specs in order, and `none` clears a type.
`default_color_specs` colors paths magenta, or cyan on Windows, line numbers
green, and matches bold red. `highlight` colors a matching line around its
matches.

`Ansi::set_color` writes `\x1B[0m`, then the styles, then each color: a basic
color as `3N` or `4N`, an intense basic color and a 256-color number as
`38;5;N` or `48;5;N`, and RGB as `38;2;R;G;B` or `48;2;R;G;B`. `NoColor`
writes no escape and reports no support for colors or hyperlinks.

`HyperlinkFormat` parses either an alias or a template with `{host}`,
`{wslprefix}`, `{path}`, `{line}`, and `{column}`, and `{{` and `}}` for
braces. A template needs `{path}`, needs `{line}` when it has `{column}`, and
starts with a URL scheme. The aliases are `cursor`, `default`, `file`,
`grep+`, `kitty`, `macvim`, `none`, `textmate`, `vscode`, `vscode-insiders`,
and `vscodium`, kept sorted for a binary search. `HyperlinkPath::from_path`
canonicalizes the path on Unix and percent-encodes every ASCII byte outside
letters, digits, and `/:-._~`. `Interpolator` writes an OSC 8 link,
`\x1B]8;;URI\x1B\\`, only to a writer that supports both colors and
hyperlinks. The prelude of each line opens a link when the format uses
`{line}` or headings are off, and otherwise the heading path carries the
link. `{line}` and `{column}` fall back to 1.

## Limits

| Constant | Value | Defined in | Effect |
| --- | --- | --- | --- |
| `DEFAULT_BUFFER_CAPACITY` | 64 KiB | `crates/search/grep/src/searcher/line_buffer.rs` | First size of the line buffer, binary check of a slice, and margin of the guarded search |
| `MMAP_THRESHOLD` | 1 MiB | `crates/search/grep/src/searcher/mod.rs` | Smallest regular file that `read_raw` maps |
| `PARALLEL_THRESHOLD` | 4 MiB | `crates/search/grep/src/searcher/mod.rs` | Smallest buffer that the parallel search splits |
| `GUARD_STEP` | 1 MiB | `crates/search/grep/src/searcher/mod.rs` | Region of the guarded search |
| `Searcher::chunk_size` | length / (threads * 64), from 1 MiB to 16 MiB | `crates/search/grep/src/searcher/mod.rs` | Size of a parallel chunk |
| `count_sequential` piece | 1 MiB | `crates/search/grep/src/searcher/parallel.rs` | Chunk of a guarded or converted count on one thread |
| `BLOCK`, `MAX_NEEDLE` | 64 bytes, 4 bytes | `crates/search/grep/src/searcher/bitcount.rs` | Block of the bitmask count and longest needle it counts |
| `GROUP` | `BLOCK * 255` | `crates/search/grep/src/searcher/bitcount.rs` | Bytes counted by `u8` lanes before they are summed |
| `MAX_LOOK_AHEAD` | 128 bytes | `crates/search/grep/src/printer/mod.rs` | Bytes after a multi-line range that the printers search |
| `size_limit`, `dfa_size_limit` | 100 MiB, 1000 MiB | `crates/search/grep/src/regex/mod.rs` | Limits passed to `matchador::RegexBuilder` |
| `nest_limit` | 250, plus 16 at the build | `crates/search/grep/src/regex/mod.rs` | Nesting passed to `matchador::RegexBuilder` |
| `Parser` depth | 10,000 | `crates/search/grep/src/regex/ast.rs` | Deepest group or class that the parser accepts |
| `DecimalFormatter::MAX_U64_LEN` | 20 | `crates/search/grep/src/printer/util.rs` | Digits of the largest line number or offset |
