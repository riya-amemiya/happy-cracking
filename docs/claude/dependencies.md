# Dependencies

| Crate | Purpose |
| ----- | --------- |
| `aes` | AES block cipher |
| `anyhow` | Error handling with context |
| `base64` | Base64 engines for `jwt`, `chain`, `auto`, and `httpload` |
| `clap` | CLI argument parsing with derive macros |
| `des` | DES block cipher |
| `hdrhistogram` | Latency histograms for `httpload` |
| `hex` | Hexadecimal encoding/decoding |
| `httparse` | HTTP response parsing for `httpload` |
| `md-5` | MD5 hash generation |
| `md4` | MD4/NTLM hashes for `hashcrack` |
| `num-bigint` | Big integer arithmetic (math, primes, Base58, Base62) |
| `num-integer` | Integer traits and operations |
| `num-traits` | Numeric traits |
| `rand` | Random sampling for `wordgen` and `zipcrack` |
| `rayon` | Parallel search in `hashcrack`, `zipcrack`, `jwt`, and `enigma` |
| `rustls` / `webpki-roots` | TLS for `httpload`, with crypto from `hc-tls-provider` |
| `serde` / `serde_json` | JSON for `jwt` and `httpload` output |
| `sha1` | SHA1 hash generation |
| `sha2` | SHA256/SHA512 hash generation |
| `socket2` | Socket setup for `httpload` |
| `umt_rust` | Base64 helpers behind the `base64` command |
| `url` | URL parsing |
| `urlencoding` | URL percent-encoding |
| `zip` | ZIP archives for `zipcrack` |

Each crate under `crates/` lists only the crates it uses in its own `Cargo.toml`. The crates under `crates/search/`, `hrg`, and `hfd` also use `memchr`, `memmap2`, `rustix` (Unix), and `unicode-normalization` (macOS), and they search with `hc-re`. `hc-pcre` searches with `hc-re` for the literals that a match starts with, and both read their Unicode data from `hc-ucd`. `regex` is only a dev-dependency of `hc-re`, whose tests and benchmark compare with it. Versions shared by several crates live in `[workspace.dependencies]` in the root `Cargo.toml`.
