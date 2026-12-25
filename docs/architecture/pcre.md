# PCRE2 compatible engine

`hc-pcre`, in `crates/search/pcre`, is a backtracking regex engine with the
syntax of PCRE2, its options, and its error codes and messages. `hrg` searches
with it when PCRE2 is enabled with `--pcre2`, and builds it in `build_pcre2`
of `crates/app/hrg/src/matchers.rs`, which turns on `utf` and `ucp` unless
Unicode is turned off. [hgrep.md](hgrep.md) describes that command line. The
crate root exports `Regex`, `Config`, `MatchOptions`, `CaptureLocations`,
`Error`, and `escape`, and re-exports `runicode` as `ucd` and its `charset`
module as `charset`. It depends on `runicode`, on `matchador`, and on
`haymdall`, and `hc-internal` re-exports it as `hc_internal::pcre`.

```mermaid
flowchart TD
    pattern["pattern and Config"] --> start["parse::parse_start, leading options"]
    start --> run["Parser::run"]
    run --> ast["ast::Ast"]
    ast --> check["check::check"]
    check --> possess["possess::analyze"]
    possess --> compile["compile::compile"]
    ast --> compile
    compile --> prog["prog::Prog and LookInfo"]
    ast --> pre["prefilter::Prefilter::new"]
    prog --> pre
    pre --> anchoring["start::anchoring"]
    pre --> units["start::analyze"]
    pre --> lits["lits::Analysis"]
```

`Regex::new` parses the pattern, checks the tree, compiles it into a
`Prog`, and builds the `Prefilter` from the tree and the program. `Inner`
holds the program, the lookaround table, the group names, and the
prefilter, and clones of a `Regex` share it through an `Arc`. Every search
on one thread uses the one `Scratch` in the thread-local `SCRATCH`, which
holds the backtracking stack, the undo trail, the registers, and the
recursion frames.

## Options

| `Config` field   | Effect                                                                             |
| ---------------- | ---------------------------------------------------------------------------------- |
| `caseless`       | Starts with the `i` option                                                         |
| `multi_line`     | Starts with the `m` option                                                         |
| `dotall`         | Starts with the `s` option                                                         |
| `extended`       | Starts with the `x` option                                                         |
| `utf`            | Reads the pattern and the subject as UTF-8                                         |
| `ucp`            | Unicode properties for `\d`, `\s`, `\w`, and POSIX classes, and turns `utf` on too |
| `crlf`           | Newline convention `ANYCRLF` in place of `LF`                                      |
| `dollar_endonly` | `$` matches only at the very end                                                   |
| `ascii_bsd`      | `\d` stays ASCII under `ucp`                                                       |
| `match_line`     | Wraps the pattern in `^(?:...)$`, multiline when `multi_line` is set               |

`ucp` also lets the subject hold invalid UTF-8, because `Regex::new` passes
it to `compile::compile` as `invalid_ok`. `MatchOptions` carries `not_bol`
and `not_eol` for one search, which make `^` and `$` fail at the start and
the end of the subject.

## Parsing

`parse::parse_start` reads the `(*...)` items at the start of the pattern:
`UTF`, `UCP`, `NOTEMPTY`, `NOTEMPTY_ATSTART`, `NO_AUTO_POSSESS`,
`NO_DOTSTAR_ANCHOR`, `NO_JIT`, `NO_START_OPT`, `CASELESS_RESTRICT`,
`TURKISH_CASING`, the limits `LIMIT_HEAP=`, `LIMIT_MATCH=`, and
`LIMIT_DEPTH=`, the newline conventions `CR`, `LF`, `CRLF`, `ANY`, `NUL`,
and `ANYCRLF`, and `BSR_ANYCRLF` and `BSR_UNICODE`. A limit that appears
twice keeps the lower value.

`Parser::run` reads the rest of the pattern in one loop. It does not
recurse into groups: an open parenthesis pushes a `Frame` onto `frames`, and
the closing one pops it and adds the finished group to the frame below.
More than `PARENS_NEST_LIMIT`, 250, open groups fail with compile error 19.
Character classes are evaluated to a `CharSet` while parsing, extended
classes with their operators included, up to `ECLASS_NEST_LIMIT`, 15,
levels. `Parser::get_ucp` reads `\p` and `\P` names, which `runicode` looks
up, and gives a bare script name, such as `\p{Greek}`, the script
extensions of that script, and `sc:` or `script=` the script alone.

