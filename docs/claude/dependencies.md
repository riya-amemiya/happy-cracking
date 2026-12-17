# Dependencies

| Crate | Purpose |
| ----- | --------- |
| `aes` | AES block cipher |
| `num-bigint` | Big integer arithmetic (math, primes, Base58, Base62) |
| `rustls` | TLS for `httpload`, with crypto from `hc-tls-provider` and the root certificates of `hc-roots` |
| `sha1` | The SHA-1 compression function under the `Sha1` of `hc-digest` |
| `sha2` | The SHA-256 and SHA-512 compression functions under the `Sha256`, `Sha384`, and `Sha512` of `hc-digest`, and the `Hash` and `Hmac` of `hc-tls-provider` |
| `zip` | ZIP archives for `zipcrack` |

Each crate under `crates/` lists only the crates it uses in its own `Cargo.toml`. The crates under `crates/search/`, `hrg`, and `hfd` also use `memchr`, `memmap2`, and `rustix` (Unix), and they search with `hc-re`. `hc-net` uses `rustix` with its `net` feature on Linux and Android to set `TCP_QUICKACK` for `httpload`. `hc-encoding` writes Base64, base64url, hexadecimal, and URL percent-encoding itself, the other crates encode and decode hexadecimal with `hc_encoding::hex`, `hc-digest` computes MD4 and MD5 itself for `hc-hash` and `hc-crack`, `hc-noise` computes ChaCha20, Poly1305, BLAKE2s, X25519, and the Noise XX handshake itself with no dependency for `hc-tls-provider` and `hc-internal`, and draws the random bytes of `hc-tls-provider` and the random indices of `wordgen` and `zipcrack` with its ChaCha20 generators, `hc-net` parses HTTP response heads and keeps latency histograms itself for `httpload`, `hc-url` parses URLs and converts international domain names itself with the Unicode data of `hc-ucd` for `hc-net` and `hc-internal`, `hc-json` writes and reads JSON itself with no dependency for the JSON printer of `hc-grep`, the summary of `hrg`, `jwt` of `hc-hash`, `httpload` of `hc-net`, and `hc-internal`, `hc-roots` holds the root certificates that Mozilla trusts for TLS servers with no dependency for `hc-net`, `hc-par` runs the parallel loops of `hc-grep`, the GNU search of `hrg`, `hashcrack`, `zipcrack`, `jwt crack`, and `enigma crack` on scoped threads of the standard library with no dependency, `hc-symmetric` computes DES and Triple-DES itself, and `hc-math` computes the GCD, the extended GCD, parity, and division with remainder of big integers itself. `hc-pcre` searches with `hc-re` for the literals that a match starts with, and both read their Unicode data from `hc-ucd`, whose `nfc` `hc-fs` calls for the NFC form of file names on macOS. `regex` is only a dev-dependency of `hc-re`, whose tests and benchmark compare with it. Versions shared by several crates live in `[workspace.dependencies]` in the root `Cargo.toml`.

`hc-error` holds the error type that the commands return, and depends on no crate.

`hc-args` parses the command line of `happy-cracking` and the fd command line of `hc-find`. The crates whose action enums derive `Subcommand` or `ValueEnum` enable its `derive` feature, which adds `hc-args-derive`, a proc-macro crate that reads the tokens of the enum itself and depends on no crate.
