# happy-cracking

A fast, comprehensive CTF (Capture The Flag) toolkit written in Rust. Provides 70+ command-line utilities for cryptographic encoding/decoding, classic ciphers, hash operations, password cracking, forensics, and analysis tools commonly used in security competitions.

## Installation

```bash
cargo install happy-cracking
```

This installs the `happy-cracking` CLI only. The companion tools are separate packages. `cargo install hrg` installs `hrg`, `hgrep`, and `hg`, and `cargo install hfd` installs `hfd` and `hfind`.

On x86_64, the byte and substring searches use AVX2 on a processor that has it, whatever CPU the build targets. The other loops of the search commands use AVX2 only when the build targets an x86-64-v3 CPU. A build inside the repository does so on Linux through `.cargo/config.toml`, and an install from crates.io does so with the flag set:

```bash
RUSTFLAGS="-C target-cpu=x86-64-v3" cargo install hrg
```

## Features

### Encoding (20 tools)

| Command     | Description                                      |
| ----------- | ------------------------------------------------ |
| `base64`    | Base64 encode/decode                             |
| `base32`    | Base32 encode/decode                             |
| `base58`    | Base58 encode/decode (Bitcoin-style)             |
| `base62`    | Base62 encode/decode                             |
| `base85`    | Base85 (ASCII85) encode/decode                   |
| `base91`    | Base91 encode/decode                             |
| `base45`    | Base45 (RFC 9285) encode/decode                  |
| `hex`       | Hexadecimal encode/decode                        |
| `url`       | URL percent-encoding encode/decode               |
| `binary`    | Binary (8-bit) encode/decode                     |
| `morse`     | Morse code encode/decode                         |
| `uuencode`  | uuencode/uudecode                                |
| `qp`        | Quoted-Printable (RFC 2045) encode/decode        |
| `a1z26`     | A=1, B=2, ..., Z=26 number-letter conversion     |
| `baudot`    | Baudot/ITA2 telegraph code                       |
| `braille`   | Braille encoding                                 |
| `nato`      | NATO phonetic alphabet                           |
| `phone`     | Phone keypad multi-tap encoding                  |
| `semaphore` | Flag semaphore encoding                          |
| `tapcode`   | Tap code encoding                                |

### Classic Ciphers (24 tools)

| Command        | Description                                              |
| -------------- | -------------------------------------------------------- |
| `rot13`        | ROT13 cipher                                             |
| `rot47`        | ROT47 cipher (ASCII 33-126 range)                        |
| `caesar`       | Caesar cipher with encrypt/decrypt/bruteforce            |
| `vigenere`     | Vigenere polyalphabetic cipher                           |
| `beaufort`     | Beaufort cipher (self-reciprocal Vigenere variant)       |
| `gronsfeld`    | Gronsfeld cipher (numeric Vigenere)                      |
| `atbash`       | Atbash cipher (A↔Z substitution)                         |
| `affine`       | Affine cipher (ax+b mod 26)                              |
| `railfence`    | Rail Fence transposition cipher                          |
| `playfair`     | Playfair cipher (5x5 digraph substitution)               |
| `foursquare`   | Four-square cipher                                       |
| `hill`         | Hill cipher (matrix-based)                               |
| `bifid`        | Bifid cipher                                             |
| `adfgvx`       | ADFGVX cipher                                            |
| `columnar`     | Columnar transposition cipher                            |
| `enigma`       | Enigma I/M3/M4 encrypt/decrypt and crib recovery         |
| `baconian`     | Baconian cipher (5-bit A/B steganographic encoding)      |
| `polybius`     | Polybius square cipher                                   |
| `otp`          | One-time pad                                             |
| `aes`          | AES-128 ECB/CBC encrypt/decrypt and ECB detection        |
| `des`          | DES and Triple-DES encrypt/decrypt                       |
| `rc4`          | RC4 stream cipher                                        |
| `substitution` | Simple substitution cipher (encode/decode/solve)         |
| `xor`          | XOR cipher, single-byte bruteforce, key-length, repeating-key crack, crib-drag |

### Hash / Crypto (8 tools)

