# Regex engine

`hc-re`, in `crates/search/re`, is the regular expression engine of the
search crates. It takes the syntax of the `regex` crate, searches byte
slices, and returns the same leftmost-first matches. The crate root exports
`Regex`, `RegexBuilder`, `RegexSet`, `RegexSetBuilder`, `SetMatches`,
`SetMatchesIter`, `Match`, `CaptureLocations`, `Error`, and `escape`. It
reads its Unicode data from `runicode` and searches bytes and substrings with
`hc-memchr`. The `regex` crate is only a dev-dependency, which the tests and the
benchmark compare with.

| Crate         | What it builds with `hc-re`                                       |
| ------------- | ----------------------------------------------------------------- |
| `hc-grep`     | The matcher in `crates/search/grep/src/regex/mod.rs`              |
| `hc-gnu`      | Translated GNU patterns in `crates/search/gnu/src/regex/mod.rs`   |
| `hc-walker`   | Glob sets in `crates/search/walker/src/glob.rs`                   |
| `hc-fs`       | Ignore rule sets in `crates/search/fs/src/ignore.rs`              |
| `hc-pcre`     | The literal search of its prefilter, see [pcre.md](pcre.md)       |
| `hc-internal` | Re-exports the crate as `hc_internal::re`                         |

[searcher-and-printer.md](searcher-and-printer.md) shows how `hc-grep` drives
the matcher, [gnu-grep-compatibility.md](gnu-grep-compatibility.md) how GNU
patterns reach it, and [walker.md](walker.md) how globs and ignore rules
become sets. A single fixed string never reaches this crate in `hg`, as
item 5 of [hgrep-hfind-performance.md](../hgrep-hfind-performance.md)
explains. The module documentation at the top of
`crates/search/re/src/lib.rs` describes the literal searches step by step,
and this file gives the structure around them.

## Compilation

`Regex::compile` turns a pattern into one `Inner`, which clones of the
`Regex` share through an `Arc`.

```mermaid
flowchart TD
    pattern["pattern and Options"] --> parse["parse::parse"]
    parse --> hir["Hir and capture names"]
    hir --> nfa["nfa::compile forward"]
    hir --> rnfa["nfa::compile reverse"]
    hir --> literal["prefilter::literal"]
    hir --> split["split::Split::build"]
    hir --> pre["prefilter::build"]
    split --> choose{"lower score wins"}
    pre --> choose
    nfa --> fwd["Dfa fwd"]
    nfa --> afwd["Dfa afwd, anchored"]
    nfa --> pike["pike::Cache"]
    rnfa --> rev["Dfa rev, anchored"]
    choose --> fwd
```

1. `parse::parse` returns the `Hir` and the names of the capture groups, or
   `Error::Syntax`.
2. `nfa::compile` builds a forward and a reverse NFA under the same size
   limit. Either one over the limit gives `Error::CompiledTooBig`.
3. `anchored_start` holds when every branch starts with `\A` or with `^`
   outside multi-line mode. Such a pattern gets no prefilter and no split,
   and a search from an offset above 0 returns no match at once.
4. `prefilter::literal` holds when the whole pattern is one literal. A
   `memmem::Finder` then answers every search, and no automaton runs.
5. `exact` holds when the pattern is only a set of literals, none of which
   starts another, and has no assertion. The prefilter then returns the
   match itself.
6. `split::Split::build` looks for a literal that every match holds after a
   prefix, and `prefilter::build` for the literals that every match starts
   with. The prefilter is dropped when the split scores lower, and the split
   is dropped otherwise.
7. Three lazy DFAs share the NFAs: `fwd` runs unanchored unless the pattern
   is anchored and jumps with the prefilter or the split, `afwd` runs
   anchored forward from a candidate, and `rev` runs anchored backwards over
   the reverse NFA.

`RegexBuilder` starts with Unicode mode on, a nest limit of 250, a size
limit of 10 MiB, and a DFA size limit of 2 MiB. It sets the flags `i`, `m`,
`s`, `U`, `u`, `x`, and `R`, octal escapes, and the line terminator byte,
which is `\n` unless set.

## Parsing and the HIR

