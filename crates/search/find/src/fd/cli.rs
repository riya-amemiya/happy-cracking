use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::exec::CommandSet;
#[cfg(unix)]
use super::filter::OwnerFilter;
use super::filter::SizeFilter;
use super::{fsx, print_error};
use hc_walker::tree_threads;

pub(super) const HIDE: u8 = 1;
pub(super) const HIDE_SHORT: u8 = 2;
pub(super) const REQUIRE_EQUALS: u8 = 4;
pub(super) const HYPHEN: u8 = 8;
pub(super) const HIDE_PV: u8 = 16;
pub(super) const HIDE_DEFAULT: u8 = 32;
pub(super) const EXCLUSIVE: u8 = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Set,
    Append,
    SetTrue,
    Count,
    Help,
    Version,
}

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Flag,
    Text,
    Path,
    Num,
    Threads,
    Millis,
    Size,
    #[cfg(unix)]
    Owner,
    Choice(&'static [Choice]),
}

pub(super) struct Choice {
    pub(super) name: &'static str,
    pub(super) aliases: &'static [&'static str],
    pub(super) help: Option<&'static str>,
}

pub(super) struct Spec {
    pub(super) id: &'static str,
    pub(super) short: Option<char>,
    pub(super) long: Option<&'static str>,
    pub(super) aliases: &'static [&'static str],
    pub(super) index: usize,
    pub(super) value: &'static str,
    pub(super) action: Action,
    pub(super) kind: Kind,
    pub(super) min: usize,
    pub(super) max: usize,
    pub(super) bits: u8,
    pub(super) conflicts: &'static [&'static str],
    pub(super) overrides: &'static [&'static str],
    pub(super) requires: &'static [&'static str],
    pub(super) default: Option<&'static str>,
    pub(super) missing: Option<&'static str>,
    pub(super) terminator: Option<&'static str>,
    pub(super) help: Option<&'static str>,
    pub(super) long_help: Option<&'static str>,
}

const fn flag(id: &'static str, long: &'static str) -> Spec {
    Spec {
        id,
        short: None,
        long: Some(long),
        aliases: &[],
        index: 0,
        value: "",
        action: Action::SetTrue,
        kind: Kind::Flag,
        min: 0,
        max: 0,
        bits: 0,
        conflicts: &[],
        overrides: &[],
        requires: &[],
        default: None,
        missing: None,
        terminator: None,
        help: None,
        long_help: None,
    }
}

const fn opt(id: &'static str, long: &'static str, value: &'static str) -> Spec {
    Spec {
        value,
        action: Action::Set,
        kind: Kind::Text,
        min: 1,
        max: 1,
        ..flag(id, long)
    }
}

const fn positional(id: &'static str, index: usize) -> Spec {
    Spec {
        long: None,
        index,
        value: id,
        ..opt(id, id, id)
    }
}

impl Spec {
    const fn short(self, short: char) -> Spec {
        Spec {
            short: Some(short),
            ..self
        }
    }

    const fn short_only(self, short: char) -> Spec {
        Spec {
            short: Some(short),
            long: None,
            ..self
        }
    }

    const fn alias(self, aliases: &'static [&'static str]) -> Spec {
        Spec { aliases, ..self }
    }

    const fn bits(self, bits: u8) -> Spec {
        Spec { bits, ..self }
    }

    const fn conflicts(self, conflicts: &'static [&'static str]) -> Spec {
        Spec { conflicts, ..self }
    }

    const fn overrides(self, overrides: &'static [&'static str]) -> Spec {
        Spec { overrides, ..self }
    }

    const fn requires(self, requires: &'static [&'static str]) -> Spec {
        Spec { requires, ..self }
    }

    const fn append(self) -> Spec {
        Spec {
            action: Action::Append,
            ..self
        }
    }

    const fn count(self) -> Spec {
        Spec {
            action: Action::Count,
            ..self
        }
    }

    const fn act(self, action: Action) -> Spec {
        Spec { action, ..self }
    }

    const fn kind(self, kind: Kind) -> Spec {
        Spec { kind, ..self }
    }

    const fn values(self, min: usize, max: usize) -> Spec {
        Spec { min, max, ..self }
    }

    const fn default(self, value: &'static str) -> Spec {
        Spec {
            default: Some(value),
            ..self
        }
    }

    const fn missing(self, value: &'static str) -> Spec {
        Spec {
            missing: Some(value),
            ..self
        }
    }

    const fn terminator(self, value: &'static str) -> Spec {
        Spec {
            terminator: Some(value),
            ..self
        }
    }

    const fn help(self, text: &'static str) -> Spec {
        Spec {
            help: Some(text),
            ..self
        }
    }

    const fn long_help(self, text: &'static str) -> Spec {
        Spec {
            long_help: Some(text),
            ..self
        }
    }

    pub(super) fn takes_value(&self) -> bool {
        self.max > 0
    }

    pub(super) fn is_positional(&self) -> bool {
        self.index > 0
    }

    pub(super) fn has(&self, bit: u8) -> bool {
        self.bits & bit != 0
    }

    pub(super) fn choices(&self) -> &'static [Choice] {
        match self.kind {
            Kind::Choice(choices) if self.takes_value() => choices,
            _ => &[],
        }
    }
}

