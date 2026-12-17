# hc-args

A command line parser driven by a static table of options, groups, and subcommands, from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. It refuses a command line with the error texts, usage lines, and tips of clap 4, and writes the help and the shell completions of the same table. It reads the fd command line of [`hfd`](https://crates.io/crates/hfd). `hc-internal` re-exports it as `hc_internal::args`. It has no dependencies.

## Installation

```bash
cargo add hc-args
```

## Items

| Item | Contents |
| --- | --- |
| `Command` | A command: its name, about text, option table, groups, subcommands, the word of its help texts that is replaced with the program name, whether a subcommand is required, the command is hidden, or its arguments stay unparsed, and the help heading it is listed under |
| `Spec`, `flag`, `opt`, `positional` | One option or positional argument, built with `const` methods: short name, aliases, value count, `Action`, `Kind`, whether it is required, conflicts, overrides, requirements, default and missing values, terminator, and help texts |
| `Kind`, `Choice`, `choice`, `described` | The value kind of an argument: a flag, text, a path, text checked by a function, or one of a list of choices |
| `Group` | Arguments that conflict with the same arguments and appear together in the usage line |
| `parse` | Parses the arguments after the program name into `Matches`, or returns `Stop` for help, version, or a refused command line |
| `Matches` | The values of each argument (`has`, `take`, `texts`, `paths`, `parsed`, `occurrences`), the chosen subcommand (`subcommand`), and the unparsed arguments of a subcommand that keeps them (`raw`) |
| `help` | `render`, `print`, and `Paint`, the help text with the layout and colors of clap 4 |
| `complete` | `generate` and `Shell`, the completion scripts for bash, elvish, fish, PowerShell, and zsh |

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
        Err(Stop::Version) => ExitCode::SUCCESS,
        Err(Stop::Error(text)) => {
            eprint!("{text}");
            ExitCode::from(2)
        }
    }
}
```

## Related crates

- [`hc-find`](https://crates.io/crates/hc-find): the fd command line of `hfd` and `hfind`, read with this crate
- [`hc-internal`](https://crates.io/crates/hc-internal): shared search helpers that re-export this crate as `args`

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