`ast::Ast` holds the root `Group`, the number of capture groups, the named
groups, and the options from the start of the pattern. A `Node` is a
literal, a set, `.` or `\N` as `Dot`, `.` under `s` or `\p{Any}` as
`AllAny`, `\C` as `AnyByte`, an assertion, a group, a repetition, a
backreference, a recursion, a condition, a backtracking verb, `\K`, `\R`,
or `\X`. A `Group` has a `GroupKind`: the top level, non-capturing,
capturing, atomic, lookahead, lookbehind, script run, or scan substring.

## Checks

`check::check` walks the tree after parsing.

1. Each lookbehind branch gets its minimum and maximum length. A branch of
   unbounded length fails with error 25, a total over `LOOKBEHIND_MAX`,
   65535, with error 87, a variable branch longer than `MAX_VARLOOKBEHIND`,
   255, with error 100, and more than 2001 branch length computations with
   error 35.
2. The first pass resolves every backreference, recursion, condition, and
   scan substring to group numbers, and fails with error 15 for a group
   that does not exist. `\K` inside an assertion fails with error 99.
3. The second pass refuses a `DEFINE` with more than one branch, error 54,
   and a condition with more than two branches, error 27.
4. `max_lookbehind` becomes the longest lookbehind, and at least 1 when the
   pattern has a word boundary or `\A`, so a search knows how many
   characters before the start it may read.

## The program

`compile::compile` turns the tree into a `Vec<Inst>`. `Item` covers the
single characters: `Byte`, `Byte2` for two case forms, `Bytes` for a run of
literal bytes in the byte pool of the program, `Class` for a
`ClassMatcher`, and `Any`, `AllAny`, and `AnyByte`. `compile_seq` joins a
run of literals into one `Bytes`, and marks a run of ASCII letters under
`i` with the top bit of its pool offset, so that it is compared without
case. A `ClassMatcher` keeps a table of 256 flags for the bytes, or for
ASCII in UTF mode, and the code points above in sorted ranges, with
shortcuts for a class that holds all of them or none.

The program keeps its state in registers. The first `ncap * 3` registers
hold the start and end of each capture group and the position where each
group opened. Atomic groups, loops whose body can match empty, lookarounds,
script runs, and scan substrings take registers of their own. `MAX_INSTS`,
4,000,000 instructions, bounds the program, and a larger one fails with
error 20.

| Instructions                                   | What they compile                                        |
| ---------------------------------------------- | -------------------------------------------------------- |
| `Item`, `Rep`                                  | One character, or a repetition of one character          |
| `Fork`, `LoopMax`, `LoopMin`, `SetPos`         | Repetitions of anything else                             |
| `Alt`, `Jmp`, `ThenBarrier`                    | Alternation, and the scope of `(*THEN)`                  |
| `CapOpen`, `CapClose`, `BackRef`               | Capture groups and backreferences                        |
| `AtomStart`, `AtomEnd`                         | Atomic groups and possessive repetitions of groups       |
| `LookStart`, `LookEnd`, `Reverse`, `VReverse`, `CheckPos` | Lookarounds, and the steps back of a lookbehind |
| `Call`, `Cond`                                 | Recursion, subroutine calls, and conditions              |
| `Verb`, `Accept`, `Fail`, `SetSom`             | Backtracking verbs, `(*ACCEPT)`, `(*FAIL)`, and `\K`     |
| `Assert`, `Newline`, `ExtUni`, `Match`         | Anchors and word boundaries, `\R`, `\X`, and the end     |
| `ScriptRunStart`, `ScriptRunEnd`, `ScsStart`   | Script runs and scan substrings                          |

A lookbehind branch of fixed length compiles to `Reverse`, which steps back
that many characters before the branch runs. A branch of variable length
compiles to `VReverse`, which steps back as far as the longest length and
then one character less on each retry down to the shortest, and
`CheckPos`, which requires the branch to end where the lookbehind started.
A loop whose body can match the empty string records its position with
`SetPos`, and `LoopMax` or `LoopMin` leaves the loop when an iteration did
not move, so such a loop cannot run forever.

## Possessive and atomic handling

