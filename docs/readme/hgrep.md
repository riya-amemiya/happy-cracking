# hgrep

`hgrep`, `hg`, and `hrg` are one search program under three names. It accepts GNU grep 3.12 and ripgrep 15.1.0 command lines, and the name it runs under decides which of the two a command line follows where they differ: `hgrep` follows GNU grep, and `hg` and `hrg` follow ripgrep. [hgrep](../architecture/hgrep.md) explains how it works, and [Why hgrep and hfind outrun ripgrep and fd](../hgrep-hfind-performance.md) compares its search with ripgrep.

```sh
hgrep [OPTION]... PATTERNS [FILE]...
hg [OPTIONS] PATTERN [PATH ...]
hrg [OPTIONS] PATTERN [PATH ...]
```

## Installing

`cargo install hrg` installs `hrg`, `hgrep`, and `hg`. In a checkout of the repository, `cargo run -p hrg --bin hgrep -- ARGS` runs `hgrep`.

The name is read from the file name of the program, so a copy or a link works the same way. A name that ends in `rg`, such as `rg`, behaves like `hg`. A link named `egrep` or `hegrep` adds `-E`, a link named `fgrep` or `hfgrep` adds `-F`, and every other name behaves like `hgrep`. Error messages start with the name, such as `hgrep:` or `hg:`.

## Examples

```bash
hgrep -rn needle src/
hgrep -E 'foo|bar' notes.txt
hgrep -n -i flag firmware.bin
hgrep -r --gitignore TODO .
hgrep needle src/
hgrep -t rust -g '!target' needle
hgrep --help
hg needle src/
hg -r replacement 'needle' src/
hrg --json needle src/
```

```console
$ printf 'alpha\nBeta\ngamma beta\ndelta\n' | hgrep -n beta
3:gamma beta
$ printf 'alpha\nBeta\ngamma beta\ndelta\n' | hgrep -i beta
Beta
gamma beta
```

## The three names

Every GNU grep flag and every ripgrep flag works under all three names. Eleven short flags mean different things in the two tools, and they take the GNU grep meaning under `hgrep` and the ripgrep meaning under `hg` and `hrg`. The other meaning of each stays reachable through its long option.

| Flag | `hgrep` | `hg` and `hrg` |
| --- | --- | --- |
| `-r` | `--recursive` | `--replace` |
| `-h` | `--no-filename` | short help |
| `-L` | `--files-without-match` | `--follow` |
| `-s` | `--no-messages` | `--case-sensitive` |
| `-E` | `--extended-regexp` | `--encoding` |
| `-z` | `--null-data` | `--search-zip` |
| `-I` | `--binary-files=without-match` | `--no-filename` |
| `-T` | `--initial-tab` | `--type-not` |
| `-U` | `--binary`, which has no effect | `--multiline` |
| `-u` | a usage error, with exit status 2 | `--unrestricted` |
| `-0` | `--context=0` | `--null` |

`-d` is `--directories` under `hgrep`. Under `hg` and `hrg`, `-d` with a number is `--max-depth`, and `-d` with `read`, `skip`, or `recurse` is `--directories`.

A few parsing details also follow each tool. Under `hgrep` a unique prefix of a long option works, such as `--colo=always`, and `-e=beta` searches for `=beta`. Under `hg` a long option must be spelled in full, `-e=beta` searches for `beta`, and an unknown long option is reported together with the similar options, when there are any. `--binary` is GNU grep's `-U` under `hgrep` and ripgrep's `--binary` under `hg`. With `POSIXLY_CORRECT` set, `hgrep` reads every argument after the first operand as an operand.

## Searching directories

A directory operand without `-r` is searched like ripgrep searches it, under all three names. Files that `.ignore` or `.rgignore` ignore are skipped, and so are the files that `.gitignore` ignores inside a git repository. Hidden files and directories are skipped unless `--hidden` is given. `--no-ignore`, `-u` under `hg`, `--glob`, `--type`, and the other filters of ripgrep apply.

`-r`, `-R`, `--recursive`, `--dereference-recursive`, and `--directories=recurse` search like GNU grep. Every file is searched, hidden or ignored, and `--include`, `--exclude`, and `--exclude-dir` filter the names. `-R` also follows symbolic links, and under `hgrep` it also reads devices, FIFOs, and sockets. With `-R` and none of `--gitignore`, `--max-depth`, `--max-filesize`, `--one-file-system`, `--glob`, or `--type`, a symbolic link loop is reported as `warning: recursive directory loop`, which does not change the exit status.

`--gitignore` skips `.git` and the paths that the `.gitignore` files, the `info/exclude` file, and the global excludes file of the git repository ignore. It needs `-r`, `-R`, or `--directories=recurse`, and outside a git repository it skips nothing.

`-d read` reports a directory operand as `Is a directory` and exits with status 2, and `-d skip` skips it.

Without a path operand, `hgrep -r` searches the current directory. Otherwise `hgrep` reads standard input, and when standard input is a terminal it searches the current directory the way a directory operand is searched. `hg` and `hrg` read standard input when it is a file, a pipe, or a socket, and otherwise search the current directory. Names found under the current directory this way are printed without the leading `./`.

## Patterns and output

`hgrep` reads patterns as POSIX basic regular expressions. `-E` selects extended regular expressions, `-F` fixed strings, and `-P` the built-in PCRE2 compatible engine, which takes one pattern only. Several patterns can be given with `-e`, with `-f FILE`, or as lines of one pattern.

