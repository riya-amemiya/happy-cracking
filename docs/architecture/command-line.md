# Command line

`crates/app/happy-cracking` builds the `happy-cracking` binary from
`src/main.rs` and the `happy_cracking` library from `src/lib.rs`. Its
`Cargo.toml` sets `autobins = false`, names `src/main.rs` as its only
`[[bin]]`, and sets `default-run = "happy-cracking"`. The library has no code
of its own. `src/lib.rs` declares `pub mod crypto;`, and `src/crypto/mod.rs`
holds 75 `pub use` lines that re-export modules of nine `hc-*` crates. Every
action enum and every function that a command calls lives in those crates,
and `main.rs` only parses the command line and picks the `run()` to call.

```mermaid
flowchart LR
    argv["argv"] --> parse["hc_args::parse with CLI"]
    parse --> commands["Commands::from_matches"]
    parse --> stop["Stop: help, missing subcommand, refusal"]
    commands --> groups["one of the six category enums"]
    groups --> grouprun["run of the category enum"]
    grouprun --> modrun["crypto::module::run(action)"]
    modrun --> crate["module of an hc-* crate"]
    crate --> stdout["println to standard output"]
    crate --> err["hc_error::Error"]
    err --> main["returned from main"]
```

## Parsing

`CLI` is a static `hc_args::Command` with the name, the about text, the
`--help` option, and the subcommands of `Commands`.
[Command line parser](args.md) describes the table and the derive macros
that write it. `Commands` derives `hc_args::Subcommand` and has six variants,
one for each category,
and each is marked `#[command(flatten)]`. Flattening puts the variants of the
six category enums straight into the top level, so no category name appears
on the command line and `--help` lists all 74 commands in one list under
`Commands:`.

A variant of a category enum holds an `action` field marked
`#[command(subcommand)]` whose type is the action enum of its module, such as
`crypto::hashcrack::HashcrackAction`. The action enums derive
`hc_args::Subcommand` in their own crates, so the subcommands, positional
arguments, options, and defaults of a command are declared next to the code
that runs them. `Rot13` and `Rot47` are the two exceptions. They take one
positional `input` and have no action enum.

The derive names each command after its variant in kebab case, so `HashExt`
becomes `hash-ext` and `Crc32Forge` becomes `crc32-forge`. `HttpLoad` sets
`name = "httpload"` to keep the name in one word. The `about` text of each
variant is its line in `--help`. The `after_help` text of `CLI` names the
companion binaries `hgrep`, `hfind`, `hg`, `hrg`, and `hfd`, which the
`happy-cracking` package does not install.

`main` passes the arguments after the program name to `hc_args::parse`, with
the file name of `argv[0]` as the name in the usage lines. A `Stop` ends the
process in `stop`. `Stop::Help`, the answer to `--help`, `-h`, and the `help`
subcommand, prints the help to standard output and exits with 0.
`Stop::Missing`, the answer to a command line without arguments and to a
command such as `base64` without its subcommand, prints the same help to
standard error and exits with 2. `Stop::Error` prints the refusal to
standard error and exits with 2. `show` renders the help at a width of 100
columns and does not wrap it, and colors it when the stream is a terminal.

## Categories

The six enums follow the comment headings in `main.rs`, such as
`// === Encoding ===`. `README.md` uses the same headings for its tables with
one difference. `hashcrack` and `zipcrack` are variants of
`HashCryptoCommands`, while the README lists them in a table of their own,
Cracking.

| Enum in `main.rs` | README.md heading | Commands | Modules from |
| --- | --- | --- | --- |
| `EncodingCommands` | Encoding | 20 | `hc-encoding` |
| `ClassicCipherCommands` | Classic Ciphers | 24 | `hc-cipher`, and `xor`, `otp`, `aes_cipher`, `des_cipher`, and `rc4` of `hc-symmetric` |
| `HashCryptoCommands` | Hash / Crypto, and Cracking | 10 | `hc-hash`, and `hashcrack` and `zipcrack` of `hc-crack` |
| `AttackReconCommands` | Attack / Recon | 3 | `solve` of `hc-solve`, `portscan` and `httpload` of `hc-net` |
| `AdvancedCryptoCommands` | Advanced Crypto | 2 | `ec` and `dh` of `hc-math` |
| `UtilitiesCommands` | Utilities | 15 | `hc-analysis`, `autodecode` and `chain` of `hc-solve`, `mathtools`, `primes`, and `numbersys` of `hc-math`, `wordgen` of `hc-crack`, `bitrot` and `padding` of `hc-symmetric` |

Most commands carry the name of their module. These do not.

| Command | Module |
| --- | --- |
| `auto` | `autodecode` |
| `math` | `mathtools` |
| `str` | `strtools` |
| `numconv` | `numbersys` |
| `aes` | `aes_cipher` |
| `des` | `des_cipher` |
| `qp` | `quotedprintable` |
| `rot13`, `rot47` | `rot` |

`crypto/mod.rs` re-exports two modules of `hc-cipher` that no command uses
directly, `polybius_utils` and `shared`. With `rot` serving two commands,
that accounts for 75 re-exports and 74 commands.

## Dispatch

Each category enum has `fn run(self) -> Result<()>` with one match arm for
each variant. An arm passes the action to the `run()` of the module, such as
`Self::Hashcrack { action } => crypto::hashcrack::run(action)`. The arms of
`Rot13` and `Rot47` print `crypto::rot::rot13(&input)` and
`crypto::rot::rot47(&input)` themselves. `main` reads `Commands` from the
`Matches` with `Commands::from_matches`, matches its six variants, and
returns the result of the category's `run`.

