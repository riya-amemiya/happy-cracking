# hfind

`hfind` and `hfd` are one file walker under two names. It accepts find expressions and fd 10.4.2 command lines, and it reads each command line as find syntax or as fd syntax from the arguments and the name it runs under. [hfind](../architecture/hfind.md) explains how it works, and [Why hgrep and hfind outrun ripgrep and fd](../hgrep-hfind-performance.md) compares its fd syntax with fd.

```sh
hfind [options] [path ...] [expression]
hfd [OPTIONS] [pattern] [path]...
```

## Installing

`cargo install hfd` installs `hfd` and `hfind`. In a checkout of the repository, `cargo run -p hfd --bin hfind -- ARGS` runs `hfind`.

The name is read from the file name of the program, so a copy or a link works the same way. Messages, help texts, and completion scripts use that name, so a link named `find` reports errors as `find:`, and a link named `myfd` shows `Usage: myfd [OPTIONS] [pattern] [path]...` in its usage errors.

## Examples

```bash
hfind .
hfind -L src -name '*.rs'
hfind . -type f -size -10k
hfind --no-ignore . -name '*.log'
hfind --help
hfd '\.rs$' src
hfd -e rs -x wc -l
hfd -H -I -t f config
```

## How a command line is read

The arguments are read from left to right.

1. A find primary, action, or operator, such as `-name`, `-type`, `-print0`, `(`, or `!`, makes the line find syntax. Find primaries that `hfind` does not implement, such as `-exec` or `-delete`, do the same, and the line is then refused.
2. `--` makes the line fd syntax.
3. `-H`, `-L`, `-P`, `--gitignore`, `--no-ignore`, `--help`, `-h`, `--version`, `-V`, `-a`, and `-o` alone decide nothing.
4. Any other fd option makes the line fd syntax. The arguments that the option takes are skipped, so in `hfind -x find {} -name x ;` the `-name` belongs to the command of `-x`.
5. When nothing decided, a name that ends in `fd`, such as `hfd`, reads the line as fd syntax, and any other name, such as `hfind`, reads it as find syntax.

A bare argument is therefore a path for `hfind` when the line holds no fd option, and the pattern followed by paths for `hfd` when the line holds no find primary.

| Command line | Read as |
| --- | --- |
| `hfind src/deep` | find syntax, listing `src/deep` and everything under it |
| `hfind -e md` | fd syntax, listing the files that end in `.md` |
| `hfind . -name x.md` | find syntax |
| `hfd '^x'` | fd syntax, with the pattern `^x` |
| `hfd src -type d` | find syntax, listing `src` and the directories under it |
| `hfd -- -name` | fd syntax, with the pattern `-name` |

## Find syntax

`hfind [options] [path ...] [expression]` walks each path and prints every entry for which the expression is true. Without a path it walks `.`. The paths are walked in the order given, and each one is printed before the entries under it, which come depth first in the order the file system lists each directory. On systems other than macOS, iOS, and the BSDs, a directory of more than 10,000 entries is listed in the order of its inode numbers. Hidden names are listed.

The options come first, before the paths:

| Option | Effect |
| --- | --- |
| `-H` | follow a symbolic link given as a path |
| `-L` | follow every symbolic link, and report a file system loop |
| `-P` | never follow a symbolic link, the default |
| `--gitignore` | skip `.git` and the paths that the git repository ignores, the default |
| `--no-ignore` | skip nothing |
| `--help` | print the help |

When several of `-H`, `-L`, and `-P` are given, the last one wins. `--help` after a path is read as a primary and refused.

The gitignore rules are those of the `.gitignore` files, the `info/exclude` file, and the global excludes file of the repository that holds the path, including the `.gitignore` files above the path. A path that the rules ignore is not walked, and outside a git repository nothing is skipped. `.ignore` and `.fdignore` files are not read in find syntax.

The expression is built from these parts.

| Part | True when |
| --- | --- |
| `-name PATTERN` | the last part of the path matches the glob `PATTERN` |
| `-iname PATTERN` | like `-name`, with ASCII letters compared without case |
| `-path PATTERN` | the whole path matches the glob `PATTERN` |
| `-ipath PATTERN` | like `-path`, with ASCII letters compared without case |
| `-regex PATTERN` | the whole path matches the regular expression `PATTERN` |
| `-iregex PATTERN` | like `-regex`, without case |
| `-type f`, `-type d`, `-type l` | the entry is a regular file, a directory, or a symbolic link |
| `-size [+-]N[cwbkMG]` | the size, rounded up to whole units, is `N`, more than `N` with `+`, or less than `N` with `-` |
| `-empty` | the entry is an empty regular file or an empty directory |
| `-mtime [+-]N` | the entry was modified `N` whole 24-hour periods ago, more with `+`, or fewer with `-` |
| `-mmin [+-]N` | like `-mtime`, in whole minutes |
| `-newer FILE` | the entry was modified after `FILE` |
| `-true`, `-false` | always, never |

Under `-L`, a link to a file or a directory has the type of its target, and a broken link stays `l`. The size units are `c` for bytes, `w` for 2 bytes, `b` for 512 bytes, `k` for 1024 bytes, `M` for 1024 `k`, and `G` for 1024 `M`, and a number without a unit counts 512-byte blocks.

| Part | Effect |
| --- | --- |
| `-print` | prints the path and a newline, and is true |
| `-print0` | prints the path and a NUL, and is true |
| `-maxdepth N` | descends at most `N` levels below each path |
| `-mindepth N` | applies the expression only `N` or more levels below each path |
| `( EXPR )` | groups |
| `! EXPR`, `-not EXPR` | is true when `EXPR` is false |
| `EXPR EXPR`, `EXPR -a EXPR`, `EXPR -and EXPR` | is true when both are, and skips the second when the first is false |
| `EXPR -o EXPR`, `EXPR -or EXPR` | is true when either is, and skips the second when the first is true |

