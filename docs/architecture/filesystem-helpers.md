# Filesystem helpers

`hc-fs` in `crates/search/fs` holds the git ignore rules, the git
configuration, the NFC form of macOS file names, and the home directory of a
user, for the walks that do not use the ignore rules of
[the walker](walker.md). `hc-internal` re-exports its modules as
`hc_internal::ignore`, `hc_internal::gitconfig`, `hc_internal::nfc`, and, on
Unix, `hc_internal::unixhome`. The find form of `hfind` uses them in its own
walk in `crates/search/find/src/walk.rs` of `hc-find`. `hgrep` uses them in `GitFilter` of
`crates/app/hrg/src/gitfilter.rs`, which `HiArgs::walk_builder_for` installs
as the `filter_entry` closure of the walker under GNU recursion, where the
walker's own ignore rules are off, when `HiArgs::gitignore` is set.
[hfind](hfind.md) and [hgrep](hgrep.md) describe those commands.
`hc-walker` does not depend on `hc-fs` and reads its ignore files with its
own `gitignore` module.

| Module | Contents | Platforms |
| --- | --- | --- |
| `ignore` | `Ignore`, a chain of compiled ignore files, `load_ignore`, and `glob_to_regex` | All |
| `gitconfig` | `repo_sources`, which reads the git configuration of a repository and loads its global and `info/exclude` rules, and `RepoOpts` | All |
| `nfc` | `precomposed`, the NFC form of a decomposed name | Converts on macOS, returns `None` elsewhere |
| `unixhome` | `home_of`, the home directory of a named user | Unix only |

The crate depends on `matchador` for the regular expressions of the rules, on
`haymdall`, and on macOS only on `runicode`.

## A repository's ignore rules

```mermaid
flowchart TD
    repo["Repository directory"] --> gitdir["resolve_gitdir: .git directory, or the gitdir line of a .git file, then its commondir"]
    gitdir --> config["repo_config: system, global, and repository configuration"]
    config --> opts["RepoOpts: fold from core.ignorecase, precompose from core.precomposeunicode"]
    config --> excludes["excludes_path: core.excludesFile, or the XDG git/ignore"]
    excludes --> global["load_ignore of the global file, no parent"]
    global --> exclude["load_ignore of info/exclude, parent: the global file"]
    exclude --> seed["Seed returned by repo_sources"]
    seed --> stack["Caller: load_ignore of each .gitignore down to the file, each on top of the last"]
    stack --> ignored["Ignore::ignored asks the nearest node first"]
```

`repo_sources` returns the seed of the chain and the `RepoOpts` of the
repository. The callers then load the `.gitignore` of each directory between
the repository and the file on top of that seed, as `GitFilter` does in
`crates/app/hrg/src/gitfilter.rs`. Because `Ignore::ignored` asks the nearest
node first, a `.gitignore` rule wins over `info/exclude`, which wins over the
global file.

## Ignore files

`Ignore` is one compiled ignore file with a link to its parent. It holds one
`RegexSet` of the rules, a `negate` and a `dir_only` flag per rule, and
`base`, the offset in the relative path where the paths below the directory
of the file start.

`Ignore::ignored` takes the path relative to the repository, as bytes, and
whether it is a directory. It walks from the node to its parents. Each node
matches the path after its `base` and takes the last rule that matches and
applies, where a `dir_only` rule applies only to a directory. The first node
with such a rule decides, and a negated rule decides that the path is kept. A
path that no node decides is kept.

`load_ignore` reads one file and returns the new node, or the parent when the
file adds nothing.

1. It reads the file with `read_ignore_file_with_limit`, at most
   `MAX_IGNORE_FILE_BYTES`, 16 MiB. A missing file returns the parent with no
   message. Any other error sets the `errors` flag that the caller passed and,
   unless `quiet` is set, prints `<prog>: <path>: <error>` to stderr.
2. It removes a UTF-8 BOM, splits the lines at `\n`, and removes a `\r`
   before it.
3. `parse_rule` turns each line into a regular expression, or into nothing.
4. A file without rules returns the parent.
5. `RegexSetBuilder` of `matchador` compiles the rules with `unicode(false)`,
   `dot_matches_new_line(true)`, `size_limit` of `IGNORE_SIZE_LIMIT`,
   `1 << 28` or 256 MiB, and `dfa_size_limit` of `IGNORE_DFA_SIZE_LIMIT`,
   16 MiB. A set that fails to compile sets the `errors` flag, prints the
   error unless `quiet` is set, and returns the parent.

`IGNORE_SIZE_LIMIT` is 256 bytes in test builds, so
`huge_rule_reports_regex_error` reaches the limit with a rule of 4000 bytes.

`parse_rule` reads a line in this order:

