# Command line parser

`hc-args` in `crates/search/args` parses a command line against a static
table and answers a refused command line, `--help`, and `--version` the way
clap 4 does. It reads the fd command line of `hc-find`, which `hfd` runs,
and `hc-internal` re-exports it as `hc_internal::args`. The crate depends on
no other crate.

```mermaid
flowchart TD
    table["Command: specs, groups, subcommands"] --> parse["parse"]
    args["arguments after the program name"] --> parse
    parse --> walk["Parser::walk: options, values, positionals, subcommand"]
    walk --> resolve["Parser::resolve: defaults and missing values"]
    resolve --> validate["Parser::validate: exclusive, conflicts, requirements"]
    validate --> sub{"subcommand chosen?"}
    sub -- "yes" --> parse
    sub -- "no" --> matches["Matches"]
    walk -- "--help, --version, refusal" --> stop["Stop"]
    validate -- "refusal" --> stop
    stop --> help["help::render and help::print"]
    table --> complete["complete::generate"]
```

## The table

`spec.rs` holds the types of the table, and every builder is a `const fn`,
so a table is a `static`.

| Item | Holds |
| --- | --- |
| `Command` | The name, the about text, the text after the long help, the word of the help texts that `rename` replaces with the program name, the `Spec` list, the `Group` list, the subcommands, each a `Command` of its own, the bits, and the heading of the help section that lists it as a subcommand |
| `Spec` | The id, the short and long names and aliases, the index of a positional argument, the value name, the `Action`, the `Kind`, the value count, the bits, the conflicts, overrides, and requirements, the default and missing values, the value terminator, and the short and long help |
| `Action` | `Set`, `Append`, `SetTrue`, `Count`, `Help`, and `Version` |
| `Kind` | `Flag`, `Text`, `Path`, `Checked` with a function that refuses a text, and `Choice` with a list of `Choice` |
| `Group` | Ids that act as one name in conflicts and in the usage line, and the ids they conflict with |

The bits of a `Spec` are `HIDE`, `HIDE_SHORT`, `REQUIRE_EQUALS`, `HYPHEN`,
`HIDE_PV`, `HIDE_DEFAULT`, `EXCLUSIVE`, and `REQUIRED`. A `Command` takes
`HIDE`, which keeps it out of the help of its parent, `REQUIRED`, which
refuses its command line without a subcommand, and `HYPHEN`, which leaves
its arguments unparsed for `Matches::raw`, so that the caller hands them to
another parser. `flag`, `opt`, and `positional` start a
`Spec`, and `choice` and `described` build a `Choice` with aliases or with a
help text. Positional indices start at 1.

## Parsing

`parse` takes the `Command`, the program name, and the arguments.
`Parser::walk` reads `--` as the end of the options, `--name` and
`--name=value` through `long`, and clusters of short names through `short`.
An argument after an option that takes a value is its value, unless the
argument is an option itself and the option has no `HYPHEN` bit. When the
next positional argument has the `HYPHEN` bit, a word that starts with `-`
and names no option of the command is its value, as `allow_hyphen_values`
of clap reads it, and an `Append` positional argument with the bit takes
every argument after its first value. A bare word
in the first position selects a subcommand when the command has any, and an
unknown word is refused with the closest subcommand name as a tip. Any other
bare word fills the next positional argument. `convert` turns each value
into a `Value` and runs the check of `Kind::Checked`. `validate` refuses an
`EXCLUSIVE` argument next to any other, an argument that conflicts with
another or with a group, a missing `REQUIRED` argument or requirement, and a
missing subcommand of a `REQUIRED` command, whose error lists the subcommands
that are not hidden. When a subcommand was
chosen, `parse` parses the rest of the arguments against it with the name
`"{name} {subcommand}"`.

A refused command line comes back as `Stop::Error` with the full text: the
`error:` line, the tip, the usage line with every group as `<a|b|c>`,
`<COMMAND>` for a `REQUIRED` command and `[COMMAND]` for another command
with subcommands, and `[OPTIONS]` only when an option other than help and
version is neither hidden nor required, and the `--help` hint, colored
when standard error is a terminal. `Matches::error` builds such a text for a
refusal that the caller finds after the parse, such as an invalid command of
`--exec` in `hc-find`.

`Matches` hands out the values by id. `has` answers whether an argument was
given, `take` and `one` move the values out, `texts`, `paths`, and `parsed`
convert them, `occurrences` keeps the values of each occurrence apart, and
`subcommand` gives the name and the `Matches` of the chosen subcommand, and
`raw` gives the arguments of a `HYPHEN` command.

## Help and completions

`help::render` writes the about text, the usage line, one section of the
subcommands that are not hidden for each heading, `Commands:` for those
without one, the `Arguments:` and `Options:` sections, and
the text after the long help, which only `--help` shows. `-h` shows the
short help texts and `--help` the long ones. `help::layout` and `help::print`
wrap the text to the width the caller gives, as the textwrap of clap does,
and `Paint` holds the ANSI styles or none.

`complete::generate` writes the completion script of the command for bash,
elvish, fish, PowerShell, or zsh, and `Shell::from_env` reads the shell from
`SHELL`. `complete::SHELLS` is the `Choice` list of the five shells for an
option that takes one.

| Module | Holds |
| --- | --- |
| `spec.rs` | `Command`, `Spec`, `Action`, `Kind`, `Choice`, `Group`, the bits, the builders, and `rename` |
| `parse.rs` | `parse`, `Parser`, `Matches`, `Value`, `Stop`, the error texts, and the usage line |
| `help.rs` | `render`, `layout`, `print`, `Paint`, and the unit test of the wrapping |
| `tests.rs` | Unit tests of required arguments, subcommands, unparsed subcommands, dash words, and the subcommand sections of the help |
| `complete.rs` | `generate`, `Shell`, `SHELLS`, and `SHELL_VALUES` |
