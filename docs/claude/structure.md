# Codebase Structure

```tree
happy-cracking/
├── Cargo.toml                # Virtual workspace manifest: members, [workspace.package], [workspace.dependencies], lints, release profile
├── Cargo.lock                # Dependency lock file
├── README.md                 # User guide, also the crates.io README of happy-cracking
├── crates/
│   ├── app/
│   │   ├── happy-cracking/   # The happy-cracking CLI and library
│   │   │   ├── src/
│   │   │   │   ├── main.rs       # CLI entry point with the command table of hc-args and the category enums
│   │   │   │   ├── lib.rs        # Library root, exposes crypto
│   │   │   │   └── crypto/mod.rs # Re-exports the modules of the hc-* crates as happy_cracking::crypto::<module>
│   │   │   └── tests/        # CLI tests that run the happy-cracking binary
│   │   │       ├── cli_help_test.rs # Checks that README.md documents every command of --help
│   │   │       ├── affine_test.rs
│   │   │       ├── autodecode_test.rs
│   │   │       ├── caesar_test.rs
│   │   │       ├── hashcrack_test.rs
│   │   │       ├── jwt_test.rs
│   │   │       ├── portscan_test.rs
│   │   │       ├── rc4_test.rs
│   │   │       ├── solve_test.rs
│   │   │       ├── substitution_test.rs
│   │   │       ├── vigenere_crack_test.rs
│   │   │       ├── wordgen_test.rs
│   │   │       ├── xor_test.rs
│   │   │       └── zipcrack_test.rs
│   │   ├── hrg/              # GNU grep + ripgrep compatible searcher, binaries hrg, hgrep, hg (argv0 picks colliding flag meanings)
│   │   │   ├── src/          # Argument parsing, search drivers, output, and src/doc help and man page templates
│   │   │   └── tests/        # hgrep_test.rs and hg_test.rs run the binaries
│   │   └── hfd/              # find + fd compatible walker, binaries hfd, hfind, which call hc_internal::find::main
│   │       ├── src/bin/      # hfd.rs and hfind.rs
│   │       └── tests/        # hfind_test.rs runs the binaries
│   ├── crypto/
│   │   ├── aes/              # hc-aes: AES-128, AES-192, and AES-256 in safe Rust with no dependencies, behind the WinZip AES entries of hc-zip and the AES-GCM of hc-tls-provider
│   │   │   ├── src/
│   │   │   │   ├── fixslice.rs       # Round keys and rounds of eight blocks in bit planes, with no ShiftRows on the state and each round key placed where the rows have drifted, and the keys of wide and sliced
│   │   │   │   ├── hybrid.rs         # HybridAes, a bitsliced pass of eight blocks with four table blocks beside it
│   │   │   │   ├── lib.rs            # Aes, constant time over passes of 8 to 64 blocks, its counter-mode Keystream, BLOCK, and SLICED
│   │   │   │   ├── sbox.rs           # The forward and inverse S-boxes as gates over bit planes, and the masks that the forward S-box takes and leaves
│   │   │   │   ├── sliced.rs         # 128 counter blocks in 128-bit planes, with the bytes that the nonce fixes computed once per run of 256 counters
│   │   │   │   ├── table.rs          # TableAes, the key schedule, and the lookup tables built at compile time
│   │   │   │   └── wide.rs           # 32 blocks in four groups of 32-bit lanes, alone, in pairs, or as counter blocks after a nonce
│   │   │   └── tests/
│   │   │       ├── aes_test.rs       # FIPS-197 and NIST ECB vectors of Aes, and every batch length against TableAes
│   │   │       ├── keystream_test.rs # Keystream::fill against TableAes on counter blocks
│   │   │       └── table_test.rs     # FIPS-197 examples of TableAes and Aes, refused key lengths, HybridAes runs, and CBC chaining
│   │   ├── bigint/           # hc-bigint: BigUint and BigInt with the names and messages of num-bigint, Montgomery modpow, roots, and radix conversion, with no dependencies
│   │   │   ├── src/
│   │   │   │   ├── int.rs            # BigInt, a sign and a BigUint magnitude, with division toward zero and >> toward negative infinity
│   │   │   │   ├── lib.rs            # Module list and the four public types
│   │   │   │   ├── limbs.rs          # Limb slices: addition, subtraction, schoolbook, Karatsuba, and Toom-3 multiplication and squaring, the one-limb and two-limb reciprocals, Knuth division, and shifts
│   │   │   │   ├── monty.rs          # modpow, Montgomery reduction for odd moduli, and the sliding window
│   │   │   │   ├── ops.rs            # Operators of BigUint, and division by a reciprocal, Knuth, or Burnikel-Ziegler
│   │   │   │   ├── radix.rs          # Text and digits in radixes 2 to 256, formatting, and ParseBigIntError
│   │   │   │   ├── roots.rs          # pow, and sqrt, cbrt, and nth_root from a recursive estimate and a Newton step
│   │   │   │   └── uint.rs           # BigUint, inline below 2^128, bytes, bits, primitive conversions, and TryFromBigIntError
│   │   │   └── tests/
│   │   │       ├── int_test.rs       # Signs, division and remainder of every sign pair, conversions, and ordering of BigInt
│   │   │       ├── monty_test.rs     # modpow with odd and even moduli up to 64 limbs, RSA, and Fermat's little theorem
│   │   │       ├── ops_test.rs       # Carries, borrows, products and quotients up to 300 limbs, shifts, and operator forms
│   │   │       ├── radix_test.rs     # Parsing and formatting in every radix, digits of radixes 58, 62, and 256, and parse errors
│   │   │       ├── roots_test.rs     # Floor square roots and nth roots up to 4096 bits, and pow
│   │   │       └── uint_test.rs      # Constants, primitive conversions, bytes, bits, ordering, and equal hashes of equal values
│   │   ├── cipher/           # hc-cipher: classic ciphers
│   │   │   ├── src/
│   │   │   │   ├── adfgvx.rs         # ADFGVX cipher
│   │   │   │   ├── affine.rs         # Affine cipher (ax+b mod 26)
│   │   │   │   ├── atbash.rs         # Atbash cipher (A↔Z substitution)
│   │   │   │   ├── baconian.rs       # Baconian cipher (5-bit A/B encoding)
│   │   │   │   ├── beaufort.rs       # Beaufort cipher (self-reciprocal Vigenere variant)
│   │   │   │   ├── bifid.rs          # Bifid cipher
│   │   │   │   ├── caesar.rs         # Caesar cipher encrypt/decrypt/bruteforce
│   │   │   │   ├── columnar.rs       # Columnar transposition cipher
│   │   │   │   ├── enigma.rs         # Enigma I/M3/M4 encrypt/decrypt and crib recovery
│   │   │   │   ├── foursquare.rs     # Four-square cipher
│   │   │   │   ├── gronsfeld.rs      # Gronsfeld cipher (numeric Vigenere)
│   │   │   │   ├── hill.rs           # Hill cipher (matrix-based)
│   │   │   │   ├── playfair.rs       # Playfair cipher (5x5 digraph substitution)
│   │   │   │   ├── polybius.rs       # Polybius square cipher
│   │   │   │   ├── polybius_utils.rs # Helper for Polybius square-based ciphers
│   │   │   │   ├── railfence.rs      # Rail Fence transposition cipher
│   │   │   │   ├── rot.rs            # ROT13, ROT47, and generic rotation cipher
│   │   │   │   ├── shared.rs         # Shared crypto utilities
│   │   │   │   ├── substitution.rs   # Simple substitution cipher
│   │   │   │   └── vigenere.rs       # Vigenere polyalphabetic cipher
│   │   │   └── tests/
│   │   │       ├── adfgvx_test.rs
│   │   │       ├── affine_test.rs
│   │   │       ├── atbash_test.rs
│   │   │       ├── baconian_test.rs
│   │   │       ├── beaufort_test.rs
│   │   │       ├── bifid_test.rs
│   │   │       ├── caesar_test.rs
│   │   │       ├── columnar_dos.rs   # Regression test for Columnar DoS
│   │   │       ├── columnar_test.rs
│   │   │       ├── enigma_test.rs
│   │   │       ├── foursquare_test.rs
│   │   │       ├── gronsfeld_test.rs
│   │   │       ├── hill_test.rs
│   │   │       ├── playfair_test.rs
│   │   │       ├── polybius_test.rs
│   │   │       ├── railfence_dos.rs  # Regression test for Rail Fence DoS
│   │   │       ├── railfence_test.rs
│   │   │       ├── rot_test.rs
│   │   │       ├── substitution_test.rs
│   │   │       ├── vigenere_crack_test.rs
│   │   │       └── vigenere_test.rs
│   │   ├── digest/           # hc-digest: MD4, MD5, SHA-1, SHA-256, SHA-384, and SHA-512
│   │   │   ├── src/
│   │   │   │   ├── buffer.rs         # Block buffer, one-shot and eight-lane hashing, and padding
│   │   │   │   ├── lanes.rs          # Rounds over eight messages at once and over one, the SHA-2 rounds of eight lanes, and whether the CPU has a fast path for SHA
│   │   │   │   ├── lib.rs            # Digest trait
│   │   │   │   ├── md4.rs            # MD4
│   │   │   │   ├── md5.rs            # MD5
│   │   │   │   ├── sha1.rs           # SHA-1 around the compression function of the sha1 crate, and its rounds over eight lanes
│   │   │   │   ├── sha256.rs         # SHA-256 around the compression function of the sha2 crate, which it makes public, and its eight lanes
│   │   │   │   └── sha512.rs         # SHA-384 and SHA-512 around the compression function of the sha2 crate, and their eight lanes
│   │   │   └── tests/
│   │   │       ├── md4_test.rs
│   │   │       ├── md5_test.rs
│   │   │       ├── sha1_test.rs
│   │   │       ├── sha256_test.rs
│   │   │       └── sha512_test.rs
│   │   ├── encoding/         # hc-encoding: CTF encodings
│   │   │   ├── src/
│   │   │   │   ├── a1z26.rs          # A=1, Z=26 number-letter cipher
│   │   │   │   ├── base32.rs         # Base32 encode/decode
│   │   │   │   ├── base45.rs         # Base45 (RFC 9285) encode/decode
│   │   │   │   ├── base58.rs         # Base58 encode/decode
│   │   │   │   ├── base62.rs         # Base62 encode/decode
│   │   │   │   ├── base64.rs         # Base64 command and the strict decode on hc-base64
│   │   │   │   ├── base85.rs         # Base85 (ASCII85) encode/decode
│   │   │   │   ├── base91.rs         # Base91 encode/decode
│   │   │   │   ├── baudot.rs         # Baudot/ITA2 telegraph code
│   │   │   │   ├── binary.rs         # Binary (8-bit) encode/decode
│   │   │   │   ├── braille.rs        # Braille encoding
│   │   │   │   ├── hex.rs            # Hex encode/decode
│   │   │   │   ├── morse.rs          # Morse code encode/decode
│   │   │   │   ├── nato.rs           # NATO phonetic alphabet
│   │   │   │   ├── phone.rs          # Phone keypad multi-tap
│   │   │   │   ├── quotedprintable.rs # Quoted-Printable (RFC 2045) encode/decode
│   │   │   │   ├── semaphore.rs      # Flag semaphore encoding
│   │   │   │   ├── tapcode.rs        # Tap code encoding
│   │   │   │   ├── url.rs            # URL encode/decode (percent-encoding)
│   │   │   │   └── uuencode.rs       # uuencode/uudecode
│   │   │   └── tests/
│   │   │       ├── a1z26_test.rs
│   │   │       ├── base32_test.rs
│   │   │       ├── base45_test.rs
│   │   │       ├── base58_test.rs
│   │   │       ├── base62_test.rs
│   │   │       ├── base64_test.rs
│   │   │       ├── base85_test.rs
│   │   │       ├── base91_test.rs
│   │   │       ├── baudot_test.rs
│   │   │       ├── binary_test.rs
│   │   │       ├── braille_test.rs
│   │   │       ├── hex_test.rs
│   │   │       ├── morse_test.rs
│   │   │       ├── nato_test.rs
│   │   │       ├── phone_test.rs
│   │   │       ├── quotedprintable_test.rs
│   │   │       ├── semaphore_test.rs
│   │   │       ├── tapcode_test.rs
│   │   │       ├── url_test.rs
│   │   │       └── uuencode_test.rs
│   │   ├── hash/             # hc-hash: checksums, hashes, and JWT
│   │   │   ├── src/
│   │   │   │   ├── crc32.rs          # CRC32 command on hc-crc32
│   │   │   │   ├── crc32_forge.rs    # CRC32 forgery
│   │   │   │   ├── hash.rs           # Generate MD5, SHA1, SHA256, SHA512
│   │   │   │   ├── hash_ext.rs       # Hash length extension attack
│   │   │   │   ├── hashid.rs         # Identify hash type from string
│   │   │   │   ├── hmac.rs           # HMAC calculation
│   │   │   │   └── jwt.rs            # JWT decode, analysis, and attacks
│   │   │   └── tests/
│   │   │       ├── crc32_forge_test.rs
│   │   │       ├── crc32_test.rs
│   │   │       ├── hash_ext_test.rs
│   │   │       ├── hash_test.rs
│   │   │       ├── hashid_test.rs
│   │   │       ├── hmac_test.rs
│   │   │       ├── jwt_attack_test.rs # JWT attack tests
│   │   │       └── jwt_test.rs
│   │   ├── math/             # hc-math: number theory and public key tools
│   │   │   ├── src/
│   │   │   │   ├── curve.rs          # Baby-step giant-step on a curve over an odd modulus, in Jacobian coordinates on field.rs, split over the threads of hc-par
│   │   │   │   ├── dh.rs             # Diffie-Hellman key exchange
│   │   │   │   ├── ec.rs             # Elliptic curve operations
│   │   │   │   ├── ecm.rs            # Elliptic curve method of factorization on Montgomery curves over field.rs, its curves split over the threads of hc-par
│   │   │   │   ├── euclid.rs         # GCD and extended GCD of big integers
│   │   │   │   ├── field.rs          # Montgomery arithmetic modulo an odd number on limb slices of one fixed length
│   │   │   │   ├── mathtools.rs      # Number theory (GCD, modinv, modpow, Montgomery)
│   │   │   │   ├── numbersys.rs      # Number base conversion (2-36)
│   │   │   │   ├── primes.rs         # Prime factorization and primality test
│   │   │   │   ├── rsa.rs            # RSA utilities
│   │   │   │   └── table.rs          # Open addressing table from a 64-bit key to the index of a baby step
│   │   │   └── tests/
│   │   │       ├── dh_dos.rs         # Regression test for DH DoS
│   │   │       ├── dh_test.rs
│   │   │       ├── ec_dos.rs         # Regression test for EC DoS
│   │   │       ├── ec_security_test.rs # Security tests for Elliptic Curve
│   │   │       ├── ec_test.rs
│   │   │       ├── mathtools_security_test.rs # Math security tests
│   │   │       ├── mathtools_test.rs
│   │   │       ├── numbersys_test.rs
│   │   │       ├── primes_dos.rs     # Regression test for Pollard's Rho DoS
│   │   │       ├── primes_test.rs
│   │   │       ├── rsa_attacks_test.rs # RSA attacks tests
│   │   │       ├── rsa_auto_test.rs  # RSA auto attack tests
│   │   │       ├── rsa_compute_d_dos.rs # Regression test for RSA compute-d DoS
│   │   │       ├── rsa_dos.rs        # Regression test for RSA DoS
│   │   │       ├── rsa_test.rs
│   │   │       └── rsa_zero_mod_fix.rs # Regression test for RSA zero modulus
│   │   ├── noise/            # hc-noise: ChaCha20-Poly1305, BLAKE2s, X25519, Edwards25519, and the Noise XX handshake
│   │   │   ├── src/
│   │   │   │   ├── aead.rs           # ChaCha20-Poly1305 of RFC 8439, out of place and in place
│   │   │   │   ├── blake2s.rs        # BLAKE2s-256 on four-word rows
│   │   │   │   ├── chacha20.rs       # ChaCha20 over sixteen blocks at once
│   │   │   │   ├── edwards.rs        # Edwards25519 points, the fixed-base table built at compile time, and variable-base multiplication
│   │   │   │   ├── field.rs          # Arithmetic modulo 2^255 - 19 on five 51-bit limbs
│   │   │   │   ├── lib.rs            # Module list
│   │   │   │   ├── noise.rs          # Noise_XX_25519_ChaChaPoly_BLAKE2s handshake and stateless transport
│   │   │   │   ├── poly1305.rs       # Poly1305 on 44-bit limbs, with sixteen 26-bit lanes when AVX2 is enabled
│   │   │   │   ├── random.rs         # Random bytes from /dev/urandom, the ChaCha20 generators Secret and Rng, and the unbiased indices of Below
│   │   │   │   └── x25519.rs         # X25519 ladder and fixed-base public keys
│   │   │   └── tests/
│   │   │       ├── aead_test.rs
│   │   │       ├── blake2s_test.rs
│   │   │       ├── chacha20_test.rs
│   │   │       ├── edwards_test.rs
│   │   │       ├── field_test.rs
│   │   │       ├── noise_test.rs     # Messages, hashes, and transport messages generated by snow
│   │   │       ├── poly1305_test.rs
│   │   │       ├── random_test.rs
│   │   │       └── x25519_test.rs
│   │   └── symmetric/        # hc-symmetric: block and stream ciphers, XOR, and padding
│   │       ├── src/
│   │       │   ├── aes_cipher.rs     # AES-128 ECB/CBC encrypt/decrypt
│   │       │   ├── bitrot.rs         # Bit rotation operations
│   │       │   ├── des.rs            # DES and Triple-DES block functions
│   │       │   ├── des_cipher.rs     # DES/Triple-DES encrypt/decrypt
│   │       │   ├── otp.rs            # One-time pad
│   │       │   ├── padding.rs        # Padding scheme utilities
│   │       │   ├── rc4.rs            # RC4 stream cipher
│   │       │   └── xor.rs            # XOR cipher, single-byte bruteforce, key-length, crack, crib-drag
│   │       └── tests/
│   │           ├── aes_cipher_test.rs
│   │           ├── bitrot_test.rs
│   │           ├── des_cipher_test.rs
│   │           ├── otp_test.rs
│   │           ├── padding_test.rs
│   │           ├── rc4_test.rs
│   │           ├── xor_crack_test.rs
│   │           ├── xor_keylength_test.rs
│   │           └── xor_test.rs
│   ├── search/
│   │   ├── args/             # hc-args: command line parser driven by a static table of options, groups, and subcommands, with clap 4 compatible errors, help, and shell completions, behind the fd command line of hc-find and the commands of happy-cracking, and a Reader that yields the options and values of a command line one at a time without a table, unit tests in src/tests.rs, src/help.rs, src/derive.rs, and src/reader.rs
│   │   ├── args-derive/      # hc-args-derive: the Subcommand and ValueEnum derive macros that hc-args re-exports with its derive feature, unit tests in src/case.rs, src/table.rs, and src/lib.rs
│   │   ├── base64/           # hc-base64: Base64 and base64url encoder and decoder with no dependencies, behind the base64 module of hc-encoding, unit tests in src/tests.rs
│   │   ├── charset/          # hc-charset: character encoding detection and streaming decoding to UTF-8, unit tests in src/tests.rs
│   │   ├── crc32/            # hc-crc32: CRC-32 of IEEE 802.3 with no dependencies, behind hc-hash and hc-zip, unit tests in src/tests.rs
│   │   ├── error/            # hc-error: error type one pointer wide with context messages and the err and bail macros, returned by the commands of happy-cracking, unit tests in src/tests.rs
│   │   ├── find/             # hc-find: find expression parser and walker, and src/fd for the fd command line, behind hfd and hfind, unit tests in the modules
│   │   ├── fs/               # hc-fs: ignore rules, git configuration, NFC name normalization, and home directory lookup
│   │   ├── gnu/              # hc-gnu: GNU grep compatible regular expressions, locale classes, colors, exclude patterns, and output
│   │   ├── grep/             # hc-grep: line searcher, regex matcher, and grep output printer
│   │   ├── inflate/          # hc-inflate: decoder of raw DEFLATE and zlib streams with an output limit, of a raw DEFLATE stream handed over in pieces, and of the start of a raw DEFLATE stream, and src/deflate.rs for the compressor to raw DEFLATE and zlib streams, with no dependencies, behind hc-zip, unit tests in src/tests.rs
│   │   ├── internal/         # hc-internal: re-exports the search crates as hc_internal::{args, base64, crc32, encoding, find, gitconfig, gnu, grep, ignore, inflate, json, memchr, nfc, par, pcre, re, ucd, unixhome, url, walker}
│   │   ├── json/             # hc-json: JSON writer with compact and indented output and JSON reader into a tree of values, with no dependencies, behind the JSON printer of hc-grep, the summary of hrg, jwt of hc-hash, and httpload of hc-net, unit tests in src/tests.rs
│   │   ├── memchr/           # hc-memchr: first and last place of one, two, or three bytes, count of a byte, and substring finder with no dependencies, behind hc-re, hc-pcre, hc-gnu, hc-grep, hc-fs, hc-walker, and hrg, unit tests in src/tests.rs
│   │   ├── par/              # hc-par: parallel searches and maps over index ranges and slices on scoped threads with a process-wide limit of helper threads, with no dependencies, behind hc-grep, the GNU search of hrg, hashcrack, zipcrack, jwt crack, enigma crack, ec pohlig-hellman, and the elliptic curve method of hc-math, unit tests in src/tests.rs
│   │   ├── pcre/             # hc-pcre: PCRE2 compatible regular expression engine, unit tests in src/tests.rs
│   │   ├── re/               # hc-re: regular expression engine with the syntax of the regex crate, unit tests in src/tests.rs, benchmark in benches/re.rs
│   │   ├── ucd/              # hc-ucd: Unicode 17 general categories, scripts, properties, case folding, and code point sets that hc-re and hc-pcre read, canonical decomposition and composition, the NFC form that hc-fs builds on macOS, and the bidi classes, joining types, and IDNA mapping that hc-url reads, unit tests in src/tests.rs
│   │   ├── url/              # hc-url: URL parser of the WHATWG URL Standard with relative resolution, IDNA hosts, Punycode, and percent-encoding, behind httpload of hc-net, unit tests in src/tests.rs
│   │   └── walker/           # hc-walker: parallel directory walker with gitignore rules, globs, overrides, and file types, unit tests in src/tests.rs
│   └── tools/
│       ├── analysis/         # hc-analysis: identification and inspection tools
│       │   ├── src/
│       │   │   ├── cipherid.rs       # Heuristic encoding/cipher identification
│       │   │   ├── entropy.rs        # Shannon entropy analysis
│       │   │   ├── filetype.rs       # File type identification from magic bytes
│       │   │   ├── frequency.rs      # Character frequency analysis
│       │   │   ├── hexdump.rs        # Hex dump display
│       │   │   ├── strings.rs        # Printable string extraction (ASCII and UTF-16LE)
│       │   │   └── strtools.rs       # String tools (reverse, ord, chr)
│       │   └── tests/
│       │       ├── cipherid_test.rs
│       │       ├── entropy_test.rs
│       │       ├── filetype_test.rs
│       │       ├── frequency_chi_ioc_test.rs
│       │       ├── frequency_test.rs
│       │       ├── hexdump_test.rs
│       │       ├── strings_test.rs
│       │       └── strtools_test.rs
│       ├── crack/            # hc-crack: password cracking and wordlists
│       │   ├── src/
│       │   │   ├── hashcrack.rs      # Hash cracking (dictionary, rules, mask, hybrid, brute-force, lookup)
│       │   │   ├── wordgen.rs        # Random, exhaustive, and mask string generation
│       │   │   └── zipcrack.rs       # ZIP password cracking (ZipCrypto and WinZip AES)
│       │   └── tests/
│       │       ├── hashcrack_ext_test.rs
│       │       ├── hashcrack_test.rs
│       │       ├── wordgen_test.rs
│       │       └── zipcrack_test.rs
│       ├── net/              # hc-net: network tools
│       │   ├── src/
│       │   │   ├── httpload/         # Concurrent HTTP load generation, with its response head parser (head.rs) and latency histogram (histogram.rs)
│       │   │   └── portscan.rs       # nmap output parsing and port scanning
│       │   └── tests/
│       │       ├── head_test.rs
│       │       ├── histogram_test.rs
│       │       ├── httpload_test.rs
│       │       └── portscan_test.rs
│       ├── roots/            # hc-roots: the root certificates that Mozilla trusts for TLS servers, as trust anchors
│       │   ├── src/          # lib.rs with Anchor, and tables.rs with TLS_SERVER_ROOTS
│       │   └── tests/        # roots_test.rs
│       ├── solve/            # hc-solve: automatic decoding and solving
│       │   ├── src/
│       │   │   ├── autodecode.rs     # Auto-detect and decode common encodings
│       │   │   ├── chain.rs          # Chain multiple operations (CyberChef-style)
│       │   │   └── solve.rs          # Aggressive auto-solve across encodings and classic ciphers
│       │   └── tests/
│       │       ├── autodecode_aggressive_test.rs
│       │       ├── autodecode_test.rs
│       │       ├── chain_test.rs
│       │       └── solve_test.rs
│       ├── tls/              # hc-tls: TLS 1.3 and TLS 1.2 client used by httpload
│       │   ├── src/          # Config and Error in lib.rs, Stream and the handshakes in stream.rs, records, codec, key schedule, suites, and the session cache
│       │   └── tests/        # stream_test.rs drives Stream against a server written in the test, with its certificate in tests/data
│       ├── tls-provider/     # hc-tls-provider: the cryptography of hc-tls and hc-x509
│       │   ├── src/          # AEAD with AES-GCM and its GHASH, hashes, HMAC and HKDF, key shares, signatures, and random bytes
│       │   └── tests/        # {module}_test.rs files, with shared helpers in tests/common/mod.rs
│       ├── x509/             # hc-x509: X.509 server certificate verification used by hc-tls
│       │   ├── src/          # certificate parsing, path building to hc-roots, constraints, names, signatures, and time
│       │   └── tests/        # {module}_test.rs files with certificates under tests/data and shared helpers in common, chain, encode, and edit
│       └── zip/              # hc-zip: ZIP reader with ZipCrypto and WinZip AES decryption behind zipcrack of hc-crack
│           ├── src/          # Archive and entries (lib.rs), ZipCrypto (zipcrypto.rs), WinZip AES (winzip.rs), and CP437 names (cp437.rs)
│           └── tests/        # zip_test.rs
├── docs/
│   ├── architecture.md       # Crates and modules, index of the design notes
│   ├── architecture/         # Design notes with diagrams, one file per topic
│   ├── claude/               # Parts of CLAUDE.md and AGENTS.md, each read for one kind of work
│   ├── readme/               # User guides of the commands, one file per category of README.md
│   └── hgrep-hfind-performance.md # Design differences behind the speed of hgrep and hfind
├── fuzz/                     # cargo-fuzz targets, a nested workspace that depends on crates/app/happy-cracking
├── .cargo/config.toml        # Builds x86_64-unknown-linux-gnu with target-cpu=x86-64-v3
├── .clusterfuzzlite/         # ClusterFuzzLite Dockerfile, build.sh, and project.yaml
├── .github/bench/            # hc-re.py, tools.py, and noise.py, which bench.yml runs to compare a pull request with its base
│   └── noise/                # noise-bench, a program outside the workspace that times hc-noise, built for both sides
└── .github/workflows/
    ├── bench.yml             # Benchmarks of hc-re, the search tools, and hc-noise on macOS when the benchmark label is put on a pull request
    ├── cflite_batch.yml      # ClusterFuzzLite batch fuzzing
    ├── cflite_cron.yml       # ClusterFuzzLite pruning and coverage
    ├── cflite_pr.yml         # ClusterFuzzLite PR fuzzing
    ├── pr-body.yml           # Strip attribution lines from pull request bodies
    ├── release.yml           # Publish every crate to crates.io on a version tag
    └── static-check.yml      # CI pipeline
```

