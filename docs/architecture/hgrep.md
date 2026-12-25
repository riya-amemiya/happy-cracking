# hgrep

The `hrg` package in `crates/app/hrg` installs three binaries from one
implementation. `src/bin/hgrep.rs`, `src/bin/hg.rs`, and `src/bin/hrg.rs` each
call `hrg::run`, which calls `app::run`. The program reads the name it was
started under, picks a `Personality`, parses the flags into `LowArgs`, resolves
them into `HiArgs`, and hands the search to one of several drivers.
`README.md` describes the three names as accepting GNU grep 3.12 and ripgrep
15.1.0 command lines, and the name decides which of the two a command line
follows where they differ.

```mermaid
flowchart TD
    argv0["argv0"] --> inv["app::invocation"]
    inv --> pers["Personality Grep or Rg, implied -E or -F"]
    pers --> parse["flags::parse_args into LowArgs"]
    parse --> cfg{"Rg, no --no-config, no help or version?"}
    cfg -- "no" --> special{"LowArgs::special set?"}
    cfg -- "yes" --> rc["flags::config_args from RIPGREP_CONFIG_PATH, parse again"]
    rc --> special
    special -- "yes" --> docs["doc help, version, or PCRE2 version"]
    special -- "no" --> hi["HiArgs::from_low_args"]
    hi --> dispatch["app::dispatch"]
    dispatch --> ordered["ordered::search"]
    dispatch --> seq["app::search"]
    dispatch --> par["app::search_parallel"]
    dispatch --> files["app::files or files_parallel"]
    dispatch --> types["app::types"]
    dispatch --> gen["app::generate"]
```

## The name picks the personality

`app::invocation` takes the file name of argv0, drops a trailing `.exe`, and
matches the stem. A missing argv0 counts as `hgrep`. The stem is kept as
`Invocation::prog`, which `messages::set_prog` puts in front of every error
message, so the same binary reports `hgrep:` or `hg:` depending on its name.
`lib.rs` stores the personality in the static `PERSONALITY`, and
`format_error` reads it to drop the ` (os error N)` suffix and the
`IO error for operation on` prefix of Rust errors under GNU grep.

| Stem | Personality | Implied flag |
| --- | --- | --- |
| `hg`, `hrg`, `rg`, or any stem ending in `rg` | `Personality::Rg` | none |
| `egrep`, `hegrep` | `Personality::Grep` | `-E` |
| `fgrep`, `hfgrep` | `Personality::Grep` | `-F` |
| `hgrep` and every other stem | `Personality::Grep` | none |

The personality decides the meaning of a short flag. `flags::grep_short` maps
a letter under `hgrep` and `flags::rg_short` under `hg`. Eleven letters
collide, and the other meaning of each stays reachable through its long
option.

| Flag | Under `hgrep` | Under `hg` and `hrg` |
| --- | --- | --- |
| `-r` | `Id::Recursive`, `--recursive` | `Id::Replace`, `--replace` |
| `-h` | `Id::WithFilenameNo`, `--no-filename` | short help |
| `-L` | `Id::FilesWithoutMatch`, `--files-without-match` | `Id::Follow`, `--follow` |
| `-s` | `Id::NoMessages`, `--no-messages` | `Id::CaseSensitive`, `--case-sensitive` |
| `-E` | `Id::ExtendedRegexp`, `--extended-regexp` | `Id::Encoding`, `--encoding` |
| `-z` | `Id::NullData`, `--null-data` | `Id::SearchZip`, `--search-zip` |
| `-I` | `Id::BinaryWithoutMatch`, `--binary-files=without-match` | `Id::WithFilenameNo`, `--no-filename` |
| `-T` | `Id::InitialTab`, `--initial-tab` | `Id::TypeNot`, `--type-not` |
| `-U` | `Id::DosBinary`, `--binary`, which has no effect | `Id::Multiline`, `--multiline` |
| `-u` | `Id::UnixByteOffsets`, a usage error | `Id::Unrestricted`, `--unrestricted` |
| `-0` | a digit of `-NUM`, `--context` | `Id::Null`, `--null` |

`-d` also differs. Under `hgrep` it is `--directories`. Under `hg`,
`rg_short` maps the `--max-depth` letter to `Id::Directories`, whose update
reads an all-digit value as the maximum depth and a word as the directory
action, so `-d 2` and `-d skip` both work.

The parser follows each tool in the details as well.