| Command       | Description                                              |
| ------------- | -------------------------------------------------------- |
| `hash`        | Generate MD5, SHA1, SHA256, SHA512 hashes                |
| `hashid`      | Identify hash type from a hash string                    |
| `hmac`        | HMAC-MD5/SHA1/SHA256/SHA512 compute and constant-time verify |
| `crc32`       | CRC32 checksum compute/verify                            |
| `crc32-forge` | CRC32 forgery (append bytes for a target CRC)            |
| `rsa`         | RSA encrypt/decrypt, factor, and common CTF attacks      |
| `hash-ext`    | SHA-256 hash length extension attack                     |
| `jwt`         | JWT decode, analyze, crack, alg=none forge, key confusion |

### Cracking (2 tools)

| Command     | Description                                                                                          |
| ----------- | ---------------------------------------------------------------------------------------------------- |
| `hashcrack` | Recover hashes via dictionary, hashcat-style rules, mask, hybrid wordlist-plus-digits, brute-force, or table lookup (MD5/SHA1/SHA256/SHA512/MD4/NTLM, optional salt, searched on every thread) |
| `zipcrack`  | Crack password-protected ZIP archives (ZipCrypto and WinZip AES) via dictionary, wordgen brute-force, mask, or random sampling, plus archive info |

### Attack / Recon (3 tools)

| Command    | Description                                                         |
| ---------- | ------------------------------------------------------------------- |
| `solve`    | Aggressive auto-solve: encodings plus classic cipher attacks        |
| `portscan` | Parse nmap output or scan hosts for common open ports               |
| `httpload` | Send concurrent HTTP requests and report throughput and latency     |

### Advanced Crypto (2 tools)

| Command | Description                                              |
| ------- | -------------------------------------------------------- |
| `ec`    | Elliptic curve add, multiply, order, Pohlig-Hellman      |
| `dh`    | Diffie-Hellman public key, shared secret, discrete log   |

### Utilities (15 tools)

| Command     | Description                                                              |
| ----------- | ------------------------------------------------------------------------ |
| `auto`      | Auto-detect and decode common encodings                                  |
| `chain`     | Chain multiple operations together (CyberChef-style)                     |
| `cipherid`  | Heuristically identify the encoding/cipher of a text                     |
| `entropy`   | Shannon entropy analysis                                                 |
| `frequency` | Character frequency analysis, chi-squared, index of coincidence          |
| `filetype`  | Identify file type from magic bytes                                      |
| `strings`   | Extract printable strings (ASCII and UTF-16LE) from binary data          |
| `math`      | Number theory tools (GCD, LCM, modular inverse, modular exponentiation)  |
| `primes`    | Prime factorization and primality test                                   |
| `str`       | String tools (reverse, ord, chr)                                         |
| `wordgen`   | Stream random, exhaustive, or partially fixed strings                    |
| `numconv`   | Number base conversion (bases 2-36)                                      |
| `hexdump`   | Hex dump display and reverse (xxd-style)                                 |
| `bitrot`    | Bit rotation (rotate left / rotate right)                                |
| `padding`   | PKCS7 and zero padding / unpadding                                       |

### Companion tools

The companion tools ship as separate crates in this repository. `cargo install hrg` installs `hrg`, `hgrep`, and `hg`, and `cargo install hfd` installs `hfd` and `hfind`. Both are built on [`hc-internal`](crates/search/internal/README.md), a library of shared walker, search, printer, regex, and encoding helpers that other crates can also depend on. TLS in `httpload` runs on [`hc-tls`](crates/tools/tls/README.md), a pure Rust TLS 1.3 and TLS 1.2 client in this repository, which checks certificates with [`hc-x509`](crates/tools/x509/README.md) and takes its cryptography from [`hc-tls-provider`](crates/tools/tls-provider/README.md). Every crate in this repository shares one version number.

| Command | Crate                                | Description                                                        |
| ------- | ------------------------------------ | ------------------------------------------------------------------ |
| `hgrep` | [`hrg`](crates/app/hrg/README.md)    | Searcher accepting GNU grep 3.12 and ripgrep 15.1.0 command lines  |
| `hg`    | [`hrg`](crates/app/hrg/README.md)    | Same binary with ripgrep meanings for colliding short flags        |
| `hrg`   | [`hrg`](crates/app/hrg/README.md)    | Same as `hg`                                                       |
| `hfind` | [`hfd`](crates/app/hfd/README.md)    | Walker accepting find expressions and fd 10.4.2 command lines      |
| `hfd`   | [`hfd`](crates/app/hfd/README.md)    | Same binary that reads bare positionals as fd's pattern and paths  |

