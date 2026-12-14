# hc-charset

Character encoding detection and decoding from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. The `hrg` searcher decodes files in other encodings to UTF-8 with this crate before it searches them.

## Installation

```bash
cargo add hc-charset
```

## Contents

| Item            | Contents                                                                              |
| --------------- | ------------------------------------------------------------------------------------- |
| `Encoding`      | Lookup of an encoding by its WHATWG label or by a byte order mark                      |
| `Decoder`       | Streaming decoding of UTF-8, UTF-16, single byte, and CJK encodings to UTF-8           |
| `decode_all`    | Decoding of a whole buffer with the options of `DecodeOptions`                         |
| `DecodeReader`  | A `Read` adapter that decodes the bytes of another reader to UTF-8                     |

## Related crates

- [`hrg`](https://crates.io/crates/hrg): GNU grep and ripgrep compatible searcher that decodes its input with this crate
- [`hc-internal`](https://crates.io/crates/hc-internal): re-exports this crate as its `encoding` module

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