`parse::Parser` is a recursive descent parser over the characters of the
pattern. `Parser::enter` counts the depth of groups and bracketed classes,
and refuses a pattern deeper than the nest limit, which bounds the recursion
of the parser. An error message repeats the pattern with a caret under the
column of the error. Backreferences are refused.

`hir::Hir` has eight variants: `Empty`, `Literal` of bytes, `Class`, `Look`,
`Repeat`, `Capture`, `Concat`, and `Alt`. `Hir::concat` flattens nested
concatenations and joins adjacent literals into one, so `panicked` is one
`Literal`. Classes are resolved while parsing. `Class::Unicode` holds sorted
code point ranges and `Class::Bytes` holds byte ranges, which the parser
writes when the `u` flag is off. Bracket operators `&&`, `--`, and `~~`, `\p`,
and case folding run on `runicode::charset::CharSet` through `unicode.rs`. A
literal under the `i` flag becomes the class of its case forms. `.` leaves
out the line terminator, or `\r` and `\n` under the `R` flag.

`hir::Look` names the assertions: `Start` and `End` for `\A`, `\z`, and `^`
and `$` without `m`, `StartLf` and `EndLf` for `(?m:^)` and `(?m:$)`,
`StartCrlf` and `EndCrlf` for those under `R`, and `Word`, `NotWord`,
`WordStart`, `WordEnd`, `WordStartHalf`, and `WordEndHalf` in an ASCII and
a Unicode form. `Look::holds` decides an assertion from a `Kind` on each
side of a position. A `Kind` is either the edge of the haystack or the bits
`WORD`, `LF`, `CR`, and `TERM` of the byte there, where `TERM` marks the
configured line terminator.

## The NFA and UTF-8

`nfa::State` has seven variants. `Range` and `Sparse` consume one byte,
`Split` lists the next states in priority order, `Look` checks an
assertion, `Save` records a capture slot, `Match` carries the index of the
pattern that matched, and `Fail` matches nothing. The compiler builds each
state after its successors, and keeps the `Range` and `Sparse` states it
built in two hash maps, so equal suffixes become one state.

The forward NFA wraps the pattern in `Save` slots 0 and 1. The reverse NFA
reads each concatenation from its last item to its first and each literal
from its last byte, and leaves out the capture groups. `Compiler::finish`
gives the forward NFA an unanchored start: a `Split` that tries the pattern
before it consumes one more byte of any value, the form of a lazy
`(?s-u:.)*?` prefix.

`Compiler::add` counts the size of every state, `size_of::<State>()` plus 8
bytes for each range of a `Sparse` and 4 for each target of a `Split`, and
returns `TooBig` past the size limit. A counted repetition copies its
sub-NFA once for each count, so the limit is what bounds a pattern such as
`\w{1000}`.

`byte_classes` cuts the 256 byte values at every boundary of a `Range` or a
`Sparse`, and at the boundaries of word bytes and of `\n`, `\r`, and the
line terminator when an assertion reads them. Bytes in one class move every
state the same way, so a DFA row has one column for each class and one more
for the end of the input.

`utf8::sequences` turns code point ranges into sequences of byte ranges. It
leaves out the surrogates, cuts at `0x7F`, `0x7FF`, and `0xFFFF`, where the
encoded length changes, and then cuts at the boundaries of the continuation
bytes until each sequence is the product of its byte ranges. The forward
compiler merges consecutive sequences that share leading byte ranges into a
trie of `Sparse` states. The reverse compiler chains `Range` states that
read each sequence from its last byte and joins the chains with one
`Split`. A class that holds only ASCII becomes one `Sparse` or `Range`
state, and an empty class becomes the shared `Fail` state.

## The lazy DFA

A `dfa::Dfa` builds its states while it scans. Its `dfa::Cache` holds a
transition table of `u32`, one row of `stride` entries for each state,
where `stride` is the class count plus one. A state is the offset of its
row. Row 0 is the dead state and row 1 is the quit state. The two top bits
of an entry are flags: `MATCH` marks a transition out of a state that
matched, and `START` marks one into a state that is the start state again.
`UNKNOWN` fills a row until a transition is computed.

