# hc-error

An error type for the functions of a command line program, from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. An `Error` is one pointer wide and holds a message or a converted error under the context messages that the callers add on the way up. The commands of [`happy-cracking`](https://crates.io/crates/happy-cracking) return it. It has no dependencies.

## Installation

```bash
cargo add hc-error
```

## Items

| Item | Contents |
| --- | --- |
| `Error` | A message, or an error of any type that implements `std::error::Error` and that `?` converts, under the context messages added to it. `{}` shows the outermost message, `{:#}` every message joined with `: `, and `{:?}` the message followed by a `Caused by:` list. `root_cause` returns the innermost error, `downcast_ref` the converted error as its own type, and `context` the error with one more message over it |
| `Result` | `std::result::Result` with `Error` as the default error type |
| `Context` | `context` and `with_context`, which put a message over the error of a `Result`, or make an error with that message from `None` |
| `err!` | Builds an `Error` from a format string, and keeps a string without arguments without copying it |
| `bail!` | Returns `Err(err!(...))` from the function |

## Example

```rust
use hc_error::{Context, Result, bail};

fn port(text: &str) -> Result<u16> {
    let port: u16 = text.parse().context("the port is not a number")?;
    if port == 0 {
        bail!("port 0 cannot be used");
    }
    Ok(port)
}

fn main() {
    match port("http") {
        Ok(port) => println!("{port}"),
        Err(error) => eprintln!("error: {error:#}"),
    }
}
```

## Related crates

- [`happy-cracking`](https://crates.io/crates/happy-cracking): the command line toolkit whose commands return this error
- [`hc-args`](https://crates.io/crates/hc-args): the command line parser of the same project

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
