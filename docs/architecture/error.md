# Error type

`hc-error` in `crates/search/error` holds the error type that `main` and
every `run()` of `happy-cracking` return. The crate is written in safe Rust
and depends on no other crate.

```mermaid
flowchart TD
    bail["bail! and err!"] --> msg["Error::msg"]
    msg --> message["Source::Message"]
    question["? on an error of another type"] --> from["the From conversion"]
    from --> known{"one of the five known types?"}
    known -- "yes" --> variant["its own variant of Source"]
    known -- "no" --> other["Source::Other with a boxed error"]
    message --> inner["the boxed Inner"]
    variant --> inner
    other --> inner
    context["context and with_context"] --> over["Wrap::over"]
    over --> inner
    inner --> show["Display and Debug"]
```

## The value

`Error` is a `Box<Inner>`, so it is one pointer wide, and `Result<()>` is
one pointer wide as well, because a box is never null. `Inner` holds the
`Source`, the first context message, and a `Vec` of the context messages
added after it, which allocates nothing while it is empty. A message and a
context message are each a `Cow<'static, str>`, so a string literal is kept
without a copy.

`Source` has one variant for a message, one each for `io::Error`,
`ParseIntError`, `ParseFloatError`, `Utf8Error`, and `FromUtf8Error`, and
`Other` for a boxed error of any other type. `From<E>` takes every type
that implements `std::error::Error`, `Send`, and `Sync`. It puts the error
into an `Option`, looks at that `Option` through `Any`, moves an error of
one of the five types into its variant, and boxes any other error. An error
of one of the five types costs one allocation, and an error of another type
two.

## Building an error

`err!` passes its `format_args!` to `Error::msg`, which keeps a format
string without arguments as a borrowed `&'static str` and formats any other
into a `String`. `bail!` returns `Err(err!(...))`. `Error::msg` is inlined,
so the place of an `err!` without arguments passes the address and the
length of its string to one call. Every function that allocates an `Error`
is `#[cold]`, so the compiler keeps it out of the path that returns a value.

`Context` adds `context` and `with_context` to a `Result` and to an
`Option`. On a `Result` they put the message over the error, and on `None`
they make an error with that message. `with_context` calls its closure only
for a failure. The error of the `Result` is an `Error` or a type that
converts into one, which the private `Wrap` trait names. `Wrap::over` builds
the `Error` of a converted error together with its first context message in
one call, and takes the message as the caller wrote it, so a string literal
is passed as an address and a length. `Error::context` puts a message over
an error that is already in hand.

## Showing an error

| Form | Shows |
| --- | --- |
| `{}` | The context message added last, or the source when there is none |
| `{:#}` | Every context message from the last to the first, the source, and the errors under the source, joined with `: ` |
| `{:?}` | The first of those messages, then `Caused by:` and the rest, numbered when there are two or more. A `main` that returns the error prints this form |

`root_cause` follows `source()` from the source to the innermost error, and
`downcast_ref` gives the source as its own type.

| File | Holds |
| --- | --- |
| `lib.rs` | `Error`, `Result`, `Context`, `err!`, and `bail!` |
| `tests.rs` | Unit tests of the width, the conversions, the context messages, and the three forms |
