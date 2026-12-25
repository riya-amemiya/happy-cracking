# Walker

`hc-walker` in `crates/search/walker` walks directory trees for `hrg` and
`hfd`, and `hc-internal` re-exports it as `hc_internal::walker`. `hrg` builds
its walker in `HiArgs::walk_builder_for` of `crates/app/hrg/src/hiargs.rs`,
and the fd form of `hfd` builds its walker in `build_walker` of
`crates/search/find/src/fd/walk.rs` in `hc-find`. The crate depends on
`matchador` for its globs and on `haymdall`. [hgrep](hgrep.md) and
[hfind](hfind.md) describe the commands, and the [architecture
document](https://github.com/riya-amemiya/matchador/blob/main/docs/architecture.md)
of `matchador` describes the regular expression engine. [Why hgrep and hfind
outrun ripgrep and fd](../hgrep-hfind-performance.md) compares four parts of
this walker with the `ignore` crate, and this file links to it instead of
repeating it.

## Public surface

| Item | Use |
| --- | --- |
| `WalkBuilder` | Collects the roots and the options, then builds a `Walk` with `build` or a `WalkParallel` with `build_parallel` |
| `Walk` | The sequential walk, an `Iterator` of `Result<DirEntry, Error>` |
| `WalkParallel` | The parallel walk, driven by `run` with a closure that makes one visitor per thread, or by `visit` with a `ParallelVisitorBuilder` |
| `ParallelVisitor` | `visit` takes one `Result<DirEntry, Error>` and returns a `WalkState` |
| `WalkState` | `Continue`, `Skip` to leave the entries of a directory unwalked, or `Quit` to stop every thread |
| `DirEntry` | The path, the `FileType`, the depth, the inode on Unix, and `error`, which carries the errors of the ignore files of a directory |
| `tree_threads` | The thread count that the walker and its callers use on each platform |
| `gitignore` | `Gitignore` and `GitignoreBuilder`, the matcher of one or more ignore files |
| `glob` | `Glob`, `GlobBuilder`, `GlobSet`, and `Candidate` |
| `overrides` | `Override` and `OverrideBuilder`, the include and exclude globs of the caller |
| `types` | `Types` and `TypesBuilder`, the file type definitions and their selection |
| `Error`, `PartialErrorBuilder`, `Match` | The error type, the collector of several errors, and the verdict of a matcher |

```mermaid
classDiagram
    WalkBuilder --> Walk : build
    WalkBuilder --> WalkParallel : build_parallel
    WalkBuilder *-- IgnoreBuilder
    IgnoreBuilder --> Ignore : build_with_cwd
    Walk --> DirEntry : yields
    WalkParallel --> DirEntry : visits
    Ignore --> Ignore : parent
    Ignore *-- Shared
    Ignore *-- Gitignore : four per directory
    Shared *-- Override
    Shared *-- Types
    Shared *-- Gitignore : global and explicit
    Override *-- Gitignore
    Gitignore *-- GlobSet
    Types *-- GlobSet
```

`Ignore` wraps an `Arc<IgnoreInner>`, so a node is shared by every job and
every child that uses it. `Shared` holds what all nodes of one walk have in
common: the overrides, the types, the explicit ignore files, the global
gitignore, the names of custom ignore files, the options, and a cache of the
nodes built for the directories above a root.

## Reading a directory

`fsys::read_dir` reads one directory with `std::fs::read_dir` into a
`Listing`. On Unix every name goes into one `Vec<u8>` and each `Ent` keeps the
offset and length of its name, its `FileType` from the directory entry, and
its inode, as
[item 4](../hgrep-hfind-performance.md#4-directory-listings-are-packed-into-one-buffer)
of the performance note shows. When the directory entry carries no type, the
walker calls `symlink_metadata` for that entry later. The first error of the
iteration stops the read and is kept in `Listing::err`, and both walks report
it after the entries that were read, unless the sequential walk sorts.

The walker needs to know whether `.git`, `.jj`, `.ignore`, `.gitignore`, and
each custom ignore name exist in a directory. `Listing::lookup_all` answers
from the listing with a `Lookup` for each name.

| `Lookup` | When | What the walker does |
| --- | --- | --- |
| `Absent` | An ASCII name that the listing does not hold | Nothing |
| `Present(ty)` | The exact name with a known type that is not a symbolic link | Uses the file |
| `Unknown` | A non-ASCII name, a name that equals a listed name only when ASCII case is ignored, a symbolic link, or no listing | Checks the path with `exists` |

The `Unknown` cases leave the decision to the filesystem, which can fold case
or normalize names. When a directory sits at `max_depth`, the parallel walk
does not list it. On Unix `fsys::check_dir` opens it with
`O_RDONLY | O_DIRECTORY | O_CLOEXEC | O_NONBLOCK` through `OpenOptions` of
the standard library, so a directory that cannot be opened still reports its
error. `custom_flags` takes `O_DIRECTORY` and `O_NONBLOCK` from
`DIRECTORY_NONBLOCK`, which holds their values for Apple systems, for
FreeBSD, OpenBSD, and NetBSD, and for Linux and Android on x86, x86-64,
RISC-V, s390x, LoongArch64, ARM, AArch64, and PowerPC. On another Unix
system `check_dir` calls `std::fs::read_dir`, as it does outside Unix.

## Filtering an entry

`Worker::generate` of the parallel walk turns one `Ent` into a job or drops
it, in this order.

```mermaid
flowchart TD
    ent["Ent of a listing"] --> ty{"Type known from the listing"}
    ty -- no --> lstat["symlink_metadata"]
    ty -- yes --> link{"Symbolic link and follow_links"}
    lstat --> link
    link -- yes --> stat["metadata of the target, then check_symlink_loop for a directory"]
    link -- no --> skip{"Ignore::should_skip"}
    stat --> skip
    skip -- yes --> drop["Dropped"]
    skip -- no --> out{"Same file as stdout"}
    out -- yes --> drop
    out -- no --> size{"File larger than max_filesize"}
    size -- yes --> drop
    size -- no --> filter{"filter_entry closure returns false"}
    filter -- yes --> drop
    filter -- no --> job["Directory: Job::Entry. File: the batch of this directory"]
```

A root, at depth 0, is never filtered. `Walk::skip_entry` of the sequential
walk runs the same checks in the same order, with one difference: when
`max_filesize` is set, it returns the size check of a file as the verdict and
does not call the `filter_entry` closure for that file.

`skip_stdout` keeps the `Handle` of stdout when stdout is a regular file,
which `Handle::stdout` reads from the metadata of a duplicate of its file
descriptor. An entry whose
inode differs from it is kept without opening it, and an entry with the same
inode is opened to compare the device and the inode. Outside Unix
`Handle::stdout` returns `None`.

## The ignore stack

`IgnoreBuilder::new` turns on `hidden`, `ignore`, `parents`, `git_global`,
`git_ignore`, `git_exclude`, and `require_git`, and leaves
`ignore_case_insensitive` off. `WalkBuilder::standard_filters` switches the
first six together. `IgnoreBuilder::build_with_cwd` builds the root node and
the `Shared` part, and every directory of the walk gets a node from
`Ignore::add_child`.

`Ignore::load` reads the rules of one directory:

| Rules | Read when | From |
| --- | --- | --- |
| Custom ignore files | `add_custom_ignore_filename` named them and they exist | The directory, in the order the names were added |
| `.ignore` | `ignore` is on and the file exists | The directory |
| `.gitignore` | `git_ignore` is on and the file exists | The directory |
| `info/exclude` | `git_exclude` is on and `.git` is not `Absent` | The git directory |

A directory has git when `.git` exists while `require_git` and `git_ignore` or
`git_exclude` are on, or when `.jj` exists. When `.git` is a file, as in a
linked worktree, `resolve_git_commondir` reads its `gitdir: ` line and then
the `commondir` file of that git directory, and takes `info/exclude` from the
common directory. Both reads go through `read_gitdir_line_with_limit`, which
reads one line of at most `MAX_GITDIR_LINE_BYTES`, 16 MiB, and fails with an
error that names Denial of Service when the line is longer, so a `commondir`
that is a link to `/dev/zero` ends with an error.

`Ignore::add_child` returns the parent node unchanged when the directory has
no rules and no `.git` or `.jj`, as
[item 2](../hgrep-hfind-performance.md#2-directories-without-ignore-files-reuse-the-parent-node)
of the performance note explains. `IgnoreInner::finish` computes `any_git`,
`rel_rules`, `abs_rules`, and `any_rules` once per node, and
`Ignore::should_skip` calls the matchers only when `any_rules` is set, as
[item 3](../hgrep-hfind-performance.md#3-ignore-matching-uses-flags-computed-once-per-node)
explains.

### Directories above a root

`Ignore::add_parents` runs once per root that is a directory, when `parents`
or one of the git options is on. It canonicalizes the root and builds a node
for every directory above it, from the top down, with the filesystem as the
probe. These nodes are marked `is_absolute_parent`, and
`Shared::compiled` keeps a `Weak` reference to each under its path, so a
second root under the same parents reuses them. A rule of such a node is
matched against the absolute path, which `matched_ignore` builds from
`absolute_base`, the canonical root, joined with the path below the root.
Those rules apply only while `parents` is on.

### The global gitignore and explicit ignore files

`GitignoreBuilder::build_global` finds the global gitignore with
`gitconfig_excludes_path`. It reads `$HOME/.gitconfig` and then
`$XDG_CONFIG_HOME/git/config`, or `~/.config/git/config` when
`XDG_CONFIG_HOME` is unset or empty, and takes the first `excludesfile` value
that the regular expression
`(?im-u)^\s*excludesfile\s*=\s*"?\s*(\S+?)\s*"?\s*$` finds, with every `~`
replaced by the home directory. Without such a value it uses
`$XDG_CONFIG_HOME/git/ignore`. The patterns of this file are relative to the
current directory, which `WalkBuilder::current_dir` sets and which is
`std::env::current_dir` otherwise. `WalkBuilder::add_ignore` adds an explicit
ignore file, relative to the same directory.

### Precedence

`Ignore::should_skip` asks `Ignore::matched` for a verdict. An `Ignore`
verdict drops the entry, a `Whitelist` verdict keeps it even when it is
hidden, and no verdict leaves the decision to the hidden check. While
`hidden` is on, that check drops a name that starts with `.`, and on Windows
also a file with the hidden attribute, which `fsys::attr_hidden` reads.

```mermaid
flowchart TD
    path["Path and whether it is a directory"] --> ov{"Overrides"}
    ov -- ignore --> dropped["Skipped"]
    ov -- whitelist --> kept["Kept"]
    ov -- none --> ig{"Ignore files"}
    ig -- ignore --> dropped
    ig -- "whitelist, remembered" --> ty{"File types"}
    ig -- none --> ty
    ty -- ignore --> dropped
    ty -- "whitelist or none" --> white{"A whitelist from the ignore files or the types"}
    white -- yes --> kept
    white -- no --> hidden{"hidden on and a hidden name"}
    hidden -- yes --> dropped
    hidden -- no --> kept
```

Inside the ignore files, `Ignore::matched_ignore` keeps one verdict per kind
of file. For each kind, the nearest directory whose rules match decides,
because the walk up the chain stops filling a kind once it has a verdict. The
kinds then combine in this order, and the first one with a verdict wins:

1. Custom ignore files.
2. `.ignore`.
3. `.gitignore`.
4. `info/exclude`.
5. The global gitignore.
6. Explicit ignore files, the last one added first.

`.gitignore` and `info/exclude` rules stop at the first directory of the chain
that has git, so the rules of a parent repository do not reach into a nested
one. With `require_git` on, the git rules and the global gitignore apply only
when some directory of the chain has `.git` or `.jj`. The tests in the
`tests` module of `crates/search/walker/src/dir.rs` pin this order:
`custom_ignore_over_ignore`, `custom_ignore_precedence`,
`ignore_over_gitignore`, `exclude_lowest`, `stops_at_git_dir`,
`gitignore_no_git`, and `gitignore_allowed_no_git`. `hidden_and_whitelist` in
`crates/search/walker/src/tests.rs` pins that a whitelisted hidden file is
walked.

### Gitignore files

`GitignoreBuilder::add` reads a file with `read_gitignore_file_with_limit`.
It reads at most `MAX_GITIGNORE_FILE_BYTES`, 16 MiB, plus one byte, and fails
with an error that names Denial of Service when the file is longer, so a
device without an end such as `/dev/zero` ends after that many bytes. Lines
end at `\n`, a `\r` before it is removed, and a U+FEFF on the first line is
removed. The first line that is not UTF-8 stops the file with an error tagged
with its line number, and the rules of the lines before it stay.
`GitignoreBuilder::add_line` turns a line into a glob:

| Line | Glob |
| --- | --- |
| Starts with `#` | No rule |
| Ends in whitespace, unless it ends with `\` and a space | The whitespace is removed |
| Starts with `\!` or `\#` | The `\` is removed and the rest is literal |
| Starts with `!` | A whitelist rule |
| Starts with `/` | The `/` is removed and the rule is anchored at the directory of the file |
| Ends with `/` | The `/` is removed and the rule matches only directories |
| Not anchored, has no `/`, and is not `**` | `**/` is put in front, so the name matches at any depth |
| Ends with `/**` | `/*` is appended |

Every glob is built with `literal_separator` and `backslash_escape` on.
`Gitignore::matched` removes `./` and the directory of the file from the
front of the path and asks `GlobSet::last_match` for the highest numbered
glob that matches and that is not a directory rule tested against a file. The
last matching line of the file therefore decides.

`create_gitignore` collects the errors of the ignore files of a directory
with `PartialErrorBuilder::push_ignore_io`, which drops I/O errors. A file
that cannot be read, that is larger than the limit, or that has a line that
is not UTF-8 therefore adds no error, while a glob that does not parse is
reported with the path and the line. `ignore_file_errors_are_attached` in
`crates/search/walker/src/tests.rs` pins that such an error reaches the
caller through `DirEntry::error` of the directory in both walks.

## Globs

`GlobBuilder::build` parses a glob into `Token`s and writes one regular
expression for it, which starts with `(?-u)`, adds `(?i)` when
`case_insensitive` is on, and is anchored with `^` and `$`.

| Token | Glob | Regular expression |
| --- | --- | --- |
| `Literal` | A character, or one after `\` when `backslash_escape` is on | The character, with ASCII meta characters escaped and other bytes as `\xNN` |
| `Any` | `?` | `[^/]` with `literal_separator`, `.` without |
| `ZeroOrMore` | `*` | `[^/]*` with `literal_separator`, `.*` without |
| `RecursivePrefix` | `**/` at the start | `(?:/?\|.*/)`, or `.*` when it is the whole glob |
| `RecursiveSuffix` | `/**` at the end | `/.*` |
| `RecursiveZeroOrMore` | `/**/` | `(?:/\|/.*/)` |
| `Class` | `[...]`, negated with `!` or `^` | `[...]` or `[^...]` |
| `Alternates` | `{a,b}` | `(?:a\|b)`, without the empty branches unless `empty_alternates` is on |

`**` that is not a whole path component becomes two `ZeroOrMore` tokens.
`backslash_escape` is on by default where `\` is not a path separator. With
`allow_unclosed_class` on, a `[` without a closing `]` is a literal `[`, and
without it the glob fails with `ErrorKind::UnclosedClass`. The regular
expressions compile through `matchador` with `dot_matches_new_line`, and both
`size_limit` and `dfa_size_limit` are `REGEX_SIZE_LIMIT`, 10 MiB.

`GlobSet::new` sorts each glob into the first `MatchStrategy` that fits it,
so most globs never run a regular expression. Each strategy keeps the indexes
of its globs.

| Strategy | Example glob | How a path is tested |
| --- | --- | --- |
| `Extension` | `**/*.rs` | Hash lookup of `Candidate::ext`, here `.rs` |
| `BasenameLiteral` | `**/target` | Hash lookup of `Candidate::basename` |
| `Literal` | `Cargo.lock` | Hash lookup of the whole path |
| `Suffix` | `**/foo/bar` | Hash lookups of the path ends of each stored length, here `/foo/bar`, and of the whole path `foo/bar` |
| `Prefix` | `abc/**` | Hash lookups of the path starts of each stored length, here `abc/` |
| `RequiredExtension` | `**/*.tar.gz` with `literal_separator`, as from a gitignore line | The regular expressions of the globs that end in `Candidate::ext`, here `.gz` |
| `Regex` | Anything else | One `RegexSet` of all such globs |

The lookups hash with `Fnv`, an FNV-1a hasher. `IndexMap` keeps a bit for
each key length it holds, with every length of 63 or more on one bit, so a
path whose length matches no key skips the lookup, and `Affix` groups its
keys by length. `Candidate` holds the path as bytes, raw on Unix and with
every separator turned into `/` elsewhere, and the offsets of its base name
and its extension. `GlobSet::last_match` keeps
the highest index that matches and skips a strategy whose highest index
cannot beat it.

## Overrides

`Override` wraps a `Gitignore` that `OverrideBuilder` builds with
`allow_unclosed_class` off. `Override::matched` inverts the verdict of the
globs, so a plain glob whitelists and a glob that starts with `!` ignores. A
file that matches no glob is ignored when at least one plain glob exists, and
a directory that matches no glob gets no verdict, so the walk still enters
it. The overrides are checked before the ignore files and the types, so a
whitelisted override wins over a `.gitignore` rule.

## File types

`TypesBuilder::add` adds a glob to a named type and refuses `all` and a name
that is not alphanumeric with `Error::InvalidDefinition`.
`TypesBuilder::add_def` takes `name:glob`, or `name:include:a,b` to copy the
globs of other types. `select` and `negate` take a type name or `all`, and
`build` fails with `Error::UnrecognizedFileType` for a name that has no
definition.

`TypesBuilder::build` compiles the globs with `literal_separator` on, and
`Types::matched` matches them against the file name alone. A directory gets
no verdict. The last matching glob decides, and a negated selection ignores
the file while a selected one whitelists it. A file that matches nothing is
ignored when any type is selected.

`TypesBuilder::add_defaults` adds `DEFAULT_TYPES` from
`crates/search/walker/src/default_types.rs`, 214 entries that each map one or
more names, such as `py` and `python`, to their globs. The test
`default_types_are_sorted` keeps the entries sorted by their first name.

## Symbolic links and file systems

Without `follow_links`, a symbolic link is yielded as an entry and not
entered. A root is the exception: the parallel walk reads a root with
`fs::metadata`, and the sequential walk enters a root that is a link to a
directory.

With `follow_links`, `Worker::generate` reads the target with
`fs::metadata`, and for a directory `check_symlink_loop` compares the
`Handle` of the target with the `Handle` of every directory in the `Ignore`
chain up to the first node above the root. A `Handle` is the device and the
inode on Unix and the canonical path elsewhere. `Ignore::add_child` keeps
every directory in the chain while links are followed, so that comparison
sees every ancestor. The sequential walk keeps the paths of the directories
it entered in `Wd::ancestors` and compares the same handles. Both walks
report `Error::Loop` with the message
`File system loop found: <child> points to an ancestor <ancestor>`, which
`symlink_loop_errors_match` pins.

`same_file_system` reads the device of each root with `fsys::device_num`. A
directory on another device is yielded and not entered. Outside Unix
`device_num` fails with `walkdir: same_file_system option not supported on
this platform`.

## Errors

| `Error` | Raised for |
| --- | --- |
| `Io` | A failed read, open, or stat |
| `WithPath` | Any error, wrapped with the path it concerns |
| `WithLineNumber` | An error of one line of an ignore file, from `Error::tagged` |
| `WithDepth` | An error of the walk, wrapped with its depth, which `Display` leaves out |
| `Loop` | A followed link that points to an ancestor |
| `Glob` | A glob that does not parse or compile |
| `UnrecognizedFileType` | A selected type without a definition |
| `InvalidDefinition` | A type name or definition that `TypesBuilder` refuses |
| `Partial` | Two or more errors, from `PartialErrorBuilder::into_error_option` |

The sequential walk yields an error as an `Err` item, and the parallel walk
passes it to `ParallelVisitor::visit`. The errors of the ignore files of a
directory travel on `DirEntry::error` of that directory instead. The errors
of the directories above a root come back from `Ignore::add_parents` before
the first entry of that root. The two walks word a missing root differently,
and `nonexistent_root_errors` pins both messages.

## The sequential walk

`Walk` drives `Wd`, an iterator in the style of `walkdir`. `Wd` keeps a stack
of `WdList`, one per open directory. A `WdList` starts as `ListState::Lazy`
and reads its directory the first time the walk needs its listing or its
next entry. `EventIter` turns the entries into `Dir`, `File`, and `Exit`
events, and `Walk` keeps one `Ignore` per open directory in `igs`, pushed on
`Dir` and popped on `Exit`. A skipped directory
pushes a copy of the current node so that its `Exit` pops it again.
`Walk::enter_dir` hands the listing of the new directory to `add_child` as the
probe when the directory was pushed and is below `max_depth`.

`WalkBuilder::sort_by_file_name` sorts each listing, with the errors of a
listing before its entries, and only the sequential walk sorts. `hrg` runs
the sequential walk in `search` and `files` of `crates/app/hrg/src/app.rs`
and in `crates/app/hrg/src/ordered.rs`, and the parallel walk in the other
paths of `app.rs`.

## The parallel walk

### Threads

`WalkBuilder::threads` sets the thread count. With 0, the walker takes
`available_parallelism` capped at 12 and passes it through `tree_threads`,
which caps it at 6 on macOS and returns it unchanged elsewhere. By default
`hrg` passes `tree_threads` of `available_parallelism` without the cap of 12,
as
[item 6](../hgrep-hfind-performance.md#6-the-default-thread-count-is-not-capped-at-12)
explains, and `hfd` passes `tree_threads` of `available_parallelism` capped
at 64, and one thread when the number of results is limited. With one thread
the walk runs on the calling thread, and otherwise `std::thread::scope` runs
one worker per thread. Each worker gets its own visitor from the
`ParallelVisitorBuilder`, and the walk builds one more visitor for the errors
of the roots.

### Jobs

```mermaid
flowchart TD
    roots["Roots, dealt round robin"] --> queue[("One Mutex VecDeque of Job per thread")]
    queue --> next["Pool::next_job: own back, then the front of the other queues"]
    next --> entry{"Job::Entry or Job::Files"}
    entry -- "Job::Entry of a file" --> visit["Visit it"]
    visit --> next
    entry -- "Job::Entry of a directory" --> read["read_dir, add_child, then visit the directory"]
    read --> state{"WalkState"}
    state -- Skip --> next
    state -- Quit --> quit["Pool::quit_now"]
    state -- Continue --> descend["Worker::descend: generate each Ent"]
    descend -- directories --> queue
    descend -- files --> batch["Worker::visit_files on this thread"]
    batch -- "idle thread and remaining cost over SPLIT_COST" --> half["Push half as Job::Files"]
    half --> queue
    entry -- "Job::Files" --> batch
    batch --> next
```

`Pool` holds one `Mutex<VecDeque<Job>>` per thread. A worker pushes to the
back of its own queue and pops from the back, and when its queue is empty it
takes from the front of the other queues, starting at the next thread. A job
is either `Job::Entry` with a `DirEntry` and the `Ignore` node of its parent,
or `Job::Files` with a batch of files. With more than one thread,
`Worker::descend` pushes only the directories as jobs and visits the files of
the directory as one batch on the same thread, as
[item 1](../hgrep-hfind-performance.md#1-files-are-visited-in-batches-not-queued-one-by-one)
explains. `Worker::visit_files` checks whether to split after each of the
first seven files and after every eighth file after that. It splits when
another thread is idle, more than one file is left, and the average time per
visited file times the files left exceeds `SPLIT_COST`, 200 microseconds.
With one thread every entry is a `Job::Entry`.

`Worker::run_one` reads a directory before it visits it, so the visitor sees
the errors of its ignore files on the entry. A visitor that returns `Skip`
for a directory keeps the walk out of it.

### Reads on macOS

On macOS `dir_read_limit` is 8, and a pool with more threads than that lets
at most 8 of them run `read_dir` at the same time. `Pool::acquire_reader`
waits for a free slot by yielding 64 times and then sleeping 50 microseconds
between tries. Elsewhere `dir_read_limit` is `usize::MAX` and the pool has no
limiter.

### The end of a walk

`Pool` counts the queued jobs in `pending` and the waiting threads in
`idle`. A thread that finds no job waits on a `Condvar`, and a push wakes one
waiting thread. When every thread is idle and no job is pending, the last
thread sets `done` and wakes the others. A visitor that returns `Quit` makes
`Pool::quit_now` set `quit` and wake every thread, and the loops of
`descend` and `visit_files` check `quit` before each entry.
`quit_stops_parallel_walk` pins that a walk of 50 directories with 4 threads
visits at most 4 entries when every visit returns `Quit`.

## Tests

The tests live in `crates/search/walker/src/tests.rs` and in the `tests`
modules of `dir.rs`, `gitignore.rs`, `glob.rs`, `overrides.rs`, and
`types.rs`. `assert_paths` in `tests.rs` runs every walk test through both the
sequential and the parallel walk and compares the sorted paths.
`many_files_are_split_across_threads` and
`slow_visitors_are_balanced_across_threads` cover the batches of files.