`AtomStart` stores the height of the backtracking stack in a register, and
`AtomEnd` cuts the stack back to that height, which drops every choice made
inside the group. A possessive repetition of a group compiles to the greedy
repetition between `AtomStart` and `AtomEnd`. A possessive repetition of
one character is a `Rep` in `RepMode::Possessive`, which takes as many
characters as it can and pushes no choice.

`possess::analyze` makes greedy repetitions possessive where no backtracking
can change the result, unless `(*NO_AUTO_POSSESS)` is set. For each greedy
repetition of one character, it computes the set of characters that can
follow, through the rest of the branch and the groups around it. When the
repeated set and the following set are disjoint, no character that the
repetition gives back can start what follows, so `compile_repeat` emits the
repetition in `RepMode::Possessive`. Capture groups pass the following set
through only when the pattern has no recursion. A following item that it
cannot read, such as a backreference, or an unknown continuation after a
rest that can be empty, such as the end of a branch inside a condition,
keeps the repetition greedy.

## The VM

`vm::Vm::run` interprets the program from one start position with an
explicit backtracking stack, so a deep pattern or a long subject does not
grow the native stack. Every choice pushes a `Bt` entry, and every register
write pushes its old value onto the trail, so a failure pops the stack and
undoes the trail back to the length the entry recorded.

| `Bt` entry          | Pushed by                          | On failure                                          |
| ------------------- | ---------------------------------- | --------------------------------------------------- |
| `Choice`            | `Fork`, `LoopMax`, `LoopMin`       | Resumes at the other branch                         |
| `Alt`               | `Alt`                              | Resumes at the next alternative, also for `(*THEN)` |
| `RepGreedy`         | A greedy `Rep`                     | Gives back one more character                       |
| `RepLazy`           | A lazy `Rep`                       | Takes one more character                            |
| `VRev`              | `VReverse`                         | Tries the next shorter length of the branch         |
| `NegLook`           | A negative lookaround or condition | Resumes at the continuation that the assertion names |
| `PosLook`           | A positive lookaround              | Turns a `(*THEN)` from inside into a plain failure  |
| `ThenBarrier`       | `ThenBarrier`                      | Keeps a `(*THEN)` inside the group that holds it    |
| `Verb`              | Backtracking verbs                 | Turns a plain failure into the code of the verb     |
| `Mark`              | `(*MARK:NAME)`                     | Turns `(*SKIP:NAME)` into a skip to the mark        |
| `Call`              | `Call`                             | Turns a verb from inside the called group into a plain failure |

A greedy `Rep` scans as far as it can and pushes one `RepGreedy` entry for
the whole run, not one for each character. When the next instruction is a
literal byte, a failure steps back with `memrchr` to the last place where
that byte follows, which skips the positions where the rest cannot start.
A positive lookaround ends by cutting the stack back to the height at its
start, which makes it atomic, and the non-atomic forms keep the stack.
`Vm::ext_uni` runs `\X` over the grapheme breaks of `runicode` and ends a
cluster where PCRE2 does, as [unicode-data.md](unicode-data.md) describes.

`Call` copies all registers into `arena` and pushes a `CallFrame` with the
return address and the position of the call. A call of a group that is
already open at the same position, with the same farthest position
reached, fails the search with error -46 or -52, which stops a recursion
that would never consume a character. A failure carries a `Code`:
`NoMatch`, or the code of `(*COMMIT)`, `(*PRUNE)`, `(*SKIP)`,
`(*SKIP:NAME)`, or `(*THEN)`, which `Vm::backtrack` passes through the
stack entries until one of them catches it.

## Finding a start

```mermaid
flowchart TD
    search["Regex::search"] --> utf{"utf and not invalid_ok"}
    utf -- yes --> check["utf8check::check"]
    check -- invalid --> error["Error::matching"]
    check -- valid --> rejects
    utf -- no --> rejects{"Prefilter::rejects"}
    rejects -- "required literal missing" --> nomatch["no match"]
    rejects -- "no" --> split{"prog.interp"}
    split -- no --> scan["Regex::scan over the subject"]
    split -- yes --> parts["Regex::scan over each run of valid UTF-8"]
    parts --> scan
    scan --> next["Prefilter::next, a candidate"]
    next --> viable{"Prefilter::viable"}
    viable -- no --> nomatch
    viable -- yes --> run["Vm::run"]
    run -- Match --> found["span of the match"]
    run -- Fail --> advance["next start"]
    advance --> next
```

