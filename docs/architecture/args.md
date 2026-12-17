# Command line parser

`hc-args` in `crates/search/args` parses a command line against a static
table and answers a refused command line, `--help`, and `--version` the way
clap 4 does. It reads the fd command line of `hc-find`, which `hfd` runs,
and the command line of `happy-cracking`, and `hc-internal` re-exports it as
`hc_internal::args`. Without its `derive` feature the crate depends on no
other crate. The feature adds `hc-args-derive` in `crates/search/args-derive`,
a proc-macro crate without dependencies that writes the table of an enum.
`Reader` reads a command line one token at a time without a table, and
`hc-find` tells its two syntaxes apart with it.

```mermaid
flowchart TD
    enums["enum with command and arg attributes"] --> derive["Subcommand and ValueEnum of hc-args-derive"]
    derive --> table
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
| `Command` | The name, the about text, the texts after the short and the long help, the word of the help texts that `rename` replaces with the program name, the `Spec` list, the `Group` list, the subcommands, each a `Command` of its own, the bits, the heading of the help section that lists it as a subcommand, and whether it offers the `help` subcommand, answers a command line without arguments with its help, and refuses a repeated option |
| `Spec` | The id, the short and long names and aliases, the index of a positional argument, the value name, the `Action`, the `Kind`, the value count, the bits, the conflicts, overrides, and requirements, the ids whose presence lifts its requirement, the default and missing values, the value terminator, and the short and long help |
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

Four builders of `Command` and one of `Spec` carry what the derive of clap
gives every command. `help_command` adds the `help` subcommand,
`help_when_empty` answers a command line without arguments with the help,
`unique` refuses an option with the action `Set` or `SetTrue` that is given
twice, and `after_help` sets the text after the short and the long help.
`Spec::unless` names the arguments whose presence lifts the requirement of
the argument, as `required_unless_present` does.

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
unknown word is refused with the similar subcommand names as a tip, from the
least to the most similar. With `help_command`, the word `help` in that
position asks for the long help of the command that the words after it
name, and it is offered among the similar names. A word after `--` that
names a subcommand is refused with the tip to remove the `--`. Any other
bare word fills the next positional argument, and a word past the last
positional argument is refused before the bad value of an earlier argument
is. `convert` turns each value
into a `Value` and runs the check of `Kind::Checked`. `validate` refuses an
`EXCLUSIVE` argument next to any other, an argument that conflicts with
another or with a group, a missing `REQUIRED` argument or requirement, an
argument with `unless` when none of the named arguments is present, and a
missing subcommand of a `REQUIRED` command, whose error lists the subcommands
that are not hidden. Before `validate`, a command with `help_when_empty`
that got no argument and no subcommand ends the parse with `Stop::Missing`,
for which the caller prints the short help to standard error. When a
subcommand was
chosen, `parse` parses the rest of the arguments against it with the name
`"{name} {subcommand}"`.

A refused command line comes back as `Stop::Error` with the full text: the
`error:` line, the tip, the usage line with every group as `<a|b|c>`,
`<COMMAND>` for a `REQUIRED` command and `[COMMAND]` for another command
with subcommands, and `[OPTIONS]` only when an option other than help and
version is neither hidden nor required, and the `--help` hint, colored
when standard error is a terminal. `Matches::error` builds such a text for a
refusal that the caller finds after the parse, such as an invalid command of
`--exec` in `hc-find`. The tip to pass a word as a value after `--` is
written only for a word that starts with `-`, and only when the command has
a positional argument.

`Matches` hands out the values by id. `has` answers whether an argument was
given, `take` and `one` move the values out, `texts`, `paths`, and `parsed`
convert them, `occurrences` keeps the values of each occurrence apart, and
`subcommand` gives the name and the `Matches` of the chosen subcommand, and
`raw` gives the arguments of a `HYPHEN` command.

## Reading without a table

`Reader` in `reader.rs` walks a slice of arguments and is an iterator of
`Token`, for a caller that matches on its few options itself and needs no
`Command`, no help, and no completions. It borrows the arguments. On Unix
it allocates nothing, and elsewhere it copies only a value that is not
UTF-8.

| Argument | Tokens |
| --- | --- |
| `--name` and `--name=value` | `Long("name")` |
| `-abc` | `Short('a')`, `Short('b')`, `Short('c')` |
| `-`, a bare word, and every argument after the first `--` | `Value` with the argument |
| The first `--` | None |

After the token of an option, `value` gives its value: the text after `=`,
the rest of the short cluster without a leading `=`, or else the next
argument, whatever it starts with. `attached` gives only the first two and
leaves the next argument, for an option whose value is optional. A value
after `=` that neither of them took makes the next item an `Err` with the
whole argument, so `--help=1` does not pass as `--help`. A long name or a
short letter that is not UTF-8 is such an `Err` too. `rest` hands out the
arguments that are left as they are and ends the tokens, and `word` is the
argument that the last token came from, for the text of an error.

`fd_token` of `hc-find` reads one argument with a `Reader` to tell whether
it is an fd option, as [hfind](hfind.md) describes.

## Help and completions

`help::render` writes the about text, the usage line, one section of the
subcommands that are not hidden for each heading, `Commands:` for those
without one, with the `help` subcommand as its last row when the command
offers it, the `Arguments:` and `Options:` sections, and the text after the
help. The long help ends with the text of `after_long_help` when the command
has one, and otherwise with the text of `after_help`, which also ends the
short help. A default that is empty or holds white space is shown in
quotes, as in `[default: "I II III"]`. `-h` shows the
short help texts and `--help` the long ones, and `Command::has_long_help`
tells a caller whether the two differ. `help::layout` and `help::print`
wrap the text to the width the caller gives, as the textwrap of clap does,
and `Paint` holds the ANSI styles or none.

`complete::generate` writes the completion script of the command for bash,
elvish, fish, PowerShell, or zsh, and `Shell::from_env` reads the shell from
`SHELL`. `complete::SHELLS` is the `Choice` list of the five shells for an
option that takes one.

| Module | Holds |
| --- | --- |
| `spec.rs` | `Command`, `Spec`, `Action`, `Kind`, `Choice`, `Group`, the bits, the builders, and `rename` |
| `parse.rs` | `parse`, `Parser`, `Matches`, `Value`, `Stop`, the `help` subcommand, the error texts, and the usage line |
| `reader.rs` | `Reader`, `Token`, and their unit tests |
| `help.rs` | `render`, `layout`, `print`, `Paint`, and the unit test of the wrapping |
| `derive.rs` | `Subcommand`, `Field` and its implementations, `HELP`, `arg`, `field`, `field_or`, the `const` helpers of the derived tables, and the unit tests of the derive macros |
| `tests.rs` | Unit tests of required arguments, subcommands, unparsed subcommands, dash words, the `help` subcommand, the empty command line, repeated options, `unless`, the tips, and the help texts |
| `complete.rs` | `generate`, `Shell`, `SHELLS`, and `SHELL_VALUES` |

## Derive macros

With the `derive` feature, `hc-args` exports the `Subcommand` and
`ValueEnum` derive macros of `hc-args-derive` next to the traits of
`derive.rs`. `#[derive(Subcommand)]` on an enum implements the `Subcommand`
trait, whose `COMMANDS` is the static table of the enum and whose `pick`
builds the variant of a subcommand name from its `Matches`.
`Subcommand::from_matches` takes the chosen subcommand out of the `Matches`
of the parent and calls `pick`.

