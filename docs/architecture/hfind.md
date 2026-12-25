# hfind

The `hfd` package in `crates/app/hfd` installs `hfind` and `hfd` from one
implementation, which lives in `hc-find` in `crates/search/find`.
`hc-internal` re-exports `hc-find` as `hc_internal::find`. `src/bin/hfind.rs` and `src/bin/hfd.rs` of `hfd`
both call `hc_internal::find::main`, which reads the arguments and the
program name from argv0, takes the reading of bare positional arguments from
the name with `args::positionals`, and calls `run`. `run` takes the
arguments, the name, and that reading as its parameters, decides whether the
command line is find syntax or fd syntax, and hands it to one of two front
ends. Find syntax is parsed in `args.rs` and `expr.rs` and walked by the
walker in `walk.rs`. Fd syntax is parsed by `hc-args` from the option
table of `fd/cli.rs`, turned into `Opts` in `fd/parse.rs`, and walked by
`hc-walker` in `fd/walk.rs`. These paths are under `crates/search/find/src`.
`README.md` of `hfd` describes the two names as accepting find expressions
and fd 10.4.2 command lines.

```mermaid
flowchart TD
    argv["args::argv: arguments and the file name of argv0"] --> positionals["args::positionals: Pattern when the name ends in fd"]
    positionals --> mode{"args::mode"}
    mode -- "Mode::Find" --> parse["args::parse: global options and roots"]
    parse --> expr["expr::parse into Expr"]
    expr --> exec["lib::execute"]
    exec --> fw["walk::for_each evaluates Expr per entry"]
    mode -- "Mode::Fd" --> fd["fd::run: parse::parse builds Opts"]
    fd --> cfg["construct_config into Config"]
    cfg --> scan["fd::walk::scan on hc-walker"]
```

`args::bin_name` takes the file name of argv0, or `hfd` when argv0 is
missing or not UTF-8. `run` stores the name it is given in `PROG`, and every
message, help text, and completion script names that program, so a link
named `find` reports `find:`, and a caller of `run` that passes another name
reports that name.

## Choosing the syntax

`args::mode` scans the arguments from left to right.

1. A token of `FIND_TOKENS` decides find syntax at once. The list holds the
   primaries, actions, and operators that `expr.rs` implements, and also
   find primaries that it does not, such as `-exec`, `-delete`, `-prune`,
   and `-printf`, so such a command line is read as find syntax and refused
   with `unknown predicate`.
2. `--` decides fd syntax and ends the scan.
3. The tokens of `FIND_GLOBALS` (`-H`, `-L`, `-P`, `--gitignore`,
   `--no-ignore`), `NEUTRAL` (`--help`, `-h`, `--version`, `-V`), and
   `AMBIGUOUS` (`-a`, `-o`) decide nothing.
4. `fd_token` reads the argument with the `Reader` of `hc-args` and
   recognizes an fd option. A long name of `FD_LONG_VALUE` takes
   the next argument unless it carries `=value`, a long name of
   `FD_LONG_FLAG` takes none, and `--exec` or `--exec-batch` takes every
   argument up to `;`. A short cluster counts when every letter is in
   `FD_SHORT_FLAG`, `HIusigFalLp0q1hV`, until a letter of `FD_SHORT_VALUE`,
   `dEteSocjC`, which takes the next argument when it ends the cluster, or
   `x` or `X`, which starts a command. The scan skips the arguments an
   option takes, so `--exclude -name` stays fd syntax.
5. At the end, an fd option or `Positionals::Pattern` decides fd syntax,
   and anything else decides find syntax. `args::positionals` gives
   `Positionals::Pattern` to a program name that ends in `fd` after a
   trailing `.exe` is dropped, and `Positionals::Paths` to any other name,
   and a caller of `run` passes the reading itself.