- A run of digits in a short cluster is `-NUM`, which `Parser::finish_digits`
  turns into `--context`. Under `hg` a `0` that follows no other digit is
  `-0`.
- `hg` drops a `=` after a short flag, so `-e=beta` searches `beta`, and
  `hgrep` keeps it, so the same flag searches `=beta`.
- `hgrep` resolves a unique prefix of a long option. `flags::find_long`
  prefers the names of `GNU_LONG` and reports an ambiguous prefix with every
  candidate. `hg` accepts exact names only and suggests flags that share
  enough three-letter pieces with an unknown name.
- `hgrep` reads `--binary` as GNU grep's `-U` through
  `GREP_SWITCHES_FOR_LONG_CONFLICTS`, where `hg` reads it as ripgrep's
  `--binary`. Both names accept `--colour` through `GREP_ONLY_LONG`.
- With `POSIXLY_CORRECT` set, `hgrep` stops reading options at the first
  operand.

## From flags to HiArgs

`DEFS` in `flags.rs` holds one `Def` per flag: its `Id`, long name, short
letter, negated name, aliases, and `Arity`. `Parser::run` walks the
arguments, `Parser::long` and `Parser::shorts` find the `Id`, and `update`
writes the value into `LowArgs`. `update` holds both tools' semantics in one
place. `--basic-regexp`, `--extended-regexp`, `--perl-regexp`, and `-X` go
through `set_gnu_matcher` under either name, and `-F` and `-P` do so under
`hgrep`. It records a `GnuMatcher` and refuses a second, different matcher
under `hgrep` with `conflicting matchers specified`.

A parse error is an `ArgError`, and `app::report_arg_error` prints it in the
wording of the tool. `ArgError::Rg` and `ArgError::GnuDie` print the message,
`ArgError::GnuUsage` adds the two usage lines of `doc::gnu_usage_hint`, and
`ArgError::GnuArgmatch` lists the valid choices of `--directories` or
`--binary-files`.

`rg_mark` sets `LowArgs::rg_only_output` when `hgrep` is given an output flag
that GNU grep does not have, or its negated form: `--colors`, `--column`,
`--count-matches`, `--field-context-separator`, `--field-match-separator`,
`--heading`, `--hyperlink-format`, `--include-zero`, `--json`, `-M`,
`--max-columns-preview`, `--multiline`, `--path-separator`, `--passthru`,
`-p`, `--replace`, `--stats`, `--trim`, or `--vimgrep`. Such a command line
leaves the GNU printer and prints like ripgrep.

`HiArgs::from_low_args` resolves the rest.

- `patterns::from_low_args` reads the patterns, described below.
- `Recursion::Gnu` is chosen when `LowArgs::directories` is
  `DirAction::Recurse`, which `-r`, `-R`, `--recursive`,
  `--dereference-recursive`, and `--directories=recurse` set. Every other
  command line gets `Recursion::Smart`. `--gitignore` without `Recursion::Gnu`
  is an error.
- `paths_from_low` picks the operands. Without one, `hgrep -r` searches `.`,
  and otherwise `hgrep` reads standard input unless it is a terminal. `hg`
  reads standard input when it is a regular file, a FIFO, or a socket. The
  fallback is the current directory, `./` in `Recursion::Smart` and `.` in
  `Recursion::Gnu`, and `Haystack::path` strips the `./` prefix from the
  names found under it.
- `GnuSettings::printer` is set for `Personality::Grep` without
  `rg_only_output`, and it chooses the GNU printer and the ordered driver.
- The number of threads is 1 with `--sort`, a single file operand, or
  standard input, the value of `-j` when given, and otherwise
  `available_parallelism` through `hc_internal::walker::tree_threads`.
  [Why hgrep and hfind outrun ripgrep and fd](../hgrep-hfind-performance.md)
  explains why that count is not capped at 12.

| Setting | `hgrep` | `hg` and `hrg` |
| --- | --- | --- |
| `--color` default | `ColorChoice::Never` | `ColorChoice::Auto` |
| Line numbers | only with `-n` | on a terminal when the input is not only standard input, and with `--column`, `--vimgrep`, or `--json` |
| Headings | only with `--heading` | on a terminal |
| File names | more than one operand, or a file found under a directory | unless the only operand is a file or standard input, and always with `--vimgrep` |
| Standard input name | `(standard input)`, or the value of `--label` | `<stdin>`, or the value of `--label` |
| Zero counts with `-c` | printed | only with `--include-zero` |
| Binary files | `binary file matches` on standard error in place of the lines that match once a NUL byte is read | `BinaryDetection::quit` for a file found by the walk, `BinaryDetection::convert` for an operand |