const fn choice(name: &'static str, aliases: &'static [&'static str]) -> Choice {
    Choice {
        name,
        aliases,
        help: None,
    }
}

const fn described(name: &'static str, help: &'static str) -> Choice {
    Choice {
        name,
        aliases: &[],
        help: Some(help),
    }
}

const FILE_TYPES: &[Choice] = &[
    choice("file", &["f"]),
    choice("directory", &["d", "dir"]),
    choice("symlink", &["l"]),
    choice("block-device", &["b"]),
    choice("char-device", &["c"]),
    Choice {
        name: "executable",
        aliases: &["x"],
        help: Some("A file which is executable by the current effective user"),
    },
    choice("empty", &["e"]),
    choice("socket", &["s"]),
    choice("pipe", &["p"]),
];

const COLORS: &[Choice] = &[
    described(
        "auto",
        "show colors if the output goes to an interactive console (default)",
    ),
    described("always", "always use colorized output"),
    described("never", "do not use colorized output"),
];

const HYPERLINKS: &[Choice] = &[
    described("auto", "Use hyperlinks only if color is enabled"),
    described("always", "Always use hyperlinks when printing file paths"),
    described("never", "Never use hyperlinks"),
];

const STRIP_CWD: &[Choice] = &[
    described("auto", "Use the default behavior"),
    described("always", "Always strip the ./ at the beginning of paths"),
    described("never", "Never strip the ./"),
];

const SHELLS: &[Choice] = &[
    choice("bash", &[]),
    choice("elvish", &[]),
    choice("fish", &[]),
    choice("powershell", &[]),
    choice("zsh", &[]),
];

pub(super) const EXECS: [&str; 3] = ["exec", "exec_batch", "list_details"];

pub(super) const EXECS_CONFLICTS: [&str; 3] = ["max_results", "quiet", "max_one_result"];

pub(super) static SPECS: &[Spec] = &[
    flag("hidden", "hidden")
        .short('H')
        .help("Search hidden files and directories")
        .long_help("Include hidden directories and files in the search results (default: hidden \
                     files and directories are skipped). Files and directories are considered to \
                     be hidden if their name starts with a `.` sign (dot). Any files or \
                     directories that are ignored due to the rules described by --no-ignore are \
                     still ignored unless otherwise specified. The flag can be overridden with \
                     --no-hidden."),
    flag("no_hidden", "no-hidden")
        .overrides(&["hidden"])
        .bits(HIDE)
        .help("Overrides --hidden"),
    flag("no_ignore", "no-ignore")
        .short('I')
        .help("Do not respect .(git|fd)ignore files")
        .long_help("Show search results from files and directories that would otherwise be \
                     ignored by '.gitignore', '.ignore', '.fdignore', or the global ignore file, \
                     The flag can be overridden with --ignore."),
    flag("ignore", "ignore")
        .overrides(&["no_ignore"])
        .bits(HIDE)
        .help("Overrides --no-ignore"),
    flag("no_ignore_vcs", "no-ignore-vcs")
        .bits(HIDE_SHORT)
        .help("Do not respect .gitignore files")
        .long_help("Show search results from files and directories that would otherwise be \
                     ignored by '.gitignore' files. The flag can be overridden with --ignore-vcs."),
    flag("ignore_vcs", "ignore-vcs")
        .overrides(&["no_ignore_vcs"])
        .bits(HIDE)
        .help("Overrides --no-ignore-vcs"),
    flag("no_require_git", "no-require-git")
        .overrides(&["require_git"])
        .bits(HIDE_SHORT)
        .help("Do not require a git repository to respect gitignores. By default, fd will only \
                respect global gitignore rules, .gitignore rules, and local exclude rules if fd \
                detects that you are searching inside a git repository. This flag allows you to \
                relax this restriction such that fd will respect all git related ignore rules \
                regardless of whether you're searching in a git repository or not")
        .long_help("Do not require a git repository to respect gitignores. By default, fd will \
                     only respect global gitignore rules, .gitignore rules, and local exclude \
                     rules if fd detects that you are searching inside a git repository. This \
                     flag allows you to relax this restriction such that fd will respect all git \
                     related ignore rules regardless of whether you're searching in a git \
                     repository or not.\n\nThis flag can be disabled with --require-git."),
    flag("require_git", "require-git")
        .overrides(&["no_require_git"])
        .bits(HIDE)
        .help("Overrides --no-require-git"),
    flag("no_ignore_parent", "no-ignore-parent")
        .bits(HIDE_SHORT)
        .help("Do not respect .(git|fd)ignore files in parent directories")
        .long_help("Show search results from files and directories that would otherwise be \
                     ignored by '.gitignore', '.ignore', or '.fdignore' files in parent \
                     directories."),
    flag("no_global_ignore_file", "no-global-ignore-file")
        .bits(HIDE)
        .help("Do not respect the global ignore file"),
    flag("rg_alias_hidden_ignore", "unrestricted")
        .short('u')
        .overrides(&["ignore", "no_hidden"])
        .count()
        .bits(HIDE_SHORT)
        .help("Unrestricted search, alias for '--no-ignore --hidden'")
        .long_help("Perform an unrestricted search, including ignored and hidden files. This is \
                     an alias for '--no-ignore --hidden'."),
    flag("case_sensitive", "case-sensitive")
        .short('s')
        .overrides(&["ignore_case"])
        .help("Case-sensitive search (default: smart case)")
        .long_help("Perform a case-sensitive search. By default, fd uses case-insensitive \
                     searches, unless the pattern contains an uppercase character (smart \
                     case)."),
    flag("ignore_case", "ignore-case")
        .short('i')
        .overrides(&["case_sensitive"])
        .help("Case-insensitive search (default: smart case)")
        .long_help("Perform a case-insensitive search. By default, fd uses case-insensitive \
                     searches, unless the pattern contains an uppercase character (smart \
                     case)."),
    flag("glob", "glob")
        .short('g')
        .conflicts(&["fixed_strings"])
        .help("Glob-based search (default: regular expression)")
        .long_help("Perform a glob-based search instead of a regular expression search."),
    flag("regex", "regex")
        .overrides(&["glob"])
        .bits(HIDE_SHORT)
        .help("Regular-expression based search (default)")
        .long_help("Perform a regular-expression based search (default). This can be used to \
                     override --glob."),
    flag("fixed_strings", "fixed-strings")
        .short('F')
        .alias(&["literal"])
        .bits(HIDE_SHORT)
        .help("Treat pattern as literal string stead of regex")
        .long_help("Treat the pattern as a literal string instead of a regular expression. Note \
                     that this also performs substring comparison. If you want to match on an \
                     exact filename, consider using '--glob'."),
    opt("exprs", "and", "pattern")
        .append()
        .bits(HIDE_SHORT | HYPHEN)
        .help("Additional search patterns that need to be matched")
        .long_help("Add additional required search patterns, all of which must be matched. \
                     Multiple additional patterns can be specified. The patterns are regular \
                     expressions, unless '--glob' or '--fixed-strings' is used."),
    flag("absolute_path", "absolute-path")
        .short('a')
        .help("Show absolute instead of relative paths")
        .long_help("Shows the full path starting from the root as opposed to relative paths. \
                     The flag can be overridden with --relative-path."),
    flag("relative_path", "relative-path")
        .overrides(&["absolute_path"])
        .bits(HIDE)
        .help("Overrides --absolute-path"),
    flag("list_details", "list-details")
        .short('l')
        .conflicts(&["absolute_path"])
        .help("Use a long listing format with file metadata")
        .long_help("Use a detailed listing format like 'ls -l'. This is basically an alias for \
                     '--exec-batch ls -l' with some additional 'ls' options. This can be used to \
                     see more metadata, to show symlink targets and to achieve a deterministic \
                     sort order."),
    flag("follow", "follow")
        .short('L')
        .alias(&["dereference"])
        .help("Follow symbolic links")
        .long_help("By default, fd does not descend into symlinked directories. Using this \
                     flag, symbolic links are also traversed. \
                     Flag can be overridden with --no-follow."),
    flag("no_follow", "no-follow")
        .overrides(&["follow"])
        .bits(HIDE)
        .help("Overrides --follow"),
    flag("full_path", "full-path")
        .short('p')
        .help("Search full abs. path (default: filename only)")
        .long_help("By default, the search pattern is only matched against the filename (or \
                     directory name). Using this flag, the pattern is matched against the full \
                     (absolute) path. Example:\n  fd --glob -p '**/.git/config'"),
    flag("null_separator", "print0")
        .short('0')
        .conflicts(&["list_details"])
        .bits(HIDE_SHORT)
        .help("Separate search results by the null character")
        .long_help("Separate search results by the null character (instead of newlines). \
                     Useful for piping results to 'xargs'."),
    opt("max_depth", "max-depth", "depth")
        .short('d')
        .alias(&["maxdepth"])
        .kind(Kind::Num)
        .help("Set maximum search depth (default: none)")
        .long_help("Limit the directory traversal to a given depth. By default, there is no \
                     limit on the search depth."),
    opt("min_depth", "min-depth", "depth")
        .bits(HIDE_SHORT)
        .alias(&["mindepth"])
        .kind(Kind::Num)
        .help("Only show search results starting at the given depth.")
        .long_help("Only show search results starting at the given depth. See also: \
                     '--max-depth' and '--exact-depth'"),
    opt("exact_depth", "exact-depth", "depth")
        .bits(HIDE_SHORT)
        .conflicts(&["max_depth", "min_depth"])
        .kind(Kind::Num)
        .help("Only show search results at the exact given depth")
        .long_help("Only show search results at the exact given depth. This is an alias for \
                     '--min-depth <depth> --max-depth <depth>'."),
    opt("exclude", "exclude", "pattern")
        .short('E')
        .append()
        .help("Exclude entries that match the given glob pattern")
        .long_help("Exclude files/directories that match the given glob pattern. This \
                     overrides any other ignore logic. Multiple exclude patterns can be \
                     specified.\n\nExamples: {n}  --exclude '*.pyc' {n}  --exclude node_modules"),
    flag("prune", "prune")
        .bits(HIDE_SHORT)
        .conflicts(&["size", "exact_depth"])
        .help("Do not traverse into directories that match the search criteria. If you want to \
                exclude specific directories, use the '--exclude=\u{2026}' option")
        .long_help("Do not traverse into directories that match the search criteria. If you \
                     want to exclude specific directories, use the '--exclude=\u{2026}' option."),
    opt("filetype", "type", "filetype")
        .short('t')
        .bits(HIDE_PV)
        .append()
        .kind(Kind::Choice(FILE_TYPES))
        .help("Filter by type: file (f), directory (d/dir), symlink (l), \
                executable (x), empty (e), socket (s), pipe (p), \
                char-device (c), block-device (b)")
        .long_help("Filter the search by type: {n}  'f' or 'file':         regular files {n}  \
                     'd' or 'dir' or 'directory':    directories {n}  'l' or 'symlink':      \
                     symbolic links {n}  's' or 'socket':       socket {n}  'p' or 'pipe':         \
                     named pipe (FIFO) {n}  'b' or 'block-device': block device {n}  'c' or \
                     'char-device':  character device {n}{n}  'x' or 'executable':   \
                     executables {n}  'e' or 'empty':        empty files or directories\n\nThis \
                     option can be specified more than once to include multiple file types. \
                     Searching for '--type file --type symlink' will show both regular files as \
                     well as symlinks. Note that the 'executable' and 'empty' filters work \
                     differently: '--type executable' implies '--type file' by default. And \
                     '--type empty' searches for empty files and directories, unless either \
                     '--type file' or '--type directory' is specified in addition.\n\nExamples: \
                     {n}  - Only search for files: {n}      fd --type file \u{2026} {n}      fd \
                     -tf \u{2026} {n}  - Find both files and symlinks {n}      fd --type file \
                     --type symlink \u{2026} {n}      fd -tf -tl \u{2026} {n}  - Find executable \
                     files: {n}      fd --type executable {n}      fd -tx {n}  - Find empty \
                     files: {n}      fd --type empty --type file {n}      fd -te -tf {n}  - \
                     Find empty directories: {n}      fd --type empty --type directory {n}      \
                     fd -te -td"),
    opt("extensions", "extension", "ext")
        .short('e')
        .append()
        .help("Filter by file extension")
        .long_help("(Additionally) filter search results by their file extension. Multiple \
                     allowable file extensions can be specified.\n\nIf you want to search for \
                     files without extension, you can use the regex '^[^.]+$' as a normal search \
                     pattern."),
    opt("size", "size", "size")
        .short('S')
        .kind(Kind::Size)
        .bits(HYPHEN)
        .append()
        .help("Limit results based on the size of files")
        .long_help("Limit results based on the size of files using the format \
                     <+-><NUM><UNIT>.\n   '+': file size must be greater than or equal to \
                     this\n   '-': file size must be less than or equal to this\n\nIf neither '+' \
                     nor '-' is specified, file size must be exactly equal to this.\n   'NUM':  \
                     The numeric size (e.g. 500)\n   'UNIT': The units for NUM. They are not \
                     case-sensitive.\nAllowed unit values:\n    'b':  bytes\n    'k':  \
                     kilobytes (base ten, 10^3 = 1000 bytes)\n    'm':  megabytes\n    'g':  \
                     gigabytes\n    't':  terabytes\n    'ki': kibibytes (base two, 2^10 = 1024 \
                     bytes)\n    'mi': mebibytes\n    'gi': gibibytes\n    'ti': tebibytes"),
    opt("changed_within", "changed-within", "date|dur")
        .alias(&["change-newer-than", "newer", "changed-after"])
        .help("Filter by file modification time (newer than)")
        .long_help("Filter results based on the file modification time. Files with modification \
                     times greater than the argument are returned. The argument can be provided \
                     as a specific point in time (YYYY-MM-DD HH:MM:SS or @timestamp) or as a \
                     duration (10h, 1d, 35min). If the time is not specified, it defaults to \
                     00:00:00. '--change-newer-than', '--newer', or '--changed-after' can be \
                     used as aliases.\n\nExamples: {n}    --changed-within 2weeks {n}    \
                     --change-newer-than '2018-10-27 10:00:00' {n}    --newer 2018-10-27 {n}    \
                     --changed-after 1day"),
    opt("changed_before", "changed-before", "date|dur")
        .alias(&["change-older-than", "older"])
        .help("Filter by file modification time (older than)")
        .long_help("Filter results based on the file modification time. Files with modification \
                     times less than the argument are returned. The argument can be provided as \
                     a specific point in time (YYYY-MM-DD HH:MM:SS or @timestamp) or as a \
                     duration (10h, 1d, 35min). '--change-older-than' or '--older' can be used \
                     as aliases.\n\nExamples: {n}    --changed-before '2018-10-27 10:00:00' {n}    \
                     --change-older-than 2weeks {n}    --older 2018-10-27"),
    #[cfg(unix)]
    opt("owner", "owner", "user:group")
        .short('o')
        .kind(Kind::Owner)
        .help("Filter by owning user and/or group")
        .long_help("Filter files by their user and/or group. Format: \
                     [(user|uid)][:(group|gid)]. Either side is optional. Precede either side \
                     with a '!' to exclude files instead.\n\nExamples: {n}    --owner john {n}    \
                     --owner :students {n}    --owner '!john:students'"),
    opt("format", "format", "fmt")
        .help("Print results according to template")
        .conflicts(&["list_details"]),
    opt("exec", "exec", "cmd")
        .short('x')
        .append()
        .values(1, usize::MAX)
        .bits(HYPHEN)
        .terminator(";")
        .conflicts(&["list_details"])
        .help("Execute a command for each search result")
        .long_help("Execute a command for each search result in parallel (use --threads=1 for sequential command execution). \
                     There is no guarantee of the order commands are executed in, and the order should not be depended upon. \
                     All positional arguments following --exec are considered to be arguments to the command - not to fd. \
                     It is therefore recommended to place the '-x'/'--exec' option last.\n\
                     The following placeholders are substituted before the command is executed:\n  \
                       '{}':   path (of the current search result)\n  \
                       '{/}':  basename\n  \
                       '{//}': parent directory\n  \
                       '{.}':  path without file extension\n  \
                       '{/.}': basename without file extension\n  \
                       '{{':   literal '{' (for escaping)\n  \
                       '}}':   literal '}' (for escaping)\n\n\
                     If no placeholder is present, an implicit \"{}\" at the end is assumed.\n\n\
                     Examples:\n\n  \
                       - find all *.zip files and unzip them:\n\n      \
                           fd -e zip -x unzip\n\n  \
                       - find *.h and *.cpp files and run \"clang-format -i ..\" for each of them:\n\n      \
                           fd -e h -e cpp -x clang-format -i\n\n  \
                       - Convert all *.jpg files to *.png files:\n\n      \
                           fd -e jpg -x convert {} {.}.png\
                    "),
    opt("exec_batch", "exec-batch", "cmd")
        .short('X')
        .append()
        .values(1, usize::MAX)
        .bits(HYPHEN)
        .terminator(";")
        .conflicts(&["exec", "list_details"])
        .help("Execute a command with all search results at once")
        .long_help("Execute the given command once, with all search results as arguments.\n\
                     The order of the arguments is non-deterministic, and should not be relied upon.\n\
                     One of the following placeholders is substituted before the command is executed:\n  \
                       '{}':   path (of all search results)\n  \
                       '{/}':  basename\n  \
                       '{//}': parent directory\n  \
                       '{.}':  path without file extension\n  \
                       '{/.}': basename without file extension\n  \
                       '{{':   literal '{' (for escaping)\n  \
                       '}}':   literal '}' (for escaping)\n\n\
                     If no placeholder is present, an implicit \"{}\" at the end is assumed.\n\n\
                     Examples:\n\n  \
                       - Find all test_*.py files and open them in your favorite editor:\n\n      \
                           fd -g 'test_*.py' -X vim\n\n  \
                       - Find all *.rs files and count the lines with \"wc -l ...\":\n\n      \
                           fd -e rs -X wc -l\
                     "),
    opt("batch_size", "batch-size", "size")
        .bits(HIDE_SHORT)
        .requires(&["exec_batch"])
        .kind(Kind::Num)
        .default("0")
        .help("Max number of arguments to run as a batch size with -X")
        .long_help("Maximum number of arguments to pass to the command given with -X. If the \
                     number of results is greater than the given size, the command given with -X \
                     is run again with remaining arguments. A batch size of zero means there is \
                     no limit (default), but note that batching might still happen due to OS \
                     restrictions on the maximum length of command lines."),
    opt("ignore_file", "ignore-file", "path")
        .bits(HIDE_SHORT)
        .append()
        .kind(Kind::Path)
        .help("Add a custom ignore-file in '.gitignore' format")
        .long_help("Add a custom ignore-file in '.gitignore' format. These files have a low \
                     precedence."),
    opt("color", "color", "when")
        .short('c')
        .kind(Kind::Choice(COLORS))
        .default("auto")
        .help("When to use colors")
        .long_help("Declare when to use color for the pattern match output"),
    opt("hyperlink", "hyperlink", "when")
        .alias(&["hyper"])
        .bits(REQUIRE_EQUALS)
        .kind(Kind::Choice(HYPERLINKS))
        .default("never")
        .missing("auto")
        .values(0, 1)
        .help("Add hyperlinks to output paths")
        .long_help("Add a terminal hyperlink to a file:// url for each path in the \
                     output.\n\nAuto mode  is used if no argument is given to this \
                     option.\n\nThis doesn't do anything for --exec and --exec-batch."),
    opt("ignore_contain", "ignore-contain", "name")
        .append()
        .help("Ignore directories containing the named entry"),
    opt("threads", "threads", "num")
        .short('j')
        .bits(HIDE_SHORT)
        .kind(Kind::Threads)
        .help("Set number of threads to use for searching & executing (default: number of \
                available CPU cores)"),
    opt("max_buffer_time", "max-buffer-time", "MAX_BUFFER_TIME")
        .bits(HIDE)
        .kind(Kind::Millis)
        .help("Milliseconds to buffer before streaming search results to console")
        .long_help("Milliseconds to buffer before streaming search results to console\n\nAmount \
                     of time in milliseconds to buffer, before streaming the search results to \
                     the console."),
    opt("max_results", "max-results", "count")
        .bits(HIDE_SHORT)
        .overrides(&["max_one_result"])
        .kind(Kind::Num)
        .help("Limit the number of search results")
        .long_help("Limit the number of search results to 'count' and quit immediately."),
    flag("max_one_result", "")
        .short_only('1')
        .bits(HIDE_SHORT)
        .overrides(&["max_results"])
        .help("Limit search to a single result")
        .long_help("Limit the search to a single result and quit immediately. This is an alias \
                     for '--max-results=1'."),
    flag("quiet", "quiet")
        .short('q')
        .alias(&["has-results"])
        .bits(HIDE_SHORT)
        .conflicts(&["max_results"])
        .help("Print nothing, exit code 0 if match found, 1 otherwise")
        .long_help("When the flag is present, the program does not print anything and will \
                     return with an exit code of 0 if there is at least one match. Otherwise, \
                     the exit code will be 1. '--has-results' can be used as an alias."),
    flag("show_errors", "show-errors")
        .bits(HIDE_SHORT)
        .help("Show filesystem errors")
        .long_help("Enable the display of filesystem errors for situations such as insufficient \
                     permissions or dead symlinks."),
    opt("base_directory", "base-directory", "path")
        .short('C')
        .bits(HIDE_SHORT)
        .kind(Kind::Path)
        .help("Change current working directory")
        .long_help("Change the current working directory of fd to the provided path. This means \
                     that search results will be shown with respect to the given base path. Note \
                     that relative paths which are passed to fd via the positional <path> \
                     argument or the '--search-path' option will also be resolved relative to \
                     this directory."),
    positional("pattern", 1)
        .default("")
        .bits(HIDE_DEFAULT)
        .help("the search pattern (a regular expression, unless '--glob' is used; optional)")
        .long_help("the search pattern which is either a regular expression (default) or a glob \
                     pattern (if --glob is used). If no pattern has been specified, every entry \
                     is considered a match. If your pattern starts with a dash (-), make sure to \
                     pass '--' first, or it will be considered as a flag (fd -- '-foo')."),
    opt("path_separator", "path-separator", "separator")
        .bits(HIDE_SHORT)
        .help("Set path separator when printing file paths")
        .long_help("Set the path separator to use when printing file paths. The default is the \
                     OS-specific separator ('/' on Unix, '\\' on Windows)."),
    positional("path", 2)
        .append()
        .kind(Kind::Path)
        .help("the root directories for the filesystem search (optional)")
        .long_help("The directory where the filesystem search is rooted (optional). If omitted, \
                     search the current working directory."),
    opt("search_path", "search-path", "search-path")
        .conflicts(&["path"])
        .bits(HIDE_SHORT)
        .append()
        .kind(Kind::Path)
        .help("Provides paths to search as an alternative to the positional <path> argument")
        .long_help("Provide paths to search as an alternative to the positional <path> \
                     argument. Changes the usage to `fd [OPTIONS] --search-path <path> \
                     --search-path <path2> [<pattern>]`"),
    opt("strip_cwd_prefix", "strip-cwd-prefix", "when")
        .conflicts(&["path", "search_path"])
        .bits(HIDE_SHORT | REQUIRE_EQUALS)
        .kind(Kind::Choice(STRIP_CWD))
        .values(0, 1)
        .missing("always")
        .help("By default, relative paths are prefixed with './' when -x/--exec, \
                -X/--exec-batch, or -0/--print0 are given, to reduce the risk of a path starting \
                with '-' being treated as a command line option. Use this flag to change this \
                behavior. If this flag is used without a value, it is equivalent to passing \
                \"always\"")
        .long_help("By default, relative paths are prefixed with './' when -x/--exec, \
                     -X/--exec-batch, or -0/--print0 are given, to reduce the risk of a path \
                     starting with '-' being treated as a command line option. Use this flag to \
                     change this behavior. If this flag is used without a value, it is \
                     equivalent to passing \"always\"."),
    #[cfg(any(unix, windows))]
    flag("one_file_system", "one-file-system")
        .alias(&["mount", "xdev"])
        .bits(HIDE_SHORT)
        .help("By default, fd will traverse the file system tree as far as other options \
                dictate. With this flag, fd ensures that it does not descend into a different \
                file system than the one it started in. Comparable to the -mount or -xdev \
                filters of find(1)")
        .long_help("By default, fd will traverse the file system tree as far as other options \
                     dictate. With this flag, fd ensures that it does not descend into a \
                     different file system than the one it started in. Comparable to the -mount \
                     or -xdev filters of find(1)."),
    opt("gen_completions", "gen-completions", "GEN_COMPLETIONS")
        .bits(HIDE | EXCLUSIVE)
        .values(0, 1)
        .kind(Kind::Choice(SHELLS)),
    flag("help", "help")
        .short('h')
        .act(Action::Help)
        .help("Print help (see more with '--help')")
        .long_help("Print help (see a summary with '-h')"),
    flag("version", "version")
        .short('V')
        .act(Action::Version)
        .help("Print version"),
];

pub(super) fn find(id: &str) -> usize {
    SPECS
        .iter()
        .position(|spec| spec.id == id)
        .unwrap_or(usize::MAX)
}

#[derive(Clone, Copy)]
pub(super) enum Flag {
    Hidden,
    NoIgnore,
    NoIgnoreVcs,
    NoRequireGit,
    NoIgnoreParent,
    NoGlobalIgnoreFile,
    CaseSensitive,
    IgnoreCase,
    Glob,
    FixedStrings,
    AbsolutePath,
    ListDetails,
    Follow,
    FullPath,
    NullSeparator,
    Prune,
    MaxOneResult,
    Quiet,
    ShowErrors,
    OneFileSystem,
}

pub(super) const FLAG_IDS: [&str; 20] = [
    "hidden",
    "no_ignore",
    "no_ignore_vcs",
    "no_require_git",
    "no_ignore_parent",
    "no_global_ignore_file",
    "case_sensitive",
    "ignore_case",
    "glob",
    "fixed_strings",
    "absolute_path",
    "list_details",
    "follow",
    "full_path",
    "null_separator",
    "prune",
    "max_one_result",
    "quiet",
    "show_errors",
    "one_file_system",
];

#[derive(Clone, Copy, Default)]
pub(super) struct Flags(pub(super) u32);

impl Flags {
    pub(super) fn has(self, flag: Flag) -> bool {
        self.0 & (1 << flag as u32) != 0
    }
}

#[derive(Default)]
pub(super) struct Opts {
    pub(super) exprs: Option<Vec<String>>,
    pub(super) max_depth: Option<usize>,
    pub(super) min_depth: Option<usize>,
    pub(super) exact_depth: Option<usize>,
    pub(super) exclude: Vec<String>,
    pub(super) filetype: Option<Vec<FileType>>,
    pub(super) extensions: Option<Vec<String>>,
    pub(super) size: Vec<SizeFilter>,
    pub(super) changed_within: Option<String>,
    pub(super) changed_before: Option<String>,
    #[cfg(unix)]
    pub(super) owner: Option<OwnerFilter>,
    pub(super) format: Option<String>,
    pub(super) exec: Exec,
    pub(super) batch_size: usize,
    pub(super) ignore_file: Vec<PathBuf>,
    pub(super) color: ColorWhen,
    pub(super) hyperlink: HyperlinkWhen,
    pub(super) ignore_contain: Vec<String>,
    pub(super) threads: Option<NonZeroUsize>,
    pub(super) max_buffer_time: Option<Duration>,
    pub(super) max_results: Option<usize>,
    pub(super) base_directory: Option<PathBuf>,
    pub(super) pattern: String,
    pub(super) path_separator: Option<String>,
    pub(super) path: Vec<PathBuf>,
    pub(super) search_path: Vec<PathBuf>,
    pub(super) strip_cwd_prefix: Option<StripCwdWhen>,
    pub(super) rg_alias_hidden_ignore: u8,
    pub(super) flags: Flags,
}

impl Opts {
    pub(super) fn search_paths(&self) -> Result<Vec<PathBuf>, String> {
        let paths = if !self.path.is_empty() {
            &self.path
        } else if !self.search_path.is_empty() {
            &self.search_path
        } else {
            let current_directory = Path::new("./");
            ensure_current_directory_exists(current_directory)?;
            return Ok(vec![self.normalize_path(current_directory)]);
        };
        Ok(paths
            .iter()
            .filter_map(|path| {
                if fsx::is_existing_directory(path) {
                    Some(self.normalize_path(path))
                } else {
                    print_error(&format!(
                        "Search path '{}' is not a directory.",
                        path.to_string_lossy()
                    ));
                    None
                }
            })
            .collect())
    }

    fn normalize_path(&self, path: &Path) -> PathBuf {
        if self.flags.has(Flag::AbsolutePath) {
            fsx::absolute_path(&path.canonicalize().unwrap()).unwrap()
        } else if path == Path::new(".") {
            PathBuf::from("./")
        } else {
            path.to_path_buf()
        }
    }

    pub(super) fn no_search_paths(&self) -> bool {
        self.path.is_empty() && self.search_path.is_empty()
    }

    pub(super) fn rg_alias_ignore(&self) -> bool {
        self.rg_alias_hidden_ignore > 0
    }

    pub(super) fn max_depth(&self) -> Option<usize> {
        self.max_depth.or(self.exact_depth)
    }

    pub(super) fn min_depth(&self) -> Option<usize> {
        self.min_depth.or(self.exact_depth)
    }

    pub(super) fn threads(&self) -> NonZeroUsize {
        self.threads.unwrap_or_else(default_num_threads)
    }

    pub(super) fn max_results(&self) -> Option<usize> {
        self.max_results
            .filter(|&m| m > 0)
            .or_else(|| self.flags.has(Flag::MaxOneResult).then_some(1))
    }

    pub(super) fn strip_cwd_prefix<P: FnOnce() -> bool>(&self, auto_pred: P) -> bool {
        self.no_search_paths()
            && match self.strip_cwd_prefix.unwrap_or(StripCwdWhen::Auto) {
                StripCwdWhen::Auto => auto_pred(),
                StripCwdWhen::Always => true,
                StripCwdWhen::Never => false,
            }
    }
}

fn default_num_threads() -> NonZeroUsize {
    std::thread::available_parallelism()
        .ok()
        .and_then(|n| NonZeroUsize::new(tree_threads(n.get().min(64))))
        .unwrap_or(NonZeroUsize::MIN)
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub(super) enum FileType {
    File,
    Directory,
    Symlink,
    BlockDevice,
    CharDevice,
    Executable,
    Empty,
    Socket,
    Pipe,
}

pub(super) const FILE_TYPE_VALUES: [FileType; 9] = [
    FileType::File,
    FileType::Directory,
    FileType::Symlink,
    FileType::BlockDevice,
    FileType::CharDevice,
    FileType::Executable,
    FileType::Empty,
    FileType::Socket,
    FileType::Pipe,
];

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub(super) enum ColorWhen {
    #[default]
    Auto,
    Always,
    Never,
}

pub(super) const COLOR_VALUES: [ColorWhen; 3] =
    [ColorWhen::Auto, ColorWhen::Always, ColorWhen::Never];

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub(super) enum StripCwdWhen {
    Auto,
    Always,
    Never,
}

pub(super) const STRIP_CWD_VALUES: [StripCwdWhen; 3] = [
    StripCwdWhen::Auto,
    StripCwdWhen::Always,
    StripCwdWhen::Never,
];

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub(super) enum HyperlinkWhen {
    Auto,
    Always,
    #[default]
    Never,
}

pub(super) const HYPERLINK_VALUES: [HyperlinkWhen; 3] = [
    HyperlinkWhen::Auto,
    HyperlinkWhen::Always,
    HyperlinkWhen::Never,
];

#[derive(Default)]
pub(super) struct Exec {
    pub(super) command: Option<CommandSet>,
}

fn ensure_current_directory_exists(current_directory: &Path) -> Result<(), String> {
    if fsx::is_existing_directory(current_directory) {
        Ok(())
    } else {
        Err("Could not retrieve current directory (has it been deleted?).".to_owned())
    }
}

pub(super) fn rename(text: &str, name: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut i = 0;
    while let Some(pos) = text[i..].find("fd") {
        let at = i + pos;
        let before = at.checked_sub(1).map(|j| bytes[j]);
        let after = bytes.get(at + 2).copied();
        let lone_before =
            before.is_none_or(|b| !(b.is_ascii_alphanumeric() || b"._|/-".contains(&b)));
        let lone_after = after.is_none_or(|b| !(b.is_ascii_alphanumeric() || b"_/)-".contains(&b)));
        if lone_before && lone_after {
            out.push_str(&text[last..at]);
            out.push_str(name);
            last = at + 2;
        }
        i = at + 2;
    }
    out.push_str(&text[last..]);
    out
}
