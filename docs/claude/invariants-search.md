# Invariants of the Search Crates, hrg, and hfd

## Regular expression engines and Unicode data

- Every path of `hc-re` where a lazy DFA returns `dfa::GaveUp` falls back to
  the PikeVM or to `find_unanchored` in `crates/search/re/src/lib.rs`. A new
  search path that runs a DFA keeps such a fallback, because the DFA gives up
  after `CLEAR_LIMIT`, 16, cache clears and on the bytes that a Unicode word
  boundary cannot judge.
- `find_prefixed` scans from each literal candidate with a budget of twice
  the rest of the haystack plus `BUDGET`, 1024, and falls back to
  `find_unanchored` when the budget runs out. That budget keeps a search with
  a prefilter linear.
- `RegexBuilder` defaults to a `nest_limit` of 250, a `size_limit` of 10 MiB,
  and a `dfa_size_limit` of 2 MiB. The thread cache keeps at most `SLOTS`, 8,
  regexes and sets per thread.
- `check` in `crates/search/re/src/tests.rs` compares the spans, `is_match`,
  the counts, and the captures of `hc-re` with `regex::bytes::Regex`. A new
  search path of `hc-re` gets cases there, including lengths around the
  thresholds it adds.
- A change to a search engine gets the `benchmark` label, so that
  `.github/workflows/bench.yml` compares the `re` bench and the `hrg` and
  `hfd` commands with the base of the pull request.
- `crates/search/re/src/tables.rs` and `crates/search/ucd/src/tables.rs` both
  hold Unicode 17.0.0 data, so a Unicode update changes both.
  `age_names_the_code_points_that_unicode_17_added` pins the 4803 code points
  of `age=17.0`.
- `class`, `may_read_right_to_left`, and `mark` in
  `crates/search/url/src/idna.rs` answer from ranges written in the source.
  The three tests of `hc-url` that compare them with the tables of `hc-ucd`
  on every code point keep them equal, so a Unicode update of `hc-ucd`
  runs them and corrects the ranges of the code points they report.
- `hc-url` depends on `hc-ucd` only and has no `unsafe`. Its `Url` keeps
  the offsets of its components as `u32`, and `Draft::finish` and
  `Url::splice` refuse a text longer than `u32::MAX` bytes.
- `hc-json` depends on no crate and has no `unsafe`. The lines of
  `hrg --json` and the summary of `httpload --output-format json` are read
  by other programs, so `float`, `quoted`, `escaped`, and `Out::line` in
  `crates/search/json/src/write.rs` and `shortest` in `src/float.rs` keep
  their layout: a whole float ends in `.0`, a float below 1e-5 or from
  1e16 on takes an exponent, the digits of a float are the fewest that
  read back as the same value and the closest to it among those, with the
  even digit on a tie, only the quote, the backslash, and the bytes below
  0x20 are escaped, and indented output steps by two spaces. `parse` in
  `src/value.rs` refuses the 128th nested array or object, so its
  recursion is bounded.
- `hc-base64` depends on no crate and has no `unsafe`. `decode` accepts a
  last group with or without its padding, and `hc_encoding::base64::decode`
  refuses a length that is not a multiple of 4 before it calls it, so the
  `base64` command keeps requiring the padding. `decode` and
  `decode_url_safe` refuse bits after the last byte that are not zero, so a
  byte sequence has one encoding, and they check the characters once after
  the loop over the groups, which a table entry of 255 for every byte outside
  the alphabet makes possible.
- `hc-crc32` depends on no crate and has no `unsafe`. `fold_byte` and
  `fold_chunk8` in `crates/search/crc32/src/lib.rs` take and return the
  register without the inversion that `checksum` applies at the start and at
  the end, and the ZipCrypto keys of `hc-zip` and the forgery of `hc-hash`
  rely on that. A change to `LANE` or `LANES` keeps `SHIFTS` equal to the
  bytes that follow each lane, which the tests on lengths around the lane
  blocks check.
- `hc-par` depends on no crate and has no `unsafe`. Its closures borrow the
  data of the caller only because every helper thread starts and is joined
  inside `std::thread::scope`, so no helper outlives the loop that started
  it. `lease` keeps the helpers of all loops of the process at or under
  `threads`, and the parallel search of `hc-grep` searches on the calling
  thread alone when its lease grants no helper, since its calling thread
  only feeds the sink and waits for chunks. A search and a map of `hc-par`
  work on helpers only while the calling thread waits, or on the calling
  thread alone with fewer than 2 helpers, and `Scope::spawn` holds two small
  blocks during the work of a helper, so that the per-index buffers of the
  helpers do not share cache lines.