Without `-print` or `-print0` in the expression, every entry for which it is true is printed with a newline. `-maxdepth` and `-mindepth` apply to the whole walk wherever they stand, the last of each wins, and in the expression they are true.

A glob compares bytes. `*` matches any run of bytes and `?` any one byte, both including `/`. `[...]` matches one byte from a set with ranges and the classes `[:alnum:]`, `[:alpha:]`, `[:blank:]`, `[:cntrl:]`, `[:digit:]`, `[:graph:]`, `[:lower:]`, `[:print:]`, `[:punct:]`, `[:space:]`, `[:upper:]`, and `[:xdigit:]`, and `[!...]` or `[^...]` matches one byte outside it. A backslash makes the next byte literal. A regular expression of `-regex` uses the syntax of the Rust `regex` crate, must match the whole path, compares bytes, and lets `.` match a newline.

`-newer` reads the time of `FILE` once, before the walk, and through a symbolic link under `-H` and `-L`. The comma operator, `-exec`, `-delete`, `-prune`, `-printf`, and the other find primaries that are not listed here are refused with `unknown predicate` or `the comma operator is not supported`.

## Fd syntax

`hfd [OPTIONS] [pattern] [path]...` lists the entries under each path, or under the current directory, whose name matches the regular expression `pattern`. Without a pattern every entry matches. `hfd -h` prints the options with short descriptions, and `hfd --help` prints every option with its full description, which is where the full list of options is. The options and their help texts are defined in `crates/search/find/src/fd/cli.rs`.

- The search skips hidden files and directories unless `-H` is given. Unless `-I` is given, it also skips what `.ignore`, `.fdignore`, and the global ignore file `fd/ignore` under `$XDG_CONFIG_HOME` or `~/.config` ignore, and inside a git repository what `.gitignore` ignores. `-u` does both.
- A pattern with an uppercase letter is case sensitive, and other patterns are not, unless `-s` or `-i` is given. `-g` reads the pattern as a glob, `-F` as a fixed string, and `-p` matches it against the whole path.
- A directory is printed with a trailing `/`. When the walk finishes within 100 ms, or within the time of `--max-buffer-time` in milliseconds, and finds at most 1000 entries, the results are printed sorted. After that, results are printed as they are found.
- Without a path, the results are printed without the leading `./`, unless `-0`, `-x`, `-X`, or `-l` is given. `--strip-cwd-prefix` changes that.
- `-x` runs a command for each result, and `-X` runs a command with all results, split into several runs when `--batch-size` or the length limit of a command line requires it. `{}`, `{/}`, `{//}`, `{.}`, and `{/.}` stand for the path, its last part, its parent, the path without its extension, and the last part without its extension, and `{{` and `}}` stand for `{` and `}`.

In a directory whose only `.md` file is `src/deep/x.md`, `--format` prints the template for it:

```console
$ hfd --format '{/.}|{//}' -e md
x|src/deep
```

The source and the tests show these differences in how a command line reaches the options:

- A line that holds a find primary is read as find syntax, also under `hfd`, so `hfd src -type d` lists directories with find syntax. Put `--` before such a word to search for it as a pattern.
- Usage lines, error messages, help texts, and completion scripts name the program as it was run, such as `Usage: hfd [OPTIONS] [pattern] [path]...` and `[hfd error]:`.
- `hfd --version` prints the program name and the version of the `hc-find` package, which is the version of every package of the workspace.
- `--gen-completions bash`, `elvish`, `fish`, `powershell`, or `zsh` prints a completion script. Without a value, the shell is taken from `SHELL`. The option is not listed in the help.

| Variable | Effect |
| --- | --- |
| `LS_COLORS` | the colors of the results |
| `NO_COLOR` | turns off colors under `--color auto`, and in the help |
| `XDG_CONFIG_HOME` | the directory that holds `fd/ignore`, when it is an absolute path |
| `SHELL` | the shell of `--gen-completions` without a value |
| `COLUMNS` | the width of the help when no terminal reports one |
| `CLICOLOR_FORCE`, `CLICOLOR`, `TERM`, `CI` | whether the help is colored |

## Help

`hfind --help` prints the options, tests, actions, and operators of find syntax, and it must come before any path. `hfd --help` and `hfd -h` print the help of fd syntax. Find syntax has no version option, so `hfind --version` is refused as an unknown predicate, and `hfd --version` prints the version.

## Exit status

In find syntax:

| Status | Meaning |
| --- | --- |
| 0 | the walk reported no error, or the help was printed |
| 1 | a path, a directory, or an entry could not be read, a symbolic link could not be followed, or a loop was found under `-L` |
| 2 | the command line does not parse, or the `FILE` of `-newer` cannot be read |

In fd syntax:

| Status | Meaning |
| --- | --- |
| 0 | the search finished, also without results, or the help, the version, or a completion script was printed |
| 0 | `-q` found a result |
| 1 | `-q` found no result |
| 1 | an error printed after `[hfd error]:`, such as an invalid regular expression, an invalid time, a pattern that names a directory, no search path that is a directory, an `--ignore-contain` value that is not a single name, or a pattern that only matches hidden names without `-H` |
| 1 | a command of `-x` or `-X` could not start or exited with a status other than 0 |
| 1 | the results could not be written |
| 2 | the options do not parse, such as an unknown option, an invalid `-S` value, `-q` with `-x`, or two placeholders in a command of `-X` |

In fd syntax, Ctrl+C ends the program by the signal. While colored results are printed, it first finishes the line in progress.
