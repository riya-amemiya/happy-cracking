# Invariants of the Command Line and the Tools

## The happy-cracking command line

- `readme_documents_every_cli_command` in
  `crates/app/happy-cracking/tests/cli_help_test.rs` reads the commands of
  `happy-cracking --help` and fails for a command that `README.md` does not
  name in backticks, so a new command gets a row in the table of its category
  in `README.md`. The same file checks that the help names `hgrep`, `hfind`,
  `hfd`, `hg`, and `hrg`, and that `README.md` names them in backticks.
- A command that prints text derived from its input escapes the control
  characters, while the library function keeps the raw text. The CLI tests of
  `affine`, `autodecode`, `caesar`, `jwt`, `portscan`, `railfence`, `rc4`,
  `solve`, `substitution`, `vigenere_crack`, `xor`, and `zipcrack` check that
  no `U+001B` reaches the terminal.
- A reader of a file with a size limit wraps the file in `take` of the limit
  plus one byte, so that `/dev/zero` and other endless files fail instead of
  filling memory. `hashcrack`, `zipcrack`, `strings`, `filetype`, and
  `portscan` have a test with `/dev/zero`.

## hc-crack, hc-solve, and hc-analysis

- `MAX_BRUTE_SPACE`, 1,000,000,000 candidates, and `MAX_BRUTE_LEN`, 32, bound
  every brute force, mask, hybrid, and random key space of `hashcrack` and
  `zipcrack`. `hashcrack` checks the length of the target hash before it opens
  a file and decodes the target only after the parameters pass, and checks the
  count and the length of the rules before it opens the wordlist.
- `wordgen` refuses a carriage return or a line feed in a character set or a
  mask literal, keeps at most `MAX_CHARSET_LEN`, 256, distinct characters and
  `MAX_OUTPUT_LEN`, 4096, characters, asks for `--force` above
  `MAX_CANDIDATES`, 1,000,000,000, outputs, and refuses an overflow of `u128`
  even with `--force`.
- `candidate_from_index` and `MaskPlan::candidate` in
  `crates/tools/crack/src/wordgen.rs` return the candidates in the order that
  the writers of `wordgen` print, because `zipcrack` splits a search between
  threads by index.
- `zipcrack` accepts a password only for an archive with an encrypted entry
  whose entries all decrypt within `MAX_VERIFY_UNCOMPRESSED`, 16 MiB, in all,
  and refuses an archive of more than `MAX_ZIP_ENTRIES`, 10,000, entries.
- `hc-zip` has no `unsafe`. `Entry::decrypt` in `crates/tools/zip/src/lib.rs`
  returns the content only when its CRC-32 matches, except for an AE-2 entry
  of WinZip AES, which stores no CRC-32. A ZipCrypto entry with Deflate is
  decrypted in steps of `PROBES`, 256 bytes, 4 KiB, and 64 KiB, and a start
  that `hc_inflate::inflate_prefix` finds invalid ends the decryption, so a
  wrong password that passes the check byte costs no full decryption. A
  WinZip AES entry returns nothing unless its HMAC-SHA1 matches, also when
  `winzip::inflate` decompresses the pieces while the HMAC runs on another
  thread. `Prf::new` overwrites its padded HMAC key block with zeros through
  `fill(0)` plus `black_box` after it has hashed the inner and outer pads,
  which `wipe_secret_overwrites_bytes` of `winzip.rs` pins, and
  `prf_keeps_its_block` pins the first PBKDF2-HMAC-SHA1 block of a
  generated 8-byte password and 16-byte salt with 1,000 iterations.
  `block_lanes` overwrites the eight padded key blocks the same way after
  `keyed`.
  `zip_test.rs` compares its results with archives that the `zip` crate
  writes.
- `auto --recursive` refuses a depth above `MAX_DECODE_DEPTH`, 12, and stops
  at `MAX_TREE_NODES`, 256, nodes. `chain` refuses more than 50 operations
  before it runs any and checks the 50 MiB of `MAX_OUTPUT_SIZE` before and
  after each operation. `solve` checks `MAX_SOLVE_BYTES`, 64 KiB, of input,
  `MAX_SOLVE_TOP`, 32, and the iterations of the substitution solver before
  it starts.

## hc-net, hc-tls, hc-x509, and hc-tls-provider

- `portscan` validates the target and the `--args` of nmap before it starts
  nmap, and removes the environment variables that change the nmap it runs.
  `portscan scan` prints nmap's output through `display_nmap_output`, which
  keeps newline and tab and escapes the other control characters, while
  `run_nmap` and `parse_nmap_output` keep the raw text.