| Line | Rule |
| --- | --- |
| Starts with `#` | None |
| Ends in spaces | The spaces are removed back to a space after an odd number of `\`, which stays |
| Starts with `!` | Negated |
| Ends with `/` | Only for directories, without the `/` |
| Empty after the above | None |
| Starts with `/` | Anchored at the directory of the file, without the `/` |
| Holds a `/` elsewhere | Anchored at the directory of the file |
| Holds no `/` | Matches at any depth |

An anchored rule becomes `^<glob>$` and any other rule `^(?:.*/)?<glob>$`.

### Globs

`glob_to_regex` turns a glob into the body of a regular expression, or
returns `None` for a glob that it cannot read, such as an unclosed `[`, a
trailing `\`, or an unknown POSIX class. `gitconfig` builds its path
conditions with the same function.

| Glob | Regular expression |
| --- | --- |
| A run of two or more `*` that fills a whole component at the end | `.*` |
| Such a run followed by `/` | `(?:.*/)?`, and the `/` is consumed |
| Any other run of `*` | `[^/]*` |
| `?` | `[^/]` |
| `[...]` | `[[...]&&[^\x2F]]`, the class without `/` |
| `[!...]` or `[^...]` | `[^\x2F...]` |
| `[:name:]` inside a class | The POSIX class of that name, one of 12 in `POSIX_CLASSES` |
| `\` and a byte | That byte, literal |
| Any other byte | An ASCII letter or digit as itself, any other byte as `\xHH` |

Every byte that is not an ASCII letter or digit is written as `\xHH`, so no
byte of the glob reaches the regular expression as a meta character.

`fold` is the `core.ignorecase` setting of the repository. Under `fold`,
`glob_to_regex` lowers the plain literal bytes, adds a lowercase copy of the
part of each range that lies in `A` to `Z`, and reads `[:upper:]` as
`[:lower:]`, while an escaped byte and a single character inside a class
stay as written. The
callers lower the ASCII letters of the path as well, in `child_rel` of
`crates/app/hrg/src/gitfilter.rs` and in `push_rel_component` and
`child_rel` of `crates/search/find/src/walk.rs`, so a folded rule and a folded
path meet in lowercase.

## Git configuration

`repo_sources` reads the configuration of one repository and returns the
global excludes file and `info/exclude` as a chain, with the `RepoOpts` that
the caller needs to build relative paths.

| `RepoOpts` | Setting | Use |
| --- | --- | --- |
| `fold` | `core.ignorecase` | Lowercase rules and paths |
| `precompose` | `core.precomposeunicode` | Pass each name through `nfc::precomposed` |

### Finding the git directory

`resolve_gitdir` takes `.git` when it is a directory. Otherwise it reads the
first line of the `.git` file, takes the path after `gitdir:` and an optional
space, relative to the repository when it is not absolute, and then reads the
first line of `commondir` in that directory. A non-empty `commondir` names
the directory that `resolve_gitdir` returns, relative to the git directory
when it is not absolute, so a linked worktree reads the configuration and
`info/exclude` of its main repository.

### Sources and their order

`repo_config` applies the sources in this order, and a later value of a key
replaces an earlier one:

1. The system file, `GIT_CONFIG_SYSTEM` or `/etc/gitconfig`, unless
   `GIT_CONFIG_NOSYSTEM` is true.
2. `GIT_CONFIG_GLOBAL` when it is set. Otherwise
   `$XDG_CONFIG_HOME/git/config`, or `$HOME/.config/git/config` when
   `XDG_CONFIG_HOME` is unset or empty, and then `$HOME/.gitconfig`.
3. `config` in the git directory.

`base_sources` reads the first two kinds once per process into a `OnceLock`.
The repository file and every included file are read on each call, because
the conditions of `includeIf` depend on the repository.

### The parser

`read_config_bytes` reads the format of git config files: `[section]` and
`[section "subsection"]` headers, `key = value` entries, a key without a
value, comments after `#` or `;`, quoted parts, the escapes `\n`, `\t`, `\b`,
`\\`, and `\"`, lines continued with `\`, and a UTF-8 BOM at the start.
Section names and keys are compared in lowercase. Any line it cannot read
ends the file with a failure, and `apply_config` parses into a copy of the
settings and keeps the copy only when the whole file parsed, so a broken file
changes nothing.

`apply_entry` keeps only what the walks need:

| Entry | Effect |
| --- | --- |
| `core.excludesFile` | The global excludes file. An empty value turns it off, and a relative path is taken from the repository directory |
| `core.ignorecase` | `RepoOpts::fold` |
| `core.precomposeunicode` | `RepoOpts::precompose` |
| `include.path` | Reads that file, relative to the including file |
| `includeIf "<condition>".path` | Reads that file when the condition holds |

A boolean key without a value is true, while `core.excludesFile`,
`include.path`, or the `path` of an `includeIf` whose condition holds fails
the file when it has no value. `config_bool` reads `true`, `yes`, and `on` as
true, the empty value, `false`, `no`, and `off` as false, and any other value
as an integer that is true when it is not 0. `config_int` reads a sign,
`0x` for hexadecimal, a leading `0` for octal, and a `k`, `m`, or `g` suffix,
with checked arithmetic, so a value that overflows is not an integer.
Includes nest at most `CONFIG_INCLUDE_DEPTH`, 10, levels, and an include
past that depth fails the file that holds it.

`condition_holds` knows three conditions:

| Condition | Holds when |
| --- | --- |
| `gitdir:<glob>` | The git directory, or its canonical path, matches the glob |
| `gitdir/i:<glob>` | The same, with both sides lowered |
| `onbranch:<glob>` | `HEAD` holds `ref: refs/heads/<branch>` and the branch matches the glob |

A `gitdir` glob that starts with `./` or `../` is taken from the canonical
directory of the including file, one that does not start with `/` gets `**/`
in front, and one that ends with `/` gets `**` appended. A `~` at its start
expands first. An `onbranch` glob that ends with `/` gets `**` appended.
Any other condition does not hold.

`expand_tilde` turns `~` into `$HOME` and `~user` into the home directory
that `unixhome::home_of` finds, and fails when that user has none.

### The size limit

Every file of this module goes through `read_config_file_with_limit`, which
reads at most `MAX_GITCONFIG_FILE_BYTES`, 16 MiB: the configuration files,
the `.git` file, `commondir`, and `HEAD`. A file over the limit fails with an
error that names Denial of Service and counts as missing.

## NFC names on macOS

The module comment of `nfc.rs` describes its input as the decomposed file
names of macOS, UTF-8-MAC or NFD, and NFC as the form that stands for the
UTF-8-MAC mapping of iconv that `core.precomposeunicode` of git uses.
`nfc::precomposed` returns
the NFC form of a name through `runicode::nfc` on macOS, and `None` for a
name that is ASCII or not UTF-8, so the caller keeps its bytes. On every
other system it returns `None` and the crate does not depend on `runicode`.
[unicode-data.md](unicode-data.md) names what the other crates read from
`runicode`. The callers ask
for it only when
`RepoOpts::precompose` is set, in `child_rel` of
`crates/app/hrg/src/gitfilter.rs` and in `crates/search/find/src/walk.rs`.

## Home directories

`unixhome` resolves `~user` without `getpwnam_r` of libc. Its module comment
gives the reason: local accounts come from `/etc/passwd`, and accounts of
NSS or LDAP fall back to `getent`, so the expansion of `~user` in git config
files keeps working off the hot path.

```mermaid
flowchart TD
    name["User name"] --> valid{"Empty, or holds NUL, slash, or colon"}
    valid -- yes --> none["None"]
    valid -- no --> passwd["Read /etc/passwd, at most 16 MiB"]
    passwd --> found{"A line whose first field is the name, with a sixth field that is not empty"}
    found -- yes --> home["That sixth field"]
    found -- "no, or the file cannot be read" --> dash{"Name starts with a dash"}
    dash -- yes --> none
    dash -- no --> getent["getent passwd name, stdout read at most 16 MiB"]
    getent --> parse["The same line search on its output"]
```

`home_from_passwd_bytes` skips empty lines and lines that start with `#`,
removes a `\r` at the end of a line, and splits a line into at most seven
fields at `:`. A name that starts with `-` never reaches `getent`, so it
cannot become an option of that command. When the output of `getent` passes
`MAX_PASSWD_FILE_BYTES`, the helper kills and reaps the child and returns
`None`, and an exit status that is not success or an empty output also
returns `None`.

## Platform differences

| Part | Unix | Elsewhere |
| --- | --- | --- |
| `unixhome` | Built, `#[cfg(unix)]` in `lib.rs` | Not built |
| `gitconfig::home_of` | `unixhome::home_of` | `None`, so `~user` does not expand |
| `gitconfig::os_path` | The raw bytes of the value | The value read as lossy UTF-8 |
| `nfc::precomposed` | NFC on macOS through `#[cfg(target_os = "macos")]`, `None` on other Unix systems | `None` |
| `runicode` | A dependency on macOS only | Not a dependency |

## Limits

| Constant | Value | Bounds |
| --- | --- | --- |
| `MAX_IGNORE_FILE_BYTES` | 16 MiB | One ignore file |
| `IGNORE_SIZE_LIMIT` | `1 << 28`, 256 MiB, and 256 bytes in tests | `size_limit` of the `RegexSet` of one ignore file |
| `IGNORE_DFA_SIZE_LIMIT` | 16 MiB | `dfa_size_limit` of the `RegexSet` of one ignore file |
| `MAX_GITCONFIG_FILE_BYTES` | 16 MiB | One configuration, `.git`, `commondir`, or `HEAD` file |
| `CONFIG_INCLUDE_DEPTH` | 10 | Nested includes |
| `MAX_PASSWD_FILE_BYTES` | 16 MiB | `/etc/passwd` and the output of `getent` |

Each reader with a limit reads one byte more than the limit through `take`
and fails when it gets it, so a device without an end, such as `/dev/zero`,
stops at the limit. The tests named `..._bounds_device_without_eof` in
`ignore.rs`, `gitconfig.rs`, and `unixhome.rs` read `/dev/zero` to pin this.

## Tests

The tests sit in the `tests` module of each source file. `gitconfig.rs`
covers the parser, the numbers, the conditions, the include depth, and
`resolve_gitdir` for a `.git` directory, a `.git` file with an absolute or
relative path, an empty one, and `commondir` in each form. `ignore.rs` covers
the globs, the rules, and `Ignore::ignored`, and `unixhome.rs` covers the
size limits and the lookup of the current user.
