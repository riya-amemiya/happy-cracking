# hc-json

JSON writer and reader from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. It writes a value as compact or indented JSON through the `ToJson` trait, and reads a JSON text into a tree of `Value`. The crate has no dependencies and no `unsafe`.

## Installation

```bash
cargo add hc-json
```

## Usage

```rust
use hc_json::{Out, ToJson, Value};

struct Hit<'a> {
    path: &'a str,
    line: u64,
}

impl ToJson for Hit<'_> {
    fn to_json(&self, out: &mut Out<'_>) {
        out.object()
            .field("path", self.path)
            .field("line", &self.line);
    }
}

fn main() -> Result<(), hc_json::Error> {
    let hit = Hit {
        path: "src/lib.rs",
        line: 7,
    };
    assert_eq!(hc_json::to_string(&hit), r#"{"path":"src/lib.rs","line":7}"#);

    let mut header = hc_json::parse(r#"{"typ":"JWT","alg":"RS256"}"#)?;
    assert_eq!(header.get("alg").and_then(Value::as_str), Some("RS256"));
    assert!(header.set("alg", Value::from("HS256")));
    assert_eq!(hc_json::to_string(&header), r#"{"alg":"HS256","typ":"JWT"}"#);
    Ok(())
}
```

## Contents

| Item                                                       | Contents                                                                                           |
| ---------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| `ToJson`                                                   | The trait of a value that writes itself as JSON                                                    |
| `Out`, `Object`, `Array`                                   | The writer that `ToJson::to_json` receives, and the open object and array that it hands out        |
| `Key`                                                      | The trait of an object key, which strings and integers implement                                   |
| `to_string`, `to_string_pretty`                            | Compact and indented JSON of a value as a `String`                                                 |
| `append`, `append_pretty`                                  | The same output added to a `Vec<u8>`, which a caller that writes many values keeps and reuses      |
| `parse`                                                    | Reads a JSON text into a `Value`                                                                   |
| `Value`, `Number`                                          | The tree of a JSON text, with `get`, `as_str`, and `set`                                           |
| `to_value`                                                 | The `Value` of anything that implements `ToJson`                                                   |
| `Error`                                                    | The reason for which a text is refused, with the byte offset where reading stopped                 |

`ToJson` is implemented for `bool`, the integer types, `f64`, `str`, `String`, `Cow<str>`, `Option`, slices, `Vec`, `BTreeMap`, `Value`, and references to them. A struct implements it by opening an object with `Out::object` and naming its fields in order.

Indented output puts every field and item on its own line after two spaces per level. A whole `f64` is written with `.0`, a value below 1e-5 or from 1e16 on with an exponent, and a value that is not finite as `null`. A string escapes the quote, the backslash, and the characters below U+0020, and nothing else. The integer keys of a map are quoted.

`parse` accepts the JSON of RFC 8259 with at most 127 nested arrays and objects. A whole number is read as `u64` or as a negative `i64`, and any other number as the nearest `f64`. An object keeps its fields sorted by key, and the last value of a repeated key.

## Related crates

- [`hc-grep`](https://crates.io/crates/hc-grep): line searcher whose JSON printer writes its messages with this crate
- [`hc-internal`](https://crates.io/crates/hc-internal): re-exports this crate as `hc_internal::json`

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