- `hc-inflate` depends on no crate and has no `unsafe`. `inflate`, `zlib`,
  `inflate_prefix`, and `inflate_pieces` in
  `crates/search/inflate/src/lib.rs` return nothing once the output passes
  the limit they are given, so a stream that expands without end stops
  there. `inflate_pieces` asks for the next piece only after it has used up
  the current one, and `fast` never reads past the slice it was given. `inflate_prefix` answers `Truncated` only when
  the input ran out before the final block ended, and `Invalid` for a
  stream that breaks the format before that, so `hc-zip` decrypts more of
  an entry only for a stream that may still be valid. `deflate` and
  `zlib_deflate` in `src/deflate.rs` compare at most `TRIES`, 24, earlier
  places for one position, so no input makes them quadratic, and `lengths`
  keeps every code within the 15 bits, or the 7 bits of the code length
  codes, that the decoder accepts. A block holds at most `TOKENS`, 32,768,
  literals and matches.
- The range tables of `hc-ucd`, its `PROPERTY_NAMES`, `DECOMPOSITION` by
  code point, and `COMPOSITION` by pair stay sorted, because they are
  searched with a binary search.
- `hc-pcre` refuses a program of more than `MAX_INSTS`, 4,000,000,
  instructions with error 20, and a nesting of parentheses deeper than
  `PARENS_NEST_LIMIT`, 250, with error 19. Its VM backtracks on an explicit
  stack and caps the match and depth limits at 10,000,000, so it never
  recurses natively.
- The index of `COMPILE_MESSAGES` in `crates/search/pcre/src/error.rs` is the
  PCRE2 error number.

## Walker, filesystem helpers, and encodings

- `assert_paths` in `crates/search/walker/src/tests.rs` runs every walker
  test through both the sequential and the parallel walk, so both return the
  same paths. A filter added to one walk is added to the other.
- The precedence of the ignore files is custom ignore files, `.ignore`,
  `.gitignore`, `info/exclude`, the global ignore file, and the explicit
  files, and a whitelist wins over the hidden file check. The tests in
  `crates/search/walker/src/dir.rs` and `hidden_and_whitelist` pin that order.
- The parallel walk detects a symbolic link loop by comparing the handles of
  the chain of `Ignore` nodes, so `add_child` keeps the chain when the walk
  follows links. `symlink_loop_errors_match` pins the same error text for
  both walks.
- `DEFAULT_TYPES` stays sorted by the first name, as `default_types_are_sorted`
  checks.
- Every reader of an ignore file, a git configuration file, a `gitdir` line,
  or `/etc/passwd` reads at most 16 MiB plus one byte, through
  `MAX_GITIGNORE_FILE_BYTES`, `MAX_GITDIR_LINE_BYTES`,
  `MAX_IGNORE_FILE_BYTES`, `MAX_GITCONFIG_FILE_BYTES`, and
  `MAX_PASSWD_FILE_BYTES`, and a test reads `/dev/zero` for each.
- The glob regexes of `hc-walker` are limited by `REGEX_SIZE_LIMIT`, 10 MiB,
  the ignore rules of `hc-fs` by `IGNORE_SIZE_LIMIT`, 256 MiB, and
  `IGNORE_DFA_SIZE_LIMIT`, 16 MiB, and git configuration includes by
  `CONFIG_INCLUDE_DEPTH`, 10.
- The default thread count of the walker is the available parallelism capped
  at 12 and passed through `tree_threads`, which caps it at 6 on macOS.
  `dir_read_limit` allows 8 concurrent directory reads on macOS. A batch of
  files is split for another thread only when its estimated time passes
  `SPLIT_COST`, 200 microseconds.
- `rustix` is a dependency of `hc-find` and `hrg` on Unix only, and `hc-ucd` a
  dependency of `hc-fs` on macOS only, for `hc_ucd::nfc`. `unixhome` is
  public on Unix only, and `hc-internal` re-exports it behind `cfg(unix)`.
- `LABELS` of `hc-charset` stays sorted for its binary search. The streaming
  decoder and the one-shot decoder return the same text, as
  `streaming_matches_one_shot` and `reader_matches_decode_all` check, and
  `max_buffer_length_is_sufficient` checks the output estimate.

## Searcher, printers, and GNU grep compatibility

- The output of a search over a buffer in memory equals the output of the
  line buffer, the parallel search equals the sequential one, and a bulk
  count equals a count line by line. `guarded_search_matches_reader`,
  `parallel_matches_sequential`, `parallel_per_line_matches_sequential`, and
  `bulk_count_matches_per_line_count` in
  `crates/search/grep/src/searcher/mod.rs` pin them.