- `httpload` refuses a carriage return, a line feed, or a NUL byte in a
  header name or value both where it parses a header line and where it builds
  the request. A redirect stays on the same origin and refuses user
  information, and the URL of the report drops it. Its limits, such as
  `MAX_CONNECTIONS`, 4096, `MAX_REQUESTS`, 50,000,000, and `MAX_REDIRECTS`,
  20, sit at the top of `crates/tools/net/src/httpload/mod.rs`.
- `httpload` checks the chain and the name of every server against
  `hc_roots::TLS_SERVER_ROOTS` through `Config::new` of `hc-tls`, and
  `Config::insecure()` of `--insecure` skips both but still checks the
  signature of the handshake with the key of the first certificate.
- `hc-tls` holds no private key and answers a `CertificateRequest` with an
  empty `Certificate`, and `hc-tls-provider` verifies signatures and makes
  none.
- `hc-tls` offers 9 cipher suites, the 3 groups X25519, secp256r1, and
  secp384r1, and the 9 signature schemes of `Scheme::ALL`, and refuses a
  PKCS#1 v1.5 scheme in TLS 1.3. A record holds at most `MAX_PLAINTEXT`,
  16384, bytes of plaintext, a TLS 1.3 record at most 16640 bytes of
  ciphertext and 16385 bytes of inner plaintext, a handshake message at most
  65535 bytes, and the server may send at most 2 `ChangeCipherSpec` records
  in a TLS 1.3 handshake. Each `Error` except `AlertReceived` sends its fatal alert, and a
  `Stream` that failed refuses every later read and write.
- The session cache of a `Config` keeps at most 256 servers and 8 TLS 1.3
  tickets for each, cuts a ticket lifetime to 604800 seconds, uses a ticket
  once, and removes the TLS 1.2 session of a server after a TLS 1.3 handshake
  with it and after a resumption whose `Finished` does not decrypt.
- A refused buffer of the AEADs of `hc-tls-provider` keeps its ciphertext:
  ChaCha20-Poly1305 and AES-GCM records of at most 96 bytes check the tag
  before they decrypt, and a longer AES-GCM record decrypts while it hashes
  and runs its keystream over the buffer again when the tag does not match.
  `tampered_ciphertext_is_rejected_and_left_encrypted` of `aead_test.rs` and
  `open_rejects_bad_tag_on_long_text_and_keeps_ciphertext` of `gcm_test.rs`
  pin both paths. `KeyShare` overwrites its secret with zeros in `Drop`
  through `fill(0)` plus `black_box`, the same shape as `Keypair`. `hmac::sign`
  overwrites its padded key block with zeros through `fill(0)` plus
  `black_box` before the outer hash finishes, which
  `wipe_secret_overwrites_bytes` of `hmac.rs` pins. `hkdf_expand` refuses a
  length above 255 times the hash length, as RFC 5869 requires, and overwrites
  the leftover last HMAC block and the truncated tail with zeros through
  `fill(0)` plus `black_box` before it returns, which
  `hkdf_expand_refuses_more_than_255_blocks` and `hkdf_expand_keeps_its_okm`
  of `hmac.rs` pin. `schedule::prf` overwrites its leftover HMAC chain and the
  truncated tail with zeros through `fill(0)` plus `black_box` before it
  returns, which `wipe_secret_overwrites_bytes` and `prf_keeps_its_okm` of
  `schedule.rs` pin. A
  TLS 1.3 ticket overwrites its PSK and a TLS 1.2 session overwrites its
  master secret with zeros in `Drop`, which `wipe_secret_overwrites_bytes` and
  `clone_of_tls12_session_keeps_its_master_after_original_drops` of `cache.rs`
  pin. A peer share of X25519 that gives an all-zero secret and a P-256 or
  P-384 share off the curve are refused.
- AES-GCM runs AES on the constant-time `Aes` and `Keystream` of `hc-aes`
  and multiplies by powers of `H` with masked integer multiplications. Its
  GHASH tables, built after a key has hashed 32 KiB, are indexed by the bytes
  of the ciphertext, the additional data, and the lengths alone, never by
  the key, `H`, or the plaintext.
- An RSA key has 2048 to 8192 bits and an odd exponent of at least 3 and at
  most 33 bits.
- `hc-x509` builds a path with at most 6 intermediates and stops after 100
  signature checks, 200000 tries of an intermediate, or 250000 name
  comparisons, and refuses the keys under `crates/tools/x509/src/distrusted`
  wherever they sit on the path.