`start::anchoring` decides whether every match starts at the start of the
search, `anchored`, or at the start of a line, `startline`. A leading `.*`
under `s` makes a pattern anchored, and one without `s` makes it start at
a line, unless a backreference refers to a group around it, it sits in an
atomic group or an assertion, the pattern has `(*PRUNE)` or `(*SKIP)`, or
`(*NO_DOTSTAR_ANCHOR)` is set. `start::analyze` finds `first`,
the code unit that every match starts with, and `req`, the last fixed code
unit that every match holds, each with its other case when the literal is
caseless. `(*NO_START_OPT)` turns both off.

`lits::Analysis` reads the tree for literals. `prefixes` returns the strings
that every match starts with, up to `MAX_LITS`, 256, strings of
`MAX_LIT_LEN`, 24, bytes, and expands sets of up to `MAX_SET_CHARS`, 24,
characters. `first_bytes` returns the set of bytes that a match can start
with. `required` returns the longest run of fixed bytes that every match of
a pattern of one branch holds, when it has 2 bytes or more.

`Prefilter::new` picks the searcher for the candidates in this order.

| Condition                                                | `next` returns                                                       |
| -------------------------------------------------------- | -------------------------------------------------------------------- |
| `anchored`                                               | The start of the search, and nothing after it                        |
| `prefixes` gives literals                                | The next literal: `memchr`, `memchr2`, `memchr3`, a byte table, `memmem::Finder`, or a `matchador` `Regex` |
| `first` is known                                         | The next `first` code unit, with `memchr` or `memchr2`               |
| `first_bytes` gives a set                                | The next byte of the set, past ASCII places without a word boundary when every branch starts with `\b` |
| `startline`                                              | The start of the next line under the newline convention              |
| Otherwise                                                | Every position                                                       |

The searcher, the `required` literal, and the skip past a leading
repetition are off when the pattern has `(*COMMIT)`, `(*PRUNE)`, `(*SKIP)`,
or a recursion. `Prefilter::rejects` runs once for each search and returns
no match when the `required` literal does not occur in the subject from
`max_lookbehind` times 4 bytes before the start. `Prefilter::viable` ends
the search at a candidate with fewer bytes left than the minimum length of
a match, or when `memchr` finds no `req` code unit after it. It keeps the
place of the last `req` it found and searches again only for a candidate
past that place.

After a failed attempt, `Regex::scan` moves on by the code of the failure.
`(*COMMIT)` ends the search, `(*SKIP)` moves to the position it marked, and
`(*SKIP:NAME)` without a matching mark retries the same start without it.
Outside `interp`, a pattern whose program starts with a repetition of one
character with a minimum of 1 and no maximum moves past the run of that
character from the failed start, and any other pattern moves to the next
character. Under a newline convention that includes CRLF, a start between
`\r` and `\n` is skipped when the pattern names neither byte.

## The literal search through matchador

