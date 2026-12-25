# hc-internal

The shared walker, search, printer, regex, encoding, and filesystem library behind [`hrg`](https://crates.io/crates/hrg) and [`hfd`](https://crates.io/crates/hfd), the companion tools of the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. Other crates can depend on it directly.

## Installation

```toml
[dependencies]
hc-internal = "2.2.0"
```

The crate is imported as `hc_internal`. It is released together with `hrg`, `hfd`, `happy-cracking`, and the other crates of the happy-cracking workspace, and every one of them shares one version number. Each module is a re-export of one of the `hc-*` crates under `crates/search/`, except `noise`, which re-exports `hc-noise` from `crates/crypto/`, and `base64`, `json`, `memchr`, `re`, `ucd`, and `url`, which re-export [`radixty`](https://crates.io/crates/radixty), [`ninjson`](https://crates.io/crates/ninjson), [`haymdall`](https://crates.io/crates/haymdall), [`matchador`](https://crates.io/crates/matchador), [`runicode`](https://crates.io/crates/runicode), and [`uriel`](https://crates.io/crates/uriel), crates with their own repositories and versions.

## Modules

| Module      | Contents                                                                                   |
| ----------- | ------------------------------------------------------------------------------------------ |
| `walker`    | Recursive directory walker (`WalkBuilder`, `DirEntry`) with gitignore, override, and file-type filters |
| `base64`    | Base64 with padding and base64url without padding (`encode`, `decode`, `encode_url_safe`, `decode_url_safe`, `Error`) |
| `crc32`     | CRC-32 of IEEE 802.3 (`checksum`, `fold_byte`, `fold_chunk8`)                              |
| `args`      | Command line parser driven by a static table of options, groups, and subcommands, with clap 4 compatible errors, help, and shell completions (`Command`, `Spec`, `parse`, `Matches`) |
| `find`      | The find expressions and fd 10.4.2 command lines of `hfd` and `hfind` (`run`, `main`, `Positionals`) |
| `grep`      | Matcher, searcher, printer, and regex layers used by `hrg`'s ripgrep-style search          |
| `gnu`       | GNU grep regex, output, color, exclude, and locale handling                                |
| `noise`     | ChaCha20-Poly1305, BLAKE2s, X25519, Edwards25519 points, and the `Noise_XX_25519_ChaChaPoly_BLAKE2s` handshake with stateless transport messages |
| `pcre`      | Built-in PCRE2 compatible regex engine                                                     |
| `re`        | Built-in regex engine with the syntax and leftmost-first matches of the `regex` crate (lazy DFA, PikeVM, literal prefilters), and pattern sets that report every pattern matching a haystack in one scan |
| `ucd`       | Unicode 17.0.0 character data: general categories, scripts, grapheme breaks, case folding, the canonical decomposition and composition of code points (`decompose`, `compose`), Normalization Form C of a string (`nfc`), bidi classes, joining types, and the IDNA mapping table (`idna`) |
| `url`       | URL parser of the WHATWG URL Standard with relative resolution, IDNA hosts, Punycode, and percent-encoding (`Url`, `Host`, `ParseError`) |
| `json`      | JSON writer with compact and indented output and JSON reader into a tree of values (`ToJson`, `Out`, `to_string`, `parse`, `Value`) |
| `inflate`   | Raw DEFLATE and zlib decoder with an output limit, the decoding of the start of a stream, and the compressor to both formats (`inflate`, `zlib`, `inflate_prefix`, `Prefix`, `deflate`, `zlib_deflate`) |
| `memchr`    | The first or last place of one, two, or three bytes, the count of a byte, and a substring finder (`memchr`, `memchr2`, `memchr3`, `memrchr`, `count`, `memmem::Finder`) |
| `encoding`  | Text encoding decoding for searched files (`Encoding`, `DecodeReader`)                     |
| `gitconfig` | Git config file reading (`RepoOpts`, `read_config_file_with_limit`)                        |
| `ignore`    | Ignore-file loading and glob-to-regex conversion                                           |
| `nfc`       | Conversion of macOS decomposed (NFD) file names to NFC                                     |
| `unixhome`  | `~user` home directory lookup without libc `getpwnam_r` (Unix only)                        |

## Example

```rust
use hc_internal::walker::WalkBuilder;

fn main() {
    for entry in WalkBuilder::new(".").build() {
        match entry {
            Ok(entry) => println!("{}", entry.path().display()),
            Err(err) => eprintln!("{err}"),
        }
    }
}
```

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