- A matcher whose line terminator differs from the one of the searcher makes
  `check_config` fail with `ConfigError::MismatchedLineTerminators`.
- `HYPERLINK_PATTERN_ALIASES` stays sorted for its binary search, as
  `aliases_are_sorted` checks.
- `unsafe` in the search crates appears only in the macro `pick!` of
  `crates/search/memchr/src/x86.rs`, in
  `crates/search/grep/src/searcher/bitcount.rs`, in the memory map of
  `crates/search/grep/src/searcher/mod.rs`, and in the C library
  declarations of `crates/search/find/src/fd`, outside the tests.
- `pick!` is the only way into the modules `avx2` and `sse2` of
  `crates/search/memchr/src/x86.rs`, and it calls `avx2` only after `wide`
  has found AVX2 on the processor. A new search goes into the macro
  `searches!`, so both modules get it, and its test into the list of
  `a_processor_without_avx2_gives_the_same_results`.
- The texts of the errors and warnings of `hc-gnu` follow GNU grep.
  `gnu_error_messages`, `gnu_warnings`, `diagnostics_match_gnu`, and
  `spencer_bre_ere_exit_status` pin them, and `gnu::regex::Matcher` and
  `Excludes` stay `Send + Sync`.
- The ten module names of `crates/search/internal/src/lib.rs` are the import
  paths of `hrg`, `hfd`, and the crates outside this workspace that depend on
  `hc-internal`, so a rename there breaks them.

## hrg and hfd

- `invocation` in `crates/app/hrg/src/app.rs` gives the ripgrep meanings to
  `hg`, `hrg`, `rg`, and every program name that ends in `rg`, and implies
  `-E` for `egrep` and `hegrep` and `-F` for `fgrep` and `hfgrep`. `hfd` reads
  a command line as fd syntax when an fd option appears or the program name
  ends in `fd`. `conflicting_shorts_follow_personality` in
  `crates/app/hrg/src/flags.rs`, `disambiguation_table` in
  `crates/search/find/src/args.rs`, and
  `unified_front_end_routes_by_tokens_and_name` in
  `crates/app/hfd/tests/hfind_test.rs` pin both rules.
- A flag of the parser of `hrg` has a `FlagDoc` in
  `crates/app/hrg/src/doc/defs.rs`, and every help, man page, and completion
  text names every flag, as `doc_table_matches_the_parser` and
  `gnu_help_lists_every_option` check. The help texts render from the
  templates of `crates/app/hrg/src/doc` through `include_str!` at run time, so
  an edit of a template needs no generated file. `UNDOCUMENTED_ALIASES` lists
  the aliases that stay out of the help.
- The GNU output of `hgrep` and the find output of `hfind` keep the order of
  the walk whatever the thread count, as the tests of
  `crates/app/hrg/tests/hgrep_test.rs` and
  `find_mode_prints_readdir_preorder` check.
- `hfind` exits with 2 for an expression it cannot parse and with 1 for an
  error during the walk, and the fd syntax exits with 2 for a command line
  that `hc_args::parse` or `fd/parse.rs` refuses and with 1 for an error of
  the search.
- `hc-args` keeps the error texts, the usage lines, the tips, the help, and
  the completion scripts of clap 4 for every command it parses, so the fd
  command line of `hfd` prints what fd 10.4.2 prints.
  `hc-args` depends on no crate without its `derive` feature, and with it
  only on `hc-args-derive`, which depends on no crate.
- `Reader` of `hc-args` borrows the arguments it is given and holds no
  table. It never drops a value after `=` in silence: when neither `value`
  nor `attached` took it, the next item is an `Err` with the whole argument.
- A command that `hc-args-derive` writes refuses a repeated option, and a
  command that nests subcommands answers a command line without one with
  `Stop::Missing`, for which the caller prints the short help to standard
  error and exits with 2.
- `hc-error` keeps `Error` and `Result<()>` one pointer wide, as
  `an_error_is_one_pointer_wide` and
  `a_result_without_a_value_is_one_pointer_wide` check, and builds an
  `Error` only in `#[cold]` functions. `hc-error` depends on no crate.
- The pattern files, the config file, the `--exclude-from` files, and the
  standard error of a preprocessor command that `hrg` reads are bounded to
  16 MiB, through `MAX_PATTERN_FILE_BYTES` and `MAX_COMMAND_STDERR_BYTES`
  among others, and tests read `/dev/zero` to pin the bounds.