## Driving a search

`app::dispatch` picks the driver from `HiArgs::mode`.

| Condition | Driver |
| --- | --- |
| `Mode::Search` and `matches_possible` is false, such as `-m 0` | no search |
| `Mode::Search` with `GnuSettings::printer` | `ordered::search` |
| `Mode::Search` under `hg` when every operand is a file and `threads` is above 1 | `ordered::search` |
| `Mode::Search` with one thread | `app::search` |
| `Mode::Search` otherwise | `app::search_parallel` |
| `Mode::Files` | `app::files` or `app::files_parallel` |
| `Mode::Types` | `app::types` |
| `Mode::Generate` | `app::generate` |

Every driver searches a `Haystack` with a `SearchWorker` from `worker.rs`.
`HaystackBuilder::build` keeps an operand, a regular file found by the walk,
and, during `Recursion::Gnu` with `-D read`, a device, FIFO, or socket. With
`-R` under `hgrep` the device action defaults to `DevAction::Read`, so `-r`
skips such files during the walk and `-R` reads them. `SearchWorker::search`
picks the binary detection of an operand or of a walked file, runs a
`--pre` command or a decompression command of `--search-zip` when one
applies, and otherwise searches the path. `process.rs` holds
`DEFAULT_COMMANDS`, which maps `.gz`, `.tgz`, `.bz2`, `.tbz2`, `.xz`, `.txz`,
`.lz4`, `.lzma`, `.br`, `.zst`, `.zstd`, and `.Z` to their decompressors and
puts `--` before the path. A decompressor that cannot start leaves the file
to be searched as it is. The standard error of a command is read up to
`MAX_COMMAND_STDERR_BYTES`, 16 MiB.

### The ripgrep path

`app::search_parallel` runs the parallel walk of
`HiArgs::walk_builder_for(roots)`. Each walker thread clones the
`SearchWorker`, whose printer writes into a `Buffer`, a `Colored<Vec<u8>>`.
After each file the thread hands the buffer to `BufferWriter::print_with`,
which locks the shared stdout sink and writes it whole, so the lines of one
file stay together while the order of files follows the walk threads. Unless
the output is line buffered, which is the default on a terminal, the sink is
a 256 KiB `BufWriter`, which
[the performance notes](../hgrep-hfind-performance.md) compare with
ripgrep. `--stats` totals are merged under a `Mutex`, and a broken pipe
turns into `WalkState::Quit`. `app::search` does the same on one thread and
applies `HiArgs::sort`.

`HiArgs::walk_builder_for` sets up the walker in two ways. In
`Recursion::Smart` it applies `.gitignore`, `.ignore`, `.rgignore`, the git
exclude file, the global gitignore, `--ignore-file`, and hidden-file
filtering, as [Walker](walker.md) describes. In `Recursion::Gnu` it turns
off those standard filters and hidden-file filtering, follows links with
`-R` or `--follow`, and adds `--gitignore` to the entry filter. Both keep
globs, file types, `--max-depth`, and `--max-filesize`, and both add
`--include`, `--exclude`, and `--exclude-dir` to the entry filter.

`--gitignore` installs a `gitfilter::GitFilter`. For the search root it finds
the repository above it, loads the sources of
`hc_internal::gitconfig::repo_sources` and every `.gitignore` from the
repository root down, and skips the root when those rules ignore it. During
the walk it skips each `.git` entry, starts over at a nested repository, and
keeps the state of each directory in a map behind a `RwLock`. Outside a
repository it applies no rule. [Filesystem helpers](filesystem-helpers.md)
covers the ignore files and the git configuration it reads.

### The ordered path

`ordered.rs` prints the results in the order of the walk while it searches
on several threads, so the output of the GNU printer, and of `hg` with file
operands only, does not depend on the thread count.

```mermaid
sequenceDiagram
    participant Prod as producer thread
    participant Jobs as WorkQueue of batches
    participant Work as worker threads
    participant Ring as Ring of slots
    participant Main as main thread
    participant Out as stdout

    Prod->>Prod: produce walks the operands in order
    Prod->>Ring: reserve sequence number
    Prod->>Jobs: push up to 256 haystacks with their numbers
    Prod->>Ring: put messages and warnings in their slots
    Jobs->>Work: pop a batch
    Work->>Work: search each haystack into a Vec
    Work->>Ring: put Ready::Done in its slot
    Main->>Ring: take the next sequence number
    Main->>Out: Emitter writes output, messages in place
    Main->>Ring: advance frees the slot
```