`hgrep`, `hg`, and `hrg` share one implementation that accepts every GNU grep flag and every ripgrep flag. The short flags whose meanings collide between the two tools (`-r -h -L -s -E -z -I -T -U -u -0`) take the GNU grep meaning under `hgrep` and the ripgrep meaning under `hg` and `hrg`; their other meaning stays reachable through the long option. Directory operands without `-r` are searched like ripgrep (ignore files, hidden-file and binary filtering); `-r`/`-R` search like GNU grep. `hgrep` defaults to GNU grep's BRE syntax and output conventions, `hg`/`hrg` to ripgrep's regex syntax and output conventions.

`hfind` and `hfd` share one implementation. A command line containing a find expression (`-name`, `-type`, `-print0`, and so on) is parsed as find syntax; otherwise it is parsed as fd syntax, except that bare positional arguments are search paths under `hfind` and fd's `[pattern] [path...]` under `hfd`.

[Why hgrep and hfind outrun ripgrep and fd](docs/hgrep-hfind-performance.md) walks through the design differences behind their speed, with diagrams.

## Usage

```bash
happy-cracking base64 decode "SGVsbG8sIFdvcmxkIQ=="
happy-cracking caesar bruteforce "Khoor"
happy-cracking solve run "ZmxhZ3tiNjR9" --aggressive
happy-cracking --help
hgrep -rn needle src/
hfind . -type f -size -10k
```

`happy-cracking --help` lists the commands, and `--help` after a command or a subcommand prints its arguments and options. The user guides below describe every command with its subcommands, options, and examples.

## Documentation

- [Encoding](docs/readme/encoding.md) explains the encode and decode subcommands of the 20 encoding commands, the input each one accepts, and the errors it reports.
- [Classic ciphers](docs/readme/classic-ciphers.md) explains the 24 cipher commands, from ROT13 and Enigma to AES, DES, RC4, and XOR, with their keys, their brute force, cracking, and solving subcommands, and their errors.
- [Hash / Crypto](docs/readme/hash-and-crypto.md) explains `hash`, `hashid`, `hmac`, `crc32`, `crc32-forge`, `rsa` with its attacks, `hash-ext`, and `jwt` with its attacks.
- [Cracking](docs/readme/cracking.md) explains the modes of `hashcrack` and `zipcrack`, their options, and their limits.
- [Attack / Recon](docs/readme/attack-and-recon.md) explains `solve`, `portscan`, and `httpload`.
- [Advanced crypto](docs/readme/advanced-crypto.md) explains the elliptic curve and Diffie-Hellman subcommands of `ec` and `dh`.
- [Utilities](docs/readme/utilities.md) explains the 15 utility commands, the operations of `chain` among them.
- [hgrep](docs/readme/hgrep.md) explains `hgrep`, `hg`, and `hrg`, the meaning of the colliding short flags under each name, and their exit status.
- [hfind](docs/readme/hfind.md) explains `hfind` and `hfd`, how a command line is read as find or fd syntax, and their exit status.
- [Architecture](docs/architecture.md) lists the crates and links to the design notes, one file per topic, which explain how each crate works, with diagrams.

## Development

```bash
cargo build --workspace  # Build happy-cracking, hgrep, and hfind
cargo test --workspace   # Run all tests
cargo fmt --all          # Format code
cargo clippy --workspace -- -D warnings  # Lint
```

`cargo run -- <command>` runs `happy-cracking`. Companion binaries ship in the `hrg` and `hfd` workspace packages under `crates/app/`: `cargo run -p hrg --bin hgrep -- <args>` and `cargo run -p hfd --bin hfind -- <args>`. `hg` and `hrg` are argv0 variants of `hgrep`. `hfd` is an argv0 variant of `hfind`. Both packages depend on the shared `hc-internal` library.

## Community

[Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Code of conduct](CODE_OF_CONDUCT.md)

## License

[MIT](LICENSE). This project is for educational and CTF competition purposes.