| Arguments | Program | Syntax | Why |
| --- | --- | --- | --- |
| none or `src` | `hfind` | find | no fd option, and the name does not end in `fd` |
| none or `src` | `hfd` | fd | the name ends in `fd` |
| `. -name x` | `hfd` | find | `-name` is a find token |
| `-e rs` | `hfind` | fd | `-e` is an fd option |
| `-H src` | `hfind` | find | `-H` decides nothing |
| `-HI` | `hfind` | fd | the whole cluster is fd letters |
| `-- -name` | `hfind` | fd | `--` comes before `-name` |
| `-x find {} -name x ;` | `hfind` | fd | `-name` is an argument of `-x` |
| `src -exec rm {} ;` | `hfind` | find | `-exec` is a find token |

A bare positional argument is a root in find syntax and the pattern, then
the paths, in fd syntax. Under `hfind` a line without an fd option reads it
as a root, and under `hfd` a line without a find token reads it as the
pattern. The rows come from `disambiguation_table` in `args.rs` and
`unified_front_end_routes_by_tokens_and_name` in `tests/hfind_test.rs`.

## Find syntax

### Parsing

`args::parse` reads the global options while they lead the line: `-H` sets
`Follow::Cli`, `-L` sets `Follow::Always`, `-P` sets `Follow::Never`,
`--gitignore` and `--no-ignore` turn the gitignore filter on and off, and
`--help` prints `args::help_text`. Every argument up to the first one that
`is_expr_start` accepts, `(`, `!`, `,`, or anything that starts with `-`, is
a root, and `.` is the root when there is none. `--help` after a root is
part of the expression, where it is an unknown predicate.

`expr::parse` is a recursive descent parser over `parse_or`, `parse_and`,
`parse_not`, `parse_primary`, and `parse_pred`, so `-o` binds looser than
`-a` and adjacent terms, and `!` or `-not` binds tightest. An odd number of
negations becomes one `Expr::Not`. When the expression holds no `-print` or
`-print0`, `parse` wraps it as `Expr::And` of the expression and
`Expr::Print { nul: false }`. `-maxdepth` and `-mindepth` store their value
in the parser and stand for `Expr::True`, so they apply to the whole walk
wherever they stand, and the last one wins.

| Primary | `Expr` | Evaluation |
| --- | --- | --- |
| `-name`, `-iname` | `Expr::Glob` with `whole` false | `glob_match` on the base name |
| `-path`, `-ipath` | `Expr::Glob` with `whole` true | `glob_match` on the whole path |
| `-regex`, `-iregex` | `Expr::Regex` | `matchador` on the whole path, anchored as `^(?:PATTERN)$`, on bytes, with `.` matching a newline |
| `-type f`, `d`, `l` | `Expr::Type` | `Kind::File`, `Kind::Dir`, or `Kind::Link` of the entry |
| `-size [+-]N[cwbkMG]` | `Expr::Size` | size rounded up to units of 1, 2, 512, 1024, 1048576, or 1073741824 bytes, 512 without a suffix |
| `-empty` | `Expr::Empty` | a regular file of length 0 or a directory without entries |
| `-mtime`, `-mmin` | `Expr::Age` | whole 24-hour periods or whole minutes since the modification time |
| `-newer FILE` | `Expr::Newer` | modified after FILE, whose time is read when the line is parsed |
| `-true`, `-false` | `Expr::True`, `Expr::False` | constant |
| `-print`, `-print0` | `Expr::Print` | appends the path and a newline or a NUL to the sink |

`glob_match` compares bytes. `*` and `?` match `/` as well, a bracket
expression takes `!` or `^` for negation, ranges, backslash escapes, and the
POSIX classes from `[:alnum:]` to `[:xdigit:]`, and the `i` forms fold ASCII
letters only. `glob_match` retries only the last star it passed, so a
pattern of many stars does not backtrack through the earlier ones, and the
unit test `glob_star_is_linear` runs one with 20 stars against 40 bytes.
`-newer` reads the time of FILE through the link under `-H` and `-L`, and a
FILE that cannot be read is a parse error.

### The walk

`walk::for_each` lists every directory into a `Listing` and prints the
listings depth first in the order that `read_dir` returned the entries. It
runs `min(available_parallelism, 8)` helper threads, which list directories
ahead of the main thread, and the main thread prints. The output does not
depend on which thread listed a directory, and
`find_mode_prints_readdir_preorder` compares it five times with a recursive
`read_dir` walk written in the test.