The producer assigns each `Item` a sequence number. `Ring::reserve` blocks
it while the number is more than the ring capacity ahead of the next number
to print, and the capacity is `(threads * 512).next_power_of_two()`. The
producer pushes a batch when it holds `BATCH`, 256, haystacks, before it
would wait on the ring, and at each `Item::Boundary`. Workers clone the
`SearchWorker` and print into a `Vec<u8>`. The main thread takes the slots in
order through `Ring::take`, and `Emitter::done` writes the output, the
separator between files, the stats, and the error and warning messages in
the place that the walk produced them. A broken pipe or `-q` after a match
sets `Ring::stop`.

The GNU printer prints `--` between groups of context lines, also across
files, and the first group of a file needs it only when something was
printed before. The GNU printer runs with `set_defer_lead(true)` here,
returns that separator as
`SearchResult::lead_separator`, and `Emitter` writes it only when an earlier
file used the output. `ordered::search_sequential` handles one thread and an
operand of `-`, and prints straight to stdout.

### The GNU walk

When `HiArgs::gnu_fast_walk` holds, which is `Recursion::Gnu` without
`--gitignore`, `--max-depth`, `--max-filesize`, `--one-file-system`, globs,
or file types, `ordered::operand_items` walks a directory operand with
`gnuwalk::Walker` in place of the walker of `hc-walker`.

- It descends depth first in the order that `read_dir` returns, without
  sorting by name. A directory of more than `INODE_SORT_THRESHOLD`, 10,000,
  entries is sorted by inode number.
- It skips symbolic links unless it follows them, and with `-R` it compares
  the device and inode of each directory with those on its stack and emits
  `warning: recursive directory loop` instead of descending.
- `(threads / 4).clamp(1, 4)` helper threads read the listings of the
  subdirectories of each directory ahead of the walk through a `Slot` per
  subdirectory, and the walk takes the listing from the slot when it gets
  there.
- It emits `Step::Boundary` before it enters a directory, which lets the
  producer send the batch it holds.

### The GNU search

`gnu_search.rs` holds the GNU printer. `GnuPrinter::search` runs a `Grep`
state over one buffer: `fillbuf` reads `GOOD_READSIZE` bytes after a
sentinel line terminator, `grepbuf` finds the matching lines, `prtext`,
`prline`, and `prpending` print them with their context, and `nlscan`
counts lines for `-n`.
[GNU grep compatibility](gnu-grep-compatibility.md) covers the output
configuration, the colors, and the regular expressions that it uses.

- Outside `-a` and `-z`, a NUL byte, or a hole in the file at the first
  read, marks the file binary. Output stops, and `binary file matches` is
  reported after the search when a line matched after that point.
  `--binary-files=without-match` ends the file at once.
- A regular file of at least `PARALLEL_MIN`, 4 MiB, is memory mapped whole
  when `GnuPrinterConfig::file_threads` is above 1, which happens when the
  search runs on one thread. `has_nul` scans the map in parallel, and
  `precompute` finds the matching lines of windows of `WINDOW`, 8 MiB, times
  the thread count with `map_init` of `hc_internal::par`, each part with its
  own copy of the matcher
  from `GnuExec::fork`. `-c` takes `parallel_count`, and output without
  context lines takes `print_parallel`.
- `worker::gnu_run` refuses an input file that is also standard output with
  `input file is also the output`.
- When `-m` stops the search of standard input, `finalize_stdin` moves its
  offset to just after the last selected line. Otherwise it seeks or reads
  standard input to its end.

## Patterns and matchers

`patterns::from_low_args` reads the patterns in one of two ways.

- Under `hgrep`, or when a GNU matcher is selected, `gnu_patterns` joins
  every `-e` and every `-f` file with newlines, or takes the first operand
  when neither is given, splits the result into lines, and drops duplicates.
  A leading `\-` of the operand is stripped unless the patterns are fixed
  strings. The sources stay in `Patterns::gnu_sources` as `GnuSource` values
  for the GNU regex compiler.
- Under `hg`, `rg_patterns` takes the first operand when no `-e` or `-f` is
  given, splits `-f` files into lines with a trailing carriage return
  dropped, refuses a line that is not UTF-8, and drops duplicates.

Pattern files, patterns from standard input, `--exclude-from` files, and the
configuration file are read through `read_pattern_with_limit`, which refuses
more than `MAX_PATTERN_FILE_BYTES`, 16 MiB.