```mermaid
flowchart LR
    tokens["tokens of the enum"] --> read["item::read"]
    read --> shape["Enum: variants, fields, attributes"]
    shape --> table["table::subcommand or table::value_enum"]
    table --> code["impl Subcommand or impl Field, as text"]
    code --> stream["parsed back into tokens"]
```

The attributes carry the keys that the commands of `happy-cracking` use,
and any other key is a compile error that names the variant or the field.

| Where | Key | Effect |
| --- | --- | --- |
| Variant, `#[command]` | `about` | The about text of the subcommand |
| Variant, `#[command]` | `name` | The name of the subcommand, in place of the variant in kebab case |
| Variant, `#[command]` | `flatten` | The variant holds one unnamed field, and the commands of its type join the table of the enum. An enum flattens every variant or none |
| Field, `#[command]` | `subcommand` | The only field of the variant, whose type is another enum that nests its commands under the subcommand |
| Field, `#[arg]` | `long`, `short` | An option named after the field in kebab case and its first letter, or after the given text and letter. A field with neither is the next positional argument |
| Field, `#[arg]` | `help` | The help text |
| Field, `#[arg]` | `default_value` | The text that is shown as the default and parsed when the argument is absent |
| Field, `#[arg]` | `default_value_t` | The value of an absent argument, shown in decimal digits for an integer and as the variant in kebab case for a `ValueEnum` |
| Field, `#[arg]` | `required_unless_present` | The id of the argument whose presence lifts the requirement |
| Field, `#[arg]` | `value_enum` | Accepted without effect, because the type of the field decides |

The type of a field decides how its argument is read, through the `Field`
trait. `String` and `PathBuf` take one value, `bool` is a flag, `usize` and
`u64` parse with `FromStr`, and `u8`, `u32`, and `i32` parse as `i64` and
refuse a value outside their range with `300 is not in 0..=255`.
`Option<T>` makes the argument optional, `Vec<T>` appends each occurrence,
and a type that derives `ValueEnum` takes one of its variants in kebab case.
A field is required when its type is neither `bool`, `Option`, nor `Vec`
and it has no default. The value name is the field name in capitals, such as
`<MIN_LEN>`.

A derived subcommand has the `-h, --help` option of `HELP` and is `unique`.
A subcommand that nests others also requires one of them, offers the `help`
subcommand, and shows its help when nothing follows it.

`hc-args-derive` has no parser crate under it. `item.rs` walks the
`proc_macro::TokenStream` for the name of the enum, the variants, the named
fields with their types, and the `key = value` items of the attributes.
`case.rs` splits a name into words the way clap does, so `Crc32Forge` is
`crc32-forge` and `HTTPLoad` is `http-load`. `table.rs` writes the
implementation as text, and `lib.rs` parses that text into the tokens the
macro returns, or returns a `compile_error!` with the refusal.

| Module of `hc-args-derive` | Holds |
| --- | --- |
| `lib.rs` | The two `proc_macro_derive` functions, `expand`, and `refusal` |
| `item.rs` | `Enum`, `Variant`, `Shape`, `Field`, `Attribute`, and `read` |
| `case.rs` | `kebab`, `shouty`, and their unit tests |
| `table.rs` | `subcommand`, `value_enum`, the known keys, and their unit tests |
