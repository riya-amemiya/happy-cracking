# Architecture

happy-cracking is a workspace of forty-one crates, which sit in four groups
under `crates/`. `app` holds the three packages that install binaries:
`happy-cracking`, the CTF command line and the library that re-exports the
modules of the `hc-*` crates as `happy_cracking::crypto::<module>`, `hrg`,
which installs `hrg`, `hgrep`, and `hg`, and `hfd`, which installs `hfd` and
`hfind`. `crypto` holds the encodings, the classic ciphers, the message
digests, the hashes and JWT, the number theory and public key tools, the
big integer arithmetic, AES, the symmetric ciphers, and the Noise handshake with
the primitives under it.
`tools` holds the analysis tools, the crackers and the wordlist generator,
the ZIP reader that `zipcrack` runs on, the automatic decoders and solvers,
the network tools, the pure Rust TLS client that `httpload` runs on with
its certificate checks and its cryptography, and the root certificates that
it trusts. `search` holds the regular expression
engines, their Unicode data, the byte and substring search under them, the
directory walker, the filesystem helpers,
the encoding decoders, the JSON writer and reader, the DEFLATE decoder and
compressor, CRC-32, the
line searcher and printer, the GNU grep
compatibility layer, the find and fd command lines behind `hfd`, and
`hc-internal`, the public library that re-exports them for `hrg`, `hfd`,
and other crates.
`search` also holds `hc-error`, the error type that the commands of
`happy-cracking` return, and `hc-args` with `hc-args-derive`, the command
line parser of `happy-cracking` and `hfd` and the derive macros that write
its tables from the action enums, and `hc-par`, the parallel loops on scoped
threads that the line searcher, the GNU search of `hrg`, the crackers,
`jwt crack`, `enigma crack`, `ec pohlig-hellman`, and the elliptic curve
method of `hc-math` run on.
The directory of a crate carries its package name without the `hc-` prefix,
so `hc-cipher` is `crates/crypto/cipher` and `hc-tls-provider` is
`crates/tools/tls-provider`. The fuzz targets under `fuzz/` form a nested
workspace that depends on `happy-cracking`.

## Crates and modules

An arrow points from a crate to a workspace crate it depends on.

```mermaid
flowchart TD
    happy["happy-cracking"]
    hrg["hrg"]
    hfd["hfd"]
    subgraph crypto["crates/crypto"]
        aes["hc-aes"]
        encoding["hc-encoding"]
        cipher["hc-cipher"]
        digest["hc-digest"]
        hash["hc-hash"]
        math["hc-math"]
        bigint["hc-bigint"]
        noise["hc-noise"]
        symmetric["hc-symmetric"]
    end
    subgraph tools["crates/tools"]
        analysis["hc-analysis"]
        crack["hc-crack"]
        solve["hc-solve"]
        net["hc-net"]
        roots["hc-roots"]
        tls["hc-tls"]
        x509["hc-x509"]
        provider["hc-tls-provider"]
        zip["hc-zip"]
    end
    subgraph search["crates/search"]
        internal["hc-internal"]
        args["hc-args"]
        base64["hc-base64"]
        derive["hc-args-derive"]
        err["hc-error"]
        find["hc-find"]
        walker["hc-walker"]
        fs["hc-fs"]
        charset["hc-charset"]
        crc32["hc-crc32"]
        grep["hc-grep"]
        gnu["hc-gnu"]
        pcre["hc-pcre"]
        re["hc-re"]
        ucd["hc-ucd"]
        url["hc-url"]
        json["hc-json"]
        par["hc-par"]
        inflate["hc-inflate"]
        memchr["hc-memchr"]
    end
    happy --> analysis
    happy --> cipher
    happy --> crack
    happy --> encoding
    happy --> hash
    happy --> math
    happy --> net
    happy --> solve
    happy --> symmetric
    hrg --> internal
    hrg --> memchr
    hfd --> internal
    cipher --> math
    math --> encoding
    math --> bigint
    encoding --> bigint
    encoding --> base64
    hash --> encoding
    hash --> digest
    hash --> crc32
    hash --> json
    symmetric --> encoding
    symmetric --> aes
    analysis --> encoding
    crack --> encoding
    solve --> analysis
    solve --> cipher
    solve --> encoding
    net --> encoding
    net --> roots
    net --> tls
    net --> url
    net --> json
    tls --> roots
    tls --> x509
    tls --> provider
    x509 --> roots
    x509 --> provider
    provider --> noise
    provider --> bigint
    provider --> aes
    crack --> digest
    crack --> noise
    crack --> par
    hash --> par
    cipher --> par
    math --> par
    crack --> zip
    zip --> digest
    zip --> crc32
    zip --> hash
    zip --> inflate
    zip --> aes
    zip --> par
    happy --> err
    analysis --> err
    cipher --> err
    crack --> err
    encoding --> err
    hash --> err
    math --> err
    net --> err
    solve --> err
    symmetric --> err
    happy --> args
    analysis --> args
    cipher --> args
    crack --> args
    encoding --> args
    hash --> args
    math --> args
    net --> args
    solve --> args
    symmetric --> args
    args --> derive
    internal --> args
    internal --> base64
    internal --> charset
    internal --> crc32
    internal --> find
    internal --> fs
    internal --> gnu
    internal --> grep
    internal --> inflate
    internal --> json
    internal --> memchr
    internal --> noise
    internal --> par
    internal --> pcre
    internal --> re
    internal --> ucd
    internal --> url
    internal --> walker
    find --> args
    find --> fs
    find --> gnu
    find --> re
    find --> walker
    walker --> re
    walker --> memchr
    fs --> re
    fs --> memchr
    fs --> ucd
    grep --> re
    grep --> json
    grep --> par
    grep --> memchr
    gnu --> re
    gnu --> memchr
    pcre --> re
    pcre --> memchr
    pcre --> ucd
    re --> memchr
    re --> ucd
    url --> ucd
```