```mermaid
flowchart TD
    start["HiArgs::matcher"] --> gnu{"uses_gnu_dialect: engine default and GnuMatcher Grep, Egrep, or Fgrep, or no matcher under hgrep"}
    gnu -- "yes" --> bg["build_gnu: hc-gnu regex, Dialect Basic, Extended, or Fixed"]
    gnu -- "no" --> eng{"EngineChoice"}
    eng -- "Default" --> br["build_rust: hc-grep RegexMatcher on matchador"]
    eng -- "Pcre2" --> bp["build_pcre2: hc-pcre"]
    eng -- "Auto" --> auto["build_rust, then build_pcre2 when it fails"]
```

`PatternMatcher` holds one of the three matchers, and each implements the
`Matcher` trait of `hc-grep`.

| Variant | Built by | Engine | Selected by |
| --- | --- | --- | --- |
| `PatternMatcher::Gnu(GnuAdapter)` | `build_gnu` | `hc_internal::gnu::regex` | `hgrep` by default with BRE, `-E` for ERE, `-F` for fixed strings, and `-G`, `-X`, `--basic-regexp`, `--extended-regexp` under either name |
| `PatternMatcher::Rust(RegexMatcher)` | `build_rust` | `hc_internal::grep::regex` on `matchador` | `hg` by default, and `-F` under `hg` |
| `PatternMatcher::Pcre(PcreMatcher)` | `build_pcre2` | `hc_internal::pcre` | `-P` under either name, `--pcre2`, `--engine pcre2` |

