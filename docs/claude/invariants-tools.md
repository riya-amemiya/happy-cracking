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
  wrong password that passes the check byte costs no full decryption.
  `zip_test.rs` compares its results with archives that the `zip` crate
  writes.
- `auto --recursive` refuses a depth above `MAX_DECODE_DEPTH`, 12, and stops
  at `MAX_TREE_NODES`, 256, nodes. `chain` refuses more than 50 operations
  before it runs any and checks the 50 MiB of `MAX_OUTPUT_SIZE` before and
  after each operation. `solve` checks `MAX_SOLVE_BYTES`, 64 KiB, of input,
  `MAX_SOLVE_TOP`, 32, and the iterations of the substitution solver before
  it starts.

## hc-net and hc-tls-provider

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
- Every rustls config of `httpload` ends in `with_no_client_auth()`, and the
  verifier of `--insecure` still checks the signature of the handshake with
  `SUPPORTED_SIG_ALGS`.
- `load_private_key` of `hc-tls-provider` refuses every key, and `provider()`
  returns 9 cipher suites and the 3 groups X25519, secp256r1, and secp384r1,
  as `crates/tools/tls-provider/tests/lib_test.rs` checks.
- The AEADs of `hc-tls-provider` check the tag before they decrypt, so a
  refused buffer keeps its ciphertext, and the key exchanges overwrite their
  secret with zeros in `Drop`. A peer share of X25519 that gives an all-zero
  secret and a P-256 or P-384 share off the curve are refused.
- An RSA key has 2048 to 8192 bits and an odd exponent of at least 3 and at
  most 33 bits, and a TLS 1.2 record holds at most `MAX_FRAGMENT_LEN`, 16384,
  bytes of plaintext.
