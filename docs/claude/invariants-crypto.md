# Invariants of the Encodings, the Ciphers, the Hashes, the Math, the Big Integers, AES, and Noise

## Limits and their order

- A size check runs before the parsing, the decoding, or the hashing that it
  protects. The `check_*_input_len` functions lower the limit they are given
  to the constant of their module with `min`, so a caller cannot raise it.
  The DoS tests, such as `crates/crypto/hash/tests/hash_test.rs`,
  `crates/crypto/hash/tests/jwt_test.rs`, and
  `crates/crypto/math/tests/rsa_dos.rs`, expect a refusal within a time limit.
- `decode_hex_with_limit` in `crates/crypto/encoding/src/hex.rs` never raises
  its limit above `MAX_HEX_BYTES`, 16 MiB, and refuses an input by its number
  of characters before it decodes. `otp`, `xor`, `bitrot`, `padding`, and
  `ecb-detect` of `aes` in `hc-symmetric` rely on it. The other subcommands of
  `aes` refuse data longer than `MAX_AES_BYTES`, 16 MiB, in `bounded_aes_hex`
  before `decode_text` decodes them in place. The keys of AES and DES decode
  with the key length as the limit.
- `base58` and `base62` check `MAX_BASE58_BYTES` and `MAX_BASE62_BYTES`,
  64 KiB, before the conversion to `BigUint`, and after the trim when they
  decode. `a1z26` refuses a third digit while it reads, before it converts the
  number.
- The brute force, crack, and solve subcommands check their input limits in
  `run`, such as `MAX_BRUTEFORCE_BYTES` of `caesar`, `affine`, `railfence`,
  and `xor`, `MAX_CRACK_BYTES` of `vigenere`, and `MAX_SOLVE_BYTES` and
  `MAX_SOLVE_ITERATIONS` of `substitution`, and the library functions stay
  unbounded. `railfence` returns its input unchanged when the rails are as
  many as the characters or more, and brute force stops at `MAX_RAILS`,
  10,000.
- `columnar` checks the length of its key and `adfgvx` the length of its
  transposition key, both at most 1,000,000, before they check the
  characters. `enigma crack` checks `MAX_CRACK_LETTERS`, 4096, and
  `MAX_CRACK_HITS`, 256, before the search, and the parallel search refuses
  more than `MAX_SCANS`, 20,000,000, scans.
- `zero_pad` takes a block size of at most `MAX_ZERO_PAD_BLOCK_SIZE`, 16 MiB.
  `xor crib` keeps at most `MAX_CRIB_HITS`, 10,000, hits.
- The JWT functions refuse a token longer than `MAX_JWT_LEN`, 64 KiB, and
  split it with `splitn` into at most 4 parts, so a token of many dots does
  no extra work. A wordlist or a key file is read through `take` of its limit
  plus one byte, and a test reads `/dev/zero`.
- `hashid` measures the length after the trim, against `MAX_HASHID_LEN`,
  4096. The verify subcommands of `hmac` refuse a tag longer than
  `MAX_HMAC_TAG_HEX_LEN`, 128, characters before they decode it and compare
  with `ct_eq`, which reads every byte. The length arithmetic of `hash-ext`
  is checked arithmetic.

## Number theory and public keys

- `modpow` refuses a modulus of 0 with `Modulus must be non-zero`, and both
  Montgomery types refuse an even modulus. `compute_d` refuses a `p` or `q`
  of 0 before it subtracts 1, and `big_modpow` of `rsa` refuses a modulus of
  0, as `rsa_compute_d_dos.rs` and `rsa_zero_mod_fix.rs` check.
- Every operand of `rsa`, `ec`, and `dh` has at most 16,384 bits, and a
  decimal argument is checked against 4933 digits before it is parsed. `rsa
  hastad` takes an `e` and a number of values of at most `MAX_HASTAD_E`, 64.
  `rsa auto` cuts the steps of Fermat's method to `MAX_FERMAT_ITERS` and the
  bound of Pollard's p − 1 to `MAX_POLLARD_P1_BOUND`, both 10,000,000,
  instead of refusing them.
- `pollard_rho` stops after `1 << 20` steps and returns the number when it
  finds no factor. `primes::factorize` never keeps a composite number as a
  factor: what Pollard's Rho leaves goes to the elliptic curve method, which
  runs until it splits the number, and `primes_dos.rs` requires the split of
  a 118-bit product of two primes within 2 seconds.
- `pollard_rho_biguint` ends at the first walk that passes 1000000 steps
  of `r` without a factor, and `ecm_biguint` ends after 64 curves with
  stage 1 up to 10000 and stage 2 up to about 1050000, so both are bounded
  for any modulus. `ecm::factor` takes the factor of the lowest `sigma` of
  the first batch that finds one, which is the lowest `sigma` that finds
  one at all, so the output is the same on every thread count.
- Every `ec` subcommand checks that its points lie on the curve before it
  computes, and `is_on_curve` returns `false` for a modulus of 0. The
  baby-step giant-step searches of `ec` and `dh` and the search of the order
  of a point stop at `1 << 22` steps, as `ec_dos.rs` and `dh_dos.rs` check.