| Crate | Modules | Responsibility |
| --- | --- | --- |
| `happy-cracking` | `main`, `lib`, `crypto` | The `happy-cracking` command line with its subcommands in categories, and the library that re-exports the modules of the `hc-*` crates |
| `hc-aes` | `fixslice`, `hybrid`, `lib`, `sbox`, `sliced`, `table`, `wide` | AES-128, AES-192, and AES-256 in safe Rust with no dependencies, as the constant-time bitsliced `Aes`, which runs passes of 8, 16, 32, or 64 blocks, with its counter-mode `Keystream`, which adds passes of 128 counter blocks, the lookup-table `TableAes`, and `HybridAes`, which runs both side by side over many blocks, behind the WinZip AES entries of `hc-zip`, the AES-GCM of `hc-tls-provider`, and the `aes` command of `hc-symmetric` |
| `hc-encoding` | `a1z26`, `base32`, `base45`, `base58`, `base62`, `base64`, `base85`, `base91`, `baudot`, `binary`, `braille`, `hex`, `morse`, `nato`, `phone`, `quotedprintable`, `semaphore`, `tapcode`, `url`, `uuencode` | Encoders and decoders of the base-N encodings, the byte encodings, and the text codes |
| `hc-cipher` | `adfgvx`, `affine`, `atbash`, `baconian`, `beaufort`, `bifid`, `caesar`, `columnar`, `enigma`, `foursquare`, `gronsfeld`, `hill`, `playfair`, `polybius`, `polybius_utils`, `railfence`, `rot`, `shared`, `substitution`, `vigenere` | Classic ciphers with their brute force, key length estimation, cracking, solving, and Enigma crib recovery |
| `hc-digest` | `buffer`, `lanes`, `md4`, `md5`, `sha1`, `sha256`, `sha512` | MD4 and MD5 written in the crate, and SHA-1, SHA-256, SHA-384, and SHA-512 with their padding in the crate around the compression functions of the `sha1` and `sha2` crates, behind one `Digest` trait with streaming, one-shot, and eight-lane hashing, which the SHA types run on rounds written in the crate when the CPU has no fast path for them, and the public SHA-1 and SHA-256 compression functions |
| `hc-hash` | `crc32`, `crc32_forge`, `hash`, `hash_ext`, `hashid`, `hmac`, `jwt` | CRC32 and its forgery, MD5, SHA-1, SHA-2, HMAC, hash length extension, hash identification, and JWT analysis and attacks |
| `hc-math` | `dh`, `ec`, `mathtools`, `numbersys`, `primes`, `rsa` | Number theory with Montgomery arithmetic, prime factorization, base conversion, RSA and its attacks, Diffie-Hellman, and elliptic curves |
| `hc-bigint` | `int`, `limbs`, `monty`, `ops`, `radix`, `roots`, `uint` | `BigUint` and `BigInt` with the names, the error messages, and the parsing rules of num-bigint, with schoolbook, Karatsuba, and Toom-3 multiplication and squaring, division by one-limb and two-limb reciprocals, Knuth's algorithm D, and Burnikel-Ziegler recursion, `modpow` in Montgomery form with a sliding window, exact floor roots by Newton's iteration, and divide and conquer radix conversion, in safe Rust with no dependencies, behind `hc-math`, Base58 and Base62 of `hc-encoding`, and the signature checks of `hc-tls-provider` |
| `hc-noise` | `aead`, `blake2s`, `chacha20`, `edwards`, `field`, `noise`, `poly1305`, `random`, `x25519` | ChaCha20-Poly1305, BLAKE2s, X25519, Edwards25519 points with a fixed-base table built at compile time, the `Noise_XX_25519_ChaChaPoly_BLAKE2s` handshake with stateless transport messages, and ChaCha20 random generators with indices under a bound without bias, in safe Rust with no dependencies |
| `hc-symmetric` | `aes_cipher`, `bitrot`, `des_cipher`, `otp`, `padding`, `rc4`, `xor` | AES, DES, Triple-DES, RC4, XOR and its cracking, one-time pad, bit rotation, and padding |
| `hc-analysis` | `cipherid`, `entropy`, `filetype`, `frequency`, `hexdump`, `strings`, `strtools` | Encoding identification, entropy, file type, frequency, hex dump, and string extraction |
| `hc-crack` | `hashcrack`, `wordgen`, `zipcrack` | Hash cracking, ZIP password cracking, and wordlist generation |
| `hc-zip` | `cp437`, `winzip`, `zipcrypto` | Reader of ZIP archives held in memory, with ZIP64, archives behind a prefix, code page 437 and Info-ZIP Unicode Path names, and the password check and the decryption of ZipCrypto and WinZip AES entries in Stored or Deflate, with AES from `hc-aes` and the key derivation, the decryption, and the inflation of a WinZip AES entry spread over as many threads as `hc-par` allows, behind `zipcrack` |
| `hc-solve` | `autodecode`, `chain`, `solve` | Automatic decoding, operation chaining, and aggressive solving across encodings and classic ciphers |
| `hc-net` | `httpload`, `portscan` | Concurrent HTTP load generation, and nmap output parsing and port scanning |
| `hc-roots` | `tables` | The 112 root certificates that Mozilla trusts for TLS servers, as the subject, the subject public key info, and the name constraints of each, with no dependencies |
| `hc-tls` | `cache`, `codec`, `record`, `schedule`, `stream`, `suites` | TLS 1.3 and TLS 1.2 client over any `Read + Write` stream with 9 cipher suites, the groups X25519, secp256r1, and secp384r1, `HelloRetryRequest`, resumption by TLS 1.3 tickets and TLS 1.2 tickets and session ids from a cache shared through `Config`, key updates, and certificate checks through `hc-x509`, behind `httpload` |
| `hc-x509` | `cert`, `constraints`, `der`, `dns`, `error`, `name`, `path`, `signature`, `time` | X.509 server certificate verification, which parses certificates, builds a path from the leaf through the intermediates to a trust anchor of `hc-roots`, checks validity, extended key usage, basic and name constraints, and signatures with `hc-tls-provider`, and matches DNS names and IP addresses |
| `hc-tls-provider` | `aead`, `ct`, `der`, `digest`, `ecdsa`, `ed25519`, `gcm`, `ghash`, `hash`, `hmac`, `kx`, `nist`, `random`, `rsa`, `verify` | The cryptography of `hc-tls` and `hc-x509` with AES-GCM, ChaCha20-Poly1305, transcript hashes, HMAC and HKDF, X25519, P-256, and P-384 key shares, and the ECDSA, Ed25519, and RSA checks of signatures, which signs nothing and takes the AES of AES-GCM from `hc-aes`, ChaCha20-Poly1305, X25519, the Edwards25519 points, and random bytes from `hc-noise`, and its big integers from `hc-bigint` |
| `hc-re` | `columns`, `dfa`, `hir`, `nfa`, `parse`, `pike`, `prefilter`, `set`, `sparse`, `split`, `tables`, `unicode`, `utf8` | Regular expression engine with the syntax and the leftmost-first matches of the regex crate, with a Thompson NFA, lazy DFAs, a PikeVM, literal prefilters, and `RegexSet` |
| `hc-pcre` | `ast`, `check`, `compile`, `error`, `lits`, `parse`, `possess`, `prefilter`, `prog`, `start`, `utf8check`, `vm` | PCRE2 compatible backtracking engine behind `--pcre2` of `hrg`, with the PCRE2 options, verbs, and error codes, and a literal prefilter that searches with `hc-re` |
| `hc-ucd` | `charset`, `tables` | Unicode 17.0.0 tables of general categories, scripts, binary properties, grapheme breaks, bidi classes, case folding, PCRE2 property names, canonical decomposition and composition, joining types, and the IDNA mapping of UTS #46, with the `CharSet` range type and `nfc`, Normalization Form C of a string |
| `hc-url` | `encode`, `host`, `idna`, `parse`, `punycode` | URL parser of the WHATWG URL Standard with relative resolution, IPv4 and IPv6 hosts, international domain names in ASCII with Punycode, and percent-encoding, behind `httpload` |
| `hc-json` | `float`, `value`, `write` | JSON writer with compact and indented output through the `ToJson` trait, and JSON reader into a tree of `Value`, with no dependencies, behind the JSON printer of `hc-grep`, the summary of `hrg`, `jwt`, and `httpload` |
| `hc-par` | `lib` | Parallel searches and maps over index ranges and slices on helper threads that `std::thread::scope` starts and joins for each loop, with a process-wide limit of helper threads, in safe Rust with no dependencies, behind the line searcher of `hc-grep`, the GNU search of `hrg`, `hashcrack`, `zipcrack`, `jwt crack`, `enigma crack`, `ec pohlig-hellman`, and the elliptic curve method of `hc-math` |
| `hc-inflate` | `lib`, `deflate` | Decoder of raw DEFLATE and zlib streams with an output limit, of a raw stream handed over in pieces one at a time, and of the start of a stream into its output, a truncated stream, or an invalid one, and compressor to raw DEFLATE and zlib streams, with no dependencies, behind `hc-zip` |
| `hc-memchr` | `lib`, `memmem`, `portable`, `x86` | The first and the last place of one, two, or three bytes, the count of a byte, the frequency rank of a byte, and a substring `Finder`, with no dependencies, behind `hc-re`, `hc-pcre`, `hc-gnu`, `hc-grep`, `hc-fs`, `hc-walker`, and `hrg` |
| `hc-walker` | `default_types`, `dir`, `fsys`, `gitignore`, `glob`, `overrides`, `types`, `walk` | Sequential and parallel directory walks filtered by `.gitignore`, `.ignore`, the global and explicit ignore files, globs, overrides, and file types |
| `hc-fs` | `gitconfig`, `ignore`, `nfc`, `unixhome` | The git ignore rules and the git configuration with its includes that the find syntax of `hfind` and the GNU recursion of `hgrep` read, NFC names on macOS, and the home directory of `~user` |
| `hc-charset` | `cjk`, `data`, `machine`, `single_byte`, `unicode` | The choice of an encoding from a byte order mark or a label, and the streaming decoding of 40 encodings to UTF-8 |
| `hc-grep` | `bytes`, `matcher`, `printer`, `regex`, `searcher` | Line searcher, regex matcher, and grep output printer |
| `hc-gnu` | `colors`, `exclude`, `locale`, `output`, `regex`, `tables` | GNU grep compatible regular expressions, locale classes, colors, exclude patterns, and output |
| `hc-args` | `complete`, `derive`, `help`, `parse`, `reader`, `spec` | A command line parser driven by a static table of options, groups, and subcommands, with the errors, the help, and the shell completions of clap 4, behind the fd command line of `hc-find` and the commands of `happy-cracking`, with the `Subcommand` and `Field` traits that the derive macros implement behind its `derive` feature, and a `Reader` that yields the options and values of a command line one at a time without a table |
| `hc-args-derive` | `case`, `item`, `table` | The `Subcommand` and `ValueEnum` derive macros, which read an enum with its `command` and `arg` attributes from the token stream and write the static table of `hc-args` and the code that fills the enum from the `Matches`, with no dependencies |
| `hc-base64` | `lib` | Base64 with padding and base64url without padding, encoded through a table of the 4096 pairs of letters and decoded through a table of the 256 byte values, with no dependencies, behind the `base64` module of `hc-encoding` |
| `hc-crc32` | `lib` | CRC-32 of IEEE 802.3, folded eight bytes at a time through tables built at compile time, with four lanes side by side for each 16 KiB, with no dependencies, behind `hc-hash` and `hc-zip` |
| `hc-error` | `lib` | The error type that `main` and every `run()` of `happy-cracking` return, one pointer wide, which holds a message or a converted error under context messages, with the `Context` trait and the `err!` and `bail!` macros, in safe Rust with no dependencies |
| `hc-find` | `args`, `expr`, `walk`, `fd` | The command lines of `hfd` and `hfind`, read as a find expression evaluated on its own preorder walk, or as an fd command line run on `hc-walker`, with `run`, which takes the arguments, the program name, and the reading of bare positional arguments, and `main`, which takes them from the process |
| `hc-internal` | `lib` | Re-exports of the search crates as `hc_internal::{args, base64, crc32, encoding, find, gitconfig, gnu, grep, ignore, inflate, json, memchr, nfc, par, pcre, re, ucd, unixhome, url, walker}`, and of `hc-noise` as `hc_internal::noise` |
| `hrg` | `app`, `escape`, `flags`, `gitfilter`, `gnu_search`, `gnuwalk`, `haystack`, `hiargs`, `hostname`, `matchers`, `messages`, `ordered`, `out`, `patterns`, `process`, `queue`, `worker`, `doc`, `bin` | The `hrg`, `hgrep`, and `hg` binaries, which take the GNU grep or the ripgrep meaning of a flag from the program name, and search with the GNU printer in the order of the walk or with the printers of `hc-grep` in parallel |
| `hfd` | `bin` | The `hfd` and `hfind` binaries, which call `hc_internal::find::main` |