```mermaid
sequenceDiagram
    participant Main as main thread
    participant Queue as queue of Slot
    participant Help as helper threads
    participant Out as BufWriter on stdout

    Main->>Main: roots visits a root and makes a Slot for it
    Main->>Main: drain takes the Slot and lists it
    Main->>Queue: queue_children pushes the Slot of each subdirectory
    Help->>Queue: pop the newest Slot
    Help->>Help: claim it, list it, queue its children
    Help->>Help: put the Listing in the Slot
    Main->>Out: write the output up to the next event
    Main->>Main: take the child Listing, or list it when no helper claimed it
```

`Walk::list` reads one directory. For each entry it skips `.git` and the
entries that the gitignore rules ignore when the filter is on, classifies
the entry, and, once the depth reaches `-mindepth`, calls the visitor of
`lib::execute`, which runs `expr::eval` and writes into the `Sink` of that
directory. A subdirectory to descend into becomes an `Event` that holds a
`Slot` with its `Node` and the offset in the output where its own listing
goes, and an error message becomes an `Event` with the text.
`Walk::drain` keeps a stack of listings, writes the bytes of each up to its
next event, prints a message after flushing stdout, and continues with the
listing of the child, which it takes from the slot. A helper that claimed
the slot first leaves the listing there, and otherwise the main thread lists
the directory itself. `AHEAD_LIMIT`, 4096, bounds the number of listings
that helpers queue children for ahead of the main thread.

- `classify` fetches metadata only when `expr::needs_meta` finds `-size`,
  `-empty`, `-mtime`, `-mmin`, or `-newer`, or when `-L` needs the target of
  a link or the identity of a directory. Otherwise the file type of the
  directory entry is enough.
- `Follow::Cli` follows a root that is a link, and `Follow::Always` follows
  every link. Each `Node` carries an `Anc` chain of the device and inode of
  its directories, and a directory already on the chain prints
  `File system loop detected` instead of being descended.
- `read_entries` sorts a directory of more than `INODE_SORT_THRESHOLD`,
  10,000, entries by inode number when `GNU_FIND` holds, which is on every
  target except macOS, iOS, and the BSDs. `GNU_FIND` also makes `-empty`
  report a directory it cannot read.
- `lib::execute` writes through a 256 KiB `BufWriter` on stdout.

The gitignore filter is on by default. `root_ignore` finds the repository
that holds a root, loads `hc_fs::gitconfig::repo_sources` and every
`.gitignore` from the repository root down to the parent of the root, and
skips the root when those rules ignore it. `Walk::scope` starts over at a
directory whose listing holds `.git`, and loads the `.gitignore` of each
directory inside a repository. Outside a repository no rule applies, and
hidden names are never skipped. Under `-L`, `skip_followed_dir` drops a
linked directory whose target is a `.git` directory or is ignored inside
the repository. [Filesystem helpers](filesystem-helpers.md) covers
`Ignore`, `load_ignore`, and the git configuration.

### Exit status

| Status | When |
| --- | --- |
| 0 | the walk reported no error, or `--help` printed the help |
| 1 | a root, a directory, or an entry could not be read, a link could not be followed, or a loop was found |
| 2 | the command line does not parse, or the FILE of `-newer` cannot be read |

Every error sets the `errors` flag that `lib::execute` reads, and `report`
and `Sink::report` print it as the program name, the path, and the system
error.

## Fd syntax

### Parsing