- `dh::baby_step_giant_step` solves one baby-step giant-step per digit of
  each prime power of the order, refuses a prime factor `q` with
  `isqrt(q) + 1` above `1 << 22` before any search, and returns `x` only
  after `g^x = target mod p` holds, so an order that `g` does not have
  gives an error and never a wrong logarithm.
- `curve::search` runs the baby-step giant-step of `ec pohlig-hellman` for an
  odd modulus above 1. It matches points by the low limb of their `x`, so it
  returns a logarithm only after `scalar_multiply` reaches the target with
  it, and it returns `None` when a `z` has no inverse or the giant stride is
  the point at infinity, which sends `bsgs_ecdlp` to its loop on `BigInt`,
  the path of every other modulus.
- `Field` takes operands below its modulus on slices of `limbs()` limbs, and
  the output slice of `mul`, `add`, and `sub` is never one of the inputs.

## Big integers

- `hc-bigint` has no `unsafe` and no dependency. Its crate root exports
  `BigUint`, `BigInt`, `ParseBigIntError`, and `TryFromBigIntError`, and its
  modules stay private.
- `BigUint` keeps a value below 2^128 as `Repr::Small` and a larger one as
  `Repr::Large` with at least 3 limbs and a top limb that is not zero, and
  `BigInt` never holds a negative zero. `PartialEq` and `Eq` are derived and
  `Hash` reads the representation, so every result is built through
  `from_vec`, `from_slice`, or `normalize`, which trim the zero top limbs and
  move a value of 2 limbs or fewer to `Small`. `uint_test.rs` checks that
  values built from bytes, from arithmetic, and from text, and a value that
  shrank below 2^128, are equal and hash the same.
- The names of the types, the methods, and the errors follow num-bigint, and
  so do the messages. `/` and `%` by zero panic with
  `attempt to divide by zero`, a subtraction below zero with
  `Cannot subtract b from a because b is larger than a.`, `modpow` with a modulus of 0 with
  `attempt to calculate with zero modulus!`, and `nth_root(0)` with
  `root degree n must be at least 1`, which `should_panic` tests pin.
  `ParseBigIntError` prints `cannot parse integer from empty string` or
  `invalid digit found in string`, and `TryFromBigIntError` prints
  `out of range conversion regarding big integer attempted`.
- `from_str_radix` takes one leading `+`, letters of either case, and `_`
  between digits, and refuses an empty string, a leading `_`, and any other
  character, as num-bigint does. `BigInt::from_str_radix` also takes one
  leading `-` in place of the `+`.
- `sqrt`, `cbrt`, and `nth_root` return the exact floor of the root. The
  estimate of `sqrt_near` and `root_near` is the floor or one above it, and
  one check of its square or nth power against the value removes the one
  above. `/` of `BigInt`
  truncates toward zero, `%` takes the sign of the dividend, and `>>` rounds
  toward negative infinity.
- The tests cross every threshold of the algorithms: products and squares
  at 40 and 300 limbs cross `KARATSUBA`, 32 limbs, and `TOOM3`, 256 limbs, a
  100-limb divisor of a dividend of about 350 limbs crosses
  `BURNIKEL_ZIEGLER`, 64 limbs, numbers of 600 decimal digits cross
  `DIRECT_LIMBS`, 16 limbs, numbers of 12000 decimal digits cross
  `HORNER_CHUNKS`, 600 chunks of 19 digits, and the exponents of
  `monty_test.rs` reach every width of the sliding window. A change of a
  threshold keeps a test on each side of it.

## Noise and its primitives

- `hc-noise` has no `unsafe` and no dependency. A choice that depends on a
  secret, the swap of the X25519 ladder, the entry of the fixed-base table,
  and the tag comparison of `aead`, goes through a mask whose input passes
  `std::hint::black_box`, never through a branch or an index.
- `aead::open` and `aead::open_in_place` compare the tag before they
  decrypt, so a refused buffer keeps its ciphertext. `x25519::shared_secret`
  returns `None` for an all-zero result.
- `Handshake` refuses a step out of order with `Error::Order`, and after a
  failed step it refuses every later one. `Transport` refuses the counter
  `u64::MAX` with `Error::Nonce` and a message above `MESSAGE`, 65535 bytes,
  with `Error::Length`. `Keypair` and `Transport` overwrite their secrets
  with zeros in `Drop`. A dropped `Handshake` overwrites its chaining key
  and cipher key with zeros through `fill(0)` plus `black_box`, which
  `wipe_secret_overwrites_bytes` of `noise.rs` pins. `hmac` overwrites its
  inner and outer pads with zeros through `fill(0)` plus `black_box` after
  it has hashed them, which `wipe_secret_overwrites_a_blake2s_block` of
  `noise.rs` pins. `hkdf` overwrites its temporary HMAC-BLAKE2s output
  through `fill(0)` plus `black_box` after it has derived the two keys,
  which `wipe_secret_overwrites_bytes` of `noise.rs` pins, and
  `hkdf_keeps_its_two_keys` pins the two keys.
