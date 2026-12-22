# hc-inflate

Decoder of raw DEFLATE and zlib streams, and compressor to both, from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. It decodes a stream into a `Vec<u8>` and refuses one whose output would pass a limit, it decodes the start of a stream to tell whether the stream ends there, needs more bytes, or cannot be valid, and it compresses a slice into a stream. The crate has no dependencies and no `unsafe`.

## Installation

```bash
cargo add hc-inflate
```

## Usage

```rust
use hc_inflate::Prefix;

fn main() {
    let stream = [0x4B, 0x4C, 0xC4, 0x04, 0x00];
    assert_eq!(hc_inflate::inflate(&stream, 20), Some(vec![b'a'; 20]));
    assert_eq!(hc_inflate::inflate(&stream, 10), None);

    assert_eq!(
        hc_inflate::inflate_prefix(&stream, 20, 20),
        Prefix::Complete(vec![b'a'; 20])
    );
    assert_eq!(hc_inflate::inflate_prefix(&stream[..2], 20, 20), Prefix::Truncated);

    let packed = hc_inflate::zlib_deflate(&[b'a'; 1000]);
    assert!(packed.len() < 20);
    assert_eq!(hc_inflate::zlib(&packed, 1000), Some(vec![b'a'; 1000]));
}
```

## Contents

| Item                       | Contents                                                                                                   |
| -------------------------- | ---------------------------------------------------------------------------------------------------------- |
| `inflate`                  | Decodes a raw DEFLATE stream whose output fits in a limit                                                  |
| `zlib`                     | Decodes a zlib stream and checks its Adler-32                                                              |
| `inflate_prefix`, `Prefix` | Decodes the start of a raw DEFLATE stream into its whole output, or reports it as truncated or invalid     |
| `inflate_pieces`           | Decodes a raw DEFLATE stream that arrives as an iterator of slices, taking each slice only when it needs it |
| `deflate`                  | Compresses a slice into a raw DEFLATE stream                                                               |
| `zlib_deflate`             | Compresses a slice into a zlib stream with its Adler-32                                                    |

Every decoding function takes the largest output it accepts and refuses a stream whose output would pass it. The bytes after the final block of a stream are ignored. `inflate_prefix` and `inflate_pieces` also take the expected size of the output and allocate that much up front, never more than the limit, so a caller that knows the size, such as a ZIP reader with the size of an entry, writes the output without growing it. `inflate_pieces` asks its iterator for the next slice only when it has decoded every bit of the current one, so a caller can decrypt or receive the input on another thread and hand over each piece as soon as it is ready.

`inflate_prefix` reports `Prefix::Invalid` only when decoding fails before it has read the last byte it was given, so a valid stream cut at any point is `Prefix::Truncated` or `Prefix::Complete`. A reader of encrypted data can decrypt a few hundred bytes, decode them, and stop at once when the result is invalid, which is the common case for a wrong password.

`deflate` and `zlib_deflate` look for matches in the last 32 KiB, prefer a longer match that starts one byte later, and write each block with its own Huffman codes, with the fixed codes, or stored, whichever is the smallest. Their speed and their output size are close to those of zlib at level 6. They take no level and no limit, since a stream is at most a few bytes per 32 KiB longer than its input.

## Related crates

- [`hc-zip`](https://crates.io/crates/hc-zip): ZIP reader whose Deflate entries are decoded with this crate
- [`hc-internal`](https://crates.io/crates/hc-internal): re-exports this crate as `hc_internal::inflate`

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