`Searcher::from_lits` turns several literal prefixes of more than one byte
into one `matchador` pattern, `(?s-u:...)` with every literal as an
alternative of `\x` escapes, built with Unicode mode off. The `Regex` of that
pattern returns the leftmost place where any literal starts, with the literal
prefilters that its [architecture
document](https://github.com/riya-amemiya/matchador/blob/main/docs/architecture.md)
describes. A single literal uses `memmem::Finder`, and literals of one byte
use `memchr` or a table of 256 flags.

## UTF-8 subjects

With `utf` on and `invalid_ok` off, `utf8check::check` validates the
subject from `max_lookbehind` characters before the start, and a start
inside a character fails with error -36. The codes follow the UTF-8 errors
of PCRE2: `err(n)` is `-(n + 2)`, so an isolated continuation byte is -22
and the bytes `0xFE` and `0xFF` are -23.

With `invalid_ok` on, no check runs, and a character item never matches an
invalid sequence. `compile::compile` sets `jit` unless the pattern has
`(*NO_JIT)`, has `\C` while UTF-8 may be invalid, or has `(*ACCEPT)` inside
a non-atomic assertion. Where `jit` is off and UTF-8 may be invalid,
`interp` is on, and `Regex::search` cuts the subject at each invalid
sequence and searches each valid run on its own, with `$` failing at a cut.
The two flags pick which behavior of PCRE2 a search shows, such as error -46
or -52 for a recursion loop and the window in which `Prefilter::viable`
looks for `req`.

## Errors

`Error` is a compile error or a match error. A compile error carries
`100 + n` for the PCRE2 error number `n` and the offset in the pattern, and
prints as `PCRE2: error compiling pattern at offset N: ...` with the text
from `COMPILE_MESSAGES`. A match error carries a negative code and prints
as `PCRE2: error matching: ...` with the text from `MATCH_MESSAGES`.

| Constant          | Code | Raised when                                                 |
| ----------------- | ---- | ----------------------------------------------------------- |
| `MATCH_LIMIT`     | -47  | The steps of one attempt pass the match limit               |
| `DEPTH_LIMIT`     | -53  | The backtracking stack reaches the depth limit              |
| `HEAP_LIMIT`      | -63  | The backtracking stack reaches the frames of the heap limit |
| `RECURSE_LOOP`    | -52  | A recursion loops, with `jit` off                           |
| `JIT_STACK_LIMIT` | -46  | A recursion loops, with `jit` on                            |
| `BAD_UTF_OFFSET`  | -36  | The start lies inside a UTF-8 character                     |

## Limits

| Limit                  | Value           | Defined in                    | What it bounds                                   |
| ---------------------- | --------------- | ----------------------------- | ------------------------------------------------ |
| `PARENS_NEST_LIMIT`    | 250             | `parse.rs`                    | Open groups, error 19                            |
| `ECLASS_NEST_LIMIT`    | 15              | `parse.rs`                    | Nesting of extended classes, error 107           |
| `MAX_GROUP_NUMBER`     | 65535           | `parse.rs`, `check.rs`        | Capture groups, error 97, and group references   |
| `MAX_REPEAT_COUNT`     | 65535           | `parse.rs`                    | Bounds of `{n,m}`, error 5                       |
| `MAX_NAME_SIZE`        | 128             | `parse.rs`                    | Length of a group name, error 48                 |
| `MAX_NAME_COUNT`       | 10000           | `parse.rs`                    | Named groups, error 49                           |
| `MAX_MARK`             | 255             | `parse.rs`                    | Length of a verb name, error 76                  |
| `LOOKBEHIND_MAX`       | 65535           | `check.rs`                    | Length of a lookbehind, error 87                 |
| `MAX_VARLOOKBEHIND`    | 255             | `check.rs`                    | Length of a variable lookbehind branch, error 100 |
| `MAX_INSTS`            | 4,000,000       | `compile.rs`                  | Instructions of a program, error 20              |
| Match limit            | 10,000,000      | `Vm::new` in `vm.rs`          | Steps of one attempt, lower with `LIMIT_MATCH=`  |
| Depth limit            | 10,000,000      | `Vm::new` in `vm.rs`          | Backtracking entries, lower with `LIMIT_DEPTH=`  |
| Heap limit             | none by default | `Vm::new` in `vm.rs`          | `LIMIT_HEAP=` KiB over `128 + 16 * ncap` bytes a frame |
| `MAX_LITS`             | 256             | `lits.rs`                     | Literal prefixes of the prefilter                |
| `MAX_LIT_LEN`          | 24              | `lits.rs`                     | Bytes of one literal prefix                      |
| `MAX_SET_CHARS`        | 24              | `lits.rs`                     | Characters of a set that the prefixes expand     |

The match limit and the depth limit start at `u32::MAX` in the tree and are
capped at 10,000,000 when a `Vm` is built, so `(a+)+$` on 64 `a` and a
`!` fails with error -47. The step count grows with each entry pushed and
with each retry of a repetition, and starts again at each start position.

## Tests

`crates/search/pcre/src/tests.rs` pins results and messages of PCRE2. The
crate has no PCRE2 library to compare with, so each test states the
expected span or text. `compile_errors_match_pcre2_text` checks the compile
messages and offsets, `match_limit_is_enforced` checks error -47 on
`(a+)+$`, `deep_nesting_does_not_overflow_the_stack` runs 200 nested groups
and a subject of 200,000 bytes, `infinite_recursion_is_an_error` checks the
recursion loop, and `jit_unsupported_patterns_use_interpreter_semantics`
checks which of -46 and -52 a pattern gets.
`prefilters_do_not_change_results` checks the matches of an alternation of
literals, a lookbehind, a repeated class, and caseless literals, and the
UTF-8 tests check invalid subjects with and without `ucp`.