`build_rust` sets `multi_line(true)`, Unicode unless `--no-unicode`, and a
line terminator outside `--multiline`, and bans the NUL byte unless binary
detection is off. Its errors suggest `--pcre2` for a backreference or
look-around, `--multiline` for a literal that is not allowed, and `--text`
for a pattern that contains `\0`. `build_pcre2` joins the patterns as
alternatives. Under `hgrep` it refuses more than one pattern with
`the -P option only supports a single pattern`, turns off `multi_line`,
sets `dollar_endonly` and `ascii_bsd`, and uses `match_line` for `-x`.
Smart case checks for an uppercase letter outside an escape. `build_gnu`
compiles every `GnuSource` into one `gnu_regex::PatternSet`, with
`Scope::Words` for `-w`, `Scope::Lines` for `-x`, and UTF-8 matching in a
UTF-8 locale, and prints the warnings of the compiler.
[PCRE](pcre.md), the
[architecture document](https://github.com/riya-amemiya/matchador/blob/main/docs/architecture.md)
of `matchador`, and [Searcher and printer](searcher-and-printer.md) describe
the engines and the matcher trait.

## Help, man page, completions, and version

The texts are rendered when they are asked for, from `src/doc`. `defs.rs`
holds `FLAGS`, one `FlagDoc` per flag with its long and short names, its
value name, its `Category`, a one-line `doc`, a roff `long_doc`, its choices,
and its `Completion`. A `long_doc` refers to another flag as `\flag{name}` or
`\flag-negate{name}`, which `render_markup` replaces.
`rename(text, prog, tool)` replaces the word `ripgrep` with `tool` and the
word `rg` with `prog`, and every renderer passes the program name for both,
so every text names the binary that printed it.

| Output | Function | Template | Reached by |
| --- | --- | --- | --- |
| GNU help | `gnu::gnu_help` | `template.gnu.help` | `--help` under `hgrep` |
| Short help | `help::help_short` | `template.short.help` | `-h` under `hg` |
| Long help | `help::help_long` | `template.long.help` | `--help` under `hg` |
| Man page | `man::man_page` | `template.1` | `--generate man` |
| Bash, zsh, fish, PowerShell completion | `complete::complete_bash`, `complete_zsh`, `complete_fish`, `complete_powershell` | `encodings.sh`, `prelude.fish` | `--generate complete-bash`, `complete-zsh`, `complete-fish`, `complete-powershell` |
| GNU version | `gnu::gnu_version` | none | `-V` or `--version` under `hgrep` |
| Version | `version::version_short`, `version_long` | none | `-V` and `--version` under `hg` |
| PCRE2 version | `version::pcre2_version` | none | `--pcre2-version` |

- A template carries `!!PROG!!` and `!!VERSION!!`, and one placeholder per
  `Category`, such as `!!input!!` and `!!output-modes!!`, which the rows of
  that category replace. The man page also carries `!!PROG_UPPER!!`.
- `help_long` strips the roff of `long_doc` in `remove_roff` and fills each
  paragraph to `WIDTH`, 71 columns, after an eight-space indent.
- `gnu_help` keeps the GNU grep layout of the template and fills
  `!!RIPGREP!!` with a row for every flag that the template does not
  mention. Only the letters of `RG_SHORTS_UNDER_GREP`, which are `.`, `M`,
  `N`, `S`, `g`, `j`, `p`, and `t`, keep their short form there.
- The man page has a `GREP COMPATIBILITY` section that lists the meanings of
  the colliding letters under `hgrep`.
- `version_short` prints the program name, the package version, and
  `(happy-cracking)`. `version_long` adds `features:+pcre2` and the line of
  `pcre2_version`, which reports the built-in engine as available and JIT as
  unavailable.

The unit tests in `doc/mod.rs` hold the texts to the parser.
`doc_table_matches_the_parser` checks that every long flag of the parser has
a `FlagDoc` and the reverse, `help_and_man_document_every_flag` and
`completions_cover_every_flag` check each output for every flag,
`gnu_help_lists_every_option` checks every GNU long option and short letter
and the 79-column limit, and `rendered_docs_have_no_leftover_markup` checks
that no placeholder or markup is left.

## Configuration and environment

`hg` and `hrg` read a configuration file. `flags::config_args` reads the file
that `RIPGREP_CONFIG_PATH` names when it is set and not empty, trims each
line, skips empty lines and lines that start with `#`, and
`app::parse_with_config` parses those arguments in front of the command line.
A file that cannot be read prints a warning and the search goes on. `hgrep`
never reads the file, and `--no-config` or a help or version flag skips it.

| Variable | Read by | Effect |
| --- | --- | --- |
| `RIPGREP_CONFIG_PATH` | `flags::config_args` | configuration file of `hg` and `hrg` |
| `POSIXLY_CORRECT` | `app::parse_with_config`, `hc_internal::gnu::exclude::fnmatch` | `hgrep` stops reading options at the first operand, and the glob matching of `--include` and `--exclude` reads it |
| `TERM` | `hiargs::resolve_color`, `hiargs::gnu_colors` | `--color=auto` colors only when `TERM` is set and not `dumb` |
| `NO_COLOR` | `hiargs::resolve_color` | turns off `--color=auto` under `hg` |
| `GREP_COLORS`, `GREP_COLOR` | `hc_internal::gnu::colors::Colors::from_env` | colors of the GNU printer |
| `LC_ALL`, `LC_CTYPE`, `LANG` | `hc_internal::gnu::locale::Locale::from_env` | the first one that is set and not empty decides whether the locale is UTF-8 |
| `WSL_DISTRO_NAME` | `hiargs::hyperlink_config` | `wsl$` prefix of hyperlinks |
| `PWD` | `hiargs::current_dir` | working directory when `current_dir` fails |

`--hostname-bin` names a program whose output, up to
`MAX_HOSTNAME_BIN_BYTES`, 16 MiB, becomes the host name of hyperlinks.
Without it `hostname.rs` takes the node name of `rustix::system::uname`. `--gitignore` reads the git
configuration through `hc-fs`.

## Exit status

`messages::err_message` sets the `ERRORED` flag for every error, also when
`-s` or `--no-messages` keeps it off standard error, and `app::dispatch`
turns the outcome into the exit status.

| Status | When |
| --- | --- |
| 0 | a line was selected and no error occurred, or a line was selected under `-q` |
| 0 | a help, version, `--pcre2-version`, or `--generate` text was printed |
| 0 | `--color` got a value it does not accept under `hgrep`, which prints the GNU help |
| 1 | no line was selected and no error occurred, also with `-m 0` |
| 1 | `--type-list` found no type definition |
| 1 | `--directories` got a value it does not accept, or `--binary-files` did under `hg`, which lists the valid choices |
| 2 | an error occurred and no line was selected, or a line was selected without `-q` |
| 2 | a usage error, another invalid flag value, a regex that does not compile, `-u` under `hgrep`, or a command line without a pattern |

Under `-L`, `hgrep` exits with the status of the selected lines, so a listed
file without a match gives 1. Under `hg` and `hrg`, a search with no path
operand that finds no file to search reports `No files were searched` and
exits 2. A matcher error during the GNU search is fatal: the driver flushes
the output and calls `std::process::exit(2)`. A closed standard output ends
the search without an error message.
