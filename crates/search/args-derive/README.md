# hc-args-derive

The derive macros of [`hc-args`](https://crates.io/crates/hc-args), from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. `#[derive(Subcommand)]` writes the static command table of an enum and the code that fills the enum from the parsed arguments, and `#[derive(ValueEnum)]` makes an enum a list of choices. They read the `command` and `arg` attributes that the clap derive reads. The crate reads the tokens of the enum itself and has no dependencies.

Use the macros through `hc-args` with its `derive` feature, which re-exports them next to the traits they implement.

## Installation

```bash
cargo add hc-args --features derive
```

## Attributes

| Where | Key | Effect |
| --- | --- | --- |
| Variant, `#[command]` | `about` | The about text of the subcommand |
| Variant, `#[command]` | `name` | The name of the subcommand, in place of the variant in kebab case |
| Variant, `#[command]` | `flatten` | The variant holds one unnamed field, and the subcommands of its type join those of the enum. An enum flattens every variant or none |
| Field, `#[command]` | `subcommand` | The only field of the variant, whose type is another enum with the subcommands under this one |
| Field, `#[arg]` | `long`, `short` | An option named after the field in kebab case and its first letter, or after the given text and letter. A field with neither is the next positional argument |
| Field, `#[arg]` | `help` | The help text |
| Field, `#[arg]` | `default_value` | The text that is shown as the default and parsed when the argument is absent |
| Field, `#[arg]` | `default_value_t` | The value of an absent argument, shown in decimal digits for an integer and as the variant in kebab case for a `ValueEnum` |
| Field, `#[arg]` | `required_unless_present` | The argument whose presence lifts the requirement |
| Field, `#[arg]` | `value_enum` | Accepted without effect, because the type of the field decides |

Any other key is a compile error that names the variant or the field.

A field may be a `String`, a `PathBuf`, a `bool`, a `usize`, a `u64`, a `u8`, a `u32`, an `i32`, an enum that derives `ValueEnum`, or an `Option` or a `Vec` of one of them.

## Example

```rust
use hc_args::{Command, REQUIRED, Stop, Subcommand, ValueEnum};

#[derive(ValueEnum)]
enum Case {
    Lower,
    Upper,
}

#[derive(Subcommand)]
enum Action {
    #[command(about = "Encode text")]
    Encode {
        #[arg(help = "The text to encode")]
        input: String,
        #[arg(short, long, default_value_t = 1, help = "How many times")]
        rounds: usize,
        #[arg(long, default_value = "lower", help = "The case of the output")]
        case: Case,
    },
}

static COMMAND: Command = Command::new("tool", "Encodes text", &[hc_args::HELP])
    .subcommands(Action::COMMANDS)
    .bits(REQUIRED)
    .help_command()
    .help_when_empty();

fn main() {
    let arguments = std::env::args_os().skip(1).collect();
    match hc_args::parse(&COMMAND, "tool", arguments) {
        Ok(mut matches) => match Action::from_matches(&mut matches) {
            Some(Action::Encode { input, rounds, case }) => {
                let text = input.repeat(rounds);
                match case {
                    Case::Lower => println!("{}", text.to_lowercase()),
                    Case::Upper => println!("{}", text.to_uppercase()),
                }
            }
            None => {}
        },
        Err(Stop::Error(text)) => eprint!("{text}"),
        Err(_) => {}
    }
}
```

## Related crates

- [`hc-args`](https://crates.io/crates/hc-args): the parser, the help, and the traits that these macros implement

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