- The messages, the handshake hash, and the transport messages that
  `noise_test.rs` pins come from snow 0.10.3 with the same keys, so a change
  that alters them breaks interoperation with snow and with every other
  implementation of the same handshake.
- The hot loops keep the shapes that LLVM vectorizes: the lane loop of
  `chacha20` in its own `#[inline(never)]` function, bounded by
  `count.min(LANES)`, on aarch64 the groups of `GROUP` lanes, each a loop
  of exactly `HALF` lanes that runs two blocks with their steps interleaved,
  the rounds written as macros because the workspace
  lints refuse `#[inline(always)]`, and the 26-bit lanes of `poly1305`
  only under `cfg!(target_feature = "avx2")` from 1024 bytes and on aarch64
  from 4096 bytes, where they beat the 44-bit limbs.

## AES

- `hc-aes` has no `unsafe` and no dependency. `Aes` and its `Keystream`,
  in every pass of 8 to 128 blocks, read no memory at an address that depends
  on the key or the data and take no branch on them, and the AES-GCM of
  `hc-tls-provider` runs on them. `TableAes` and the table blocks of
  `HybridAes` index their tables with bytes of the state, so their timing
  depends on the cache. Only the WinZip AES entries of `hc-zip`, which
  `zipcrack` decrypts with passwords that it tries itself, and the `aes`
  command of `hc-symmetric`, which takes its key and data from the command
  line of the person who runs it, run on `TableAes` and `HybridAes`.
- The encryption round keys of `fixslice`, `wide`, and `sliced` carry
  `INPUT_MASK` and `OUTPUT_MASK` of `sbox`, which `sbox::forward` expects on
  its inputs and leaves on its outputs, so a change to the masks or to the
  gates of `forward` changes the round keys with them. A state that enters the
  bitsliced rounds from elsewhere, as the second-round states of the table
  rounds do in `RoundKeys::encrypt_counters_with`, gets `INPUT_MASK` before
  the first `forward`. `sbox::inverse` and the decryption keys carry no masks.
- `Aes::new`, `TableAes::new`, and `HybridAes::new` return `None` for a key of
  any length other than 16, 24, or 32 bytes.
- `table_test.rs` pins the examples of appendix C of FIPS-197 for the three
  key lengths, and `aes_test.rs` pins the ECB vectors of NIST. `aes_test.rs`
  compares `Aes` with `TableAes` on runs of 1 to 20 blocks and of 24 to 130
  blocks, which reach the 16, 32, and 64-block passes, `keystream_test.rs`
  compares `Keystream::fill` with `TableAes` on each counter block from starts
  inside and at the edge of a run of 128 and across the wrap of the counter,
  and `table_test.rs` compares `encrypt_blocks` and `decrypt_blocks` of
  `HybridAes` and of `TableAes` with `TableAes` one block at a time on runs of
  0 to 60 blocks, so a change to a round, the key schedule, a table, a pass,
  the four blocks side by side of `TableAes`, or the split of `HybridAes`
  keeps all three types equal. `plan` in `hybrid.rs` decides by processor
  whether `HybridAes` pairs bitsliced passes at all, so these tests reach the
  pairs only on a processor that pairs, such as every aarch64 runner.
  `table_test.rs` also compares `apply_ctr_le` with `TableAes` on each
  counter, including counters that
  change more than their low byte and that wrap, so a change to the
  precomputed first two rounds or to the bitsliced placement of the second
  round keeps the counter mode equal to the block cipher.
- The processors that `plan` pairs, `ENCRYPT_HYBRID_BLOCKS` and
  `DECRYPT_HYBRID_BLOCKS` of `aes_cipher`, and the 16 KiB pieces of its
  output follow timings of the `aes` command against its base on the x86_64
  and Apple Silicon runners of CI, and a change to them needs the same
  timings.

## Output and pinned results

- A subcommand that prints a candidate derived from its input escapes the
  control characters through a `display_*` function, and the library returns
  the raw text. `jwt decode` and `jwt analyze` print through
  `display_jwt_text`.
- `substitution solve` seeds its generator with 42, so a change to the seed
  or to `BIGRAM_HUNDREDTHS` changes the key that `substitution_test.rs` pins.
  `enigma_test.rs` pins the double stepping, the two turnovers of the rotors
  VI to VIII, and the ciphertext `BDZGO`.
- `crc32_forge_test.rs` checks that the suffix forged from bytes and from hex
  is the same and reaches the target for data of every length from 0 to 24
  bytes, and pins the suffix `7fd9a5c6` for `deadbeef` and `cafebabe`.
- The steps of 32 and the scalar paths of `hex` match a byte by byte
  `{byte:02x}` encoder and return the original bytes in their tests, and the
  decoder of
  Quoted-Printable matches a byte by byte reference in its tests.
  `const` assertions in `nato.rs` and `semaphore.rs` stop the build when a
  decode table misses a code.
- The crates of this file contain no `unsafe`. `hex` checks no CPU feature
  at run time, and `rot.rs` and `atbash.rs` stay scalar loops that LLVM
  vectorizes.