`fd::run` calls `parse::parse(bin(), args)`, which hands the arguments to
`hc_args::parse` with `COMMAND`, the `hc_args::Command` of `fd/cli.rs`.
`COMMAND` holds `SPECS`, the table of every option and positional argument,
the group of `--exec`, `--exec-batch`, and `--list-details` with its
conflicts, the about text, the text after the long help, and `fd` as the
word that the help replaces with the program name. A `Spec` holds the names,
the value kind, the action, the choices, the conflicts and requirements, and
the help texts of one argument, and `--exec` and `--exec-batch` take `;` as
their value terminator. The values of `--max-depth`, `--threads`,
`--max-buffer-time`, `--size`, and `--owner` are checked by the functions of
`fd/cli.rs` that their `Kind::Checked` names. `fd/parse.rs` builds `Opts`
from the `hc_args::Matches` and packs the switches of `FLAG_IDS` into
`Flags`. A refused command line, `--help`, and `--version` come back as
`hc_args::Stop`. `hc_args::help::render` builds the help, and
`hc_args::complete::generate` writes the completion scripts of the hidden
`--gen-completions` from the same table. The
[command line parser](args.md) describes the parsing, the errors, the help,
and the completions. The width of the help is the terminal width that
`terminal_width` reads with `rustix::termios::tcgetwinsize` from standard output, standard error, or
standard input, then `COLUMNS`, then 100, and never more than 98.
`hc_args::help::print` lays out and wraps the help text to that width.

`run_opts` turns `Opts` into a search.

1. `set_working_dir` applies `--base-directory`.
2. `Opts::search_paths` keeps the paths that are directories and reports the
   others, and an empty result is `No valid search paths given.`
3. `ensure_search_pattern_is_not_a_path` refuses a pattern that holds a path
   separator and names a directory, unless `--full-path` is given.
4. `build_pattern_regex` turns a `--glob` pattern into a regex through
   `GlobBuilder` and escapes a `--fixed-strings` pattern with
   `matchador::escape`.
5. `construct_config` resolves smart case with
   `smart::pattern_has_uppercase_char`, colors, hyperlinks, the ignore
   switches, and the filters into `Config`, whose switches are bits of
   `Set`.
6. `ensure_use_hidden_option_for_leading_dot_pattern` refuses a pattern that
   only matches names that start with a dot while hidden files are skipped.
7. `build_regex` compiles each pattern with `matchador::RegexBuilder`,
   case insensitive unless the search is case sensitive, and drops empty
   patterns, which match everything.
8. `walk::scan` walks and prints.

| Module | Holds |
| --- | --- |
| `fd/cli.rs` | `COMMAND`, `SPECS`, the value checks, `Opts`, `Flags`, and `FileType` |
| `fd/parse.rs` | `parse`, which builds `Opts` from `hc_args::Matches`, and `Completions` |
| `fd/mod.rs` | `run`, `run_opts`, `Config`, `Set`, and `Exit` |
| `fd/walk.rs` | `scan`, `build_walker`, `Visitor`, `Extensions`, the output buffer, and the SIGINT handler |
| `fd/output.rs` | `print_entry`, `LsColors`, and hyperlinks |
| `fd/exec.rs` | `CommandSet`, `FormatTemplate`, and the placeholders `{}`, `{/}`, `{//}`, `{.}`, `{/.}`, `{{`, `}}` |
| `fd/filter.rs` | `SizeFilter`, `TimeFilter`, `OwnerFilter`, and `FileTypes` |
| `fd/when.rs` | the durations and dates of `--changed-within` and `--changed-before` |
| `fd/smart.rs` | the regex scan for uppercase letters and for patterns that need a leading dot |
| `fd/fsx.rs` | path helpers and `config_dir` |

### The walk

`build_walker` sets up `hc_walker::WalkBuilder` from `Config`:
hidden files, `.ignore` and `.fdignore`, ignore files of parent directories,
`.gitignore`, the global gitignore, the git exclude file, whether a git
repository is required, `--exclude` as `!glob` overrides, `--follow`,
`--one-file-system`, `--max-depth`, `--ignore-file`, and the global ignore
file `fd/ignore` under `fsx::config_dir`, which is `XDG_CONFIG_HOME` when it
is absolute and `~/.config/` otherwise. `--max-results` runs the walk on one
thread. [Walker](walker.md) describes the walk itself.

`scan` runs the parallel walk with one `Visitor` per walker thread.
`Visitor::visit` skips the roots, skips a directory that holds an entry
named by `--ignore-contain`, turns a broken link into an entry, applies
`--min-depth`, and calls `Visitor::matches`, which checks the patterns
against the file name, or against the absolute path with `--full-path`,
then `Extensions`, `--type`, `--owner`, `--size` on files, and the time
filters. `--prune` stops the descent into a matching directory.

