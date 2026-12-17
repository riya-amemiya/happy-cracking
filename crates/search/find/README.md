# hc-find

The file walker behind `hfd` and `hfind`, from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. It reads a command line as a find expression or as an fd 10.4.2 command line and runs it on a parallel walk. `hc-internal` re-exports it as `hc_internal::find`.

## Installation

```bash
cargo add hc-find
```

## Functions

| Item          | Contents                                                                                         |
| ------------- | ------------------------------------------------------------------------------------------------ |
| `run`         | Runs the arguments after the program name, printing under the given name, and returns the exit status |
| `main`        | Reads the arguments and the name of the process and calls `run`, as the `hfd` and `hfind` binaries do |
| `Positionals` | Whether bare positional arguments of an fd command line are search paths, as under `hfind`, or fd's `[pattern] [path...]`, as under `hfd` |

A command line containing a find expression (`-name`, `-type`, `-print0`, and so on) is read as find syntax; otherwise it is read as fd syntax, and `Positionals::Pattern` makes a command line without fd options fd syntax as well.

## Example

```rust
use std::process::ExitCode;

use hc_find::Positionals;

fn main() -> ExitCode {
    let arguments = std::env::args_os().skip(1).collect();
    hc_find::run(arguments, "finder", Positionals::Pattern)
}
```

## Related crates

- [`hfd`](https://crates.io/crates/hfd): the `hfd` and `hfind` binaries built on this crate
- [`hc-internal`](https://crates.io/crates/hc-internal): shared search helpers that re-export this crate as `find`
- [`hc-walker`](https://crates.io/crates/hc-walker): the parallel walker that fd command lines run on
- [`hc-args`](https://crates.io/crates/hc-args): the command line parser that reads fd command lines

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