```mermaid
stateDiagram-v2
    [*] --> Start: start state of the context before the position
    Start --> Known: entry of the class of the next byte
    Known --> Known: entry without flags, next byte
    Known --> Computed: UNKNOWN entry
    Computed --> Known: closure and step, intern the new set
    Computed --> Cleared: memory over the DFA size limit
    Cleared --> Known: cache reset, scan goes on
    Cleared --> GaveUp: more than 16 clears in one scan
    Known --> Dead: DEAD entry
    Known --> GaveUp: quit entry
    Dead --> [*]
    GaveUp --> [*]: PikeVM takes over
```

`Dfa::transition` interns a `Key` of the context of the byte that led to the
state, the set of NFA states, and, for a set, the patterns that matched. A
state therefore knows the byte before it, and `Dfa::closure` evaluates each
`Look` with that byte on one side and the next byte on the other. The match
flag sits on the transition out of a matching state, so a match is reported
one byte late, after the assertions at its end have seen the byte that
follows. `kinds` drops the `Kind` bits that no assertion of the pattern
reads, so bytes that the pattern does not tell apart share one context and
one start state.

`Dfa::intern` charges `stride * 4 + (set + matched) * 8 + 64` bytes for each
new state. When the cache would pass the DFA size limit, it is reset, and
the scan goes on from the new state in the emptied cache. After more than
`CLEAR_LIMIT`, 16, resets in one scan, or when a state offset reaches
`MASK`, the scan returns `GaveUp`. The contexts of the DFA mark only ASCII
letters, digits, and `_` as word bytes, so a pattern with a Unicode word
boundary sends every byte from `0x80` up to the quit state, which returns
`GaveUp` too.

`scan_fwd` and `find_rev` follow entries without flags in an inner loop of
their own, which leaves only for an entry with a flag, an `UNKNOWN` entry,
or the end of the scan. A transition back into the same state, such as the
letters of `\w+` once the loop runs, goes to `stay` in `scan_fwd`, a
function kept out of line that steps over every byte with the same entry,
and to a loop of the same kind in `find_rev`. Keeping that loop out of the
main loop leaves the registers of the main loop to the common entries, so a
short scan, such as one path of a glob set, pays no more for each call than
the plain loop.

## Searching

```mermaid
flowchart TD
    call["Regex::find_at"] --> one{"whole pattern is one literal"}
    one -- yes --> memmem["memmem::Finder"]
    one -- no --> kind{"prefilter or split"}
    kind -- prefilter --> cand["Prefilter::find, next candidate"]
    cand --> afwd["afwd from the candidate"]
    afwd -- "no match, budget left" --> cand
    afwd -- "budget spent" --> fwd
    kind -- split --> inner["memmem the inner literal, rev of the prefix"]
    inner --> afwd2["afwd from the leftmost start"]
    afwd2 -- "no match" --> fwd
    kind -- neither --> fwd["fwd finds the end"]
    fwd --> rev["rev finds the start"]
    afwd -- GaveUp --> pike["PikeVM"]
    afwd2 -- GaveUp --> pike
    fwd -- GaveUp --> pike
    rev -- "GaveUp or no start" --> pike
```

| Path                   | When                                        | What runs                                         |
| ---------------------- | ------------------------------------------- | ------------------------------------------------- |
| `literal` of `Inner`   | The pattern is one literal                  | `memmem` alone                                    |
| `exact` of `Inner`     | The pattern is a set of literals            | The prefilter, whose literal is the match         |
| `Inner::find_prefixed` | A prefilter on the start of every match     | `afwd` from each candidate                        |
| `Inner::find_split`    | A split                                     | `memmem`, `rev` of the prefix, then `afwd`        |
| `Inner::find_within`   | A pattern without either, and the fallbacks | `fwd` to the end of the match, `rev` to its start |
| `Inner::pike`          | A DFA gave up                               | The PikeVM from the same offset                   |

A prefilter that finds a candidate costs one anchored scan, which can read
far past the candidate before it fails. `find_prefixed` gives these scans a
budget of twice the rest of the haystack plus `BUDGET`, 1024 bytes, and
when they spend it, the search goes on with `find_unanchored`. That search
reads the haystack once forward, and then back from the end of the match,
never past the offset where it began. A haystack whose candidates all fail
late therefore costs a linear search, not one long scan for each
candidate. `fwd` also jumps with the prefilter or the split: a transition
with the `START` flag, taken while no match is pending, asks `Skip::next`
for the next candidate and restarts from there.