`hg` and `hrg` read patterns with the syntax of the Rust `regex` crate. `-P` or `--pcre2` selects the built-in PCRE2 compatible engine, and `--engine auto` tries the default engine first and the PCRE2 compatible one when the pattern does not compile there. Under every name, a pattern file may be at most 16 MiB.

`hgrep` prints like GNU grep. A line is prefixed with the file name when more than one operand is given or the file was found in a directory, line numbers appear with `-n`, and colors appear only with `--color`. Standard input is named `(standard input)`, or the value of `--label`. Once `hgrep` reads a NUL byte in a file, it prints no more lines of that file, and when a line matches after that point, it reports on standard error that the binary file matches:

```console
$ printf 'secret\0\1\2payload\n' > case.bin
$ hgrep secret case.bin
hgrep: case.bin: binary file matches
```

`-a` prints such a file as text. `-c` prints a count for each file, also when it is 0. The GNU grep output of `hgrep` keeps the order of the files on the command line and of the directory walk, whatever the number of threads. When the output goes into a file that the search reads, `hgrep` reports `input file is also the output` for that file and exits with status 2.

`hg` and `hrg` print like ripgrep. On a terminal they print a heading per file, line numbers, and colors. In a pipe each matching line follows its path and a colon, without a line number, such as `keep/a.txt:needle`, and a single file operand prints the lines alone. A file found in a directory stops being searched at its first NUL byte. `--json` prints the results as JSON, and `-r` replaces each match with the given text. The files of a directory come out in the order the threads finish them, the lines of one file stay together, and file operands alone keep their order on the command line.

Under `hgrep`, an output flag that GNU grep does not have switches to the output of ripgrep. These are `--colors`, `--column`, `--count-matches`, `--field-context-separator`, `--field-match-separator`, `--heading`, `--hyperlink-format`, `--include-zero`, `--json`, `-M`, `--max-columns-preview`, `--multiline`, `--path-separator`, `--passthru`, `-p`, `--replace`, `--stats`, `--trim`, and `--vimgrep`, and their negated forms.

## Configuration file and environment

`hg` and `hrg` read the configuration file that `RIPGREP_CONFIG_PATH` names. Each line of the file is one argument, after whitespace at both ends is trimmed. Empty lines and lines that start with `#` are skipped, and the arguments go in front of the command line. A file that cannot be read prints a warning, and the search goes on. `--no-config` skips the file, and `hgrep` never reads it.

| Variable | Effect |
| --- | --- |
| `RIPGREP_CONFIG_PATH` | the configuration file of `hg` and `hrg` |
| `POSIXLY_CORRECT` | `hgrep` stops reading options at the first operand, and the matching of `--include` and `--exclude` reads it |
| `TERM` | `--color=auto` colors only when `TERM` is set and is not `dumb` |
| `NO_COLOR` | turns off `--color=auto` under `hg` and `hrg` |
| `GREP_COLORS`, `GREP_COLOR` | the colors of `hgrep` |
| `LC_ALL`, `LC_CTYPE`, `LANG` | the first one that is set and not empty decides whether `hgrep` reads text as UTF-8 |
| `WSL_DISTRO_NAME` | the `wsl$` prefix of hyperlinks |

`--gitignore` also reads the git configuration files, which `HOME`, `XDG_CONFIG_HOME`, `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_SYSTEM`, and `GIT_CONFIG_NOSYSTEM` locate, as [Filesystem helpers](../architecture/filesystem-helpers.md) describes.

## Help, man page, and completions

`hgrep --help` prints the help in the layout of GNU grep, followed by a section named `Options from ripgrep, also accepted here`, and lists every flag of the program. `hg -h` prints one line per ripgrep flag, and `hg --help` prints every ripgrep flag with its full description. These texts hold the full list of flags.

`--generate man` prints the man page, and `--generate complete-bash`, `complete-zsh`, `complete-fish`, or `complete-powershell` prints a completion script. Every text names the program it was run as, so `hgrep --generate man` prints a page for `hgrep`. The man page has a `GREP COMPATIBILITY` section for the flags above, and it suggests where to save each script: the bash script as `hg.bash` in `$XDG_CONFIG_HOME/bash_completion` or `/etc/bash_completion.d/`, the fish script as `hg.fish` in `$HOME/.config/fish/completions`, and the zsh script as `_hg` in a directory of `$fpath`.

```sh
hg --generate man > hg.1
hg --generate complete-zsh > _hg
```

The first line of `hg --version` holds the name, the version, and `(happy-cracking)`, and `--pcre2-version` reports the built-in PCRE2 compatible engine. The first line of `hgrep --version` holds the name, `(happy-cracking)`, and the version.

## Exit status

| Status | Meaning |
| --- | --- |
| 0 | a line was selected and no error occurred, or a line was selected under `-q` |
| 1 | no line was selected and no error occurred |
| 2 | an error occurred, such as a bad pattern, a usage error, or a file that cannot be read |

A file that cannot be read gives status 2 even with `-s` under `hgrep`, which only hides the message. With `-L`, `hgrep` follows the selected lines: listing a file that has no match gives 1, and listing nothing because every file matched gives 0. `-d read` on a directory operand, `-u` under `hgrep`, and a command line without a pattern give 2. `--help`, `--version`, and `--generate` give 0, and `--type-list` gives 1 when no file type is defined. Under `hgrep`, a value that `-d` or `--directories` does not accept prints the valid values and gives 1, and a value that `--color` does not accept prints the help and gives 0. Under `hg` and `hrg`, a search without a path operand that finds no file to search reports that no files were searched and gives 2.