Each crate under `crates/` sits in a group directory (`app`, `crypto`, `search`, or `tools`) and is named after its package without the `hc-` prefix. Every crate except `happy-cracking` has its own `README.md`; `happy-cracking` uses the root `README.md` through `readme = "../../../README.md"`.

Companion binaries ship from separate workspace packages: `cargo install hrg` installs `hrg`, `hgrep`, and `hg`, and `cargo install hfd` installs `hfd` and `hfind`. `cargo install happy-cracking` installs only `happy-cracking`. Shared walker, search, printer, regex, encoding, and filesystem helpers live in the crates under `crates/search/`, and the public `hc-internal` library at `crates/search/internal/` re-exports them for `hrg`, `hfd`, and other crates that depend on it, among them `hc-find` as `hc_internal::find` and `hc-args` as `hc_internal::args`, together with `hc-base64` as `hc_internal::base64`, `hc-noise` from `crates/crypto/noise/` as `hc_internal::noise`, `hc-ucd` as `hc_internal::ucd`, `hc-url` as `hc_internal::url`, `hc-json` as `hc_internal::json`, `hc-par` as `hc_internal::par`, `hc-inflate` as `hc_internal::inflate`, and `hc-memchr` as `hc_internal::memchr`. Each crate under `crates/` except `happy-cracking` has its own `README.md`, which crates.io shows on the crate page; `happy-cracking` points `readme` at the root `README.md`. `httpload` in `hc-net` opens its TLS connections with `hc_tls::Stream` from `crates/tools/tls/`, a pure Rust TLS 1.3 and TLS 1.2 client that checks certificates with `hc-x509` from `crates/tools/x509/` and takes its cryptography from `hc-tls-provider` from `crates/tools/tls-provider/`, which verifies signatures only, signs nothing, and takes the AES of AES-GCM from `hc-aes`, ChaCha20-Poly1305, X25519, the Edwards25519 points, and random bytes from `hc-noise`, and its big integers from `hc-bigint`. The root certificates that `httpload` trusts come from `hc_roots::TLS_SERVER_ROOTS` of `crates/tools/roots/`. `hc-bigint` in `crates/crypto/bigint/` holds the big integers of `hc-math`, of Base58 and Base62 in `hc-encoding`, and of `hc-tls-provider`. `hc-aes` in `crates/crypto/aes/` holds the AES of the WinZip AES entries of `hc-zip` and of the AES-GCM of `hc-tls-provider`. Every package takes its version from `[workspace.package]`, and every `hc-*` crate is pinned with `=` in `[workspace.dependencies]`, so bump them together; the release workflow publishes every package from one tag.