## Topics

Each topic has its own file in `docs/architecture/`.

- [Command line](architecture/command-line.md) covers how `main.rs` parses a command, groups the commands into categories, and reaches the `run()` of a module, and what `cli_help_test.rs` pins.
- [Encodings](architecture/encodings.md) covers the base-N encodings, the byte encodings, and the text codes of `hc-encoding`.
- [Classic ciphers](architecture/classic-ciphers.md) covers the ciphers of `hc-cipher`, their shared helpers, and their brute force, cracking, solving, and crib recovery.
- [AES](architecture/aes.md) covers the constant-time `Aes` and its `Keystream`, the lookup-table `TableAes`, and `HybridAes` of `hc-aes`, their key schedule, and how their rounds are laid out for speed.
- [Symmetric ciphers](architecture/symmetric-ciphers.md) covers AES, DES, RC4, the one-time pad, XOR and its cracking, bit rotation, and padding.
- [Message digests](architecture/digests.md) covers the `Digest` trait of `hc-digest`, its buffering and padding, its eight-lane batches, and how the MD4 and MD5 rounds are laid out.
- [Hashes and JWT](architecture/hashes-and-jwt.md) covers hashing, hash identification, HMAC, CRC32 and its forgery, length extension, and the JWT attacks.
- [Number theory](architecture/number-theory.md) covers Montgomery arithmetic, primality and factorization, base conversion, RSA and its attacks, elliptic curves, and Diffie-Hellman.
- [Big integers](architecture/bigint.md) covers how `hc-bigint` stores `BigUint` and `BigInt`, multiplies, divides, raises to a power modulo a number in Montgomery form, takes roots, converts between radixes, and keeps the names and the messages of num-bigint.
- [Noise](architecture/noise.md) covers the XX handshake of `hc-noise`, its transport messages, and how ChaCha20, Poly1305, BLAKE2s, X25519, and the Edwards25519 table are laid out for speed.
- [Analysis](architecture/analysis.md) covers the identification and inspection tools of `hc-analysis`.
- [Cracking](architecture/cracking.md) covers `hashcrack`, `wordgen`, and `zipcrack`.
  - [ZIP reader](architecture/zip.md) covers how `hc-zip` finds the entries of an archive, checks a password, and decrypts ZipCrypto and WinZip AES entries, and how `hc-inflate` decodes DEFLATE and the start of a stream, and compresses to DEFLATE.