```mermaid
flowchart TD
    visit["Visitor::visit on a walker thread"] --> matches{"Visitor::matches"}
    matches -- "no" --> next["next entry"]
    matches -- "yes" --> emit["Visitor::emit"]
    emit --> cmd{"--exec or --exec-batch?"}
    cmd -- "exec" --> run["CommandSet::execute on this thread"]
    cmd -- "exec-batch" --> batch["batch of 256 paths to the executor thread"]
    cmd -- "neither" --> quiet{"--quiet?"}
    quiet -- "yes" --> stop["record a result and quit"]
    quiet -- "no" --> stream{"streaming?"}
    stream -- "no" --> buf["print_entry into scratch, push to Buffer"]
    buf --> full{"over 1000 entries or past the deadline?"}
    full -- "yes" --> start["start_streaming writes the Buffer"]
    stream -- "yes" --> local["print_entry into the local Vec"]
    local --> flush{"local Vec at FLUSH_AT, 64 KiB?"}
    flush -- "yes" --> write["write_out to stdout"]
```

`Visitor::emit` formats each result on the walker thread that found it with
`output::print_entry`. Until streaming starts the formatted bytes go into
the shared `Buffer` with their path. Streaming starts when the buffer holds
more than `MAX_BUFFER_LENGTH`, 1000, entries, or when the deadline of
`DEFAULT_MAX_BUFFER_TIME`, 100 ms, or of `--max-buffer-time` passes, which a
timer thread also watches. When the walk ends before that, `scan` sorts the
buffer by path and writes it, so a short listing comes out sorted. After
streaming starts each visitor writes its local buffer when it reaches
`FLUSH_AT`, 64 KiB, and when it is dropped at the end of the walk.
[Why hgrep and hfind outrun ripgrep and fd](../hgrep-hfind-performance.md)
compares this with the receiver thread of fd and covers the ASCII fast path
of `Extensions`.

`--exec` runs the command for each result on the walker thread. With more
than one thread, `CommandSet::execute` captures the output of the command
and writes it under the locks of stdout and stderr. `--exec-batch` and
`--list-details` send the paths in chunks of `BATCH_CHUNK`, 256, over an
`mpsc` channel to one executor thread, which splits them into command lines
that fit `--batch-size` and the argument length that `exec.rs` computes with
`sysconf`.

`print_entry` writes an OSC 8 hyperlink around the path when hyperlinks are
on, uses the `--format` template when given, colors the path with `LsColors`
from `LS_COLORS` or `DEFAULT_LS_COLORS`, writes the raw bytes of the path
when standard output is not a terminal, appends the path separator to a
directory outside `--format`, and ends the entry with a newline or, with
`--print0`, a NUL. Without a search path, `./` is stripped from the results
unless `--print0` or a command is given, and `--strip-cwd-prefix` overrides
that.

With colors on and no command, `scan` installs a SIGINT handler. The first
interrupt sets `INTERRUPTED`, the walkers quit, stdout is flushed, and
`Exit::KilledBySigint` restores the default action and raises SIGINT again,
so the process ends by the signal after a complete line, which
`fd_interrupt_during_colored_output_dies_by_sigint` checks. A second
interrupt raises it at once.

### Exit status

`Exit` in `fd/mod.rs` turns into the exit code.

| Status | When |
| --- | --- |
| 0 | the walk finished, also without a result, or `--quiet` found a result, or help, version, or completions were printed |
| 1 | `--quiet` found no result |
| 1 | an error printed after `[hfd error]:`, with the program name in the brackets, such as an invalid regex, an invalid date or duration, a pattern that names a directory, no valid search path, or a leading-dot pattern without `--hidden` |
| 1 | a command of `--exec` or `--exec-batch` failed to start or exited with a status other than 0 |
| 1 | stdout could not be written |
| 1 | `--gen-completions` without a value and no known shell in `SHELL` |
| 2 | `hc_args::parse` or `fd/parse.rs` refused the command line, such as an unknown option, an invalid `--size`, or `--quiet` with `--exec` |
| SIGINT | an interrupt during colored output ends the process by the signal |
