# hc-base64

Base64 and base64url encoder and decoder from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. It encodes bytes into the letters of RFC 4648 and decodes them back, and it refuses text that is not a valid encoding. The crate has no dependencies and no `unsafe`.

## Installation

```bash
cargo add hc-base64
```

## Usage

```rust
fn main() {
    assert_eq!(hc_base64::encode(b"flag{b64}"), b"ZmxhZ3tiNjR9");
    assert_eq!(hc_base64::decode(b"ZmxhZ3tiNjR9"), Ok(b"flag{b64}".to_vec()));
    assert_eq!(hc_base64::decode(b"Zg"), Ok(b"f".to_vec()));
    assert_eq!(hc_base64::decode(b"Zm9!"), Err(hc_base64::Error::Byte(b'!')));

    assert_eq!(hc_base64::encode_url_safe(&[0xFB, 0xFF]), b"-_8");
    assert_eq!(hc_base64::decode_url_safe(b"-_8"), Ok(vec![0xFB, 0xFF]));
}
```

## Contents

| Item              | Contents                                                                                       |
| ----------------- | ---------------------------------------------------------------------------------------------- |
| `encode`          | Encodes bytes with `+` and `/`, and pads the last group with `=` to 4 characters               |
| `decode`          | Decodes text with `+` and `/`, with or without the `=` of the last group                       |
| `encode_url_safe` | Encodes bytes with `-` and `_`, without padding                                                |
| `decode_url_safe` | Decodes text with `-` and `_`, without padding                                                 |
| `Error`           | `Byte` for a character outside the alphabet, `Padding` for an `=` before the end, `Length` for 1 character after the groups of 4, and `TrailingBits` for bits after the last byte that are not zero |

Both decoders refuse bits after the last byte that are not zero, so a byte sequence has exactly one encoding, and they report the first character outside the alphabet.

## Related crates

- [`hc-encoding`](https://crates.io/crates/hc-encoding): the `base64` module of `happy-cracking`, which decodes with this crate and requires the padding
- [`hc-internal`](https://crates.io/crates/hc-internal): re-exports this crate as `hc_internal::base64`

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