- [Solving](architecture/solving.md) covers `auto`, `chain`, and `solve`.
- [Network](architecture/network.md) covers `portscan` and `httpload`.
  - [URL parser](architecture/url.md) covers how `hc-url` parses and resolves URLs, reads hosts, converts international domain names, and percent-encodes each component.
- [TLS client](architecture/tls.md) covers the records, the handshakes, the session cache, and the alerts of `hc-tls`, and how `httpload` uses it.
  - [X.509](architecture/x509.md) covers how `hc-x509` parses certificates, builds and checks a path to a trust anchor, and matches the server name.
  - [TLS provider](architecture/tls-provider.md) covers the ciphers, hashes, key shares, and signature checks of `hc-tls-provider`.
  - [Root certificates](architecture/roots.md) covers the trust anchors of `hc-roots`, how they are laid out, and how they are generated from the CCADB report.
- [Regex engine](architecture/regex-engine.md) covers `hc-re` from parsing to its matching engines, and its benchmark.
  - [PCRE](architecture/pcre.md) covers the PCRE2 compatible engine of `hc-pcre`.
  - [Byte search](architecture/memchr.md) covers how `hc-memchr` finds one, two, or three bytes from either end, counts a byte, and finds a substring with AVX2 or SSE2 chosen at run time on x86_64 and with blocks that the compiler turns into vector instructions elsewhere.
  - [Unicode data](architecture/unicode-data.md) covers the tables of `hc-ucd` that both engines read, its canonical decomposition and composition, its Normalization Form C, and the IDNA mapping, bidi classes, and joining types that `hc-url` reads.