A scan from a candidate does not read again the bytes that the literal
search already compared. When the prefilter is one `Substring`, every match
starts with its literal, so `find_prefixed` hands the literal to `scan_fwd`
through `Prefixed`, and the scan starts after the literal in the state that
the literal leads to from the start state. `Dfa::after` steps over the
literal once for each context and keeps the state in `Cache::after`. When
a step meets a match, a return to the start, the dead or the quit state, or
a reset of the cache, it answers `DEAD`, and the scan reads the literal as
before.
The split skips the same way through `Past`, as
[The inner literal split](#the-inner-literal-split) describes.

The `Substring` prefilter and the literal of a split take their candidates
through the `Ahead` of the prefilter memo. The first call of a search call
runs `Finder::find` alone, so a search that needs one candidate costs one
literal search. A later call takes up to `AHEAD`, 32, places at once from
`Finder::find_many` and answers the calls after it from that batch, so a
haystack in which most candidates fail costs one batch for each 32
candidates instead of one literal search for each.
`Matches::count` of a pattern that is one literal counts the places that
`find_many` writes, skipping the places that overlap the match before.

Before a search call borrows a cache, `Inner::find`, `Inner::shortest`, and
`Inner::is_match` look for the first literal that a match needs, through
`Prefilter::first` where `Prefilter::direct` allows it or through
`Split::literal`. A haystack without that literal costs one literal search,
and a pattern that is only literals is found without a cache.
`shortest_match` and `is_match` run the forward DFA with `earliest` and stop
at the first match state. `Matches::count` counts the ends of the matches
with `Inner::find_end`, which skips the reverse scan.

## The PikeVM and capture groups

`pike::search` keeps the threads of one position in a `SparseSet`, in
priority order, with one row of capture slots for each NFA state. It adds
the start state at each position until a thread matches, and a thread that
matches drops the threads of lower priority. Unicode word boundaries decode
the UTF-8 character on each side of the position and ask
`unicode::is_word_char`. Next to an invalid sequence, `\B` fails,
`\b{start-half}` needs a valid non-word character or the edge before the
position, `\b{end-half}` needs one after it, and `\b`, `\<`, and `\>` count
the invalid sequence as a non-word character.

`Regex::captures_read_at` finds the span of the match with the DFAs first,
and then runs the PikeVM anchored on that span alone. When the PikeVM does
not end at the same place, the locations hold only group 0.

## Literals and prefilters

`prefilter::seq` collects the literals that every match starts with. A class
of up to `MAX_CLASS`, 16, code points expands into its characters. An
alternation gathers up to `MAX_GATHERED`, 1024, literals, and when it holds
more than `MAX_LITERALS`, 64, it cuts each one to its first `MAX_KEPT`, 4,
3, or `MIN_KEPT`, 2, bytes, the longest cut that leaves at most 64. A
concatenation multiplies the literals of its items up to 64, and cuts every
literal at `MAX_LENGTH`, 16, bytes. A repetition with a minimum of 0 adds an
empty literal and ends the literals there, and a pattern whose literals
include an empty one gets no prefilter.

`prefilter::build` sorts the literals, leaves out each one that starts with
another unless the pattern also has a split, and picks the first kind of
`Prefilter` whose condition holds.

| Kind        | Condition                                                                           | Search                                                              |
| ----------- | ----------------------------------------------------------------------------------- | ------------------------------------------------------------------- |
| `Byte1`     | One literal of one byte                                                             | `memchr`                                                            |
| `Substring` | One literal of more bytes                                                           | `memmem::Finder`                                                    |
| `Byte2`, `Byte3` | Two or three literals of one byte                                              | `memchr2`, `memchr3`                                                |
| `Multi`     | More literals of one byte                                                           | Three tables of 64-bit masks, one for each of the first three bytes |
| `Rare`      | One offset holds at most 3 bytes in all literals, whose `frequency` sums to `RARE`, 60, or less | `memchr` at that offset, `Multi` checks each place      |
| `Set`       | At most `MAX_SET`, 4, literals of `MIN_SET_LENGTH`, 3, bytes or more                | One `memmem::Finder` for each literal                               |
| `Columns`   | Two offsets give at most 12 byte pairs, see [Columns](#columns)                     | Byte pairs at two offsets                                           |
| `Multi`     | Every other set                                                                     | The tables of `Multi` at each position                              |

`frequency` gives each byte a fixed weight, 150 for the space and 90 for
`e`, down to 1 for the bytes outside printable ASCII, and `rate` multiplies
the two lowest weights of a literal of two bytes or more. A `Rare` whose
bytes sum above `COMMON`, 4, also gets a `Dense` search, which is a `Set` of
up to `MAX_DENSE_SET`, 3, literals or `Columns`. The search counts the
candidates that fail in the first `SAMPLE`, 2048, bytes that it reads of
each stretch up to the next multiple of `WINDOW`, 32 KiB, and gives the rest
of the stretch to the dense search once they reach its quota. The quota is
`SAMPLE` times the literals over `SET_GAP`, 400, or times the byte pairs
over `COLUMNS_GAP`, 800. A haystack shorter than `SAMPLE` runs `memchr`
alone. The counts live in the `Stretch` of a `prefilter::Memo`, which the
search cache holds. The reset before each search call clears the rest of
the memo and keeps the stretch, so a caller that searches one haystack line
by line counts each stretch once.

## The inner literal split

`split::Split` serves a pattern such as `\w+@\w+\.com`, which has no literal
at its start. `Split::build` looks at the items of the top concatenation
after the first one. It prefers a literal that does not overlap itself and
holds a byte that no item before it can match. The search finds the
literal with `memmem`, runs a reverse DFA of the items before it back from
there, and jumps to the leftmost start that the reverse DFA reaches. The
byte outside the prefix stops every reverse scan at the previous occurrence,
so the reverse scans read each byte at most once.

`Split::build` also records the bytes that a match of the prefix can end
with, and whether the prefix can match the empty string. Unless it can, an
occurrence of the literal at the offset where the search began, or after a
byte that is not one of them, cannot follow a match of the prefix, so it
costs no reverse scan. A split whose literal holds a byte outside the
prefix is exact: every start that the reverse DFA reaches from an occurrence
gives a match that ends at the same place. The forward scan therefore asks
the reverse scan for the first start that it meets, the one nearest to the
literal, instead of the leftmost one, since the reverse scan from the end
of the match finds the leftmost start later. When the forward scan jumps to
that start, `Past` also hands it the end of the literal, and the scan starts
there in the state that `Dfa::after` computes from the bytes up to that end
and keeps in `Cache::past` for each context. A pattern with a Unicode word
boundary skips this, because its states depend on more than the byte before
them.

When every byte of the literal can occur in the prefix, `Split::build`
takes the literal only when the prefix cannot match a space and the literal
has three bytes or a byte rated `RARE` or less, and the reverse DFA runs
`prefixes` of the prefix, every string that a match of the prefix starts
with. The score of a split is `rate` of its literal times `SPLIT_COST`, 8, so
a split replaces a prefilter only when its literal is much rarer than the
literals of the prefilter.

## Columns

`columns::Columns` searches literals that hold no rare byte. It picks two
byte offsets that every literal covers, the pair whose cost is lowest, and
keeps the byte pairs of the literals at those offsets as up to `MAX_TERMS`,
12, terms. A column in which the literals differ only in ASCII case is
compared with `0x20` set, so one term covers both cases. `scan` compares a
block of up to `STEP`, 128, positions in one loop whose length is known
only at run time, a form that the compiler turns into vector instructions,
and `Multi` confirms each candidate. `Seen` keeps the candidates of the
last block, so a later search in the same block does not compare it again.
A rest of the haystack of at most `BRIEF`, 64, bytes, such as one line, is
compared in one pass by `brief` over a copy that zeros follow.

## Pattern sets

`RegexSet` compiles its patterns into one NFA with `nfa::compile_set`, in
which the match state of each pattern carries its index, and scans the
haystack once with a DFA built by `Dfa::set`. That DFA keeps every thread
past a match, so a state entered through a match lists the patterns that
matched. When every pattern ends with `\z`, the NFA is compiled backwards
and the scan runs anchored from the end of the haystack. Otherwise it runs
forward, anchored when every pattern starts with `\A`. `Dfa::scan_set`
stops once every pattern is marked. When the DFA gives up,
`SetInner::fallback` builds one `Regex` for each pattern, once and without a
size limit, and searches with those for the patterns not yet marked.

## Caches and threads

The DFA caches, the PikeVM cache, the slots, and the prefilter memo of one
search form one `Cache`, boxed so that moving it moves one pointer. Each
thread keeps the caches of up to `SLOTS`, 8, regexes in a thread-local
`Slots`, keyed by the address of the shared `Inner`, and a weak reference
keeps that address from passing to another regex while the slot holds it.
The slot of a dropped regex goes to the next regex that needs one. A cache
that finds no slot goes to the `Mutex<Vec<Cache>>` pool of its regex. A
search call borrows the cache where the slot holds it, and a match iterator
takes the cache out until it is dropped, so a search inside its loop does
not reset what the prefilter remembers of the haystack. `RegexSet` keeps
its caches the same way in a slot table of its own.

## Unicode classes

`unicode::property` reads `\p{...}` and `\P{...}`. It splits a `key=value`,
`key:value`, or `key!=value` name, and `normalize` drops spaces,
underscores, hyphens, and a leading `is`, and lowercases the rest. A name
without a key is tried as a general category, a script, and a binary
property, in that order. The keys `gc`, `sc`, `scx`, `age`, `gcb`, `sb`, and
`wb` select one property.

| Source                       | Properties                                                                                   |
| ---------------------------- | -------------------------------------------------------------------------------------------- |
| `runicode::property_ranges`  | General categories, scripts, script extensions, and most binary properties                  |
| `tables.rs` of `hc-re`       | `Age`, `Grapheme_Cluster_Break`, `Sentence_Break`, `Word_Break`, and ten binary properties  |
| `unicode.rs`                 | `any`, `assigned`, `ascii`, and 42 long category names that `GENERAL_CATEGORY_ALIASES` maps to short ones |

`script_extensions` keeps, for `Common` and `Inherited`, only the code
points whose extension list is empty or names that script. `\d` is `Nd`,
`\s` is `White_Space`, and `\w` is the union of `Alphabetic`, the marks,
`Nd`, `Pc`, and `Join_Control`. Each of the three is built once in a
`OnceLock`. Case folding calls `CharSet::case_closure` with Unicode folding
on, no ASCII restriction, and no Turkish casing. `tables.rs` keeps its own
`Bidi_Mirrored`, which `binary` reads before `runicode`, because `runicode`
defines it as PCRE2 does. [unicode-data.md](unicode-data.md) describes what
the engines read from `runicode`.

## Leftmost-first semantics

Every part keeps the order of preference of the pattern. A greedy repetition
lists its body before its exit in a `Split`, a lazy one lists the exit
first, and an alternation lists its branches from left to right. The
unanchored start of the forward NFA tries the pattern before it skips a
byte, so an earlier start always wins. `Dfa::closure` of a forward DFA stops
at the first `Match` in that order and drops the threads after it, and
`scan_fwd` keeps the last match it saw until the state dies, which gives the
end of the leftmost-first match. The reverse DFA scans back to the leftmost
start of a match that ends there. The PikeVM drops the threads of lower
priority once one matches. A match iterator skips an empty match that ends
where the previous match ended. The module documentation of `lib.rs`
promises the leftmost-first matches of the `regex` crate, and the tests
check every one of these rules against it.

## Limits

| Limit                  | Value           | Defined in                            | What it bounds                                          |
| ---------------------- | --------------- | ------------------------------------- | ------------------------------------------------------- |
| `nest_limit`           | 250             | `RegexBuilder::new` in `lib.rs`       | Depth of groups and classes, and the recursion of the parser |
| `size_limit`           | 10 MiB          | `RegexBuilder::new` in `lib.rs`       | Size of each NFA, `Error::CompiledTooBig` past it       |
| `dfa_size_limit`       | 2 MiB           | `RegexBuilder::new` in `lib.rs`       | Memory of each lazy DFA cache before it is reset        |
| `CLEAR_LIMIT`          | 16              | `dfa.rs`                              | Cache resets in one scan before the PikeVM takes over  |
| `BUDGET`               | 1024 bytes      | `lib.rs`                              | Bytes of anchored scans past twice the rest of the haystack |
| `SLOTS`                | 8               | `lib.rs`                              | Caches that one thread keeps without the pool           |
| Hex escape digits      | 8               | `Parser::hex` in `parse.rs`           | Digits of a `\x{...}` escape                            |
| `MAX_LITERALS`         | 64              | `prefilter.rs`                        | Literals of a prefilter                                 |
| `MAX_GATHERED`         | 1024            | `prefilter.rs`                        | Literals that one alternation collects before it gives up |
| `MAX_LENGTH`           | 16              | `prefilter.rs`                        | Bytes of one prefilter literal                          |
| `MAX_TERMS`            | 12              | `columns.rs`                          | Byte pairs of a `Columns` search                        |
| `SPLIT_COST`           | 8               | `split.rs`                            | Factor on the rate of a split literal                   |
| `AHEAD`                | 32              | `prefilter.rs`                        | Places of a literal that one batch of `find_many` keeps |

## Tests

`crates/search/re/src/tests.rs` holds the unit tests of the crate. Its
`check` builds a pattern with `hc-re` and with `regex::bytes::Regex`, and
requires that both refuse it or that both agree on every haystack: the spans
of `find_iter`, `is_match`, the count of the matches, the span of
`captures_read`, and every capture group. `matches_agree_with_the_regex_crate`
runs a fixed list of patterns over fixed haystacks with invalid UTF-8,
case-folding characters, and line endings. Other tests generate thousands of
patterns or haystacks with an xorshift generator and a fixed seed: random
patterns, literal jumps inside and outside the alphabet of the prefix,
literal sets, case-insensitive alternations, and haystacks around the
lengths at which a prefilter changes its way. `check_set` does the same for
`RegexSet`, also with a DFA size limit of 0, which makes the DFA give up.

The Unicode tests compare the properties with the `regex` crate on the code
points of `\p{age=16.0}`, and pin the 4803 code points that
`\p{age=17.0}` adds. Further tests pin which prefilter a pattern gets, which
patterns take a split, the quota of each dense search, and how a thread
keeps its caches.

## Benchmark

`crates/search/re/benches/re.rs` is a benchmark without a harness. It
builds a haystack of 32 MiB of numbered lines of words, URLs, e-mail
addresses, and numbers from a fixed seed, and times `find_iter().count()`
and `Regex::new` for 13 patterns with `hc-re` and with the `regex` crate,
as the best of 7 runs after one warm-up run. It then times three sets,
`ignore rules`, `globs`, and `extensions`, over 200,000 generated paths
with `is_match` and `matches`. Last, it times the patterns of the first two
sets as 1, 2, 4, 8, and 16 regexes searched in turn, and the rules of the
first set as sets of three searched in turn. Every section asserts that
both crates give the same counts, so a change that alters an answer makes
the benchmark panic.

```mermaid
sequenceDiagram
    participant W as bench.yml hc-re job
    participant C as cargo bench
    participant P as .github/bench/hc-re.py
    W->>C: build the re bench of base and head, no run
    C-->>W: paths of the two executables
    W->>P: base path, head path, 5 rounds
    loop 5 rounds, the order of the sides alternating
        P->>P: run base and head, parse their tables
    end
    P-->>W: best value of each row, as a Markdown table
```

The `hc-re` job of `.github/workflows/bench.yml` runs when the `benchmark`
label is put on a pull request to `main`, and on every push while the label
stays. It checks out the head into `head` and the base commit into `base`,
builds the `re` bench of each with `cargo bench --no-run`, and reads the
path of each executable from the JSON messages of cargo with `jq`. The
`hc-re.py` script of the head runs the two executables in turn for 5
rounds, reverses their order in every second round, and keeps the best
value of each row: the highest rate in MiB/s, and the lowest time in
nanoseconds or microseconds. It reads only the columns of `hc-re`, prints
the base, the head, and their speed, where a value above 1 means the head
is faster, and the job appends the table to its summary. The script starts
each executable through `subprocess.run` with `check=True`, so a panic in
the benchmark fails the job.