The `run()` of a module matches its action enum, calls the functions of the
module, and prints the result with `println!` or `print!`. `wordgen` is the
one module that writes through its own `BufWriter` of 64 KiB on the locked
standard output, because it writes one line for each candidate it
generates. [Cracking](cracking.md) describes it.

## Errors and exit status

`main` returns `hc_error::Result<()>`, and so does every `run()`.
[Error type](error.md) describes it. A module refuses bad input with
`hc_error::bail!` and wraps I/O errors with `.context()`
or `.with_context()`, such as `Failed to open file: <path>` in
`filetype.rs`. The error travels up through the category `run` and out of
`main`, and the process ends with a failed exit status and the message on
standard error. `hashcrack_test.rs` checks both for a salt longer than
`MAX_SALT_LEN`, and `zipcrack_test.rs` for a wordlist entry longer than
`MAX_WORD_LEN`, whose message names the limit and ends in
`to prevent Denial of Service`.

`wordgen::run` is the one place that turns an error into success. When a
write fails with `io::ErrorKind::BrokenPipe`, it returns `Ok(())`, so
`happy-cracking wordgen ... | head` exits cleanly.
`wordgen_exits_successfully_when_downstream_pipe_closes` runs
`wordgen enumerate --charset ab --min-len 1 --max-len 25 --force`, reads one
line, closes the pipe, and checks the exit status.

## Text from the input on the terminal

A command that prints text decoded from its input, or a name read from a
file, escapes control characters before printing, so a crafted input cannot
send escape sequences to the terminal. Each module has its own function for
it, and the library functions return the raw text. Only the printer escapes.

| Module | Function | `\n` and `\t` | `\r` | Other control characters |
| --- | --- | --- | --- | --- |
| `autodecode` | `display_autodecode_text` | kept | `\r` | `U+` and four hex digits |
| `solve` | `display_solve_text` | kept | `\r` | `U+` and four hex digits |
| `portscan` | `display_scan_text` | `\n` and `\t` | `\r` | `U+` and four hex digits |
| `zipcrack` | `display_entry_name` | `\n` and `\t` | `\r` | `U+` and four hex digits |
| `frequency` | `display_char_label` | `\n` and `\t` | `\r` | `U+` and four hex digits, and a space as `SPACE` |

Twelve files in `crates/app/happy-cracking/tests` run the binary through
`env!("CARGO_BIN_EXE_happy-cracking")` with input that holds a carriage
return and `ESC [31m`, and check that the output holds neither byte and holds
`\r` and `U+001B` instead: `affine_test.rs`, `autodecode_test.rs`,
`caesar_test.rs`, `jwt_test.rs`, `portscan_test.rs`, `railfence_test.rs`,
`rc4_test.rs`, `solve_test.rs`, `substitution_test.rs`,
`vigenere_crack_test.rs`, `xor_test.rs`, and `zipcrack_test.rs`. Tests in the
crates check the other side, that `detect_and_decode`, `solve::solve`,
`zipcrack::list_entries`, and `portscan::parse_nmap_output` keep the control
characters.

## Library use

A program that depends on the `happy-cracking` package reaches a module as
`happy_cracking::crypto::<module>`, with the module name and not the command
name. The CLI tests import `happy_cracking::crypto::hashcrack::MAX_SALT_LEN`
and `happy_cracking::crypto::zipcrack`, and the fuzz targets under
`fuzz/fuzz_targets/` call `happy_cracking::crypto::autodecode`, `chain`,
`filetype`, and `hexdump`. A program can also depend on one `hc-*` crate and
use `hc_solve::autodecode` and the like, as the tests of each crate do.

Each module exposes the functions that its `run()` calls. A limit is a
`pub const`, such as `hexdump::MAX_HEXDUMP_BYTES`, and a function that
enforces it often has a `_with_limit` form, such as
`hexdump::dump_with_limit`, that takes a smaller limit and clamps a larger
one to the constant with `.min()`. The tests use these forms to reach a limit
with small inputs. Some limits sit only in `run()` and not in the library
function. `run_rule` caps the rule count at `MAX_RULES`, while
`hashcrack::rule_attack` takes any number of rules, which
`library_rule_attack_stays_unbounded` pins, and `solve::run` checks
`MAX_SOLVE_BYTES` and `MAX_SOLVE_TOP` before it calls `solve::solve`.

## What `cli_help_test.rs` pins

`crates/app/happy-cracking/tests/cli_help_test.rs` runs
`happy-cracking --help` and checks the README against it.

| Test | Check |
| --- | --- |
| `help_lists_hgrep_companion` | `--help` contains `hgrep` |
| `help_lists_hfind_companion` | `--help` contains `hfind`, `hfd`, `hg`, and `hrg` |
| `readme_documents_every_cli_command` | every command listed under `Commands:` in `--help`, up to `Options:` and except `help`, appears in `README.md` in backticks |
| `readme_documents_hgrep` | `README.md` contains `` `hgrep` `` |
| `readme_documents_hfind` | `README.md` contains `` `hfind` ``, `` `hfd` ``, and `` `hg` `` |

`readme_documents_every_cli_command` takes the first word of each line under
`Commands:` and reads the README with
`include_str!("../../../../README.md")`, so a new variant in any category
enum fails the test until the README names the command in backticks. The
companion checks hold because of the `after_help` text of `CLI`, and they fail
if that text loses a name.

A new command therefore touches four places: its module and action enum in
an `hc-*` crate, a `pub use` line in `src/crypto/mod.rs`, a variant and a
match arm in the category enum of `main.rs`, and a backticked entry in
`README.md`.