- [Walker](architecture/walker.md) covers the parallel directory walker of `hc-walker`.
  - [Filesystem helpers](architecture/filesystem-helpers.md) covers the ignore rules, git configuration, name normalization, and home directory lookup of `hc-fs`.
- [Charset](architecture/charset.md) covers how `hc-charset` picks an encoding from a byte order mark or a label and decodes it to UTF-8 in one call or as a stream.
- [Searcher and printer](architecture/searcher-and-printer.md) covers the matcher, the searcher, and the printers of `hc-grep`.
  - [JSON](architecture/json.md) covers how `hc-json` writes values as compact or indented JSON, formats numbers and strings, and reads a JSON text into a tree of values.
- [GNU grep compatibility](architecture/gnu-grep-compatibility.md) covers `hc-gnu`.
- [hc-internal](architecture/hc-internal.md) covers the public library that re-exports the search crates.
- [hgrep](architecture/hgrep.md) covers the binaries of `hrg`, their argument parsing, and their search drivers.
- [Command line parser](architecture/args.md) covers the option table, the parsing, the help, and the shell completions of `hc-args`, and the derive macros of `hc-args-derive`.
- [Error type](architecture/error.md) covers the `Error` of `hc-error`, its conversions, its context messages, and the forms it is shown in.
- [Parallel loops](architecture/parallel.md) covers how `hc-par` splits a range over scoped threads, stops a search after a match, keeps the order of a map, and limits the helper threads of the process.
- [hfind](architecture/hfind.md) covers the binaries of `hfd`, their find and fd command lines, and their walk.
- [Why hgrep and hfind outrun ripgrep and fd](hgrep-hfind-performance.md) compares the walker, the literal fast path, and the output of `hg` and `hfd` with ripgrep and fd.
- [Fuzzing](architecture/fuzzing.md) covers the fuzz targets and the ClusterFuzzLite workflows.
