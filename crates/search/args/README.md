# hc-args

A command line parser driven by a static table of options, groups, and subcommands, from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. It refuses a command line with the error texts, usage lines, and tips of clap 4, and writes the help and the shell completions of the same table. It reads the fd command line of [`hfd`](https://crates.io/crates/hfd) and the command line of [`happy-cracking`](https://crates.io/crates/happy-cracking). Its `Reader` reads a command line one token at a time for a caller that needs no table. `hc-internal` re-exports it as `hc_internal::args`. It has no dependencies. Its `derive` feature adds [`hc-args-derive`](https://crates.io/crates/hc-args-derive), which has none either, and exports the `Subcommand` and `ValueEnum` derive macros that write the table of an enum.

## Installation

```bash
cargo add hc-args
```

With the derive macros:

```bash
cargo add hc-args --features derive
```

## Items

| Item | Contents |
| --- | --- |
| `Command` | A command: its name, about text, option table, groups, subcommands, the word of its help texts that is replaced with the program name, whether a subcommand is required, the command is hidden, or its arguments stay unparsed, the help heading it is listed under, the text after its help (`after_help`), and whether it offers the `help` subcommand (`help_command`), answers a command line without arguments with its help (`help_when_empty`), and refuses a repeated option (`unique`) |
| `Spec`, `flag`, `opt`, `positional` | One option or positional argument, built with `const` methods: short name, aliases, value count, `Action`, `Kind`, whether it is required, the arguments whose presence lifts that requirement (`unless`), conflicts, overrides, requirements, default and missing values, terminator, and help texts |
| `Kind`, `Choice`, `choice`, `described` | The value kind of an argument: a flag, text, a path, text checked by a function, or one of a list of choices |
| `Group` | Arguments that conflict with the same arguments and appear together in the usage line |
| `parse` | Parses the arguments after the program name into `Matches`, or returns `Stop` for help (`Help`), a command line without arguments for a command that then shows its help (`Missing`), version (`Version`), or a refused command line (`Error`) |
| `Matches` | The values of each argument (`has`, `take`, `texts`, `paths`, `parsed`, `occurrences`), the chosen subcommand (`subcommand`), and the unparsed arguments of a subcommand that keeps them (`raw`) |
| `Reader`, `Token` | An iterator over a slice of arguments that needs no table: `Short` for each letter of a cluster, `Long` for a name, and `Value` for a bare word and for every argument after `--`, with `value` and `attached` for the value of an option, `rest` for the arguments that are left, and `word` for the argument of the last token |
| `help` | `render`, `print`, and `Paint`, the help text with the layout and colors of clap 4 |
| `complete` | `generate` and `Shell`, the completion scripts for bash, elvish, fish, PowerShell, and zsh |
| `Subcommand`, `ValueEnum` | With the `derive` feature: the derive macros for an enum of subcommands and for an enum of choices, and the `Subcommand` trait with `COMMANDS`, the table of the enum, and `from_matches`, which reads the enum from the `Matches` of its parent |
| `Field`, `HELP` | With the `derive` feature: the trait that decides how the type of a field is read, and the `-h, --help` option of every derived command |

## Example

```rust
use std::process::ExitCode;

use hc_args::help::{self, Paint};
use hc_args::{Action, Command, REQUIRED, Spec, Stop, flag, opt, positional};

static SPECS: &[Spec] = &[
    positional("input", 1).bits(REQUIRED).help("The file to read"),
    opt("output", "output", "FILE").short('o').help("Where to write"),
    flag("verbose", "verbose").short('v').help("Print more"),
    flag("help", "help").short('h').act(Action::Help).help("Print help"),
];

static COMMAND: Command = Command::new("tool", "Copies a file", SPECS);

fn main() -> ExitCode {
    let arguments = std::env::args_os().skip(1).collect();
    match hc_args::parse(&COMMAND, "tool", arguments) {
        Ok(mut matches) => {
            let input = matches.texts("input");
            let output = matches.texts("output");
            println!("{input:?} {output:?} {}", matches.has("verbose"));
            ExitCode::SUCCESS
        }
        Err(Stop::Help { cmd, name, long }) => {
            help::print(&help::render(cmd, &name, long, 80, Paint::new(false)), 80);
            ExitCode::SUCCESS
        }
        Err(Stop::Missing { cmd, name }) => {
            eprint!("{}", help::render(cmd, &name, false, 80, Paint::new(false)));
            ExitCode::from(2)
        }
        Err(Stop::Version) => ExitCode::SUCCESS,
        Err(Stop::Error(text)) => {
            eprint!("{text}");
            ExitCode::from(2)
        }
    }
}
```

## Reading without a table

A command with a few options can match on them itself. `Reader` yields the options and the values in order and borrows the arguments. A value after `=` that nothing took, as in `--verbose=1`, comes back as an `Err` with the whole argument.

```rust
use std::ffi::OsString;
use std::process::ExitCode;

use hc_args::{Reader, Token};

fn main() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut reader = Reader::new(&arguments);
    let mut verbose = false;
    let mut output = None;
    while let Some(token) = reader.next() {
        match token {
            Ok(Token::Short('v') | Token::Long("verbose")) => verbose = true,
            Ok(Token::Short('o') | Token::Long("output")) => output = reader.value(),
            Ok(Token::Value(input)) => {
                println!("{} {verbose} {output:?} {:?}", input.display(), reader.rest());
            }
            Ok(Token::Short(_) | Token::Long(_)) | Err(_) => {
                eprintln!(
                    "unknown option {}",
                    reader.word().unwrap_or_default().display()
                );
                return ExitCode::from(2);
            }
        }
    }
    ExitCode::SUCCESS
}
```

## Related crates

- [`hc-args-derive`](https://crates.io/crates/hc-args-derive): the derive macros behind the `derive` feature
- [`hc-find`](https://crates.io/crates/hc-find): the fd command line of `hfd` and `hfind`, read with this crate
- [`hc-internal`](https://crates.io/crates/hc-internal): shared search helpers that re-export this crate as `args`

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
